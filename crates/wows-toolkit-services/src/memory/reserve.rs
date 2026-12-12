//! The allocator that holds a block in reserve and gives it up when an allocation is refused.
//!
//! A refused allocation aborts the process. Giving up the reserve lets the allocation that was
//! refused, and the work that follows it, complete; the watcher then releases cached data and
//! takes the reserve again once memory is available.

use std::alloc::GlobalAlloc;
use std::alloc::Layout;
use std::alloc::System;
use std::num::NonZeroU64;
use std::ptr;
use std::sync::atomic::AtomicPtr;
use std::sync::atomic::AtomicU64;
use std::sync::atomic::AtomicUsize;
use std::sync::atomic::Ordering;

use super::ByteCount;

/// The size of the reserve block.
pub const RESERVE_SIZE: ByteCount = ByteCount::mib(64);

/// The reserve's alignment. A block this large is mapped on its own by every supported system
/// allocator, so freeing it returns the whole commitment at once.
const PAGE: usize = 4096;

/// Refused allocations seen by a [`ReserveAlloc`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Failures {
    /// How many allocations were refused this session.
    pub count: NonZeroU64,
    /// The size of the most recent refused request.
    pub last_request: ByteCount,
}

/// What the memory watcher needs of the installed allocator.
pub trait Reserve: Sync {
    /// The refused allocations so far, `None` when there were none.
    fn failures(&self) -> Option<Failures>;
    /// Whether the reserve block is held.
    fn is_held(&self) -> bool;
    /// Takes the reserve block if it is not held. Returns whether it is held afterward.
    fn take(&self) -> bool;
}

/// A [`GlobalAlloc`] over `A` that frees a reserve block and tries once more when `A` refuses an
/// allocation.
///
/// Only atomics are used on the allocation path: it must not lock, allocate, log or unwind.
pub struct ReserveAlloc<A = System> {
    inner: A,
    reserve_layout: Layout,
    reserve: AtomicPtr<u8>,
    failures: AtomicU64,
    last_request: AtomicUsize,
}

impl<A> ReserveAlloc<A> {
    /// An allocator over `inner` with a reserve of [`RESERVE_SIZE`], not yet taken.
    pub const fn new(inner: A) -> Self {
        Self::with_reserve(inner, RESERVE_SIZE.get() as usize)
    }

    const fn with_reserve(inner: A, size: usize) -> Self {
        let reserve_layout = match Layout::from_size_align(size, PAGE) {
            Ok(layout) => layout,
            Err(_) => panic!("the reserve size is a valid layout"),
        };
        Self {
            inner,
            reserve_layout,
            reserve: AtomicPtr::new(ptr::null_mut()),
            failures: AtomicU64::new(0),
            last_request: AtomicUsize::new(0),
        }
    }
}

impl<A: GlobalAlloc> ReserveAlloc<A> {
    /// Records a refused request of `size` bytes and frees the reserve if it is held.
    fn on_refusal(&self, size: usize) {
        self.last_request.store(size, Ordering::Relaxed);
        self.failures.fetch_add(1, Ordering::Release);
        let block = self.reserve.swap(ptr::null_mut(), Ordering::AcqRel);
        if block.is_null() {
            return;
        }
        // SAFETY: `block` was allocated by `inner` with `reserve_layout`, and the swap gave this
        // call sole ownership of it.
        unsafe { self.inner.dealloc(block, self.reserve_layout) };
    }
}

impl<A: GlobalAlloc + Sync> Reserve for ReserveAlloc<A> {
    fn failures(&self) -> Option<Failures> {
        let count = NonZeroU64::new(self.failures.load(Ordering::Acquire))?;
        let last_request = ByteCount::new(self.last_request.load(Ordering::Relaxed) as u64);
        Some(Failures { count, last_request })
    }

    fn is_held(&self) -> bool {
        !self.reserve.load(Ordering::Acquire).is_null()
    }

    fn take(&self) -> bool {
        if self.is_held() {
            return true;
        }
        // SAFETY: the layout has a nonzero size.
        let block = unsafe { self.inner.alloc(self.reserve_layout) };
        if block.is_null() {
            return false;
        }
        // Left untouched: Windows charges the commit when the block is allocated, which is the
        // limit a refused allocation hits there, and touching it would only add to the working set.
        if self.reserve.compare_exchange(ptr::null_mut(), block, Ordering::AcqRel, Ordering::Acquire).is_err() {
            // Another thread took the reserve first.
            // SAFETY: `block` was allocated above with the same layout and was not published.
            unsafe { self.inner.dealloc(block, self.reserve_layout) };
        }
        true
    }
}

// SAFETY: every request is forwarded to `inner`; the reserve is only ever freed through `inner`
// with the layout it was allocated with.
unsafe impl<A: GlobalAlloc> GlobalAlloc for ReserveAlloc<A> {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // SAFETY: the caller's contract for `layout` is passed on.
        let block = unsafe { self.inner.alloc(layout) };
        if !block.is_null() {
            return block;
        }
        self.on_refusal(layout.size());
        // SAFETY: as above. Tried again even when no reserve was held, as another thread may
        // have freed memory since.
        unsafe { self.inner.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        // SAFETY: the caller's contract for `layout` is passed on.
        let block = unsafe { self.inner.alloc_zeroed(layout) };
        if !block.is_null() {
            return block;
        }
        self.on_refusal(layout.size());
        // SAFETY: as above.
        unsafe { self.inner.alloc_zeroed(layout) }
    }

    unsafe fn dealloc(&self, block: *mut u8, layout: Layout) {
        // SAFETY: the caller's contract is passed on.
        unsafe { self.inner.dealloc(block, layout) }
    }

    unsafe fn realloc(&self, block: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        // SAFETY: the caller's contract is passed on. A refused realloc leaves `block` valid.
        let moved = unsafe { self.inner.realloc(block, layout, new_size) };
        if !moved.is_null() {
            return moved;
        }
        self.on_refusal(new_size);
        // SAFETY: as above.
        unsafe { self.inner.realloc(block, layout, new_size) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The system allocator, refusing the number of requests set in `refuse` before serving
    /// again. Frees are never refused.
    struct Refusing {
        refuse: AtomicUsize,
    }

    impl Refusing {
        fn refuse_next(&self, requests: usize) {
            self.refuse.store(requests, Ordering::SeqCst);
        }

        fn refuses(&self) -> bool {
            self.refuse.try_update(Ordering::SeqCst, Ordering::SeqCst, |left| left.checked_sub(1)).is_ok()
        }
    }

    unsafe impl GlobalAlloc for Refusing {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            if self.refuses() { ptr::null_mut() } else { unsafe { System.alloc(layout) } }
        }

        unsafe fn dealloc(&self, block: *mut u8, layout: Layout) {
            unsafe { System.dealloc(block, layout) }
        }

        unsafe fn realloc(&self, block: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
            if self.refuses() { ptr::null_mut() } else { unsafe { System.realloc(block, layout, new_size) } }
        }
    }

    const RESERVE: usize = 64 * 1024;

    fn allocator() -> ReserveAlloc<Refusing> {
        let alloc = ReserveAlloc::with_reserve(Refusing { refuse: AtomicUsize::new(0) }, RESERVE);
        assert!(alloc.take());
        alloc
    }

    fn layout(size: usize) -> Layout {
        Layout::from_size_align(size, 8).expect("a valid layout")
    }

    #[test]
    fn a_refused_request_frees_the_reserve_and_is_served_on_the_second_try() {
        let alloc = allocator();
        alloc.inner.refuse_next(1);

        let block = unsafe { alloc.alloc(layout(1000)) };
        assert!(!block.is_null());
        assert!(!alloc.is_held(), "the reserve was freed");
        let failures = alloc.failures().expect("the refusal was recorded");
        assert_eq!(failures.count.get(), 1);
        assert_eq!(failures.last_request, ByteCount::new(1000));

        unsafe { alloc.dealloc(block, layout(1000)) };
    }

    #[test]
    fn a_request_refused_twice_returns_null() {
        let alloc = allocator();
        alloc.inner.refuse_next(2);

        let block = unsafe { alloc.alloc_zeroed(layout(1000)) };
        assert!(block.is_null());
        assert!(!alloc.is_held());
    }

    #[test]
    fn a_refusal_with_no_reserve_held_is_recorded_and_tried_again() {
        let alloc = allocator();
        alloc.inner.refuse_next(1);
        let first = unsafe { alloc.alloc(layout(16)) };
        alloc.inner.refuse_next(1);

        let second = unsafe { alloc.alloc(layout(32)) };
        assert!(!second.is_null(), "the second try is made although nothing was freed");
        let failures = alloc.failures().expect("both refusals were recorded");
        assert_eq!(failures.count.get(), 2);
        assert_eq!(failures.last_request, ByteCount::new(32));

        unsafe {
            alloc.dealloc(first, layout(16));
            alloc.dealloc(second, layout(32));
        }
    }

    #[test]
    fn a_refused_realloc_keeps_the_contents_and_frees_the_reserve() {
        let alloc = allocator();
        let block = unsafe { alloc.alloc(layout(8)) };
        unsafe { block.write_bytes(7, 8) };
        alloc.inner.refuse_next(1);

        let moved = unsafe { alloc.realloc(block, layout(8), 4096) };
        assert!(!moved.is_null());
        assert!(!alloc.is_held());
        assert_eq!(unsafe { std::slice::from_raw_parts(moved, 8) }, &[7; 8]);
        assert_eq!(alloc.failures().map(|failures| failures.last_request), Some(ByteCount::new(4096)));

        unsafe { alloc.dealloc(moved, layout(4096)) };
    }

    #[test]
    fn the_reserve_is_taken_again_after_it_was_freed() {
        let alloc = allocator();
        alloc.inner.refuse_next(1);
        let block = unsafe { alloc.alloc(layout(64)) };
        assert!(!alloc.is_held());

        assert!(alloc.take());
        assert!(alloc.is_held());

        unsafe { alloc.dealloc(block, layout(64)) };
        assert!(alloc.release_for_test());
    }

    #[test]
    fn the_reserve_is_not_taken_while_the_inner_allocator_refuses() {
        let alloc = ReserveAlloc::with_reserve(Refusing { refuse: AtomicUsize::new(1) }, RESERVE);
        assert!(!alloc.take());
        assert!(!alloc.is_held());
        assert_eq!(alloc.failures(), None, "the reserve's own request is not a refusal of a caller's");
    }

    impl<A: GlobalAlloc> ReserveAlloc<A> {
        /// Frees the reserve, so a test does not leak it.
        fn release_for_test(&self) -> bool {
            let block = self.reserve.swap(ptr::null_mut(), Ordering::AcqRel);
            if block.is_null() {
                return false;
            }
            unsafe { self.inner.dealloc(block, self.reserve_layout) };
            true
        }
    }
}

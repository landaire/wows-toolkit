//! Memory pressure: the reserve allocator, the watcher that answers a refused allocation or low
//! available memory by releasing cached data, the constrained mode the caches size themselves by,
//! and the check made before a large load.

mod os;
mod reserve;

use std::sync::Arc;
use std::sync::LazyLock;
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;
use std::sync::atomic::AtomicU64;
use std::sync::atomic::Ordering;
use std::time::Duration;

pub use self::reserve::Failures;
pub use self::reserve::RESERVE_SIZE;
pub use self::reserve::Reserve;
pub use self::reserve::ReserveAlloc;

/// A quantity of memory in bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ByteCount(u64);

impl ByteCount {
    pub const fn new(bytes: u64) -> Self {
        Self(bytes)
    }

    pub const fn mib(mebibytes: u64) -> Self {
        Self(mebibytes << 20)
    }

    pub const fn gib(gibibytes: u64) -> Self {
        Self(gibibytes << 30)
    }

    pub const fn get(self) -> u64 {
        self.0
    }

    pub const fn saturating_sub(self, other: Self) -> Self {
        Self(self.0.saturating_sub(other.0))
    }
}

impl std::fmt::Display for ByteCount {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.0 >= 1 << 20 { write!(f, "{} MiB", self.0 >> 20) } else { write!(f, "{} bytes", self.0) }
    }
}

/// How large the caches may grow.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MemoryMode {
    Normal,
    /// The machine is small or memory has run short this session: caches keep less.
    Constrained,
}

/// Machines with less physical memory than this run constrained from the start.
pub const SMALL_MACHINE: ByteCount = ByteCount::gib(8);

impl MemoryMode {
    /// The mode of a machine with `total` physical memory, `None` when it is not known.
    pub fn of(total: Option<ByteCount>, pressured: bool) -> Self {
        if pressured || total.is_some_and(|total| total < SMALL_MACHINE) { Self::Constrained } else { Self::Normal }
    }
}

/// Set once memory has run short; it stays set for the session.
static PRESSURED: AtomicBool = AtomicBool::new(false);

/// The mode the caches are sized by. Read where a cache is filled, so a session that becomes
/// constrained keeps less from then on.
pub fn mode() -> MemoryMode {
    static TOTAL: LazyLock<Option<ByteCount>> = LazyLock::new(os::total_physical);
    MemoryMode::of(*TOTAL, PRESSURED.load(Ordering::Relaxed))
}

/// Marks the session constrained. Returns whether it was not already.
fn note_pressure() -> bool {
    !PRESSURED.swap(true, Ordering::Relaxed)
}

/// The memory available to allocations, `None` where the platform does not report it.
pub fn available() -> Option<ByteCount> {
    os::AvailableReader::new().read()
}

type Purge = Arc<dyn Fn() + Send + Sync>;

static PURGES: Mutex<Vec<(u64, Purge)>> = Mutex::new(Vec::new());
static NEXT_PURGE: AtomicU64 = AtomicU64::new(0);

/// A purge registered with [`register_purge`]. Dropping it removes the purge.
#[must_use = "dropping the registration removes the purge"]
pub struct PurgeRegistration(u64);

impl Drop for PurgeRegistration {
    fn drop(&mut self) {
        PURGES.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).retain(|(id, _)| *id != self.0);
    }
}

/// Registers `purge` to be run when memory runs short. It releases cached data and must not
/// wait on the UI thread.
pub fn register_purge(purge: impl Fn() + Send + Sync + 'static) -> PurgeRegistration {
    let id = NEXT_PURGE.fetch_add(1, Ordering::Relaxed);
    PURGES.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).push((id, Arc::new(purge)));
    PurgeRegistration(id)
}

/// Runs every registered purge.
///
/// Runs after an allocation was refused, so it allocates nothing itself: each purge is taken
/// from the list one at a time and run outside the lock, so a purge may drop a registration.
pub fn purge() {
    let mut index = 0;
    loop {
        let next = PURGES
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .get(index)
            .map(|(_, purge)| Arc::clone(purge));
        let Some(purge) = next else { break };
        purge();
        index += 1;
    }
}

/// Less available memory than this is treated as memory running short.
pub const LOW_AVAILABLE: ByteCount = ByteCount::mib(512);

/// Available memory at or above this has recovered: the reserve is taken again and a later drop
/// below [`LOW_AVAILABLE`] counts as a new shortage.
pub const RECOVERED: ByteCount = ByteCount::gib(1);

const POLL_INTERVAL: Duration = Duration::from_millis(250);

/// Starts the thread that watches for memory running short. `reserve` is the installed
/// allocator, `None` when another allocator is installed.
pub fn start_watcher(reserve: Option<&'static dyn Reserve>) -> std::io::Result<()> {
    std::thread::Builder::new().name("memory-watcher".to_owned()).spawn(move || watch(reserve)).map(drop)
}

fn watch(reserve: Option<&'static dyn Reserve>) {
    let mut reader = os::AvailableReader::new();
    let mut state = Watch::default();
    loop {
        std::thread::sleep(POLL_INTERVAL);
        let seen = Seen {
            failures: reserve.and_then(Reserve::failures),
            available: reader.read(),
            reserve_held: reserve.is_some_and(Reserve::is_held),
        };
        let response = state.observe(seen);

        // Released before anything is logged: the log lines allocate, and the reserve that made
        // room for them may already be spent.
        let constrained_now = response.purge && note_pressure();
        if response.purge {
            purge();
        }

        let available = seen.available.map_or_else(|| "not reported".to_owned(), |available| available.to_string());
        if let Some(failures) = response.refused {
            tracing::warn!(
                "memory: a request for {} was refused; the reserve was released ({} refusals this session, {available} available before caches were released)",
                failures.last_request,
                failures.count,
            );
        }
        if response.became_low {
            tracing::warn!("memory: {available} available, less than {LOW_AVAILABLE}; caches were released");
        }
        if constrained_now {
            tracing::warn!("memory: caches are held to their constrained sizes for the rest of the session");
        }
        if response.retake
            && let Some(reserve) = reserve
        {
            if reserve.take() {
                tracing::info!("memory: the reserve of {RESERVE_SIZE} is held again ({available} available)");
            } else {
                tracing::debug!("memory: the reserve of {RESERVE_SIZE} could not be taken again");
            }
        }
    }
}

/// One poll's readings.
#[derive(Clone, Copy, Debug)]
struct Seen {
    failures: Option<Failures>,
    available: Option<ByteCount>,
    reserve_held: bool,
}

/// What the watcher does about one poll.
#[derive(Debug, Default, PartialEq, Eq)]
struct Response {
    /// Refusals since the last poll.
    refused: Option<Failures>,
    /// Available memory has fallen below [`LOW_AVAILABLE`] since the last poll.
    became_low: bool,
    purge: bool,
    retake: bool,
}

#[derive(Default)]
struct Watch {
    refusals_seen: u64,
    /// Available memory fell below [`LOW_AVAILABLE`] and has not yet recovered.
    low: bool,
}

impl Watch {
    fn observe(&mut self, seen: Seen) -> Response {
        let refused = seen.failures.filter(|failures| failures.count.get() > self.refusals_seen);
        if let Some(failures) = refused {
            self.refusals_seen = failures.count.get();
        }

        let was_low = self.low;
        match seen.available {
            Some(available) if available < LOW_AVAILABLE => self.low = true,
            Some(available) if available >= RECOVERED => self.low = false,
            _ => {}
        }
        let became_low = self.low && !was_low;
        let purge = refused.is_some() || became_low;

        // Where nothing is reported, the purge is what is waited for: the reserve is taken on the
        // poll after it.
        let recovered = seen.available.is_none_or(|available| available >= RECOVERED);
        let retake = !seen.reserve_held && seen.failures.is_some() && !purge && recovered;

        Response { refused, became_low, purge, retake }
    }
}

/// Less memory is available than a load needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("{needed} of memory is needed and {available} is available")]
pub struct Shortfall {
    pub needed: ByteCount,
    pub available: ByteCount,
}

/// Memory admitted to loads still running, which a reading of available memory does not yet
/// show as spent.
static ADMITTED: AtomicU64 = AtomicU64::new(0);

/// Memory set aside for one load while it runs. Dropping it returns the memory to the next load.
#[must_use = "the admission ends when it is dropped"]
pub struct Admission(ByteCount);

impl Drop for Admission {
    fn drop(&mut self) {
        ADMITTED.fetch_sub(self.0.get(), Ordering::AcqRel);
    }
}

/// Admits a load that needs `needed` bytes, counting the loads admitted before it that are still
/// running. If too little is available, cached data is released and the check is made again.
/// Admits where the platform does not report available memory.
pub fn admit(needed: ByteCount) -> Result<Admission, Shortfall> {
    let admitted = admit_with(needed, available, || {
        note_pressure();
        purge();
    });
    if let Err(shortfall) = &admitted {
        tracing::warn!("memory: a load was refused: {shortfall}");
    }
    admitted
}

fn admit_with(
    needed: ByteCount,
    available: impl Fn() -> Option<ByteCount>,
    purge: impl FnOnce(),
) -> Result<Admission, Shortfall> {
    // Counted before the reading, so two loads checked at once each see the other.
    let others = ByteCount::new(ADMITTED.fetch_add(needed.get(), Ordering::AcqRel));
    let admission = Admission(needed);
    let unclaimed = || available().map(|available| available.saturating_sub(others));
    check_available(needed, unclaimed, purge).map(|()| admission)
}

fn check_available(
    needed: ByteCount,
    mut available: impl FnMut() -> Option<ByteCount>,
    purge: impl FnOnce(),
) -> Result<(), Shortfall> {
    match available() {
        Some(before) if before < needed => {}
        _ => return Ok(()),
    }
    purge();
    match available() {
        Some(after) if after < needed => Err(Shortfall { needed, available: after }),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroU64;

    use super::*;

    #[test]
    fn a_small_machine_or_a_shortage_is_constrained() {
        assert_eq!(MemoryMode::of(Some(ByteCount::gib(16)), false), MemoryMode::Normal);
        assert_eq!(MemoryMode::of(Some(ByteCount::mib(7 * 1024 + 800)), false), MemoryMode::Constrained);
        assert_eq!(MemoryMode::of(Some(ByteCount::gib(16)), true), MemoryMode::Constrained);
        assert_eq!(MemoryMode::of(None, false), MemoryMode::Normal, "an unknown size is not taken as small");
    }

    #[test]
    fn enough_memory_loads_without_a_purge() {
        let mut purged = false;
        let checked = check_available(ByteCount::mib(512), || Some(ByteCount::gib(2)), || purged = true);
        assert_eq!(checked, Ok(()));
        assert!(!purged);
    }

    #[test]
    fn a_shortage_the_purge_relieves_loads() {
        let mut readings = [ByteCount::mib(100), ByteCount::mib(900)].into_iter();
        let mut purged = false;
        let checked = check_available(ByteCount::mib(512), || readings.next(), || purged = true);
        assert_eq!(checked, Ok(()));
        assert!(purged);
    }

    #[test]
    fn a_shortage_the_purge_does_not_relieve_is_refused_with_the_reading_after_it() {
        let mut readings = [ByteCount::mib(100), ByteCount::mib(300)].into_iter();
        let checked = check_available(ByteCount::mib(512), || readings.next(), || {});
        assert_eq!(checked, Err(Shortfall { needed: ByteCount::mib(512), available: ByteCount::mib(300) }));
    }

    #[test]
    fn no_reading_loads() {
        assert_eq!(check_available(ByteCount::mib(512), || None, || panic!("no purge without a reading")), Ok(()));
    }

    /// Two loads that each fit what is available, but not together, are not both admitted.
    #[test]
    fn a_load_admitted_while_another_runs_counts_the_other() {
        let reading = || Some(ByteCount::mib(700));
        let first = admit_with(ByteCount::mib(512), reading, || {}).expect("the first load fits");
        let second = admit_with(ByteCount::mib(512), reading, || {});
        assert_eq!(second.err(), Some(Shortfall { needed: ByteCount::mib(512), available: ByteCount::mib(188) }));

        drop(first);
        assert!(admit_with(ByteCount::mib(512), reading, || {}).is_ok(), "the first load's memory is returned");
    }

    fn refusals(count: u64) -> Option<Failures> {
        Some(Failures { count: NonZeroU64::new(count).expect("nonzero"), last_request: ByteCount::mib(1) })
    }

    #[test]
    fn a_refusal_purges_once_and_the_reserve_is_taken_once_memory_recovers() {
        let mut watch = Watch::default();
        let short = Seen { failures: refusals(1), available: Some(ByteCount::mib(200)), reserve_held: false };

        let first = watch.observe(short);
        assert!(first.purge && first.refused.is_some() && first.became_low);
        assert!(!first.retake);

        assert_eq!(watch.observe(short), Response::default(), "the same refusal is not answered twice");

        let recovered = Seen { available: Some(ByteCount::gib(2)), ..short };
        assert!(watch.observe(recovered).retake);

        let held = Seen { reserve_held: true, ..recovered };
        assert_eq!(watch.observe(held), Response::default());
    }

    #[test]
    fn low_memory_purges_once_until_it_recovers() {
        let mut watch = Watch::default();
        let at = |mib| Seen { failures: None, available: Some(ByteCount::mib(mib)), reserve_held: true };

        assert!(watch.observe(at(400)).purge);
        assert!(!watch.observe(at(600)).purge, "a reading between the thresholds is still the same shortage");
        assert!(!watch.observe(at(400)).purge);
        assert!(!watch.observe(at(2048)).purge);
        assert!(watch.observe(at(400)).purge, "a shortage after recovery is a new one");
    }

    #[test]
    fn without_readings_the_reserve_is_taken_on_the_poll_after_the_purge() {
        let mut watch = Watch::default();
        let seen = Seen { failures: refusals(1), available: None, reserve_held: false };
        assert!(!watch.observe(seen).retake);
        assert!(watch.observe(seen).retake);
    }
}

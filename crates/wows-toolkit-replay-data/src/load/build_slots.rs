//! Which builds [`super::GameDataCache`] keeps loaded.
//!
//! A loaded build is a couple of hundred megabytes, and a walk over a replay folder that spans a
//! year of updates asks for each build in turn. Only a few are held; the rest are let go once
//! loaded and used, and come back from the disk caches when asked for again. A build let go of
//! while some caller still holds it is reused rather than loaded a second time.

use std::collections::HashMap;
use std::num::NonZeroUsize;
use std::sync::Arc;
use std::sync::OnceLock;
use std::sync::Weak;

use super::BuildSlot;
use super::LoadedGameData;

/// The builds held, and those let go of that may still be alive.
#[derive(Default)]
pub(super) struct BuildSlots {
    held: HashMap<u32, Arc<BuildSlot>>,
    /// The held builds, least recently asked for first.
    recency: Vec<u32>,
    released: HashMap<u32, Weak<LoadedGameData>>,
}

impl BuildSlots {
    /// `build`'s slot, made and held if it has none, and marked the most recently asked for.
    pub(super) fn slot(&mut self, build: u32) -> Arc<BuildSlot> {
        self.touch(build);
        if let Some(slot) = self.held.get(&build) {
            return Arc::clone(slot);
        }

        let slot = Arc::new(OnceLock::new());
        if let Some(alive) = self.released.remove(&build).and_then(|released| released.upgrade()) {
            let _ = slot.set(Ok(alive));
        }
        self.held.insert(build, Arc::clone(&slot));
        slot
    }

    /// Holds `loaded` as its build's data, already loaded.
    #[cfg(any(test, feature = "test-support"))]
    pub(super) fn hold(&mut self, loaded: Arc<LoadedGameData>) {
        let build = loaded.build();
        let slot: BuildSlot = OnceLock::new();
        let _ = slot.set(Ok(loaded));
        self.touch(build);
        self.held.insert(build, Arc::new(slot));
    }

    /// Forgets `build`'s `slot`, whose load failed, so the next ask loads it again. A slot another
    /// caller has made since is left alone.
    pub(super) fn forget(&mut self, build: u32, slot: &Arc<BuildSlot>) {
        if !self.held.get(&build).is_some_and(|held| Arc::ptr_eq(held, slot)) {
            return;
        }
        self.held.remove(&build);
        self.recency.retain(|held| *held != build);
    }

    #[cfg(test)]
    pub(super) fn is_empty(&self) -> bool {
        self.held.is_empty()
    }

    /// `build`'s data if it is loaded, held or not.
    pub(super) fn loaded(&self, build: u32) -> Option<Arc<LoadedGameData>> {
        match self.held.get(&build) {
            Some(slot) => slot.get()?.as_ref().ok().cloned(),
            None => self.released.get(&build)?.upgrade(),
        }
    }

    /// Every build loaded, held or not.
    pub(super) fn all_loaded(&self) -> Vec<Arc<LoadedGameData>> {
        let held = self.held.values().filter_map(|slot| slot.get()?.as_ref().ok().cloned());
        let released = self.released.values().filter_map(Weak::upgrade);
        held.chain(released).collect()
    }

    /// The newest build loaded, held or not.
    pub(super) fn newest(&self) -> Option<Arc<LoadedGameData>> {
        self.all_loaded().into_iter().max_by_key(|loaded| loaded.build())
    }

    /// Lets go of the least recently asked for builds until at most `capacity` are held.
    ///
    /// The newest build held is kept whatever its recency: it is the install's own, which most
    /// replays and every map drawn ahead of a replay's own build read. Newest by the data loaded
    /// rather than the build asked for, as a dump of another server's build may answer for it. A
    /// build still loading is kept too, as its callers are waiting on its slot.
    pub(super) fn release_beyond(&mut self, capacity: NonZeroUsize) {
        self.released.retain(|_, released| released.strong_count() > 0);
        let newest = self
            .held
            .iter()
            .filter_map(|(asked, slot)| Some((*asked, slot.get()?.as_ref().ok()?.build())))
            .max_by_key(|(_, loaded)| *loaded)
            .map(|(asked, _)| asked);
        while self.held.len() > capacity.get() {
            let releasable =
                self.recency.iter().copied().find(|build| {
                    Some(*build) != newest && self.held.get(build).is_some_and(|slot| slot.get().is_some())
                });
            let Some(build) = releasable else { break };
            self.recency.retain(|held| *held != build);
            let released = match self.held.remove(&build).as_deref().and_then(OnceLock::get) {
                Some(Ok(loaded)) => Arc::downgrade(loaded),
                _ => continue,
            };
            // The slot is dropped above before the map can grow, so a release made because memory
            // ran short frees the build before it allocates; it is only recorded if a caller still
            // holds it.
            if released.strong_count() > 0 {
                self.released.insert(build, released);
            }
        }
    }

    fn touch(&mut self, build: u32) {
        self.recency.retain(|held| *held != build);
        self.recency.push(build);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn loaded(build: u32) -> Arc<LoadedGameData> {
        let provider = wowsunpack::game_params::provider::GameMetadataProvider::from_params_no_specs(Vec::new())
            .expect("an empty provider builds");
        let vfs: wowsunpack::vfs::VfsPath = wowsunpack::vfs::MemoryFS::new().into();
        Arc::new(LoadedGameData::for_test(provider, vfs, build))
    }

    fn load(slots: &mut BuildSlots, build: u32) -> Arc<LoadedGameData> {
        let slot = slots.slot(build);
        let data = slot.get_or_init(|| Ok(loaded(build))).as_ref().expect("the load succeeds").clone();
        slots.release_beyond(NonZeroUsize::new(2).expect("two"));
        data
    }

    /// A walk over many builds holds the newest and the one in use, not all of them.
    #[test]
    fn a_walk_over_many_builds_holds_only_the_newest_and_the_latest_asked_for() {
        let mut slots = BuildSlots::default();
        drop(load(&mut slots, 900));
        for build in [100, 200, 300, 400] {
            drop(load(&mut slots, build));
        }

        let mut held: Vec<u32> = slots.held.keys().copied().collect();
        held.sort_unstable();
        assert_eq!(held, vec![400, 900]);
        assert!(slots.loaded(100).is_none(), "a build let go of and no longer used is freed");
    }

    /// A build let go of while a caller still holds it is handed out again rather than loaded twice.
    #[test]
    fn a_build_let_go_of_but_still_in_use_is_reused() {
        let mut slots = BuildSlots::default();
        drop(load(&mut slots, 900));
        let in_use = load(&mut slots, 100);
        drop(load(&mut slots, 200));
        assert!(!slots.held.contains_key(&100), "the older build was let go of");

        let again = slots.slot(100);
        let reused = again.get().and_then(|result| result.as_ref().ok()).expect("the slot is already loaded");
        assert!(Arc::ptr_eq(reused, &in_use));
    }

    /// A build still loading is not let go of, as its callers wait on its slot.
    #[test]
    fn a_build_still_loading_is_held() {
        let mut slots = BuildSlots::default();
        drop(load(&mut slots, 900));
        let pending = slots.slot(100);
        drop(load(&mut slots, 200));
        drop(load(&mut slots, 300));

        assert!(pending.get().is_none());
        assert!(slots.held.contains_key(&100), "the loading build is still held");
    }

    /// A caller forgetting a failed load does not forget the slot a later caller made to retry.
    #[test]
    fn forgetting_a_failed_load_leaves_a_newer_attempt_alone() {
        let mut slots = BuildSlots::default();
        let failed = slots.slot(100);
        slots.forget(100, &failed);
        let retry = slots.slot(100);
        slots.forget(100, &failed);

        assert!(slots.held.get(&100).is_some_and(|held| Arc::ptr_eq(held, &retry)));
    }

    /// The newest data loaded is kept, even when another server's build number asked for an
    /// older dump.
    #[test]
    fn the_newest_data_loaded_is_kept_whatever_build_asked_for_it() {
        let mut slots = BuildSlots::default();
        drop(load(&mut slots, 500));
        let asked_for_by_another_server = slots.slot(999);
        drop(asked_for_by_another_server.get_or_init(|| Ok(loaded(100))).clone());
        drop(load(&mut slots, 200));

        let mut held: Vec<u32> = slots.held.keys().copied().collect();
        held.sort_unstable();
        assert_eq!(held, vec![200, 500]);
    }
}

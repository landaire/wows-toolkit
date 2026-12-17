//! One listing: its scan, its watch, the index's facts about its replays, and the rows they
//! make.
//!
//! The install's replays directory and every directory the reader opened each have one, as does
//! each set of replays dropped together. The scan reads every replay's header off the UI thread,
//! then the watch, when the listing is watched, reports what changes after it. Every result is
//! checked against the scan and watch it belongs to, since the listing may have been read again
//! while it was on its way.

use std::collections::BTreeSet;
use std::collections::HashMap;
use std::collections::HashSet;
use std::path::Path;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;
use std::time::Instant;

use futures::StreamExt as _;
use futures::channel::mpsc;
use futures::channel::oneshot;
use landaire_ui::TreeMemory;
use wows_toolkit_config::ReplayGrouping;
use wows_toolkit_config::index::rows::IndexError;
use wows_toolkit_config::index::rows::RowSummary;
use wows_toolkit_replay_data::browser_tree::RecordScope;
use wows_toolkit_replay_data::force_reindex::ReindexCandidate;
use wows_toolkit_replay_data::replay_dir::APPEARED_REPLAY_ATTEMPTS;
use wows_toolkit_replay_data::replay_dir::APPEARED_REPLAY_RETRY;
use wows_toolkit_replay_data::replay_dir::DirChange;
use wows_toolkit_replay_data::replay_dir::DirWatch;
use wows_toolkit_replay_data::replay_dir::MissingBuild;
use wows_toolkit_replay_data::replay_dir::ScanProgress;
use wows_toolkit_replay_data::replay_dir::ScannedReplay;
use wows_toolkit_replay_data::replay_dir::UnreadableReplay;
use wows_toolkit_replay_data::replay_dir::WatchMessage;
use wows_toolkit_replay_data::replay_dir::WatchState;
use wows_toolkit_replay_data::replay_dir::WatchStopCause;
use wows_toolkit_replay_data::replay_dir::missing_builds;
use wows_toolkit_replay_data::replay_dir::read_replay;
use wows_toolkit_replay_data::replay_dir::read_replay_files;
use wows_toolkit_replay_data::replay_dir::report_missed_in;
use wows_toolkit_replay_data::replay_dir::scan_folder;
use wows_toolkit_replay_data::replay_dir::start_planned_watch;
use wows_toolkit_replay_data::replay_folder::ReplayFolder;
use wows_toolkit_replay_data::replay_folder::WatchPlan;
use wows_toolkit_replay_data::replay_index::SourceScope;
use wows_toolkit_services::supervision::NextStep;
use wows_toolkit_services::supervision::RestartPolicy;
use wows_toolkit_viewmodel::listing_row::RowFreshness;
use wows_toolkit_viewmodel::listing_row::file_mtime_secs;
use wows_toolkit_viewmodel::listing_row::row_freshness;
use zgui::reactive::LocalStorage;
use zgui::reactive::Owner;
use zgui::reactive::RenderEffect;
use zgui::reactive::RwSignal;
use zgui::reactive::StoredValue;
use zgui::reactive::on_cleanup_local;
use zgui::reactive::prelude::Get;
use zgui::reactive::prelude::GetUntracked;
use zgui::reactive::prelude::Set;
use zgui::reactive::prelude::Update;
use zgui::reactive::prelude::UpdateValue;
use zgui::reactive::prelude::With;
use zgui::reactive::prelude::WithUntracked;
use zgui::reactive::prelude::WithValue;
use zgui::task::Task;
use zgui::task::spawn_local;
use zgui::view::FrameHandle;
use zgui::view::TimeoutHandle;
use zgui::view::Timers;
use zgui::vocab::Timestamp;

use crate::long_job::JobPanicked;
use crate::long_job::long_job;
use crate::long_job::short_job;
use crate::services::GameDataState;
use crate::services::Services;
use crate::tabs::replays::browser::tree::BrowserTree;
use crate::tabs::replays::browser::tree::NodeKey;
use crate::tabs::replays::browser::tree::TreeInputs;

/// How long a landed replay's row glows: the length of its `wt-row-arrival` animation.
const ARRIVAL_GLOW: Duration = Duration::from_millis(1200);

/// What a listing reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ListingSource {
    /// The install's replays directory, found from the game directory in the settings.
    Install,
    /// A directory the reader opened.
    Chosen(PathBuf),
    /// Replays dropped on the window together, from any directories.
    Dropped(Vec<PathBuf>),
}

/// Whether a listing follows its directory after the scan.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListingWatch {
    Watched,
    Unwatched,
}

/// What the listing has to show.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScanStatus {
    /// No game directory is set, so the install's directory is unknown.
    NoInstall,
    Loading,
    Loaded,
    /// The directory holds no replay.
    Empty(PathBuf),
    /// The listing stopped on an internal error.
    Failed(JobPanicked),
}

/// What a listing tells its owner as it happens.
#[derive(Clone, Debug)]
pub enum ListingEvent {
    /// A replay new to the directory was read.
    Appeared(PathBuf),
    /// A listed replay was written again and read again.
    Changed(PathBuf),
    /// Listed replays the game wrote again after the index read them, such as a battle whose
    /// results arrived while the app was closed.
    Stale(Vec<PathBuf>),
    Removed(PathBuf),
    WatchStopped {
        cause: WatchStopCause,
        next: NextStep,
    },
    /// A watch that had stopped is running again.
    WatchResumed,
    /// The listing stopped watching because it was told to, so whatever was said about its
    /// watch no longer holds.
    WatchWithdrawn,
    /// The listed replays need these builds, which nothing on this machine can read.
    BuildsMissing(Vec<MissingBuild>),
    /// The builds the listed replays were recorded on, with the version each one's replays name.
    BuildsListed(Vec<(u32, Option<String>)>),
}

/// One directory's listing, as a `Copy` handle. Made in a component's body; everything it
/// started stops with that component.
#[derive(Clone, Copy)]
pub struct Listing {
    pub source: RwSignal<ListingSource, LocalStorage>,
    pub files: RwSignal<Vec<ScannedReplay>, LocalStorage>,
    /// Dropped replays whose headers could not be read.
    pub unreadable: RwSignal<Vec<UnreadableReplay>, LocalStorage>,
    pub status: RwSignal<ScanStatus, LocalStorage>,
    pub progress: RwSignal<Option<ScanProgress>, LocalStorage>,
    pub summaries: RwSignal<HashMap<PathBuf, RowSummary>, LocalStorage>,
    /// The directory the last scan read.
    pub directory: RwSignal<Option<PathBuf>, LocalStorage>,
    pub grouping: RwSignal<ReplayGrouping, LocalStorage>,
    pub watch_state: RwSignal<WatchState, LocalStorage>,

    pub tree: RwSignal<Rc<BrowserTree>, LocalStorage>,
    pub selection: RwSignal<HashSet<NodeKey>, LocalStorage>,
    pub expanded: RwSignal<HashSet<NodeKey>, LocalStorage>,
    /// The rows' cursor, shift anchor and scroll offset, kept while a scan or a wait shows in
    /// their place.
    pub kept: TreeMemory<NodeKey>,
    /// Replays the watch added since the reader last looked and not opened since: they carry the
    /// New tag.
    pub arrivals: RwSignal<HashSet<PathBuf>, LocalStorage>,
    /// Replays the watch just added, whose rows glow once as they arrive whether or not they are
    /// opened.
    pub glowing: RwSignal<HashSet<PathBuf>, LocalStorage>,
    /// Builds of listed replays that nothing on this machine can read, as of the last scan.
    unreadable_builds: RwSignal<BTreeSet<u32>, LocalStorage>,

    work: StoredValue<Work, LocalStorage>,
}

/// What a listing runs, none of which a view reads.
struct Work {
    services: Services,
    owner: Owner,
    timers: Option<Timers>,
    report: Rc<dyn Fn(ListingEvent)>,
    watch: ListingWatch,
    watcher: Option<DirWatch>,
    restarts: RestartPolicy,
    scan_generation: u64,
    watch_generation: u64,
    summaries_generation: u64,
    scan: Option<Task>,
    watching: Option<Task>,
    summaries: Option<Task>,
    restart: Option<TimeoutHandle>,
    /// Groups seen so far, so a new one opens expanded and one the reader closed stays closed.
    known_groups: HashSet<NodeKey>,
    /// The index scope of each dropped replay, which is its own directory's.
    dropped_scopes: HashMap<PathBuf, SourceScope>,
    /// Replays already sent to be indexed again, so a row the index cannot freshen is not read
    /// on every reload of the summaries.
    reindex_asked: HashSet<PathBuf>,
    glows: GlowClock,
}

impl Listing {
    /// A listing of `source`. The install's is scanned at once and whenever the game directory
    /// changes; a chosen directory's when [`Listing::relist`] is called, once the directory has
    /// been found. Called from a component's body.
    pub fn new(
        source: ListingSource,
        watch: ListingWatch,
        grouping: ReplayGrouping,
        report: Rc<dyn Fn(ListingEvent)>,
    ) -> Self {
        let services = Services::current();
        let listing = Self {
            source: RwSignal::new_local(source),
            files: RwSignal::new_local(Vec::new()),
            unreadable: RwSignal::new_local(Vec::new()),
            status: RwSignal::new_local(ScanStatus::Loading),
            progress: RwSignal::new_local(None),
            summaries: RwSignal::new_local(HashMap::new()),
            directory: RwSignal::new_local(None),
            grouping: RwSignal::new_local(grouping),
            watch_state: RwSignal::new_local(WatchState::Starting),
            tree: RwSignal::new_local(Rc::new(BrowserTree::default())),
            selection: RwSignal::new_local(HashSet::new()),
            expanded: RwSignal::new_local(HashSet::new()),
            kept: TreeMemory::new(),
            arrivals: RwSignal::new_local(HashSet::new()),
            glowing: RwSignal::new_local(HashSet::new()),
            unreadable_builds: RwSignal::new_local(BTreeSet::new()),
            work: StoredValue::new_local(Work {
                services,
                owner: Owner::current().expect("a listing is made inside a component"),
                timers: Timers::current(),
                report,
                watch,
                watcher: None,
                restarts: RestartPolicy::new(),
                scan_generation: 0,
                watch_generation: 0,
                summaries_generation: 0,
                scan: None,
                watching: None,
                summaries: None,
                restart: None,
                known_groups: HashSet::new(),
                dropped_scopes: HashMap::new(),
                reindex_asked: HashSet::new(),
                glows: GlowClock::default(),
            }),
        };

        listing.follow_inputs(services);
        on_cleanup_local(move || {
            listing.work.try_update_value(|work| {
                work.watcher = None;
                work.restart = None;
                work.glows.frame = None;
            });
        });
        // The install's directory follows the game directory, which the settings name once they
        // are read and the reader may change.
        let relisting = RenderEffect::new(move |previous: Option<Option<String>>| {
            let wows_dir = services.settings.read(|settings| settings.wows_dir.clone());
            let follows = listing.source.with_untracked(|source| *source == ListingSource::Install);
            if follows && previous.as_ref() != Some(&wows_dir) {
                // The last install's directory is no longer this listing's, even while the new
                // one is being resolved.
                if listing.directory.get_untracked().is_some() {
                    listing.directory.set(None);
                }
                listing.relist();
            }
            wows_dir
        });
        on_cleanup_local(move || drop(relisting));

        listing
    }

    /// Builds the rows again whenever what they are made of changes.
    fn follow_inputs(self, services: Services) {
        let effect = RenderEffect::new(move |_| {
            let state = services.game_data.state();
            let cache = services.game_data.cache();
            let locale = services.settings.read(|settings| settings.locale.clone()).flatten();
            let names = services.settings.name_display();
            // Hidden until the settings are read, as the setting's own default hides them.
            let hide_test_ship_stats =
                services.settings.read(|settings| settings.replay.hide_test_ship_stats_in_listing).unwrap_or(true);
            let grouping = self.grouping.get();
            // Random and Ranked only until the settings are read, as the setting's own default is.
            let all_modes =
                services.settings.read(|settings| settings.replay.group_win_rate_all_modes).unwrap_or(false);
            let record_scope = if all_modes { RecordScope::AllModes } else { RecordScope::Rated };
            // Hidden only once the settings are read, as the setting's own default hides them.
            let show_unreadable =
                services.settings.read(|settings| settings.replay.show_replays_without_game_data).unwrap_or(true);
            // Dropped replays were named one by one, so each is shown.
            let dropped = self.source.with(|source| matches!(source, ListingSource::Dropped(_)));
            let no_builds = BTreeSet::new();
            let fallback = match &state {
                GameDataState::Ready(loaded) => Some(std::sync::Arc::clone(loaded.provider())),
                _ => None,
            };
            let tree = self.unreadable_builds.with(|unreadable_builds| {
                let hidden_builds = if show_unreadable || dropped { &no_builds } else { unreadable_builds };
                self.files.with(|files| {
                    self.unreadable.with(|unreadable| {
                        self.summaries.with(|summaries| {
                            BrowserTree::build(&TreeInputs {
                                files,
                                unreadable,
                                summaries,
                                cache: cache.as_ref(),
                                fallback: fallback.as_deref(),
                                grouping,
                                record_scope,
                                locale: locale.as_deref(),
                                names,
                                hide_test_ship_stats,
                                hidden_builds,
                            })
                        })
                    })
                })
            });

            let fresh: Vec<NodeKey> = self.work.with_value(|work| {
                tree.groups()
                    .map(|id| NodeKey::Group(id.clone()))
                    .filter(|key| !work.known_groups.contains(key))
                    .collect()
            });
            if !fresh.is_empty() {
                self.work.update_value(|work| work.known_groups.extend(fresh.iter().cloned()));
                self.expanded.update(|expanded| expanded.extend(fresh));
            }
            self.tree.set(Rc::new(tree));
        });
        on_cleanup_local(move || drop(effect));
    }

    /// The index scope the listing's replays are written under. `None` for dropped replays, which
    /// are each written under their own directory's.
    pub fn index_scope(self) -> Option<SourceScope> {
        self.source.with_untracked(|source| match source {
            ListingSource::Install => Some(SourceScope::Live),
            ListingSource::Chosen(root) => Some(SourceScope::Folder(root.clone())),
            ListingSource::Dropped(_) => None,
        })
    }

    /// Whether the listing holds `path`.
    pub fn holds(self, path: &Path) -> bool {
        self.files.with_untracked(|files| files.iter().any(|file| file.path == path))
    }

    /// The listed replays, in listing order.
    pub fn listed_paths(self) -> Vec<PathBuf> {
        self.tree.with_untracked(|tree| tree.order().to_vec())
    }

    /// The listed replays as a forced re-index sees them, each under its own scope.
    pub fn reindex_candidates(self) -> Vec<ReindexCandidate> {
        let shared = self.index_scope();
        self.work.with_value(|work| {
            self.files.with_untracked(|files| {
                files
                    .iter()
                    .filter_map(|file| {
                        let scope = shared.as_ref().or_else(|| work.dropped_scopes.get(&file.path))?;
                        Some(file.reindex_candidate(scope))
                    })
                    .collect()
            })
        })
    }

    /// The selected replays, sorted. Groups in the selection add nothing.
    pub fn selected_paths(self) -> Vec<PathBuf> {
        // A selected row the tree no longer lists, such as one of a build now hidden, is not
        // acted on.
        let mut paths: Vec<PathBuf> = self.tree.with_untracked(|tree| {
            self.selection.with_untracked(|selection| {
                selection
                    .iter()
                    .filter_map(|key| key.leaf_path())
                    .filter(|path| tree.leaf(path).is_some())
                    .map(Path::to_path_buf)
                    .collect()
            })
        });
        paths.sort();

        paths
    }

    /// "Ship - Map" for `path` while it is listed.
    pub fn battle_label(self, path: &Path) -> Option<String> {
        self.tree.with_untracked(|tree| tree.leaf(path).map(|leaf| leaf.battle.clone()))
    }

    /// The row was opened, so it is no longer new.
    pub fn mark_opened(self, path: &Path) {
        if self.arrivals.with_untracked(|arrivals| arrivals.contains(path)) {
            self.arrivals.update(|arrivals| {
                arrivals.remove(path);
            });
        }
    }

    /// The reader left the listing, so nothing in it is new any more.
    pub fn clear_arrivals(self) {
        if self.arrivals.with_untracked(|arrivals| !arrivals.is_empty()) {
            self.arrivals.set(HashSet::new());
        }
    }

    /// Has `path`'s row glow for as long as its arrival animation runs, timed by the window's
    /// frames.
    fn glow(self, path: PathBuf) {
        self.glowing.update(|glowing| {
            glowing.insert(path.clone());
        });
        let idle = self.work.try_update_value(|work| {
            work.glows.started.insert(path, None);
            work.glows.frame.is_none()
        });
        if idle == Some(true) {
            self.next_glow_frame();
        }
    }

    fn next_glow_frame(self) {
        let Some(timers) = self.work.with_value(|work| work.timers.clone()) else { return };
        let frame = timers.request_frame(move |now| self.glow_frame(now));
        self.work.update_value(|work| work.glows.frame = Some(frame));
    }

    /// Moves the glows on to the frame at `now`, taking off those that have run their length.
    fn glow_frame(self, now: Timestamp) {
        let ticked = self.work.try_update_value(|work| {
            let ended = work.glows.tick(now);
            if work.glows.started.is_empty() {
                work.glows.now = None;
                work.glows.frame = None;
            }
            (ended, !work.glows.started.is_empty())
        });
        let Some((ended, glowing)) = ticked else { return };

        if !ended.is_empty() {
            self.glowing.update(|shown| {
                for path in &ended {
                    shown.remove(path);
                }
            });
        }
        if glowing {
            self.next_glow_frame();
        }
    }

    /// How long `path`'s row has glowed, or `None` when it does not glow.
    pub fn glow_elapsed(self, path: &Path) -> Option<Duration> {
        self.work.try_with_value(|work| work.glows.elapsed(path)).flatten()
    }

    pub fn set_grouping(self, grouping: ReplayGrouping) {
        if self.grouping.get_untracked() != grouping {
            self.grouping.set(grouping);
        }
    }

    /// Says what the listing has to show. Written only when it changes, since every write wakes
    /// whatever reads it, as each landing battle would.
    fn set_status(self, status: ScanStatus) {
        if self.status.with_untracked(|shown| *shown != status) {
            self.status.set(status);
        }
    }

    /// Names another directory, as when a chosen directory turns out to be another path. The
    /// caller relists once the directory is known to be there.
    pub fn set_source(self, source: ListingSource) {
        if self.source.get_untracked() != source {
            self.source.set(source);
        }
    }

    pub fn set_watch(self, watch: ListingWatch) {
        let changed = self.work.try_update_value(|work| std::mem::replace(&mut work.watch, watch) != watch);
        if changed != Some(true) {
            return;
        }

        match watch {
            ListingWatch::Unwatched => self.end_watch(),
            // A scan under way starts the watch when it finishes.
            ListingWatch::Watched if self.status.get_untracked() == ScanStatus::Loading => {}
            ListingWatch::Watched => self.relist(),
        }
    }

    pub fn watch(self) -> ListingWatch {
        self.work.with_value(|work| work.watch)
    }

    /// Starts a stopped watch again, with its restarts counted afresh.
    pub fn restart_watch(self) {
        if !matches!(self.watch_state.get_untracked(), WatchState::Stopped { .. }) {
            return;
        }
        self.work.update_value(|work| {
            work.restarts.reset();
            work.restart = None;
        });
        self.relist();
    }

    /// Reads the listing again from the start.
    pub fn relist(self) {
        let generation = self.work.try_update_value(|work| {
            work.scan_generation += 1;
            if let Some(scan) = work.scan.take() {
                scan.cancel();
            }
            work.scan_generation
        });
        let Some(generation) = generation else { return };

        let source = self.source.get_untracked();
        let wows_dir =
            self.work.with_value(|work| work.services.settings.read_untracked(|settings| settings.wows_dir.clone()));
        if source == ListingSource::Install && wows_dir.as_deref().is_none_or(str::is_empty) {
            self.end_watch();
            self.set_status(ScanStatus::NoInstall);
            return;
        }

        self.set_status(ScanStatus::Loading);
        self.progress.set(Some(ScanProgress::default()));
        let task = self.spawn(async move {
            let folder = match source {
                ListingSource::Install => {
                    let wows = PathBuf::from(wows_dir.unwrap_or_default());
                    match short_job(move || ReplayFolder::from_app_install(&wows)).await {
                        Ok(folder) => folder,
                        Err(err) => {
                            self.progress.set(None);
                            self.set_status(ScanStatus::Failed(err));
                            return;
                        }
                    }
                }
                ListingSource::Chosen(root) => ReplayFolder::from_dir(root),
                ListingSource::Dropped(paths) => return self.read_dropped(generation, paths, wows_dir).await,
            };
            let dir = folder.path().to_path_buf();
            let directory_changed = self.directory.get_untracked().as_ref() != Some(&dir);
            if directory_changed {
                self.directory.set(Some(dir.clone()));
                // The facts held are replaced when the index answers, so the rows do not read as
                // unindexed meanwhile.
                self.load_summaries();
            }

            let (reports, mut progress) = mpsc::unbounded();
            let scanned_folder = folder.clone();
            let scan = long_job(move || {
                let scanned = scan_folder(&scanned_folder, &reports);
                (scanned, scanned_folder.watch_plan())
            });
            let shown = self.spawn(async move {
                while let Some(report) = progress.next().await {
                    self.show_scan_progress(generation, report);
                }
            });
            let scanned = scan.await;
            shown.cancel();
            if !self.is_current_scan(generation) {
                return;
            }

            self.progress.set(None);
            let (scanned, plan) = match scanned {
                Ok(scanned) => scanned,
                Err(err) => {
                    self.set_status(ScanStatus::Failed(err));
                    return;
                }
            };
            let status = if scanned.files.is_empty() { ScanStatus::Empty(dir.clone()) } else { ScanStatus::Loaded };
            self.files.set(scanned.files);
            self.set_status(status);
            self.watch_dir(folder, plan, generation, scanned.walked);
            self.report_missing_builds();
        });
        self.work.update_value(|work| work.scan = Some(task));
    }

    /// Reads dropped replays for scan `generation`, each with the index scope it is written
    /// under.
    async fn read_dropped(self, generation: u64, paths: Vec<PathBuf>, wows_dir: Option<String>) {
        let (reports, mut progress) = mpsc::unbounded();
        let read = long_job(move || {
            // Every real directory the install's replays live in, as a dropped replay's parent
            // is compared after canonicalizing.
            let install: Vec<PathBuf> = match wows_dir.filter(|dir| !dir.is_empty()) {
                Some(dir) => ReplayFolder::from_app_install(Path::new(&dir))
                    .content_dirs()
                    .into_iter()
                    // A directory that does not resolve is compared by the path it was named by.
                    .map(|replays| std::fs::canonicalize(&replays).unwrap_or(replays))
                    .collect(),
                None => Vec::new(),
            };
            let read = read_replay_files(&paths, &reports);
            let scopes: HashMap<PathBuf, SourceScope> = read
                .files
                .iter()
                .filter_map(|file| Some((file.path.clone(), dropped_scope(&file.path, &install)?)))
                .collect();
            (read, scopes)
        });
        let shown = self.spawn(async move {
            while let Some(report) = progress.next().await {
                self.show_scan_progress(generation, report);
            }
        });
        let read = read.await;
        shown.cancel();
        if !self.is_current_scan(generation) {
            return;
        }

        self.progress.set(None);
        let (read, scopes) = match read {
            Ok(read) => read,
            Err(err) => {
                self.set_status(ScanStatus::Failed(err));
                return;
            }
        };
        self.work.update_value(|work| work.dropped_scopes = scopes);
        self.files.set(read.files);
        self.unreadable.set(read.unreadable);
        self.set_status(ScanStatus::Loaded);
        self.load_summaries();
        self.report_missing_builds();
    }

    /// Reads the index's facts about the listed replays, which the rows report.
    pub fn load_summaries(self) {
        let scopes: Vec<SourceScope> = match self.index_scope() {
            Some(SourceScope::Live) => vec![SourceScope::Live],
            Some(SourceScope::Folder(_)) => {
                let Some(dir) = self.directory.get_untracked() else { return };
                vec![SourceScope::Folder(dir)]
            }
            None => self.work.with_value(|work| {
                let mut scopes: Vec<SourceScope> = Vec::new();
                for scope in work.dropped_scopes.values() {
                    if !scopes.contains(scope) {
                        scopes.push(scope.clone());
                    }
                }
                scopes
            }),
        };
        let listed: Option<HashSet<PathBuf>> = self
            .source
            .with_untracked(|source| matches!(source, ListingSource::Dropped(_)))
            .then(|| self.work.with_value(|work| work.dropped_scopes.keys().cloned().collect()));
        let services = self.work.with_value(|work| work.services);
        let listed_paths: Vec<PathBuf> =
            self.files.with_untracked(|files| files.iter().map(|file| file.path.clone()).collect());
        let Some(pool) = services.settings.pool() else { return };
        let generation = self.work.try_update_value(|work| {
            work.summaries_generation += 1;
            work.summaries_generation
        });
        let Some(generation) = generation else { return };

        let task = self.spawn(async move {
            let read = services
                .on_tokio(async move {
                    let mut summaries = HashMap::new();
                    for scope in scopes {
                        let Some(source) = scope.existing(&pool).await? else { continue };
                        let held = wows_toolkit_config::index::query::row_summaries_for_source(&pool, source).await?;
                        // A dropped listing keeps its own replays' facts, not their whole directories'.
                        summaries.extend(
                            held.into_iter()
                                .filter(|(path, _)| listed.as_ref().is_none_or(|listed| listed.contains(path))),
                        );
                    }
                    // A file written since the index read it holds what the index lacks.
                    let stale: Vec<PathBuf> = listed_paths
                        .into_iter()
                        .filter(|path| row_freshness(summaries.get(path), file_mtime_secs(path)) == RowFreshness::Stale)
                        .collect();
                    Ok::<_, IndexError>((summaries, stale))
                })
                .await;
            let current = self.work.try_with_value(|work| work.summaries_generation == generation);
            if current != Some(true) {
                return;
            }
            match read {
                Ok(Ok((summaries, stale))) => {
                    self.summaries.set(summaries);
                    self.reindex(stale);
                }
                Ok(Err(err)) => tracing::warn!(error = %err, "the listing's index facts could not be read"),
                Err(err) => tracing::warn!(error = %err, "the listing's index facts could not be read"),
            }
        });
        self.work.update_value(|work| work.summaries = Some(task));
    }

    /// Asks for `stale` to be indexed again, leaving out any replay asked for before.
    fn reindex(self, stale: Vec<PathBuf>) {
        // Without game data nothing can be read, and a later load of the summaries asks again. A
        // dropped listing writes nothing to the index.
        let readable = self.work.with_value(|work| work.services.game_data.cache_untracked()).is_some();
        if !readable || self.index_scope().is_none() {
            return;
        }

        let asked = self.work.try_update_value(|work| {
            stale.into_iter().filter(|path| work.reindex_asked.insert(path.clone())).collect::<Vec<_>>()
        });
        let Some(asked) = asked.filter(|asked| !asked.is_empty()) else { return };

        self.say(ListingEvent::Stale(asked));
    }

    /// Whether `path` was sent to be indexed again.
    #[cfg(test)]
    pub fn asked_to_reindex(self, path: &Path) -> bool {
        self.work.with_value(|work| work.reindex_asked.contains(path))
    }

    /// Drops `path`, which left the directory.
    pub fn forget(self, path: &Path) {
        self.files.update(|files| files.retain(|file| file.path != path));
        let key = NodeKey::Leaf(path.to_path_buf());
        if self.selection.with_untracked(|selection| selection.contains(&key)) {
            self.selection.update(|selection| {
                selection.remove(&key);
            });
        }
        self.mark_opened(path);
    }

    /// Shows how far scan `generation` has got, unless a later scan has started since.
    pub(super) fn show_scan_progress(self, generation: u64, report: ScanProgress) {
        if self.is_current_scan(generation) {
            self.progress.set(Some(report));
        }
    }

    #[cfg(test)]
    pub(super) fn scan_generation(self) -> u64 {
        self.work.with_value(|work| work.scan_generation)
    }

    fn is_current_scan(self, generation: u64) -> bool {
        self.work.try_with_value(|work| work.scan_generation == generation) == Some(true)
    }

    fn is_current_watch(self, scan: u64, watch: u64) -> bool {
        self.work.try_with_value(|work| work.scan_generation == scan && work.watch_generation == watch) == Some(true)
    }

    /// Runs `future` under the listing's component, so it stops with it even when started
    /// from a listener.
    fn spawn(self, future: impl Future<Output = ()> + 'static) -> Task {
        let owner = self.work.with_value(|work| work.owner.clone());
        owner.with(|| spawn_local(future))
    }

    fn say(self, event: ListingEvent) {
        if let Some(report) = self.work.try_with_value(|work| Rc::clone(&work.report)) {
            report(event);
        }
    }

    /// Reports the builds the listed replays were recorded on, and those of them that nothing here
    /// can read.
    fn report_missing_builds(self) {
        let listed = self.listed_builds();
        if !listed.is_empty() {
            self.say(ListingEvent::BuildsListed(listed));
        }

        // Before the settings name a cache nothing is offered unasked.
        let Some(cache) = self.work.with_value(|work| work.services.game_data.cache_untracked()) else { return };
        let missing = self.files.with_untracked(|files| missing_builds(files, &cache));
        // Without an install every build reads as missing, and hiding them all would leave an
        // unconfigured app with an empty listing.
        let unreadable: BTreeSet<u32> =
            if cache.has_install() { missing.iter().map(|missing| missing.build).collect() } else { BTreeSet::new() };
        if self.unreadable_builds.with_untracked(|known| *known != unreadable) {
            self.unreadable_builds.set(unreadable);
        }
        if !missing.is_empty() {
            self.say(ListingEvent::BuildsMissing(missing));
        }
    }

    /// Every build a listed replay was recorded on, once, with the version its replays name.
    pub fn listed_builds(self) -> Vec<(u32, Option<String>)> {
        let mut builds: std::collections::BTreeMap<u32, Option<String>> = std::collections::BTreeMap::new();
        self.files.with_untracked(|files| {
            for file in files {
                let Some(build) = file.listed.build else { continue };
                let entry = builds.entry(build).or_default();
                if entry.is_none() {
                    *entry = file.version.as_ref().map(wows_toolkit_replay_data::force_reindex::version_said);
                }
            }
        });
        builds.into_iter().collect()
    }

    /// The builds the listed replays need that nothing here can read. With no cache yet, every
    /// listed build is.
    pub fn missing_builds(self) -> Vec<MissingBuild> {
        let cache = self.work.with_value(|work| work.services.game_data.cache_untracked());
        self.files.with_untracked(|files| match &cache {
            Some(cache) => missing_builds(files, cache),
            None => {
                let mut counted: std::collections::BTreeMap<u32, MissingBuild> = std::collections::BTreeMap::new();
                for file in files {
                    let Some(build) = file.listed.build else { continue };
                    let entry = counted.entry(build).or_insert_with(|| MissingBuild {
                        build,
                        version: file.version.as_ref().map(wows_toolkit_replay_data::force_reindex::version_said),
                        replays: 0,
                    });
                    entry.replays += 1;
                }
                counted.into_values().collect()
            }
        })
    }

    /// Drops the watch, as the listing no longer follows its directory.
    fn end_watch(self) {
        let was_stopped = matches!(self.watch_state.get_untracked(), WatchState::Stopped { .. });
        self.stop_watching();
        self.work.update_value(|work| {
            work.restart = None;
            work.restarts.reset();
        });
        self.watch_state.set(WatchState::Starting);
        if was_stopped {
            self.say(ListingEvent::WatchWithdrawn);
        }
    }

    fn stop_watching(self) {
        self.work.update_value(|work| {
            work.watcher = None;
            work.watch_generation += 1;
            if let Some(task) = work.watching.take() {
                task.cancel();
            }
        });
    }

    /// Follows `folder` from the end of scan `scan`, which read the files in `walked`, through
    /// the watch `plan` prepared alongside the scan.
    fn watch_dir(self, folder: ReplayFolder, plan: WatchPlan, scan: u64, walked: HashSet<PathBuf>) {
        self.stop_watching();
        if self.watch() == ListingWatch::Unwatched {
            return;
        }

        let (messages, mut received) = mpsc::unbounded();
        let started = start_planned_watch(plan, messages.clone());
        let watcher = match started {
            Ok(watcher) => watcher,
            Err(cause) => {
                self.watch_stopped(cause);
                return;
            }
        };
        let watch = self.work.with_value(|work| work.watch_generation);
        self.work.update_value(|work| {
            work.watcher = Some(watcher);
            work.restarts.started(Instant::now());
        });
        let was_stopped = matches!(self.watch_state.get_untracked(), WatchState::Stopped { .. });
        self.watch_state.set(WatchState::Running);
        if was_stopped {
            self.say(ListingEvent::WatchResumed);
        }

        let missed = long_job(move || report_missed_in(&folder, &walked, &messages));
        let task = self.spawn(async move {
            // The watch runs on without the replays missed while it started.
            if let Err(err) = missed.await {
                tracing::warn!(%err, "replay listing: replays written while the watch started were not read");
            }
            let cause = loop {
                let Some(message) = received.next().await else { break WatchStopCause::Exited };
                if !self.is_current_watch(scan, watch) {
                    return;
                }
                match message {
                    WatchMessage::Stopped(cause) => break cause,
                    WatchMessage::Rescan => {
                        self.relist();
                        return;
                    }
                    WatchMessage::Missed(path) if self.holds(&path) => {}
                    WatchMessage::Missed(path) | WatchMessage::Change(DirChange::Appeared(path)) => {
                        self.read_changed(path, scan, watch).await;
                    }
                    WatchMessage::Change(DirChange::Changed(path)) => self.read_changed(path, scan, watch).await,
                    WatchMessage::Change(DirChange::Removed(path)) => {
                        self.forget(&path);
                        self.say(ListingEvent::Removed(path));
                    }
                }
            };
            if self.is_current_watch(scan, watch) {
                self.watch_stopped(cause);
            }
        });
        self.work.update_value(|work| work.watching = Some(task));
    }

    /// Reads a replay the watch reported, waiting for the game to finish writing its header.
    async fn read_changed(self, path: PathBuf, scan: u64, watch: u64) {
        let mut read = None;
        for attempt in 0..APPEARED_REPLAY_ATTEMPTS {
            if attempt > 0 {
                self.sleep(APPEARED_REPLAY_RETRY).await;
            }
            let reading = path.clone();
            read = match short_job(move || read_replay(reading)).await {
                Ok(read) => read,
                // A read that panicked would panic again.
                Err(err) => {
                    tracing::warn!(path = %path.display(), %err, "a replay the watch reported could not be read");
                    return;
                }
            };
            if read.is_some() {
                break;
            }
        }
        let Some(replay) = read else {
            tracing::warn!(path = %path.display(), "a replay the watch reported could not be read");
            return;
        };
        if !self.is_current_watch(scan, watch) {
            return;
        }

        let listed = self.holds(&path);
        self.files.update(|files| match files.iter_mut().find(|file| file.path == path) {
            Some(file) => *file = replay,
            None => files.push(replay),
        });
        if listed {
            self.say(ListingEvent::Changed(path));
        } else {
            self.arrivals.update(|arrivals| {
                arrivals.insert(path.clone());
            });
            self.glow(path.clone());
            self.set_status(ScanStatus::Loaded);
            self.say(ListingEvent::Appeared(path));
        }
        self.report_missing_builds();
    }

    async fn sleep(self, after: Duration) {
        let Some(timers) = self.work.with_value(|work| work.timers.clone()) else { return };
        let (done, waited) = oneshot::channel();
        let _timer = timers.set_timeout(after, move || {
            let _ = done.send(());
        });
        let _ = waited.await;
    }

    /// The watch stopped: schedules a restart while the policy allows one.
    fn watch_stopped(self, cause: WatchStopCause) {
        self.stop_watching();
        let Some(next) = self.work.try_update_value(|work| work.restarts.stopped(Instant::now())) else { return };
        if let NextStep::Retry { delay, .. } = next {
            let timer = self
                .work
                .with_value(|work| work.timers.clone())
                .map(|timers| timers.set_timeout(delay, move || self.relist()));
            self.work.update_value(|work| work.restart = timer);
        }
        self.watch_state.set(WatchState::Stopped { cause: cause.clone(), next });
        self.say(ListingEvent::WatchStopped { cause, next });
    }
}

/// When each glowing row's replay arrived, on the window's clock, so a row built again while it
/// glows carries on its fade rather than starting it over.
#[derive(Default)]
struct GlowClock {
    /// Each glowing replay's first frame, once a frame has run since it arrived.
    started: HashMap<PathBuf, Option<Timestamp>>,
    /// The newest frame's time, while a row glows.
    now: Option<Timestamp>,
    /// The next frame's callback, while a row glows.
    frame: Option<FrameHandle>,
}

impl GlowClock {
    /// How long `path`'s row has glowed, or `None` when it does not glow.
    fn elapsed(&self, path: &Path) -> Option<Duration> {
        let started = self.started.get(path)?;
        let elapsed = match (started, self.now) {
            (Some(started), Some(now)) => now.saturating_since(*started),
            // It arrived since the last frame.
            _ => Duration::ZERO,
        };

        Some(elapsed)
    }

    /// Starts at `now` the glows that arrived since the last frame, and gives back those that have
    /// run their length.
    fn tick(&mut self, now: Timestamp) -> Vec<PathBuf> {
        self.now = Some(now);
        for started in self.started.values_mut() {
            started.get_or_insert(now);
        }

        let ended: Vec<PathBuf> = self
            .started
            .iter()
            .filter(|(_, started)| started.is_some_and(|started| now.saturating_since(started) >= ARRIVAL_GLOW))
            .map(|(path, _)| path.clone())
            .collect();
        for path in &ended {
            self.started.remove(path);
        }

        ended
    }
}

/// The index scope a dropped replay is written under: the Live source's when it is in one of the
/// directories `install` holds the install's replays in, otherwise its own directory's, as a tab
/// listing that directory would write it. `None` for a path with no directory.
fn dropped_scope(path: &Path, install: &[PathBuf]) -> Option<SourceScope> {
    let dir = path.parent()?;
    // A directory that does not resolve is named as it was dropped.
    let dir = std::fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
    if install.contains(&dir) {
        return Some(SourceScope::Live);
    }

    Some(SourceScope::Folder(dir))
}

//! The tracker's state: the period, sorts and filter it remembers, the players it reads from the
//! config database, and which rows are opened.

use std::collections::HashMap;
use std::collections::HashSet;

use jiff::Timestamp;
use sqlx::sqlite::SqlitePool;
use wows_core::pseudonym::NameDisplay;
use wows_replays::types::AccountId;
use wows_toolkit_config::index::query;
use wows_toolkit_config::index::query_text;
use wows_toolkit_config::index::rows::ClanCorrection;
use wows_toolkit_config::index::rows::IndexError;
use wows_toolkit_config::index::rows::MatchFilter;
use wows_toolkit_config::index::rows::PlayerFacet;
use wows_toolkit_config::index::rows::TwitchSightings;
use wows_toolkit_viewmodel::player_tracker::ClanSort;
use wows_toolkit_viewmodel::player_tracker::ClanSortColumn;
use wows_toolkit_viewmodel::player_tracker::PlayerRow;
use wows_toolkit_viewmodel::player_tracker::PlayerRowFilter;
use wows_toolkit_viewmodel::player_tracker::Sort;
use wows_toolkit_viewmodel::player_tracker::SortColumn;
use wows_toolkit_viewmodel::player_tracker::TRACKER_SETTINGS_KEY;
use wows_toolkit_viewmodel::player_tracker::TimePeriod;
use wows_toolkit_viewmodel::player_tracker::TrackerSettings;
use wows_toolkit_viewmodel::player_tracker::annotations::AnnotationEdit;
use wows_toolkit_viewmodel::player_tracker::annotations::PlayerIdentity;
use wows_toolkit_viewmodel::player_tracker::clans::ClanRow;
use wows_toolkit_viewmodel::player_tracker::clans::build_clan_breakdown;
use wows_toolkit_viewmodel::player_tracker::clans::visible_clans;
use wows_toolkit_viewmodel::player_tracker::live::CurrentMatchViewMode;
use wows_toolkit_viewmodel::player_tracker::live::WinRateMode;
use wows_toolkit_viewmodel::player_tracker::saved_view;
use wows_toolkit_viewmodel::player_tracker::store;
use wows_toolkit_viewmodel::player_tracker::tracked;
use wows_toolkit_viewmodel::player_tracker::tracked::TrackedPlayer;
use wows_toolkit_viewmodel::player_tracker::visible_player_rows;
use wows_toolkit_viewmodel::query_bar::seed;
use wows_toolkit_viewmodel::text_filter::FilterQuery;
use wt_translations::t;
use zgui::reactive::LocalStorage;
use zgui::reactive::Memo;
use zgui::reactive::Owner;
use zgui::reactive::RwSignal;
use zgui::reactive::Signal;
use zgui::reactive::StoredValue;
use zgui::reactive::prelude::Get;
use zgui::reactive::prelude::GetUntracked;
use zgui::reactive::prelude::GetValue;
use zgui::reactive::prelude::Set;
use zgui::reactive::prelude::SetValue;
use zgui::reactive::prelude::Update;
use zgui::reactive::prelude::UpdateValue;
use zgui::reactive::prelude::With;
use zgui::reactive::prelude::WithUntracked;
use zgui::reactive::prelude::WithValue;
use zgui::task::spawn_local;

use crate::services::Services;
use crate::services::Settings;
use crate::shell::Shell;
use crate::shell::palette::TabRequest;
use crate::tabs::player_tracker::live::LiveModel;

/// Where a table is in reading the index.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LoadState {
    /// Before the config database is available, or before the table is first wanted.
    Idle,
    Loading,
    Failed(String),
    Loaded,
}

/// Whether a read of the index shows the tables as loading, or keeps their rows on screen until
/// the answer lands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Reading {
    Shown,
    Behind,
}

/// Bumped per index query, so a slower earlier answer cannot overwrite a later one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Generation(u64);

/// The view fields the reader changed before the saved view loaded.
#[derive(Clone, Copy, Debug, Default)]
struct ViewEdits {
    period: bool,
    sort: bool,
    clan_sort: bool,
    filter: bool,
    seen_in_twitch_chat: bool,
}

impl ViewEdits {
    fn any(self) -> bool {
        self.period || self.sort || self.clan_sort || self.filter || self.seen_in_twitch_chat
    }
}

/// The tracker tab's state, as one `Copy` handle.
#[derive(Clone, Copy)]
pub struct TrackerModel {
    pub services: Services,
    pub period: RwSignal<TimePeriod, LocalStorage>,
    pub sort: RwSignal<Sort, LocalStorage>,
    pub clan_sort: RwSignal<ClanSort, LocalStorage>,
    pub filter: RwSignal<String, LocalStorage>,
    /// `filter`, folded once for every row it is tried on.
    pub query: Memo<FilterQuery>,
    /// Everyone the index returned for the period, unfiltered.
    pub players: RwSignal<Vec<PlayerFacet>, LocalStorage>,
    /// Encounters kept against the players met.
    pub tracked: RwSignal<HashMap<AccountId, TrackedPlayer>, LocalStorage>,
    /// The period's battles in which each player was matched to a Twitch chat login.
    pub twitch: RwSignal<HashMap<AccountId, TwitchSightings>, LocalStorage>,
    /// The index's latest clan per account, and the encounters whose clan at the time differed.
    clan_latest: RwSignal<HashMap<AccountId, String>, LocalStorage>,
    clan_corrections: RwSignal<Vec<ClanCorrection>, LocalStorage>,
    /// The roster's view settings, as the settings hold them.
    pub show_division_mates: Signal<bool, LocalStorage>,
    /// Keeps only the players matched to a Twitch chat login.
    pub seen_in_twitch_chat: RwSignal<bool, LocalStorage>,
    pub view_mode: Signal<CurrentMatchViewMode, LocalStorage>,
    pub win_rate_mode: Signal<WinRateMode, LocalStorage>,
    pub load: RwSignal<LoadState, LocalStorage>,
    pub clan_load: RwSignal<LoadState, LocalStorage>,
    generation: StoredValue<Generation>,
    /// Whether this session has marked the index's division encounters on the stored players.
    division_synced: StoredValue<bool>,
    /// `Some` until the saved view has loaded. The load keeps the fields changed meanwhile, and
    /// saving waits for it so a partial view does not stand in for the saved one.
    view_edits: StoredValue<Option<ViewEdits>>,
    /// Opened rows, keyed by identity so a re-sort carries the open state with the row.
    pub expanded_players: RwSignal<HashSet<AccountId>, LocalStorage>,
    pub expanded_clans: RwSignal<HashSet<String>, LocalStorage>,
    /// The tab's scope. Work started from a menu or a dialog runs here, so it is not cancelled
    /// when the menu or dialog closes.
    owner: StoredValue<Owner, LocalStorage>,
    pub rows: Memo<Vec<PlayerRow>>,
    pub clans: Memo<Vec<ClanRow>>,
    /// How player names and clan tags are shown. The filter and every key read the real ones.
    pub names: Memo<NameDisplay>,
    pub live: LiveModel,
}

impl TrackerModel {
    /// Made once by the shell, whose life it shares. `live` is the shell's, which runs before it.
    pub fn new(services: Services, live: LiveModel) -> Self {
        let owner = Owner::current().expect("the tracker model is made inside a component");
        let period = RwSignal::new_local(TimePeriod::default());
        let sort = RwSignal::new_local(Sort::default());
        let clan_sort = RwSignal::new_local(ClanSort::default());
        let filter = RwSignal::new_local(String::new());
        let query = Memo::new(move |_| FilterQuery::new(&filter.get()));
        let players = RwSignal::new_local(Vec::new());
        let tracked = RwSignal::new_local(HashMap::new());
        let twitch = RwSignal::new_local(HashMap::new());
        let clan_latest = RwSignal::new_local(HashMap::new());
        let clan_corrections = RwSignal::new_local(Vec::new());
        let settings = services.settings;
        // Until the settings are read, each reads as the setting's own default.
        let show_division_mates = Signal::derive_local(move || {
            settings.read(|settings| settings.tracker_view_modes.show_division_mates).unwrap_or_default()
        });
        let view_mode = Signal::derive_local(move || {
            settings.read(|settings| settings.tracker_view_modes.current_match_view_mode).unwrap_or_default()
        });
        let win_rate_mode = Signal::derive_local(move || {
            settings.read(|settings| settings.tracker_view_modes.win_rate_mode).unwrap_or_default()
        });
        let seen_in_twitch_chat = RwSignal::new_local(false);

        // The rows have no equality, so a recompute always notifies; the inputs change rarely.
        let rows = Memo::new_with_compare(
            move |_| {
                let since = period.get().earliest(Timestamp::now());
                players.with(|players| {
                    tracked.with(|tracked| {
                        twitch.with(|twitch| {
                            query.with(|query| {
                                let filter = PlayerRowFilter {
                                    query,
                                    since,
                                    show_division_mates: show_division_mates.get(),
                                    seen_in_twitch_chat: seen_in_twitch_chat.get(),
                                };
                                visible_player_rows(players, tracked, twitch, filter, sort.get())
                            })
                        })
                    })
                })
            },
            always_changed,
        );
        let clans = Memo::new_with_compare(
            move |_| {
                let since = period.get().earliest(Timestamp::now());
                let rows = tracked.with(|tracked| {
                    clan_latest.with(|latest| {
                        clan_corrections.with(|corrections| {
                            build_clan_breakdown(tracked, latest, corrections, since, show_division_mates.get())
                        })
                    })
                });
                query.with(|query| visible_clans(rows, query, clan_sort.get()))
            },
            always_changed,
        );
        let names = Memo::new(move |_| settings.name_display());
        Self {
            services,
            period,
            sort,
            clan_sort,
            filter,
            query,
            players,
            tracked,
            twitch,
            clan_latest,
            clan_corrections,
            show_division_mates,
            seen_in_twitch_chat,
            view_mode,
            win_rate_mode,
            load: RwSignal::new_local(LoadState::Idle),
            clan_load: RwSignal::new_local(LoadState::Idle),
            generation: StoredValue::new(Generation::default()),
            division_synced: StoredValue::new(false),
            view_edits: StoredValue::new(Some(ViewEdits::default())),
            expanded_players: RwSignal::new_local(HashSet::new()),
            expanded_clans: RwSignal::new_local(HashSet::new()),
            owner: StoredValue::new_local(owner),
            rows,
            clans,
            names,
            live,
        }
    }

    fn pool(self) -> Option<SqlitePool> {
        self.services.settings.pool()
    }

    fn spawn(self, work: impl Future<Output = ()> + 'static) {
        self.owner.with_value(|owner| owner.with(|| spawn_local(work)));
    }

    /// Reads the saved view back, then the tracked players and the index. Called once the database
    /// is open.
    pub fn start(self, pool: SqlitePool) {
        let services = self.services;
        let read = pool.clone();
        self.spawn(async move {
            let stored = services.on_tokio(async move { saved_view::load(&read).await }).await;
            let edits = self.view_edits.get_value().unwrap_or_default();
            self.view_edits.set_value(None);
            match stored {
                Ok(Ok(Some(settings))) => {
                    if !edits.period {
                        self.period.set(settings.period);
                    }
                    if !edits.sort {
                        self.sort.set(settings.sort);
                    }
                    if !edits.clan_sort {
                        self.clan_sort.set(settings.clan_sort);
                    }
                    if !edits.filter {
                        self.filter.set(settings.filter);
                    }
                    if !edits.seen_in_twitch_chat {
                        self.seen_in_twitch_chat.set(settings.seen_in_twitch_chat);
                    }
                }
                // Nothing saved: the defaults stand.
                Ok(Ok(None)) => {}
                Ok(Err(err)) => tracing::warn!("player tracker: the saved view could not be read: {err}"),
                Err(err) => tracing::warn!("player tracker: the saved view did not load: {err}"),
            }
            if edits.any() {
                self.save_view();
            }
            self.refresh(pool);
        });
    }

    /// Reads the tracked players. The first read of the session also marks the index's division
    /// encounters, which a tracker recorded before they were marked lacks. A read that a later
    /// `generation` overtook is dropped, as it may predate a battle the later one saw.
    fn load_tracked(self, pool: SqlitePool, generation: Generation) {
        let services = self.services;
        let sync_divisions = !self.division_synced.get_value();
        self.division_synced.set_value(true);
        let again = pool.clone();
        self.spawn(async move {
            let read = services
                .on_tokio(async move {
                    // Imports the tracker's settings blob into its tables, once. The view settings
                    // it carried were written after the settings were read, so they are read back.
                    let imported_modes = match store::import_blob_once(&pool).await {
                        Ok(store::Imported::Migrated { .. }) => Some(store::load_view_modes(&pool).await),
                        Ok(store::Imported::NothingStored) => None,
                        Err(err) => {
                            tracing::warn!("player tracker: the stored blob was not imported: {err}");
                            None
                        }
                    };
                    if sync_divisions && let Err(err) = store::sync_division_mates(&pool).await {
                        tracing::warn!("player tracker: the division mates were not marked: {err}");
                    }
                    let players = store::load(&pool).await?;
                    Ok::<_, sqlx::Error>((players, imported_modes))
                })
                .await;
            let current = self.generation.get_value();
            if current != generation {
                // The read that overtook this one skipped the division sync this one ran, and may
                // have read the rows before it finished.
                if sync_divisions {
                    self.load_tracked(again, current);
                }
                return;
            }
            match read {
                Ok(Ok((players, imported_modes))) => {
                    self.tracked.set(players);
                    if let Some(modes) = imported_modes {
                        self.set_win_rate_mode(modes.win_rate_mode);
                        self.set_view_mode(modes.current_match_view_mode);
                        self.set_show_division_mates(modes.show_division_mates);
                    }
                }
                Ok(Err(err)) => tracing::warn!("player tracker: the stored players could not be read: {err}"),
                Err(err) => tracing::warn!("player tracker: the read did not run: {err}"),
            }
        });
    }

    fn next_generation(self) -> Generation {
        self.generation.update_value(|generation| generation.0 = generation.0.wrapping_add(1));
        self.generation.get_value()
    }

    /// Reads the players met in the period, and the tracked players, again.
    pub fn refresh(self, pool: SqlitePool) {
        self.read_index(pool, Reading::Shown);
    }

    /// Reads the tables again with their rows left on screen, for a change the reader did not ask
    /// for, such as a battle recorded.
    pub fn reread(self, pool: SqlitePool) {
        self.read_index(pool, Reading::Behind);
    }

    fn read_index(self, pool: SqlitePool, reading: Reading) {
        let generation = self.next_generation();
        // A clans table with rows reads its inputs again at once; one not yet shown waits until
        // it is.
        let clans_loaded = self.clan_load.with_untracked(|state| *state == LoadState::Loaded);
        match reading {
            Reading::Behind if clans_loaded => self.read_clan_inputs(pool.clone(), generation, reading),
            Reading::Behind | Reading::Shown => self.clan_load.set(LoadState::Idle),
        }
        if reading == Reading::Shown {
            self.load.set(LoadState::Loading);
        }
        self.load_tracked(pool.clone(), generation);

        let filter = self.period.get_untracked().match_filter(Timestamp::now());
        let services = self.services;
        self.spawn(async move {
            let found = services
                .on_tokio(async move {
                    let players = query::distinct_players(&pool, &filter).await?;
                    // The perspective player of a replay is not someone you met; left in they
                    // lead the table, since they were in every battle their own replay recorded.
                    let own = query::self_account_ids(&pool, &filter).await?;
                    let twitch = query::twitch_sightings(&pool, &filter).await?;
                    Ok::<_, IndexError>((players, own, twitch))
                })
                .await;
            if self.generation.get_value() != generation {
                return;
            }
            match found {
                Ok(Ok((players, own, twitch))) => {
                    self.players.set(players.into_iter().filter(|facet| !own.contains(&facet.account_id)).collect());
                    self.twitch.set(twitch);
                    self.load.set(LoadState::Loaded);
                }
                Ok(Err(err)) => self.load.set(LoadState::Failed(err.to_string())),
                Err(err) => self.load.set(LoadState::Failed(err.to_string())),
            }
        });
    }

    /// Records every encounter the index holds into the tracker, then reads the tables again.
    pub fn populate(self) {
        let Some(pool) = self.pool() else { return };
        self.load.set(LoadState::Loading);
        let services = self.services;
        let write = pool.clone();
        self.spawn(async move {
            let populated = services.on_tokio(async move { store::populate_from_index(&write).await }).await;
            let failed = match populated {
                Ok(Ok(())) => None,
                Ok(Err(err)) => Some(err.to_string()),
                Err(err) => Some(err.to_string()),
            };
            if let Some(reason) = failed {
                tracing::warn!("player tracker: the tracker was not populated: {reason}");
                self.load.set(LoadState::Failed(reason));
                return;
            }

            // The populate marked the division encounters itself.
            self.division_synced.set_value(true);
            self.refresh(pool);
        });
    }

    /// Reads the clans table's own all-time aggregates, once per refresh. They are whole-index
    /// scans, so they wait until the table is shown.
    pub fn load_clan_inputs_if_idle(self) {
        if self.clan_load.with_untracked(|state| *state != LoadState::Idle) {
            return;
        }
        let Some(pool) = self.pool() else { return };
        self.read_clan_inputs(pool, self.generation.get_value(), Reading::Shown);
    }

    fn read_clan_inputs(self, pool: SqlitePool, generation: Generation, reading: Reading) {
        if reading == Reading::Shown {
            self.clan_load.set(LoadState::Loading);
        }
        let services = self.services;
        self.spawn(async move {
            let found = services
                .on_tokio(async move {
                    // Scoped to the live source, so a directory opened once does not cost every
                    // later read a scan of its rows.
                    let filter = MatchFilter {
                        source_ids: query::live_source_id(&pool).await?.map(|source| vec![source]),
                        ..Default::default()
                    };
                    let latest = query::distinct_players(&pool, &filter).await?;
                    let corrections = query::clan_history_corrections(&pool, &filter).await?;
                    Ok::<_, IndexError>((latest, corrections))
                })
                .await;
            if self.generation.get_value() != generation {
                return;
            }
            match found {
                Ok(Ok((latest, corrections))) => {
                    self.clan_latest.set(latest.into_iter().map(|facet| (facet.account_id, facet.clan)).collect());
                    self.clan_corrections.set(corrections);
                    self.clan_load.set(LoadState::Loaded);
                }
                Ok(Err(err)) => {
                    tracing::warn!("player tracker: the clan inputs could not be read: {err}");
                    self.clan_load.set(LoadState::Failed(err.to_string()));
                }
                Err(err) => {
                    tracing::warn!("player tracker: the clan inputs did not load: {err}");
                    self.clan_load.set(LoadState::Failed(err.to_string()));
                }
            }
        });
    }

    fn save_view(self) {
        if self.view_edits.with_value(Option::is_some) {
            return;
        }
        let settings = TrackerSettings {
            period: self.period.get_untracked(),
            sort: self.sort.get_untracked(),
            clan_sort: self.clan_sort.get_untracked(),
            filter: self.filter.get_untracked(),
            seen_in_twitch_chat: self.seen_in_twitch_chat.get_untracked(),
        };
        self.services.settings.save(TRACKER_SETTINGS_KEY, &settings);
    }

    /// Notes a view field changed before the saved view loaded.
    fn note_edit(self, edit: impl FnOnce(&mut ViewEdits)) {
        self.view_edits.update_value(|edits| {
            if let Some(edits) = edits {
                edit(edits);
            }
        });
    }

    pub fn set_period(self, period: TimePeriod) {
        if self.period.get_untracked() == period {
            return;
        }
        self.period.set(period);
        self.note_edit(|edits| edits.period = true);
        self.save_view();
        // A different window of time is a different query, not a filter over what is loaded.
        if let Some(pool) = self.pool() {
            self.refresh(pool);
        }
    }

    pub fn set_filter(self, text: String) {
        if self.filter.with_untracked(|filter| *filter == text) {
            return;
        }
        self.filter.set(text);
        self.note_edit(|edits| edits.filter = true);
        self.save_view();
    }

    pub fn sort_by(self, column: SortColumn) {
        self.sort.update(|sort| *sort = sort.toggled(column));
        self.note_edit(|edits| edits.sort = true);
        self.save_view();
    }

    pub fn sort_clans_by(self, column: ClanSortColumn) {
        self.clan_sort.update(|sort| *sort = sort.toggled(column));
        self.note_edit(|edits| edits.clan_sort = true);
        self.save_view();
    }

    pub fn set_show_division_mates(self, show: bool) {
        save_show_division_mates(self.services.settings, show);
    }

    pub fn set_seen_in_twitch_chat(self, seen: bool) {
        if self.seen_in_twitch_chat.get_untracked() == seen {
            return;
        }
        self.seen_in_twitch_chat.set(seen);
        self.note_edit(|edits| edits.seen_in_twitch_chat = true);
        self.save_view();
    }

    pub fn set_view_mode(self, mode: CurrentMatchViewMode) {
        save_view_mode(self.services.settings, mode);
    }

    pub fn set_win_rate_mode(self, mode: WinRateMode) {
        save_win_rate_mode(self.services.settings, mode);
    }

    pub fn toggle_player_expanded(self, account: AccountId) {
        self.expanded_players.update(|expanded| {
            if !expanded.remove(&account) {
                expanded.insert(account);
            }
        });
    }

    pub fn toggle_clan_expanded(self, clan: String) {
        self.expanded_clans.update(|expanded| {
            if !expanded.remove(&clan) {
                expanded.insert(clan);
            }
        });
    }

    pub fn note_for(self, account: AccountId) -> Option<String> {
        self.services
            .annotations
            .with_untracked(|annotations| annotations.get(&account).and_then(|annotation| annotation.note.clone()))
    }

    pub fn nickname_for(self, account: AccountId) -> Option<String> {
        self.services
            .annotations
            .with_untracked(|annotations| annotations.get(&account).and_then(|annotation| annotation.nickname.clone()))
    }

    /// Keeps `edit` against `account`.
    pub fn store_annotation(self, account: AccountId, edit: AnnotationEdit) {
        self.services.annotations.edit(account, self.identity(account), edit);
    }

    /// The name and clan the row an annotation creates is stored under: the index's latest, else
    /// the tracker's. An account neither knows is stored unnamed until a battle names it.
    fn identity(self, account: AccountId) -> PlayerIdentity {
        let facet = self.players.with_untracked(|players| {
            players
                .iter()
                .find(|facet| facet.account_id == account)
                .map(|facet| PlayerIdentity { name: facet.latest_name.clone(), clan: facet.clan.clone() })
        });
        let identity = facet.or_else(|| {
            self.tracked.with_untracked(|tracked| {
                tracked
                    .get(&account)
                    .map(|player| PlayerIdentity { name: player.last_name.clone(), clan: player.clan.clone() })
            })
        });

        identity.unwrap_or_default()
    }

    /// Forgets every tracked player once the delete has landed, so a failed write does not leave
    /// an empty table that fills again on the next load.
    pub fn clear_tracked(self) {
        let Some(pool) = self.pool() else { return };
        let services = self.services;
        self.spawn(async move {
            match services.on_tokio(async move { wows_toolkit_config::tracker::clear_tracker(&pool).await }).await {
                Ok(Ok(())) => {
                    self.tracked.set(HashMap::new());
                    // The clear took every nickname and note with the rows.
                    services.annotations.read_saved();
                }
                Ok(Err(err)) => tracing::error!("player tracker: the tracker was not cleared: {err}"),
                Err(err) => tracing::error!("player tracker: the clear did not complete: {err}"),
            }
        });
    }

    /// Shows the Search tab with a query for every match `account` was in.
    pub fn find_player_matches(shell: Shell, account: AccountId) {
        let query = query_text::print_query(&seed::matches_with_player(account));
        shell.palette.send(shell, TabRequest::Search(query));
    }

    /// The same for a clan tag, which also matches the tag inside a name.
    pub fn find_clan_matches(shell: Shell, clan: &str) {
        let query = query_text::print_query(&seed::matches_mentioning_clan(clan));
        shell.palette.send(shell, TabRequest::Search(query));
    }

    /// Seeds what the database reads would have produced.
    #[cfg(test)]
    pub fn seed(self, players: Vec<PlayerFacet>, tracked: HashMap<AccountId, TrackedPlayer>) {
        self.players.set(players);
        self.tracked.set(tracked);
        self.load.set(LoadState::Loaded);
        self.clan_load.set(LoadState::Loaded);
    }

    /// Seeds what the Twitch read would have produced.
    #[cfg(test)]
    pub fn seed_twitch(self, twitch: HashMap<AccountId, TwitchSightings>) {
        self.twitch.set(twitch);
    }
}

/// What a table says in place of its rows, or `None` when it has rows to show.
pub fn table_status(state: &LoadState, rows: usize, loading_key: &str, empty_key: &str) -> Option<String> {
    match state {
        LoadState::Idle => Some(t!("ui-player_tracker-waiting_for_index").into_owned()),
        LoadState::Loading => Some(t!(loading_key).into_owned()),
        LoadState::Failed(reason) => Some(t!("ui-player_tracker-index_failed", reason = reason).into_owned()),
        LoadState::Loaded if rows == 0 => Some(t!(empty_key).into_owned()),
        LoadState::Loaded => None,
    }
}

/// Saves whether the Historical and Clans tables count battles played in a division.
pub fn save_show_division_mates(settings: Settings, show: bool) {
    settings.edit(tracked::SHOW_DIVISION_MATES_KEY, |settings| {
        settings.tracker_view_modes.show_division_mates = show;
        show
    });
}

/// Saves how much of each player the Current Match roster shows.
pub fn save_view_mode(settings: Settings, mode: CurrentMatchViewMode) {
    settings.edit(tracked::CURRENT_MATCH_VIEW_MODE_KEY, |settings| {
        settings.tracker_view_modes.current_match_view_mode = mode;
        mode
    });
}

/// Saves which scope the Current Match roster's figures come from.
pub fn save_win_rate_mode(settings: Settings, mode: WinRateMode) {
    settings.edit(tracked::WIN_RATE_MODE_KEY, |settings| {
        settings.tracker_view_modes.win_rate_mode = mode;
        mode
    });
}

/// A memo comparison for values without equality.
fn always_changed<T>(_: Option<&T>, _: Option<&T>) -> bool {
    true
}

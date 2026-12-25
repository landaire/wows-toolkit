//! The Player Tracker tab driven in the headless shell, with its state seeded through its model.

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

use landaire_ui::Appearance;
use landaire_ui::FoldingRegion;
use landaire_ui::RegionExtent;
use landaire_ui::SavedLayout;
use landaire_ui::Share;
use landaire_ui::test_support::HeadlessOptions;
use landaire_ui::test_support::HeadlessWindow;
use sqlx::sqlite::SqlitePool;
use tokio::runtime::Runtime;
use wows_core::pseudonym::NameDisplay;
use wows_replays::ReplayFile;
use wows_replays::analyzer::arena_scan::ArenaState;
use wows_replays::types::AccountId;
use wows_replays::types::ArenaId;
use wows_toolkit_config::index::query;
use wows_toolkit_config::index::rows::IndexedVehicleRow;
use wows_toolkit_config::index::rows::MatchOutcome;
use wows_toolkit_config::index::rows::ObjectiveMatch;
use wows_toolkit_config::index::rows::PlayerFacet;
use wows_toolkit_config::index::rows::ReplayRecord;
use wows_toolkit_config::index::rows::TwitchHistory;
use wows_toolkit_config::index::rows::TwitchLogin;
use wows_toolkit_config::index::rows::TwitchSightings;
use wows_toolkit_config::index::rows::VehicleRelation;
use wows_toolkit_config::queries;
use wows_toolkit_replay_data::live_match::ARENA_INFO_FILE;
use wows_toolkit_replay_data::recording;
use wows_toolkit_services::settings::StartupSettings;
use wows_toolkit_viewmodel::match_stats::PlayerStatsOut;
use wows_toolkit_viewmodel::match_stats::PlayerStatsStatus;
use wows_toolkit_viewmodel::match_stats::Region;
use wows_toolkit_viewmodel::player_tracker::TRACKER_SETTINGS_KEY;
use wows_toolkit_viewmodel::player_tracker::TrackerSettings;
use wows_toolkit_viewmodel::player_tracker::annotations::AnnotationEdit;
use wows_toolkit_viewmodel::player_tracker::annotations::PlayerIdentity;
use wows_toolkit_viewmodel::player_tracker::live::CurrentMatchViewMode;
use wows_toolkit_viewmodel::player_tracker::live::LiveIdentities;
use wows_toolkit_viewmodel::player_tracker::live::LiveIdentity;
use wows_toolkit_viewmodel::player_tracker::live::LiveMatch;
use wows_toolkit_viewmodel::player_tracker::live::StatsState;
use wows_toolkit_viewmodel::player_tracker::store;
use wows_toolkit_viewmodel::player_tracker::tracked;
use wows_toolkit_viewmodel::player_tracker::tracked::TrackedPlayer;
use wows_toolkit_viewmodel::twitch::SniperCandidate;
use wows_toolkit_viewmodel::twitch::history_hover_text;
use zgui::reactive::prelude::GetUntracked;
use zgui::reactive::prelude::Set;
use zgui::reactive::prelude::WithUntracked;
use zgui::vocab::Modifiers;
use zgui::vocab::NamedKey;

use crate::interaction_tests::REVIEW_SIZE;
use crate::interaction_tests::open_shell;
use crate::interaction_tests::returning_reader;
use crate::interaction_tests::review_options;
use crate::interaction_tests::save_shot;
use crate::interaction_tests::settle_in_real_time;
use crate::interaction_tests::shell;
use crate::services::GameDataRequest;
use crate::shell::replay_index::follow_recordings_in_this_test;
use crate::tabs::player_tracker::built_dock;
use crate::tabs::player_tracker::built_model;
use crate::tabs::player_tracker::layout::DOCK_LAYOUT_KEY;
use crate::tabs::player_tracker::layout::allow_persistence;
use crate::tabs::player_tracker::live::take_stats_lookups;
use crate::tabs::player_tracker::model::LoadState;
use crate::tabs::player_tracker::model::TrackerModel;
use crate::tabs::player_tracker::roster::sniper_hover_text;
use crate::tabs::player_tracker::tables::twitch_hover;

pub(crate) const ARENA_INFO: &str = r#"{
    "gameMode": 7,
    "matchGroup": "pvp",
    "gameType": "RandomBattle",
    "clientVersionFromExe": "13, 11, 0, 12668706",
    "mapDisplayName": "ocean",
    "mapId": 1,
    "clientVersionFromXml": "13, 11, 0, 12668706",
    "duration": 1200,
    "gameLogic": null,
    "name": "12x12",
    "scenario": "Domination",
    "playerID": 0,
    "vehicles": [{"shipId": 100, "relation": 0, "id": 1, "name": "Harvey635"},
                 {"shipId": 200, "relation": 2, "id": 2, "name": "Stranger99"}],
    "playersPerTeam": 12,
    "dateTime": "28.12.2023 00:52:26",
    "mapName": "spaces/00_CO_ocean",
    "playerName": "Harvey635",
    "scenarioConfigId": 1,
    "teamsCount": 2,
    "logic": null,
    "playerVehicle": "PFSD110-Kleber"
}"#;

/// The ally's rating chip in each scope, and the caption Detailed labels the ship line with.
const OVERALL_PR: &str = "tracker-roster-ally-0-status-0-pr";
const SHIP_PR: &str = "tracker-roster-ally-0-status-1-pr";
const SHIP_STATS: &str = "tracker-roster-ally-0-ship-stats";

/// Held by the tests that save the view settings: they share one database, and a test that opens
/// the tab reads back what another saved.
static VIEW_MODES: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// The settings database the tests share, read and written outside any window.
struct SavedView {
    runtime: Runtime,
    pool: SqlitePool,
}

impl SavedView {
    fn open() -> Self {
        let runtime = wows_toolkit_services::runtime::build().expect("a tokio runtime starts");
        returning_reader(&runtime);
        let pool = runtime.block_on(wows_toolkit_config::open_db()).expect("the settings database opens");
        Self { runtime, pool }
    }

    fn mode(&self) -> CurrentMatchViewMode {
        self.runtime.block_on(store::load_view_modes(&self.pool)).current_match_view_mode
    }

    fn set(&self, mode: CurrentMatchViewMode) {
        let write = queries::set_setting(&self.pool, tracked::CURRENT_MATCH_VIEW_MODE_KEY, &mode);
        self.runtime.block_on(write).expect("the view is saved");
    }

    /// Runs `window`'s frames until the database holds `mode`: the tab saves on the tokio runtime.
    fn wait_for(&self, window: &mut HeadlessWindow, mode: CurrentMatchViewMode) {
        for _ in 0..100 {
            if self.mode() == mode {
                return;
            }
            window.advance(Duration::from_millis(100));
            std::thread::sleep(Duration::from_millis(25));
        }
        panic!("the tab did not save {mode:?}");
    }
}

/// The shell, open on the Player Tracker tab.
struct TrackerWindow {
    window: HeadlessWindow,
    model: TrackerModel,
}

impl TrackerWindow {
    fn open(options: HeadlessOptions) -> Self {
        let mut window = open_shell(options);
        let tab = window.by_test_id("player-tracker").expect("the strip has a Player Tracker tab");
        window.click(tab).expect("the tab can be pressed");
        // The tests share one settings database, so a filter or a Twitch toggle an earlier test
        // set is read back here; both are cleared once that read has landed.
        settle_in_real_time(&mut window);
        let model = built_model().expect("the Player Tracker tab was built");
        model.set_filter(String::new());
        model.set_seen_in_twitch_chat(false);
        window.advance(Duration::from_millis(300));
        Self { window, model }
    }

    fn settle(&mut self) {
        self.window.advance(Duration::from_millis(400));
    }

    fn has(&self, test_id: &str) -> bool {
        self.window.by_test_id(test_id).is_some()
    }

    fn press(&mut self, test_id: &str) {
        let element = self.window.by_test_id(test_id).unwrap_or_else(|| panic!("{test_id} is shown"));
        self.window.click(element).unwrap_or_else(|err| panic!("{test_id} can be pressed: {err}"));
        self.settle();
    }

    fn top(&self, test_id: &str) -> f32 {
        let element = self.window.by_test_id(test_id).unwrap_or_else(|| panic!("{test_id} is shown"));
        self.window.bounds(element).expect("a shown row has bounds").origin.y.0
    }

    fn left(&self, test_id: &str) -> f32 {
        let element = self.window.by_test_id(test_id).unwrap_or_else(|| panic!("{test_id} is shown"));
        self.window.bounds(element).expect("a shown row has bounds").origin.x.0
    }

    fn height(&self, test_id: &str) -> f32 {
        let element = self.window.by_test_id(test_id).unwrap_or_else(|| panic!("{test_id} is shown"));
        self.window.bounds(element).expect("a shown row has bounds").size.height.0
    }

    fn label(&mut self, test_id: &str) -> String {
        let element = self.window.by_test_id(test_id).unwrap_or_else(|| panic!("{test_id} is shown"));
        self.window.a11y(element).and_then(|state| state.label).unwrap_or_else(|| panic!("{test_id} has a label"))
    }

    fn band(&self, test_id: &str) -> Option<String> {
        let element = self.window.by_test_id(test_id).unwrap_or_else(|| panic!("{test_id} is shown"));
        self.window.attribute(element, "data-band")
    }

    fn seed_two_players(&mut self) {
        let facet = |id: i64, name: &str, count: i64| PlayerFacet {
            account_id: AccountId(id),
            latest_name: name.to_owned(),
            clan: "WTK".to_owned(),
            match_count: count,
        };
        // Met an hour and three hours ago, so the counts and the Last Encountered column have
        // something to show in the default period.
        let now = jiff::Timestamp::now().as_second();
        let met = |seconds_ago: i64| jiff::Timestamp::from_second(now - seconds_ago).expect("a valid timestamp");
        let tracked: HashMap<AccountId, TrackedPlayer> = [(
            AccountId(7),
            TrackedPlayer {
                last_name: "Harvey635".to_owned(),
                names: ["Harvey635".to_owned(), "Harvey42".to_owned()].into_iter().collect(),
                timestamps: [met(60 * 60), met(3 * 60 * 60)].into_iter().collect(),
                arena_ids: [ArenaId::new(1), ArenaId::new(2)].into_iter().collect(),
                ..TrackedPlayer::new(AccountId(7))
            },
        )]
        .into_iter()
        .collect();
        self.model.seed(vec![facet(7, "Harvey635", 3), facet(8, "Abel", 1)], tracked);
        self.settle();
    }

    fn show_current_match(&mut self) {
        let tab = self.window.by_test_id("current-match").expect("the strip has a Current Match tab");
        self.window.click(tab).expect("the tab can be pressed");
        self.settle();
    }

    fn seed_battle(&mut self) -> LiveMatch {
        self.seed_battle_from(ARENA_INFO)
    }

    fn seed_battle_from(&mut self, arena_info: &str) -> LiveMatch {
        let replay = ReplayFile::from_decrypted_parts(arena_info.as_bytes().to_vec(), Vec::new())
            .expect("the arena info parses");
        let live = LiveMatch::from_meta(&replay.meta).expect("the arena info carries a date");
        self.model.live.seed(live.clone());
        self.settle();
        live
    }

    /// Names the ally Harvey635 as account 4242 and answers the lookup for him.
    fn seed_harvey_stats(&mut self) {
        let account = AccountId(4242);
        let identity = LiveIdentity {
            account_id: account,
            region: Some(Region::Eu),
            clan: Some("WTK".to_owned()),
            clan_color: None,
        };
        let identities = LiveIdentities { by_name: [("harvey635".to_owned(), identity)].into_iter().collect() };
        let stats = vec![PlayerStatsOut {
            account_id: account,
            region: "eu".to_owned(),
            ship_id: 100u64.into(),
            status: PlayerStatsStatus::Ok,
            battles: Some(1234),
            overall_win_rate: Some(54.25),
            overall_avg_damage: Some(48_210),
            ship_win_rate: Some(61.0),
            ship_battles: Some(120),
            ship_avg_damage: Some(83_266),
            ship_pr: Some(2834.0),
            pr: Some(1650.0),
        }];
        self.model.live.seed_stats(identities, stats);
        self.settle();
    }

    /// The tab on a battle with the ally's figures in, open on Current Match.
    fn open_on_battle() -> Self {
        let mut tracker = Self::open(HeadlessOptions::new(REVIEW_SIZE));
        tracker.seed_battle();
        tracker.show_current_match();
        tracker.seed_harvey_stats();
        tracker
    }
}

#[test]
fn the_chip_hover_names_each_login_and_its_sightings() {
    let hover = sniper_hover_text(&[
        SniperCandidate { login: "harvey635".to_owned(), minutes: vec![-1, 5] },
        SniperCandidate { login: "harvey_635".to_owned(), minutes: vec![3] },
    ]);
    assert!(hover.contains("harvey635") && hover.contains("harvey_635"), "every login is named: {hover}");
    assert!(hover.contains("-1, 5") && hover.contains('3'), "with the minutes each was seen: {hover}");
}

/// A battle recorded while the tab is open reads the tables again, keeping the rows on screen
/// meanwhile. One recorded during a pass waits for the pass to end.
#[test]
fn a_battle_recorded_while_the_tab_is_open_reads_the_tables_again() {
    follow_recordings_in_this_test();
    let mut tracker = TrackerWindow::open(HeadlessOptions::new(REVIEW_SIZE));
    let seeded = |model: TrackerModel| {
        model.players.with_untracked(|players| {
            let accounts: Vec<AccountId> = players.iter().map(|facet| facet.account_id).collect();
            accounts == [AccountId(7), AccountId(8)]
        })
    };
    let index = shell().replay_index;

    tracker.seed_two_players();
    index.set_folder_pass(true);
    recording::announce_for_test();
    settle_in_real_time(&mut tracker.window);
    assert!(seeded(tracker.model), "a running pass holds the read back");

    index.set_folder_pass(false);
    tracker.window.advance(Duration::from_millis(16));
    assert_eq!(tracker.model.load.get_untracked(), LoadState::Loaded, "the rows stay while the read runs");
    settle_in_real_time(&mut tracker.window);
    assert!(!seeded(tracker.model), "the pass ending reads the index again");

    tracker.seed_two_players();
    recording::announce_for_test();
    settle_in_real_time(&mut tracker.window);
    assert!(!seeded(tracker.model), "a battle recorded outside a pass reads the index again");
}

#[test]
fn clicking_a_column_sorts_by_it_and_clicking_again_reverses() {
    let mut tracker = TrackerWindow::open(HeadlessOptions::new(REVIEW_SIZE));
    tracker.seed_two_players();

    tracker.press("tracker-sort-Name");
    let (harvey, abel) = (tracker.top("tracker-player-7"), tracker.top("tracker-player-8"));
    let ascending = abel < harvey;
    tracker.press("tracker-sort-Name");
    let (harvey, abel) = (tracker.top("tracker-player-7"), tracker.top("tracker-player-8"));
    assert_eq!(abel < harvey, !ascending, "the second press reverses the order");
}

/// Clan leads, and the expand caret sits under the Player heading.
#[test]
fn the_player_headings_follow_the_egui_column_order() {
    let mut tracker = TrackerWindow::open(HeadlessOptions::new(REVIEW_SIZE));
    tracker.seed_two_players();

    let mut headings: Vec<(f32, &str)> = ["Name", "Clan", "TotalEncounters", "Encounters", "LastEncountered"]
        .into_iter()
        .map(|column| (tracker.left(&format!("tracker-sort-{column}")), column))
        .collect();
    headings.sort_by(|a, b| a.0.total_cmp(&b.0));
    let order: Vec<&str> = headings.iter().map(|(_, column)| *column).collect();
    assert_eq!(order, ["Clan", "Name", "TotalEncounters", "Encounters", "LastEncountered"]);

    let caret = tracker.left("tracker-player-expand-7");
    assert!(caret >= tracker.left("tracker-sort-Name"), "the caret is in the Player column");
    assert!(caret < tracker.left("tracker-sort-TotalEncounters"), "the caret is in the Player column");
}

#[test]
fn the_filter_narrows_the_rows_to_matching_names() {
    let mut tracker = TrackerWindow::open(HeadlessOptions::new(REVIEW_SIZE));
    tracker.seed_two_players();

    tracker.press("tracker-filter");
    tracker.window.type_text("abe");
    tracker.settle();
    assert!(tracker.has("tracker-player-8"), "the matching player stays");
    assert!(!tracker.has("tracker-player-7"), "the other goes");

    tracker.window.press_key(NamedKey::Escape, Modifiers::NONE);
    tracker.settle();
    assert!(tracker.has("tracker-player-7"), "Escape empties the filter and the other comes back");
}

/// A kept row marks what the filter matched in its name or its tag, and leaves the other plain.
#[test]
fn the_filter_marks_names_and_tags() {
    let mut tracker = TrackerWindow::open(HeadlessOptions::new(REVIEW_SIZE));
    tracker.seed_two_players();

    tracker.model.set_filter("abe".to_owned());
    tracker.settle();
    let marked = tracker.window.texts_by_class(landaire_ui::MARK_CLASS);
    assert!(marked.contains(&"Abe".to_owned()), "{marked:?}");

    tracker.model.set_filter("wtk".to_owned());
    tracker.settle();
    let marked = tracker.window.texts_by_class(landaire_ui::MARK_CLASS);
    assert_eq!(marked.iter().filter(|piece| *piece == "WTK").count(), 2, "kept by the tag: {marked:?}");
    assert!(!marked.contains(&"Abe".to_owned()), "the names are plain");
}

/// The words beside the division mates box tick and untick it, as the box itself does.
#[test]
fn the_division_mates_label_toggles_its_box() {
    let _modes = VIEW_MODES.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut tracker = TrackerWindow::open(HeadlessOptions::new(REVIEW_SIZE));
    let before = tracker.model.show_division_mates.get_untracked();

    tracker.press("tracker-show-division-mates-label");
    assert_eq!(tracker.model.show_division_mates.get_untracked(), !before, "the label ticks the box");
    tracker.press("tracker-show-division-mates-label");
    assert_eq!(tracker.model.show_division_mates.get_untracked(), before, "and unticks it");
}

/// A player matched to a chat login carries the Twitch glyph naming the login, and the toggle
/// narrows the table to such players and is saved.
#[test]
fn the_twitch_toggle_keeps_the_players_seen_in_chat() {
    let _modes = VIEW_MODES.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let saved = SavedView::open();
    let mut tracker = TrackerWindow::open(HeadlessOptions::new(REVIEW_SIZE));
    tracker.seed_two_players();
    let sightings = TwitchSightings { battles: 1, logins: vec![TwitchLogin("harvey_tv".to_owned())] };
    let hover = twitch_hover(&sightings, NameDisplay::Real);
    tracker.model.seed_twitch([(AccountId(7), sightings)].into_iter().collect());
    tracker.settle();

    assert_eq!(tracker.label("tracker-player-twitch-7"), hover, "the glyph names the login");
    assert!(hover.contains("harvey_tv"), "{hover}");
    assert!(!tracker.has("tracker-player-twitch-8"), "a player never matched carries no glyph");
    assert!(tracker.has("tracker-player-8"), "the toggle starts off and keeps everyone");

    tracker.press("tracker-seen-in-twitch-chat");
    assert!(tracker.has("tracker-player-7"), "the matched player stays");
    assert!(!tracker.has("tracker-player-8"), "the other goes");

    let stored = || {
        let read = queries::try_get_setting::<TrackerSettings>(&saved.pool, TRACKER_SETTINGS_KEY);
        saved.runtime.block_on(read).expect("the view row reads").is_some_and(|view| view.seen_in_twitch_chat)
    };
    for _ in 0..100 {
        if stored() {
            break;
        }
        tracker.window.advance(Duration::from_millis(100));
        std::thread::sleep(Duration::from_millis(25));
    }
    assert!(stored(), "the toggle is saved");

    tracker.press("tracker-player-expand-7");
    let lines = tracker.window.texts_by_class("wt-tracker-small");
    assert!(lines.contains(&hover), "the opened row repeats the match: {lines:?}");

    tracker.press("tracker-seen-in-twitch-chat-label");
    assert!(tracker.has("tracker-player-8"), "unticking brings the other back");
}

/// With names anonymized, the glyph and the opened row name the login by its pseudonym, as the
/// replay listing does.
#[test]
fn anonymized_names_hide_the_twitch_login() {
    let mut tracker = TrackerWindow::open(HeadlessOptions::new(REVIEW_SIZE));
    let settings = tracker.model.services.settings;
    // The setting is written to a database of this test's own, so other windows keep real names.
    settings.use_private_database_for_test();
    tracker.seed_two_players();
    let sightings = TwitchSightings { battles: 1, logins: vec![TwitchLogin("harvey_tv".to_owned())] };
    tracker.model.seed_twitch([(AccountId(7), sightings)].into_iter().collect());
    settings.edit(wows_toolkit_viewmodel::settings::keys::REPLAY_SETTINGS, |settings| {
        settings.replay.anonymize_player_names = true;
        settings.replay.clone()
    });
    tracker.settle();

    let pseudonym = wows_core::pseudonym::player_name("harvey_tv");
    let label = tracker.label("tracker-player-twitch-7");
    assert!(!label.contains("harvey_tv"), "the glyph hides the login: {label}");
    assert!(label.contains(&pseudonym), "and names its pseudonym: {label}");

    tracker.press("tracker-player-expand-7");
    let lines = tracker.window.texts_by_class("wt-tracker-small");
    assert!(lines.iter().all(|line| !line.contains("harvey_tv")), "the opened row hides it too: {lines:?}");
    assert!(lines.iter().any(|line| line.contains(&pseudonym)), "{lines:?}");
}

#[test]
fn a_historical_row_opens_on_its_aliases_and_account_id() {
    let mut tracker = TrackerWindow::open(HeadlessOptions::new(REVIEW_SIZE));
    tracker.seed_two_players();
    assert!(!tracker.has("tracker-player-detail-7"), "rows start closed");

    tracker.press("tracker-player-expand-7");
    assert!(tracker.has("tracker-player-detail-7"), "the caret opens the row");
    assert!(tracker.has("tracker-account-id-7"), "the account id is offered to copy");
    let mut window = tracker.window;
    assert!(
        window.by_label(&wt_translations::t!("ui-player_tracker-aliases_hover", names = "Harvey42")).is_some(),
        "the alias is listed"
    );
}

#[test]
fn an_opened_players_row_keeps_the_note_typed_into_it() {
    let mut tracker = TrackerWindow::open(HeadlessOptions::new(REVIEW_SIZE));
    tracker.seed_two_players();

    tracker.press("tracker-player-expand-8");
    assert!(tracker.has("tracker-player-detail-8"), "the row opens on its detail");
    tracker.press("tracker-note-input");
    tracker.window.type_text("camps the cap");
    tracker.window.press_key(NamedKey::Enter, Modifiers::NONE);
    tracker.window.type_text("never pushes");
    tracker.press("tracker-nickname-input");
    tracker.settle();
    assert_eq!(
        tracker.model.note_for(AccountId(8)).as_deref(),
        Some("camps the cap\nnever pushes"),
        "leaving the field keeps every line of the note"
    );
    assert!(tracker.has("tracker-name-8-note"), "the note is marked beside the name");
}

#[test]
fn a_note_being_typed_is_kept_when_its_row_goes() {
    let mut tracker = TrackerWindow::open(HeadlessOptions::new(REVIEW_SIZE));
    // The note is written to a database of this test's own, so no other finds it.
    tracker.model.services.settings.use_private_database_for_test();
    tracker.seed_two_players();
    tracker.press("tracker-player-expand-8");
    tracker.press("tracker-note-input");
    tracker.window.type_text("camps the cap");

    tracker.model.toggle_player_expanded(AccountId(8));
    tracker.settle();

    assert!(!tracker.has("tracker-player-detail-8"), "the row has closed under the field");
    assert_eq!(tracker.model.note_for(AccountId(8)).as_deref(), Some("camps the cap"));
}

#[test]
fn a_nickname_typed_beside_the_note_leads_the_players_row() {
    let mut tracker = TrackerWindow::open(HeadlessOptions::new(REVIEW_SIZE));
    tracker.seed_two_players();

    tracker.press("tracker-player-expand-7");
    tracker.press("tracker-nickname-input");
    tracker.window.type_text("Camper");
    tracker.window.press_key(NamedKey::Enter, Modifiers::NONE);
    tracker.settle();

    assert_eq!(tracker.model.nickname_for(AccountId(7)).as_deref(), Some("Camper"), "Enter keeps the nickname");
    let names = tracker.window.texts_by_class("wt-player-name__text");
    assert!(names.iter().any(|name| name == "Camper"), "the row leads with the nickname: {names:?}");
    assert!(tracker.has("tracker-name-7-real"), "with the in-game name beside it");
}

#[test]
fn a_right_click_on_a_players_name_offers_the_note() {
    let mut tracker = TrackerWindow::open(HeadlessOptions::new(REVIEW_SIZE));
    tracker.seed_two_players();

    let name = tracker.window.by_test_id("tracker-name-8").expect("the row draws the name");
    tracker.window.right_click(name).expect("the name takes a right-click");
    tracker.settle();
    assert!(tracker.has("player-name-menu"), "the right-click opens the name's menu");

    tracker.press("player-menu-note");
    assert!(tracker.has("player-annotation-dialog"), "its note item opens the dialog");
}

#[test]
fn the_rosters_names_carry_the_note_and_its_menu() {
    let mut tracker = TrackerWindow::open_on_battle();
    let annotations = tracker.model.services.annotations;
    let identity = PlayerIdentity { name: "Harvey635".to_owned(), clan: "WTK".to_owned() };
    annotations.edit(AccountId(4242), identity.clone(), AnnotationEdit::note("plays the flank"));
    tracker.settle();
    assert!(tracker.has("tracker-roster-ally-0-name-note"), "a noted player is marked in the roster");

    let name = tracker.window.by_test_id("tracker-roster-ally-0-name").expect("the roster draws the name");
    tracker.window.right_click(name).expect("the name takes a right-click");
    tracker.settle();
    assert!(tracker.has("player-menu-note"), "the right-click opens the name's menu");

    annotations.edit(AccountId(4242), identity, AnnotationEdit::Note(None));
    tracker.settle();
}

#[test]
fn finding_a_players_matches_opens_the_search_tab() {
    let mut tracker = TrackerWindow::open(HeadlessOptions::new(REVIEW_SIZE));
    tracker.seed_two_players();

    tracker.press("tracker-find-player-7");
    assert!(tracker.has("search-tab"), "the Search tab is shown with the query");
}

#[test]
fn a_scanned_identity_joins_its_player_to_the_looked_up_statistics() {
    let mut tracker = TrackerWindow::open(HeadlessOptions::new(REVIEW_SIZE));
    tracker.seed_battle();
    tracker.show_current_match();
    assert!(tracker.has("tracker-roster-ally-0"), "the battle's roster is listed");
    assert!(!tracker.has("tracker-roster-ally-0-status-0-pr"), "no account, no figures");

    tracker.seed_harvey_stats();

    let mut window = tracker.window;
    assert!(window.by_label("[WTK] Harvey635").is_some(), "the scan's clan tag reaches the name");
    assert!(window.by_test_id("tracker-roster-ally-0-status-0-pr").is_some(), "the rating chip is drawn");
}

/// A co-op battle shows its players' Random figures, overall and ship, says they are Random
/// battle statistics, and leaves out only the rating. A Random battle's figures need no caption.
#[test]
fn a_co_op_battle_shows_random_statistics_by_name() {
    let _modes = VIEW_MODES.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut tracker = TrackerWindow::open(HeadlessOptions::new(REVIEW_SIZE));
    tracker.seed_battle_from(
        &ARENA_INFO
            .replace(r#""gameType": "RandomBattle""#, r#""gameType": "CooperativeBattle""#)
            .replace(r#""matchGroup": "pvp""#, r#""matchGroup": "cooperative""#),
    );
    tracker.show_current_match();
    tracker.seed_harvey_stats();
    tracker.press("tracker-view-mode-Detailed");

    let caption = wt_translations::t!("ui-player_tracker-stats_mode_random").into_owned();
    assert_eq!(tracker.label("tracker-stats-mode"), caption, "the figures are named");
    // Battles and damage, overall then ship. The win rate is drawn with both scopes as its hover,
    // so its band and the team average say it is in.
    for figure in ["1,234", "48,210", "120", "83,266"] {
        assert!(tracker.window.by_label(figure).is_some(), "{figure} is shown");
    }
    assert!(tracker.band("tracker-roster-ally-0").is_some(), "the win rate bands the row");
    assert!(tracker.has("tracker-team-ally-avg-wr"), "and makes the team average");
    assert!(!tracker.has(OVERALL_PR) && !tracker.has(SHIP_PR), "the ratings are not");
    assert!(tracker.has("tracker-roster-ally-0-status-0-pr-unrated"), "and say why");
    drop(tracker);

    let mut random = TrackerWindow::open_on_battle();
    random.press("tracker-view-mode-Detailed");
    assert!(!random.has("tracker-stats-mode"), "a Random battle's figures are its own");
}

/// Detailed stacks the ship's figures under the account's on a second line;
/// Compact shows the selected scope alone on one line.
#[test]
fn detailed_stacks_ship_figures_under_overall_and_compact_shows_one_scope() {
    let _modes = VIEW_MODES.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut tracker = TrackerWindow::open_on_battle();

    tracker.press("tracker-view-mode-Detailed");
    tracker.press("tracker-win-rate-mode-Overall");
    assert!(tracker.has(SHIP_STATS), "Detailed labels the ship line");
    assert!(tracker.has(OVERALL_PR) && tracker.has(SHIP_PR), "and shows both scopes");
    assert_eq!(tracker.left(SHIP_PR), tracker.left(OVERALL_PR), "in the same column");
    assert!(tracker.top(SHIP_PR) > tracker.top(OVERALL_PR), "the ship's under the account's");
    let detailed = tracker.height("tracker-roster-ally-0");

    tracker.press("tracker-view-mode-Compact");
    assert!(!tracker.has(SHIP_STATS), "Compact has no ship line");
    assert!(tracker.has(OVERALL_PR) && !tracker.has(SHIP_PR), "only the selected scope");
    let compact = tracker.height("tracker-roster-ally-0");
    assert!(compact < detailed, "a Compact row ({compact}) is one line, a Detailed row ({detailed}) two");

    tracker.press("tracker-win-rate-mode-Ship");
    assert!(!tracker.has(OVERALL_PR) && tracker.has(SHIP_PR), "the scope selector picks the figures");

    // The scope still colours the rows and picks the team averages, so Detailed keeps its selector.
    tracker.press("tracker-view-mode-Detailed");
    assert!(tracker.has("tracker-win-rate-mode-Overall"), "Detailed keeps the scope selector");
    assert!(tracker.has(OVERALL_PR) && tracker.has(SHIP_PR), "and still shows both scopes");
}

/// The team averages take the band, and so the colour, a player's figure of that value takes.
#[test]
fn team_averages_carry_the_band_of_a_player_with_the_same_figures() {
    let _modes = VIEW_MODES.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut tracker = TrackerWindow::open_on_battle();
    tracker.press("tracker-view-mode-Compact");
    tracker.press("tracker-win-rate-mode-Overall");

    // Harvey635 is the only ally with figures, so the ally averages are his.
    let rate_band = tracker.band("tracker-team-ally-avg-wr");
    assert!(rate_band.is_some(), "the average win rate is banded");
    assert_eq!(rate_band, tracker.band("tracker-roster-ally-0"), "as his win rate is");
    let rating_band = tracker.band("tracker-team-ally-avg-pr");
    assert!(rating_band.is_some(), "the average rating is banded");
    assert_eq!(rating_band, tracker.band(OVERALL_PR), "as his rating is");

    assert!(!tracker.has("tracker-team-enemy-avg-wr"), "no enemy figures, no average win rate");
    assert!(!tracker.has("tracker-team-enemy-avg-pr"), "and no average rating");
}

/// Current Match marks the players met, so opening it first reads them as the tracker would.
#[test]
fn the_current_match_reads_the_players_met_without_the_tracker() {
    let mut window = open_shell(HeadlessOptions::new(REVIEW_SIZE));
    let tab = window.by_test_id("current-match").expect("the strip has a Current Match tab");
    window.click(tab).expect("the tab can be pressed");
    settle_in_real_time(&mut window);

    assert!(window.by_test_id("player-tracker-tab").is_none(), "the tracker was never shown");
    let model = built_model().expect("the Current Match tab was built");
    assert_ne!(model.load.get_untracked(), LoadState::Idle, "the players met were read");
}

/// The view chosen is saved, and the tab opens on it.
#[test]
fn the_current_match_opens_on_the_saved_view() {
    let _modes = VIEW_MODES.lock().unwrap_or_else(std::sync::PoisonError::into_inner);

    let saved = SavedView::open();

    for (mode, other, detailed) in [
        (CurrentMatchViewMode::Compact, CurrentMatchViewMode::Detailed, false),
        (CurrentMatchViewMode::Detailed, CurrentMatchViewMode::Compact, true),
    ] {
        saved.set(other);
        let mut chooser = TrackerWindow::open_on_battle();
        chooser.press(&format!("tracker-view-mode-{mode:?}"));
        saved.wait_for(&mut chooser.window, mode);
        drop(chooser);

        let tracker = TrackerWindow::open_on_battle();
        assert_eq!(tracker.model.view_mode.get_untracked(), mode, "the saved view is read back");
        assert_eq!(tracker.has(SHIP_STATS), detailed, "and drawn: {mode:?}");
    }
}

#[test]
fn the_dock_layout_is_saved_and_put_back() {
    let _persists = allow_persistence();
    let saved = SavedView::open();
    let extent = RegionExtent::Share(Share::new(31.0).expect("a valid share"));

    let mut first = TrackerWindow::open(HeadlessOptions::new(REVIEW_SIZE));
    let dock = built_dock().expect("the tab built its dock");
    dock.set_region_extent(FoldingRegion::Left, extent);
    let stored = || {
        let read = queries::try_get_setting::<SavedLayout>(&saved.pool, DOCK_LAYOUT_KEY);
        saved.runtime.block_on(read).expect("the layout row reads")
    };
    for _ in 0..100 {
        if stored().is_some_and(|layout| layout.extents.left == extent) {
            break;
        }
        first.window.advance(Duration::from_millis(100));
        std::thread::sleep(Duration::from_millis(25));
    }
    assert_eq!(stored().map(|layout| layout.extents.left), Some(extent), "the change is saved");
    drop(first);

    let _second = TrackerWindow::open(HeadlessOptions::new(REVIEW_SIZE));
    let dock = built_dock().expect("the tab built its dock again");
    assert_eq!(dock.region_extent(FoldingRegion::Left), extent, "the saved layout is put back");
    assert_eq!(dock.panels_untracked().len(), 2, "with every section");
}

#[test]
fn a_chat_login_that_names_a_player_puts_a_chip_on_their_row() {
    let mut tracker = TrackerWindow::open(HeadlessOptions::new(REVIEW_SIZE));
    let live = tracker.seed_battle();
    tracker.show_current_match();
    assert!(!tracker.has("tracker-twitch-ally-0"), "no observations, no chip");

    tracker
        .model
        .live
        .seed_chat(vec![("harvey_635".to_owned(), live.started_at), ("someoneelse".to_owned(), live.started_at)]);
    tracker.settle();
    assert!(tracker.has("tracker-twitch-ally-0"), "the login that names the ally chips them");
    assert!(!tracker.has("tracker-twitch-enemy-0"), "the enemy nobody named keeps no chip");

    let long_after = jiff::Timestamp::from_second(live.started_at.as_second() + 60 * 60).expect("a valid timestamp");
    tracker.model.live.seed_chat(vec![("harvey_635".to_owned(), long_after)]);
    tracker.settle();
    assert!(!tracker.has("tracker-twitch-ally-0"), "an hour later is not this battle");

    // Copying one of two logins that both name the ally would be a guess, so the chip opens a
    // picker instead.
    tracker
        .model
        .live
        .seed_chat(vec![("harvey_635".to_owned(), live.started_at), ("harvey635x".to_owned(), live.started_at)]);
    tracker.settle();
    assert!(!tracker.has("tracker-twitch-pick-ally-0-0"), "the picker opens from the chip");
    tracker.press("tracker-twitch-ally-0");
    assert_eq!(
        tracker.label("tracker-twitch-pick-ally-0-0"),
        "harvey635x",
        "the picker lists the candidates alphabetically"
    );
    assert_eq!(tracker.label("tracker-twitch-pick-ally-0-1"), "harvey_635");
}

/// A player the chat of earlier battles named, and this battle's chat did not, carries the history
/// mark, which says so and copies the login. The recording player never does, and this battle's
/// chat naming the player brings back the regular chip.
#[test]
fn earlier_twitch_matches_mark_a_player_this_battles_chat_did_not_name() {
    let mut tracker = TrackerWindow::open(HeadlessOptions::new(REVIEW_SIZE));
    let live = tracker.seed_battle();
    tracker.show_current_match();
    let identity = |account: i64| LiveIdentity {
        account_id: AccountId(account),
        region: Some(Region::Eu),
        clan: None,
        clan_color: None,
    };
    let identities = LiveIdentities {
        by_name: [("harvey635".to_owned(), identity(4242)), ("stranger99".to_owned(), identity(4343))]
            .into_iter()
            .collect(),
    };
    tracker.model.live.seed_stats(identities, Vec::new());
    let earlier = TwitchHistory {
        battles: 3,
        logins: vec![TwitchLogin("stranger_tv".to_owned())],
        last_seen: jiff::Timestamp::from_second(live.started_at.as_second() - 24 * 60 * 60).expect("a valid timestamp"),
    };
    tracker
        .model
        .live
        .seed_twitch_history([(AccountId(4242), earlier.clone()), (AccountId(4343), earlier.clone())].into());
    tracker.settle();

    assert!(!tracker.has("tracker-twitch-history-ally-0"), "the recording player is never marked");
    assert!(!tracker.has("tracker-twitch-enemy-0"), "this battle's chat named nobody");
    assert_eq!(
        tracker.label("tracker-twitch-history-enemy-0"),
        history_hover_text(&earlier),
        "the enemy matched before is marked, and the mark says so"
    );
    tracker.press("tracker-twitch-history-enemy-0");
    assert_eq!(tracker.window.clipboard_text().as_deref(), Some("stranger_tv"), "a press copies the login");

    tracker.model.live.seed_chat(vec![("stranger_99".to_owned(), live.started_at)]);
    tracker.settle();
    assert!(tracker.has("tracker-twitch-enemy-0"), "this battle's chat naming the enemy shows the regular chip");
    assert!(!tracker.has("tracker-twitch-history-enemy-0"), "in place of the history mark");
}

/// Under pseudonyms the history mark names, and copies, its login's pseudonym, as the Players
/// list does.
#[test]
fn anonymized_names_hide_the_earlier_twitch_login() {
    let mut tracker = TrackerWindow::open(HeadlessOptions::new(REVIEW_SIZE));
    let settings = tracker.model.services.settings;
    // The setting is written to a database of this test's own, so other windows keep real names.
    settings.use_private_database_for_test();
    let live = tracker.seed_battle();
    tracker.show_current_match();
    let identity = LiveIdentity { account_id: AccountId(4343), region: Some(Region::Eu), clan: None, clan_color: None };
    let identities = LiveIdentities { by_name: [("stranger99".to_owned(), identity)].into_iter().collect() };
    tracker.model.live.seed_stats(identities, Vec::new());
    let earlier = TwitchHistory {
        battles: 1,
        logins: vec![TwitchLogin("stranger_tv".to_owned())],
        last_seen: jiff::Timestamp::from_second(live.started_at.as_second() - 24 * 60 * 60).expect("a valid timestamp"),
    };
    tracker.model.live.seed_twitch_history([(AccountId(4343), earlier)].into());
    settings.edit(wows_toolkit_viewmodel::settings::keys::REPLAY_SETTINGS, |settings| {
        settings.replay.anonymize_player_names = true;
        settings.replay.clone()
    });
    tracker.settle();

    let pseudonym = wows_core::pseudonym::player_name("stranger_tv");
    let label = tracker.label("tracker-twitch-history-enemy-0");
    assert!(!label.contains("stranger_tv"), "the mark hides the login: {label}");
    assert!(label.contains(&pseudonym), "and names its pseudonym: {label}");
    tracker.press("tracker-twitch-history-enemy-0");
    assert_eq!(tracker.window.clipboard_text(), Some(pseudonym), "a press copies the pseudonym");
}

/// Under pseudonyms the live Twitch chip names, and copies, its login's pseudonym.
#[test]
fn anonymized_names_hide_the_live_twitch_login() {
    let mut tracker = TrackerWindow::open(HeadlessOptions::new(REVIEW_SIZE));
    let settings = tracker.model.services.settings;
    // The setting is written to a database of this test's own, so other windows keep real names.
    settings.use_private_database_for_test();
    let live = tracker.seed_battle();
    tracker.show_current_match();
    tracker.model.live.seed_chat(vec![("harvey_635".to_owned(), live.started_at)]);
    settings.edit(wows_toolkit_viewmodel::settings::keys::REPLAY_SETTINGS, |settings| {
        settings.replay.anonymize_player_names = true;
        settings.replay.clone()
    });
    tracker.settle();

    let pseudonym = wows_core::pseudonym::player_name("harvey_635");
    let label = tracker.label("tracker-twitch-ally-0");
    assert!(!label.contains("harvey_635"), "the chip hides the login: {label}");
    assert!(label.contains(&pseudonym), "and names its pseudonym: {label}");
    tracker.press("tracker-twitch-ally-0");
    assert_eq!(tracker.window.clipboard_text(), Some(pseudonym), "a press copies the pseudonym");
}

/// Takes a game directory whose replays directory holds `files` as the settings' own, without
/// saving it, and reloads the game data from it. Nothing is installed there, so no build loads.
fn adopt_install(files: &[(&str, &[u8])]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("a temporary directory can be made");
    let wows = std::fs::canonicalize(dir.path()).expect("the directory resolves").join("wows");
    let replays = wows.join("replays");
    std::fs::create_dir_all(&replays).expect("the replays directory is made");
    for (name, bytes) in files {
        std::fs::write(replays.join(name), bytes).expect("the file is written");
    }

    let services = shell().services();
    let pool = services.settings.pool().expect("the settings database is open");
    let runtime = services.runtime().expect("the runtime is up");
    let mut settings = runtime.block_on(StartupSettings::load(&pool));
    settings.wows_dir = wows.display().to_string();
    services.settings.adopt_unsaved(settings);
    services.game_data.adopt(GameDataRequest {
        wows_dir: Some(wows),
        cache_dir: String::new(),
        locale: None,
        auto_dump: false,
    });

    dir
}

/// Runs frames in real time until the shell's live watch reports a battle.
fn wait_for_battle(window: &mut HeadlessWindow) -> LiveMatch {
    for _ in 0..10 {
        if let Some(live) = shell().live.current_match().and_then(|current| current.live_match.get_untracked()) {
            return live;
        }
        settle_in_real_time(window);
    }
    panic!("the live watch did not report the battle");
}

/// The shell watches for a battle from startup: one under way is found and its roster offered for
/// a lookup without the Player Tracker being opened, and the lookup is sent only once the Current
/// Match section is shown.
#[test]
fn the_live_watch_runs_without_the_tab_and_looks_up_stats_once_shown() {
    let mut window = open_shell(HeadlessOptions::new(REVIEW_SIZE));
    take_stats_lookups();
    let _install = adopt_install(&[(ARENA_INFO_FILE, ARENA_INFO.as_bytes())]);

    let live = wait_for_battle(&mut window);
    let current = shell().live.current_match().expect("the current match is retained");
    let names: Vec<&str> = live.players.iter().map(|player| player.name.as_str()).collect();
    assert_eq!(names, ["Harvey635", "Stranger99"], "the battle's roster is read");
    assert!(window.by_test_id("player-tracker-tab").is_none(), "the tab was never built");

    let arena = ArenaId::new(4242);
    shell().live.seed_scan(shell().services(), ArenaState { arena_id: arena, players: Vec::new() });
    settle_in_real_time(&mut window);
    assert!(take_stats_lookups().is_empty(), "no lookup while the section has never been shown");
    assert!(matches!(current.stats.get_untracked(), StatsState::Held), "the lookup is held");

    let tab = window.by_test_id("player-tracker").expect("the strip has a Player Tracker tab");
    window.click(tab).expect("the tab can be pressed");
    settle_in_real_time(&mut window);
    assert!(take_stats_lookups().is_empty(), "the tab opens on the players, which leaves the lookup held");

    let mut tracker = TrackerWindow { window, model: built_model().expect("the Player Tracker tab was built") };
    tracker.show_current_match();
    settle_in_real_time(&mut tracker.window);
    assert_eq!(take_stats_lookups(), [arena], "showing the section sends the held lookup once");
    assert!(matches!(current.stats.get_untracked(), StatsState::Ready(_)), "and its answer is shown");
}

/// The local API reports the current match without its view: while it does, the battle's
/// statistics are looked up with the tab never built.
#[test]
fn the_local_api_looks_up_stats_without_the_tab() {
    let mut window = open_shell(HeadlessOptions::new(REVIEW_SIZE));
    take_stats_lookups();
    let _install = adopt_install(&[(ARENA_INFO_FILE, ARENA_INFO.as_bytes())]);
    wait_for_battle(&mut window);
    let current = shell().live.current_match().expect("the current match is retained");

    shell().live.set_api_demand(shell().services(), true);
    let arena = ArenaId::new(4343);
    shell().live.seed_scan(shell().services(), ArenaState { arena_id: arena, players: Vec::new() });
    settle_in_real_time(&mut window);

    assert!(window.by_test_id("player-tracker-tab").is_none(), "the tab was never built");
    assert_eq!(take_stats_lookups(), [arena], "the lookup is sent for the API");
    assert!(matches!(current.stats.get_untracked(), StatsState::Ready(_)), "and its answer is kept");
    shell().live.set_api_demand(shell().services(), false);
}

#[test]
fn session_matches_survive_returning_to_port_and_can_be_reopened() {
    let mut tracker = TrackerWindow::open(HeadlessOptions::new(REVIEW_SIZE));
    let install = adopt_install(&[(ARENA_INFO_FILE, ARENA_INFO.as_bytes())]);
    let first = wait_for_battle(&mut tracker.window);
    tracker.show_current_match();
    let has_rating = |tracker: &TrackerWindow| tracker.has(OVERALL_PR) || tracker.has(SHIP_PR);
    tracker.model.live.seed_scan(shell().services(), ArenaState { arena_id: ArenaId::new(84001), players: Vec::new() });
    settle_in_real_time(&mut tracker.window);
    tracker.seed_harvey_stats();
    tracker.model.live.seed_chat(vec![("harvey_635".to_owned(), first.started_at)]);
    tracker.settle();
    take_stats_lookups();

    let arena_info = install.path().join("wows/replays").join(ARENA_INFO_FILE);
    std::fs::remove_file(&arena_info).expect("the game removes the temporary arena info");
    for _ in 0..10 {
        settle_in_real_time(&mut tracker.window);
        if !tracker.model.live.in_battle.get_untracked() {
            break;
        }
    }
    assert!(!tracker.model.live.in_battle.get_untracked(), "the launcher no longer considers the user in battle");
    assert!(has_rating(&tracker), "returning to port retains fetched statistics");
    assert!(tracker.has("tracker-twitch-ally-0"), "returning to port retains the chat observation");
    assert!(tracker.window.by_label("[WTK] Harvey635").is_some(), "returning to port retains identities");
    assert!(!tracker.has("tracker-debug-replay"), "session history needs no debug mode");

    let second_info = ARENA_INFO.replace("00:52:26", "01:12:26").replace("Harvey635", "NextCaptain");
    std::fs::write(&arena_info, &second_info).expect("the next match writes its arena info");
    for _ in 0..10 {
        settle_in_real_time(&mut tracker.window);
        if tracker.model.live.current_match().is_some_and(|current| {
            current
                .live_match
                .with_untracked(|live| live.as_ref().is_some_and(|live| live.started_at != first.started_at))
        }) {
            break;
        }
    }
    let second = tracker
        .model
        .live
        .current_match()
        .expect("the next match is retained")
        .live_match
        .get_untracked()
        .expect("the next match has a roster");
    assert_ne!(second.started_at, first.started_at, "the poll detects the next match");
    assert!(tracker.window.by_label("NextCaptain").is_some(), "the next match opens automatically");
    assert!(!has_rating(&tracker), "the next match does not inherit the previous match's figures");

    tracker.press("tracker-session-match-trigger");
    tracker.press(&format!("tracker-session-match-{}", first.started_at.as_second()));
    assert!(tracker.window.by_label("[WTK] Harvey635").is_some(), "the cached roster keeps its identity");
    assert!(has_rating(&tracker), "the cached roster keeps its statistics");
    assert!(tracker.has("tracker-twitch-ally-0"), "the cached roster keeps its chat observation");
    assert!(take_stats_lookups().is_empty(), "opening a cached answer does not request statistics again");

    std::fs::write(&arena_info, &second_info).expect("the game rewrites the same match's metadata");
    for _ in 0..6 {
        settle_in_real_time(&mut tracker.window);
    }
    assert_eq!(tracker.model.live.matches.with_untracked(Vec::len), 2, "a rewrite does not duplicate a match");
    assert!(tracker.window.by_label("[WTK] Harvey635").is_some(), "a rewrite does not replace the selected history");

    tracker.press("tracker-session-match-trigger");
    tracker.press(&format!("tracker-session-match-{}", second.started_at.as_second()));
    assert!(tracker.window.by_label("NextCaptain").is_some(), "the latest match can be reopened");
    tracker.press("tracker-session-match-trigger");
    tracker.press(&format!("tracker-session-match-{}", first.started_at.as_second()));

    let third_info = ARENA_INFO.replace("00:52:26", "01:32:26").replace("Harvey635", "ThirdCaptain");
    std::fs::write(&arena_info, third_info).expect("another match writes its arena info");
    for _ in 0..10 {
        settle_in_real_time(&mut tracker.window);
        if tracker.window.by_label("ThirdCaptain").is_some() {
            break;
        }
    }
    assert!(tracker.window.by_label("ThirdCaptain").is_some(), "a new match replaces the historical selection");
    assert_eq!(tracker.model.live.matches.with_untracked(Vec::len), 3, "all three session matches remain cached");
}

#[test]
fn selecting_a_cached_match_sends_only_its_held_lookup() {
    let mut tracker = TrackerWindow::open(HeadlessOptions::new(REVIEW_SIZE));
    take_stats_lookups();
    let first = tracker.seed_battle();
    let first_arena = ArenaId::new(85001);
    tracker.model.live.seed_scan(shell().services(), ArenaState { arena_id: first_arena, players: Vec::new() });

    let mut second = first.clone();
    second.started_at = first.started_at.checked_add(Duration::from_secs(1200)).expect("a valid timestamp");
    let second_started_at = second.started_at;
    tracker.model.live.seed(second);
    let second_arena = ArenaId::new(85002);
    tracker.model.live.seed_scan(shell().services(), ArenaState { arena_id: second_arena, players: Vec::new() });
    tracker.settle();
    assert!(take_stats_lookups().is_empty(), "neither lookup is sent while Current Match is hidden");

    tracker.model.live.select_match(shell().services(), first.started_at);
    tracker.show_current_match();
    settle_in_real_time(&mut tracker.window);
    assert_eq!(take_stats_lookups(), [first_arena], "opening history sends that match's held lookup only");

    tracker.press("tracker-session-match-trigger");
    tracker.press(&format!("tracker-session-match-{}", second_started_at.as_second()));
    settle_in_real_time(&mut tracker.window);
    assert_eq!(take_stats_lookups(), [second_arena], "returning to the latest sends its held lookup");

    tracker.press("tracker-session-match-trigger");
    tracker.press(&format!("tracker-session-match-{}", first.started_at.as_second()));
    settle_in_real_time(&mut tracker.window);
    assert!(take_stats_lookups().is_empty(), "reopening an answered match reuses its statistics");
}

#[test]
fn two_views_of_one_arena_share_the_in_flight_lookup() {
    let mut tracker = TrackerWindow::open(HeadlessOptions::new(REVIEW_SIZE));
    take_stats_lookups();
    let mut replay = tracker.seed_battle();
    tracker.show_current_match();

    let live = tracker.model.live;
    let original = live.current_match().expect("the real match is cached");
    let arena_id = ArenaId::new(86001);
    let scan = || ArenaState { arena_id, players: Vec::new() };
    live.seed_scan(shell().services(), scan());

    replay.started_at = replay.started_at.checked_add(Duration::from_secs(1)).expect("a valid timestamp");
    live.seed(replay);
    let second = live.current_match().expect("the second view has a model");
    live.seed_scan(shell().services(), scan());
    settle_in_real_time(&mut tracker.window);

    assert_eq!(take_stats_lookups(), [arena_id], "the same arena spends one request");
    assert!(matches!(original.stats.get_untracked(), StatsState::Ready(_)));
    assert!(matches!(second.stats.get_untracked(), StatsState::Ready(_)));
}

/// In debug mode the Current Match tab offers the replays in the watched directory, and the
/// one chosen is taken as the battle in progress. Outside debug mode it is not offered.
#[test]
fn the_debug_replay_picker_shows_in_debug_mode_and_seeds_the_battle() {
    const REPLAY: &str = "10000_1736020571_20250101_215420_PVSB018-Ipiranga_41_Conquest.wowsreplay";
    let fixture =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../wows-replay-insights/tests/fixtures/replays").join(REPLAY);
    let bytes = std::fs::read(&fixture).expect("the fixture reads");
    let meta = ReplayFile::meta_from_file(&fixture).expect("the fixture's header reads");
    let expected = LiveMatch::from_meta(&meta).expect("the fixture carries a date");

    let mut tracker = TrackerWindow::open(HeadlessOptions::new(REVIEW_SIZE));
    let _install = adopt_install(&[(REPLAY, &bytes)]);
    settle_in_real_time(&mut tracker.window);
    tracker.show_current_match();
    assert!(!tracker.has("tracker-debug-replay"), "the picker is hidden outside debug mode");

    shell().debug_mode.set(true);
    // The directory is listed off the UI thread.
    settle_in_real_time(&mut tracker.window);
    assert!(tracker.has("tracker-debug-replay"), "debug mode shows the picker");
    assert!(shell().live.current_match().is_none(), "no battle is under way");

    tracker.press("tracker-debug-replay-trigger");
    tracker.press("tracker-debug-replay-0");
    settle_in_real_time(&mut tracker.window);
    let live = shell()
        .live
        .selected_match()
        .expect("the debug preview is selected")
        .live_match
        .get_untracked()
        .expect("the chosen replay is taken as the battle");
    assert_eq!(live.started_at, expected.started_at);
    assert_eq!(live.players.len(), expected.players.len());
    assert!(tracker.has("tracker-roster-ally-0"), "its roster is listed");
    assert!(!tracker.has("tracker-session-match-trigger"), "a debug replay does not enter the session history");
    assert!(!shell().live.in_battle.get_untracked(), "a debug replay does not count as a battle in progress");

    shell().debug_mode.set(false);
    tracker.settle();
    assert!(!tracker.has("tracker-debug-replay"), "leaving debug mode hides the picker");
}

/// One battle in the shared index: `recorder` in division 1 with `mate`, against `enemy` of clan
/// `clan`, fought five minutes ago so every period shows it.
fn index_division_battle(
    arena_id: ArenaId,
    recorder: AccountId,
    mate: AccountId,
    enemy: AccountId,
    clan: &str,
) -> jiff::Timestamp {
    let pool = shell().services().settings.pool().expect("the settings database is open");
    let runtime = shell().services().runtime().expect("the shell has a runtime");
    let at = jiff::Timestamp::from_second(jiff::Timestamp::now().as_second() - 5 * 60).expect("a valid timestamp");
    let vehicle = |account: AccountId, relation: VehicleRelation, division_id: Option<i64>| IndexedVehicleRow {
        arena_id,
        account_id: account,
        player_name: format!("Player{}", account.raw()),
        clan: clan.to_owned(),
        realm: None,
        ship_id: 100u64.into(),
        ship_index: "PFSD110".into(),
        ship_name: "Kleber".into(),
        nation: "france".into(),
        species: "Destroyer".into(),
        tier: 10,
        relation,
        division_id,
        survived: None,
        damage: None,
        kills: None,
        spotting: None,
        potential: None,
        received: None,
        planes_killed: None,
        anti_air_damage: None,
        pr: None,
        mc: None,
        mc_version: None,
        mc_torpedoes_observed: false,
        is_test_ship: false,
        disconnected: None,
        is_stream_sniper: None,
        sniper_twitch_login: None,
    };
    let vehicles = [
        vehicle(recorder, VehicleRelation::SelfPlayer, Some(1)),
        vehicle(mate, VehicleRelation::Ally, Some(1)),
        vehicle(enemy, VehicleRelation::Enemy, None),
    ];

    runtime.block_on(async move {
        let root = std::path::Path::new("C:/tracker-populate/replays");
        let source = query::ensure_default_source(&pool, root, at).await.expect("a source is recorded");
        let objective = ObjectiveMatch {
            arena_id,
            timestamp: at,
            map: "Ocean".into(),
            game_mode: "Domination".into(),
            game_mode_id: None,
            game_type: "pvp".into(),
            match_group: "pvp".into(),
            version_build: None,
        };
        query::upsert_match(&pool, &objective).await.expect("a match is recorded");
        query::upsert_vehicles(&pool, &vehicles).await.expect("the roster is recorded");
        let record = ReplayRecord {
            arena_id,
            source_id: source,
            replay_path: root.join(format!("{}.wowsreplay", arena_id.raw())),
            file_mtime: None,
            outcome: MatchOutcome::Win,
            self_account_id: Some(recorder),
            self_ship_id: None,
            self_survived: None,
            self_damage: None,
            self_kills: None,
            self_pr: None,
            self_credits: None,
            self_experience: None,
            results_available: true,
            indexed_at: at,
        };
        query::upsert_record(&pool, &record).await.expect("a record is recorded");
    });

    at
}

/// Populate records the index's battles into the tracker: the Players table counts and dates the
/// opponent, the Clans table lists their clan, the division mate is marked, and the recorder is
/// left out.
#[test]
fn populate_fills_the_tables_from_the_index() {
    let mut tracker = TrackerWindow::open(HeadlessOptions::new(REVIEW_SIZE));
    let (recorder, mate, enemy) = (AccountId(970_001), AccountId(970_002), AccountId(970_003));
    let arena = ArenaId::new(97_000_001);
    let at = index_division_battle(arena, recorder, mate, enemy, "PPLT");

    tracker.press("tracker-repopulate");
    let mut row = None;
    for _ in 0..10 {
        row = tracker.model.rows.get_untracked().into_iter().find(|row| row.facet.account_id == enemy);
        if row.as_ref().is_some_and(|row| row.total_encounters.is_some()) {
            break;
        }
        settle_in_real_time(&mut tracker.window);
    }

    let row = row.expect("the opponent has a row");
    assert_eq!(row.total_encounters, Some(1), "Total counts the battle");
    assert_eq!(row.last_seen, Some(at), "Last seen is the battle's time");
    assert!(tracker.has(&format!("tracker-player-{}", enemy.raw())), "the row is shown");
    let clan = tracker.model.clans.get_untracked().into_iter().find(|clan| clan.clan == "PPLT");
    assert_eq!(clan.map(|clan| clan.matches), Some(1), "the Clans table counts the opponent's clan");
    tracker.model.tracked.with_untracked(|tracked| {
        assert!(!tracked.contains_key(&recorder), "the recorder is not someone they met");
        assert!(tracked[&mate].arena_in_division(arena), "the division mate is marked");
        assert!(!tracked[&enemy].arena_in_division(arena));
    });
}

#[test]
#[ignore = "draws on the graphics device; run by hand to review the tab"]
fn the_tracker_renders_in_dark_and_light() {
    let _modes = VIEW_MODES.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    for (appearance, name) in [(Appearance::Dark, "dark"), (Appearance::Light, "light")] {
        let mut tracker = TrackerWindow::open(review_options(appearance));
        tracker.seed_two_players();
        tracker.press("tracker-player-expand-7");
        println!("{}", save_shot(&mut tracker.window, &format!("tracker-players-{name}")).display());

        let live = tracker.seed_battle();
        tracker.seed_harvey_stats();
        tracker.model.live.seed_chat(vec![("harvey_635".to_owned(), live.started_at)]);
        tracker.show_current_match();
        for mode in CurrentMatchViewMode::ALL {
            tracker.press(&format!("tracker-view-mode-{mode:?}"));
            println!("{}", save_shot(&mut tracker.window, &format!("tracker-live-{mode:?}-{name}")).display());
        }
    }
}

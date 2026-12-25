//! The Search tab, driven headlessly through the shell.

use std::cell::Cell;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use landaire_ui::Appearance;
use landaire_ui::MARK_CLASS;
use landaire_ui::test_support::Element;
use landaire_ui::test_support::HeadlessOptions;
use landaire_ui::test_support::HeadlessWindow;
use landaire_ui::test_support::WindowSize;
use wows_core::game_types::ArenaId;
use wows_core::pseudonym::NameDisplay;
use wows_replays::types::AccountId;
use wows_replays::types::GameParamId;
use wows_toolkit_config::index::query;
use wows_toolkit_config::index::query::SortColumn;
use wows_toolkit_config::index::query_ast::Expr;
use wows_toolkit_config::index::query_text;
use wows_toolkit_config::index::rows::IndexedVehicleRow;
use wows_toolkit_config::index::rows::MatchHit;
use wows_toolkit_config::index::rows::MatchOutcome;
use wows_toolkit_config::index::rows::ObjectiveMatch;
use wows_toolkit_config::index::rows::ReplayRecord;
use wows_toolkit_config::index::rows::SourceId;
use wows_toolkit_config::index::rows::SourceKind;
use wows_toolkit_config::index::rows::VehicleRelation;
use wows_toolkit_replay_data::load::LoadedGameData;
use wows_toolkit_replay_data::recording;
use wows_toolkit_viewmodel::query_bar::seed;
use wowsunpack::data::Version;
use wowsunpack::game_params::provider::GameMetadataProvider;
use wowsunpack::game_params::types::Species;
use zgui::geom::Device;
use zgui::geom::DevicePx;
use zgui::geom::Point;
use zgui::geom::Rect;
use zgui::reactive::prelude::Get;
use zgui::reactive::prelude::GetUntracked;
use zgui::reactive::prelude::Set;
use zgui::vocab::Modifiers;
use zgui::vocab::NamedKey;
use zgui::vocab::Role;

use crate::game_art::testing::upright_class_icon;
use crate::interaction_tests::REVIEW_SIZE;
use crate::interaction_tests::open_shell;
use crate::interaction_tests::review_options;
use crate::interaction_tests::save_shot;
use crate::interaction_tests::settle_in_real_time;
use crate::interaction_tests::shell;
use crate::shell::replay_index::follow_recordings_in_this_test;
use crate::shell::tabs::TabKey;
use crate::tabs::replays;
use crate::tabs::replays::workspace::OpenTarget;
use crate::tabs::search::model::Search;
use crate::tabs::search::model::Status;

type DeviceRect = Rect<DevicePx, Device>;

thread_local! {
    /// The last Search tab built on this thread, for the tests to drive.
    static BUILT: Cell<Option<Search>> = const { Cell::new(None) };
}

pub(super) fn publish(search: Search) {
    BUILT.with(|built| built.set(Some(search)));
}

pub(crate) fn built() -> Search {
    BUILT.with(Cell::get).expect("the Search tab was built")
}

fn settle(window: &mut HeadlessWindow) {
    window.advance(Duration::from_millis(400));
}

fn click(window: &mut HeadlessWindow, id: &str) {
    let element = window.by_test_id(id).unwrap_or_else(|| panic!("{id} is shown"));
    window.click(element).unwrap_or_else(|error| panic!("{id} can be clicked: {error:?}"));
    settle(window);
}

/// One result, so a row is drawn with every action available.
fn hit(path: &str, outcome: MatchOutcome, map: &str) -> MatchHit {
    MatchHit {
        arena_id: wows_replays::types::ArenaId::from(1i64),
        timestamp: jiff::Timestamp::from_second(1_760_000_000).expect("a timestamp in range"),
        map: map.to_string(),
        game_mode: "Domination".to_string(),
        game_mode_id: None,
        game_type: "RandomBattle".to_string(),
        match_group: "pvp".to_string(),
        version_build: Some(13_187_581),
        source_id: wows_toolkit_config::index::rows::SourceId(1),
        outcome,
        self_account_id: None,
        self_ship_id: None,
        self_ship_name: Some("Thunderer".to_string()),
        self_survived: Some(true),
        self_damage: Some(112_345),
        self_kills: Some(2),
        self_pr: Some(1543.0),
        self_mc: Some(1288.0),
        self_credits: None,
        self_experience: None,
        results_available: true,
        replay_path: PathBuf::from(path),
        file_mtime: None,
    }
}

fn sample_hits() -> Vec<MatchHit> {
    vec![
        hit("/replays/one.wowsreplay", MatchOutcome::Win, "Okinawa"),
        hit("/replays/two.wowsreplay", MatchOutcome::Loss, "Ocean"),
        hit("/replays/three.wowsreplay", MatchOutcome::Draw, "Hotspot"),
    ]
}

/// Opens the shell on the Search tab with an empty bar. The saved row is read and run first:
/// every test in the process shares one config database, so what another test saved is cleared
/// rather than left to land under this one.
fn open_search(options: HeadlessOptions) -> HeadlessWindow {
    let mut window = open_shell(options);
    click(&mut window, "search");
    settle_in_real_time(&mut window);
    built().set_query_text(String::new());
    settle_in_real_time(&mut window);
    window
}

/// Opens the Search tab showing `hits`, all on disk.
fn open_with_hits(options: HeadlessOptions, hits: Vec<MatchHit>) -> (HeadlessWindow, Search) {
    let mut window = open_search(options);
    let search = built();
    let on_disk = vec![true; hits.len()];
    search.show_results_for_test(hits, on_disk);
    settle(&mut window);
    (window, search)
}

/// Typing a term and pressing Enter turns it into a pill, empties the box and remembers the query.
#[test]
fn enter_turns_the_typed_term_into_a_pill() {
    let mut window = open_search(HeadlessOptions::new(REVIEW_SIZE));
    let search = built();
    click(&mut window, "search-query");
    window.type_text("map:ocean");
    settle(&mut window);
    window.press_key(NamedKey::Enter, Modifiers::NONE);
    settle(&mut window);

    assert_eq!(search.committed.get_untracked(), "map:ocean", "the term is a pill");
    assert!(search.pending.get_untracked().is_empty(), "the box is empty for the next term");
    assert!(window.by_test_id("search-pill-0").is_some(), "the pill is drawn");
    assert_eq!(search.history.get_untracked().first().map(String::as_str), Some("map:ocean"));
}

/// The bar's Stats button waits for the game data, then opens the stats of the query that was run,
/// apart from the session's.
#[test]
fn the_stats_button_opens_the_stats_of_the_query() {
    let mut window = open_search(HeadlessOptions::new(REVIEW_SIZE));
    let search = built();
    // A battle the index holds, so a query run again as the game data loads still finds it.
    index_named_battle(AccountId(735_001_234), GameParamId::from(4_281_000_111_u64));
    search.set_query_text("map:north".to_owned());
    settle_in_real_time(&mut window);
    assert!(!search.results.get_untracked().hits.is_empty(), "the battle is found");
    let button = window.by_test_id("search-stats").expect("the button is shown");
    assert!(window.a11y(button).is_some_and(|state| state.disabled), "the game data is not loaded");

    let provider = GameMetadataProvider::from_params_no_specs(Vec::new()).expect("an empty provider builds");
    let version = Version::from_client_exe("0,13,0,7654321");
    let loaded = LoadedGameData::for_test_with_version(provider, upright_class_icon(Species::Battleship), version);
    shell().services().game_data.set_ready_for_test(Arc::new(loaded));
    settle_in_real_time(&mut window);
    // The load has the published result mappings checked, whose failure is told in a toast tall
    // enough to cover the button.
    shell().toasts().clear();
    settle(&mut window);

    click(&mut window, "search-stats");
    let opened = shell().selected_untracked();
    let Some(TabKey::ReplaySetStats(id)) = opened else { panic!("a stats tab of its own is shown: {opened:?}") };
    let source = shell().replay_set_stats(id).expect("the tab is open").source;
    assert_eq!(source.tab_label(NameDisplay::Real), "Stats: Map contains north");
}

/// The ids a seeded query carries are looked up in the index, so a player's, a ship's and a
/// folder's pills read as names.
#[test]
fn pills_read_the_names_of_the_ids_they_carry() {
    let mut window = open_search(HeadlessOptions::new(REVIEW_SIZE));
    let search = built();
    let account = AccountId(735_001_234);
    let ship = GameParamId::from(4_281_000_111_u64);
    let source = index_named_battle(account, ship);

    let expr = Expr::All(vec![
        seed::source_scoped(source),
        seed::matches_with_player(account),
        seed::my_matches_in_ship(ship),
    ]);
    search.set_query_text(query_text::print_query(&expr));
    settle_in_real_time(&mut window);

    let pills = window.texts_by_class("wt-search-pill").join(" | ");
    for name in ["Pill folder", "PillPlayer", "Pill Ship"] {
        assert!(pills.contains(name), "{name} is read in the pills: {pills}");
    }
    assert!(!pills.contains('#'), "no pill reads as an id: {pills}");
}

/// An indexing pass that wrote rows runs the query again, since what it matches may have changed.
/// A pass that wrote nothing leaves the results as they are.
#[test]
fn a_pass_that_wrote_rows_runs_the_query_again() {
    let mut window = open_search(HeadlessOptions::new(REVIEW_SIZE));
    let search = built();
    search.set_query_text("map:ocean".to_owned());
    settle_in_real_time(&mut window);
    assert_eq!(search.status.get_untracked(), Status::Done);
    let first = search.results.get_untracked().generation;

    shell().replay_index.note_written(0);
    settle_in_real_time(&mut window);
    assert_eq!(search.results.get_untracked().generation, first, "nothing was written");

    shell().replay_index.note_written(3);
    settle_in_real_time(&mut window);
    assert_eq!(search.status.get_untracked(), Status::Done);
    assert_ne!(search.results.get_untracked().generation, first, "the query ran again");
}

/// A battle recorded outside a pass, as one landing in a watched folder is, runs the query again.
/// One recorded while a pass runs waits for the pass to end.
#[test]
fn a_battle_recorded_outside_a_pass_runs_the_query_again() {
    follow_recordings_in_this_test();
    let mut window = open_search(HeadlessOptions::new(REVIEW_SIZE));
    let search = built();
    search.set_query_text("map:ocean".to_owned());
    settle_in_real_time(&mut window);
    assert_eq!(search.status.get_untracked(), Status::Done);
    let first = search.results.get_untracked().generation;

    recording::announce_for_test();
    settle_in_real_time(&mut window);
    assert_eq!(search.status.get_untracked(), Status::Done);
    let landed = search.results.get_untracked().generation;
    assert_ne!(landed, first, "the query ran again");

    let index = shell().replay_index;
    index.set_folder_pass(true);
    recording::announce_for_test();
    settle_in_real_time(&mut window);
    assert_eq!(search.results.get_untracked().generation, landed, "a running pass holds the query back");

    index.set_folder_pass(false);
    settle_in_real_time(&mut window);
    assert_eq!(search.status.get_untracked(), Status::Done);
    assert_ne!(search.results.get_untracked().generation, landed, "the pass ending runs it");
}

/// A count of matches without a game mode asked for while another is being taken is taken again
/// once that one lands: the one in flight may have been read before a pass wrote rows.
#[test]
fn a_game_mode_gap_asked_for_during_a_count_is_counted_again() {
    let mut window = open_search(HeadlessOptions::new(REVIEW_SIZE));
    let search = built();
    let before = search.gap_counts();

    search.run();
    search.index_written();
    settle_in_real_time(&mut window);

    assert_eq!(search.gap_counts() - before, 2, "the count asked for during the first was taken after it");
}

/// A name lookup sent before a pass wrote rows is superseded by the one sent after it, so its late
/// reply is not taken in over newer names.
#[test]
fn a_name_lookup_sent_before_an_index_write_is_not_taken_in() {
    let mut window = open_search(HeadlessOptions::new(REVIEW_SIZE));
    let search = built();
    let account = AccountId(735_001_234);
    index_named_battle(account, GameParamId::from(4_281_000_111_u64));

    search.resolve_pill_names(&seed::matches_with_player(account));
    search.index_written();
    settle_in_real_time(&mut window);

    assert!(!search.pill_names().players.contains_key(&account), "the reply from before the write was dropped");
}

/// Writes one battle with `account` sailing `ship` into the index, under a folder source of its
/// own, and answers that source.
fn index_named_battle(account: AccountId, ship: GameParamId) -> SourceId {
    let pool = shell().services().settings.pool().expect("the settings database is open");
    let runtime = shell().services().runtime().expect("the shell has a runtime");
    let arena = ArenaId::new(7_350_012_340);

    runtime.block_on(async move {
        let now = jiff::Timestamp::from_second(1_700_000_000).expect("a timestamp in range");
        let root = PathBuf::from("/search-tests/pill-folder");
        let source = query::ensure_source(&pool, "Pill folder", SourceKind::ImportedDir, &root, now)
            .await
            .expect("a source is recorded");
        let objective = ObjectiveMatch {
            arena_id: arena,
            timestamp: now,
            map: "North".into(),
            game_mode: "Domination".into(),
            game_mode_id: None,
            game_type: "pvp".into(),
            match_group: "pvp".into(),
            version_build: None,
        };
        query::upsert_match(&pool, &objective).await.expect("a match is recorded");
        let vehicle = IndexedVehicleRow {
            arena_id: arena,
            account_id: account,
            player_name: "PillPlayer".into(),
            clan: String::new(),
            realm: None,
            ship_id: ship,
            ship_index: "PASB017".into(),
            ship_name: "Pill Ship".into(),
            nation: "usa".into(),
            species: "Battleship".into(),
            tier: 10,
            relation: VehicleRelation::SelfPlayer,
            division_id: None,
            survived: Some(true),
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
            disconnected: Some(false),
            is_stream_sniper: None,
            sniper_twitch_login: None,
        };
        query::upsert_vehicles(&pool, &[vehicle]).await.expect("a vehicle is recorded");
        let record = ReplayRecord {
            arena_id: arena,
            source_id: source,
            replay_path: root.join("named.wowsreplay"),
            file_mtime: None,
            outcome: MatchOutcome::Win,
            self_account_id: Some(account),
            self_ship_id: Some(ship),
            self_survived: Some(true),
            self_damage: None,
            self_kills: None,
            self_pr: None,
            self_credits: None,
            self_experience: None,
            results_available: false,
            indexed_at: now,
        };
        query::upsert_record(&pool, &record).await.expect("a record is written");

        source
    })
}

/// A structural edit can be undone and redone from the keyboard, and a query that does not parse
/// says where.
#[test]
fn a_pill_edit_undoes_and_redoes() {
    let mut window = open_search(HeadlessOptions::new(REVIEW_SIZE));
    let search = built();
    search.set_query_text("map:ocean outcome=win".to_owned());
    settle(&mut window);

    click(&mut window, "search-query");
    // Backspace in the empty box takes the pill before the caret.
    window.press_key(NamedKey::Backspace, Modifiers::NONE);
    settle(&mut window);
    let edited = search.full_query();
    assert!(!edited.contains("win"), "the last pill went: {edited}");
    assert!(search.can_undo());

    window.press_character('z', Modifiers::PRIMARY);
    settle(&mut window);
    assert!(search.full_query().contains("win"), "undo puts it back: {}", search.full_query());
    assert!(search.can_redo());

    window.press_character('y', Modifiers::PRIMARY);
    settle(&mut window);
    assert_eq!(search.full_query(), edited, "redo takes it again");

    search.set_query_text("map:(".to_owned());
    settle(&mut window);
    assert!(window.by_test_id("search-parse-error").is_some(), "the parse error is shown");
}

/// Up walks back through the queries run, and Down returns to the text the walk started from.
#[test]
fn the_arrows_walk_the_history() {
    let mut window = open_search(HeadlessOptions::new(REVIEW_SIZE));
    let search = built();
    search.history.set(vec!["outcome=win".to_owned(), "map:ocean".to_owned()]);
    click(&mut window, "search-query");

    window.press_key(NamedKey::ArrowUp, Modifiers::NONE);
    settle(&mut window);
    assert_eq!(search.full_query(), "outcome=win");
    window.press_key(NamedKey::ArrowUp, Modifiers::NONE);
    settle(&mut window);
    assert_eq!(search.full_query(), "map:ocean");
    window.press_key(NamedKey::ArrowDown, Modifiers::NONE);
    window.press_key(NamedKey::ArrowDown, Modifiers::NONE);
    settle(&mut window);
    assert_eq!(search.full_query(), "", "the walk ends on the text it started from");
}

/// Clicking the Search button records the query in history, and recalling from history can be
/// undone.
#[test]
fn search_button_records_history_and_history_recall_undoes() {
    let mut window = open_search(HeadlessOptions::new(REVIEW_SIZE));
    let search = built();
    click(&mut window, "search-query");
    window.type_text("map:ocean");
    settle(&mut window);
    click(&mut window, "search-run");
    assert_eq!(search.history.get_untracked().first().map(String::as_str), Some("map:ocean"));

    search.set_query_text("outcome=win".to_owned());
    settle(&mut window);
    click(&mut window, "search-query");
    window.press_key(NamedKey::ArrowUp, Modifiers::NONE);
    settle(&mut window);
    assert_eq!(search.full_query(), "map:ocean");

    window.press_character('z', Modifiers::PRIMARY);
    settle(&mut window);
    assert_eq!(search.full_query(), "outcome=win", "undo restores the query from before the recall");
}

/// Typing offers completions; the arrows walk them and Enter takes the highlighted one into the
/// bar rather than running the query.
#[test]
fn a_completion_is_taken_with_the_keyboard() {
    let mut window = open_search(HeadlessOptions::new(REVIEW_SIZE));
    let search = built();
    click(&mut window, "search-query");
    window.type_text("ma");
    settle(&mut window);
    assert!(search.completions_open.get_untracked(), "typing opens the completions");
    assert!(window.by_test_id("search-completion-0").is_some(), "they are listed");

    let first = search.offered_untracked()[0].replacement.clone();
    window.press_key(NamedKey::ArrowDown, Modifiers::NONE);
    window.press_key(NamedKey::Enter, Modifiers::NONE);
    settle(&mut window);
    assert_eq!(search.full_query(), first.trim(), "the highlighted row was taken");

    window.press_key(NamedKey::Escape, Modifiers::NONE);
    settle(&mut window);
    assert!(!search.completions_open.get_untracked(), "Escape closes the dropdown");
}

/// Escape closes open completions first and keeps the text; with them closed it empties the text.
#[test]
fn escape_closes_the_completions_then_empties_the_text() {
    let mut window = open_search(HeadlessOptions::new(REVIEW_SIZE));
    let search = built();
    click(&mut window, "search-query");
    window.type_text("ma");
    settle(&mut window);
    assert!(search.completions_open.get_untracked(), "typing opens the completions");

    window.press_key(NamedKey::Escape, Modifiers::NONE);
    settle(&mut window);
    assert!(!search.completions_open.get_untracked(), "Escape closes the dropdown");
    assert_eq!(search.pending.get_untracked(), "ma", "and keeps the text");

    window.press_key(NamedKey::Escape, Modifiers::NONE);
    settle(&mut window);
    assert_eq!(search.pending.get_untracked(), "", "a second Escape empties the text");
    assert!(!search.completions_open.get_untracked(), "and the dropdown stays closed");
}

/// Emptying the box with Escape runs what the pills hold at once, so the results follow the cleared
/// text rather than staying on it.
#[test]
fn escape_runs_the_query_without_the_cleared_text() {
    let mut window = open_search(HeadlessOptions::new(REVIEW_SIZE));
    let search = built();
    click(&mut window, "search-query");
    window.type_text("map:ocean");
    settle(&mut window);
    assert_eq!(search.ran.get_untracked(), query_text::parse_query("map:ocean").ok(), "the typed term ran");

    window.press_key(NamedKey::Escape, Modifiers::NONE);
    window.advance(Duration::from_millis(10));
    assert_eq!(search.pending.get_untracked(), "map:ocean", "the first Escape only closes the completions");
    window.press_key(NamedKey::Escape, Modifiers::NONE);
    window.advance(Duration::from_millis(10));
    assert_eq!(search.pending.get_untracked(), "");
    assert_eq!(search.ran.get_untracked(), query_text::parse_query("").ok(), "the empty query runs at once");

    settle_in_real_time(&mut window);
    assert_eq!(search.status.get_untracked(), Status::Done);
    assert_eq!(search.ran.get_untracked(), query_text::parse_query("").ok(), "no later run brings the old text back");
}

fn focused(window: &mut HeadlessWindow, id: &str) -> bool {
    let element = window.by_test_id(id).unwrap_or_else(|| panic!("{id} is shown"));
    window.a11y(element).is_some_and(|state| state.focused)
}

/// A retyped value written with Enter, or given up with Escape, hands the caret back to the
/// query box, so the next term can be typed straight away.
#[test]
fn ending_a_value_edit_from_the_keyboard_returns_to_the_query_box() {
    let mut window = open_search(HeadlessOptions::new(REVIEW_SIZE));
    let search = built();
    search.set_query_text("map:ocean".to_owned());
    settle(&mut window);

    click(&mut window, "search-pill-value");
    assert!(focused(&mut window, "search-value-input"), "the value box takes the caret");
    window.press_key(NamedKey::Escape, Modifiers::NONE);
    settle(&mut window);
    assert!(search.value_edit.get_untracked().is_none(), "Escape gives the edit up");
    assert!(focused(&mut window, "search-query"), "Escape returns to the query box");

    click(&mut window, "search-pill-value");
    window.press_character('a', Modifiers::PRIMARY);
    window.type_text("okinawa");
    window.press_key(NamedKey::Enter, Modifiers::NONE);
    settle(&mut window);
    let committed = search.committed.get_untracked();
    assert!(committed.contains("okinawa") && !committed.contains("ocean"), "Enter writes the value: {committed}");
    assert!(focused(&mut window, "search-query"), "Enter returns to the query box");
}

/// Opens the Search tab holding `query` as pills.
fn open_with_query(query: &str) -> (HeadlessWindow, Search) {
    let mut window = open_search(HeadlessOptions::new(REVIEW_SIZE));
    let search = built();
    search.set_query_text(query.to_owned());
    settle_in_real_time(&mut window);

    (window, search)
}

/// A point on the pill `id` before its first segment.
fn pill_edge(window: &HeadlessWindow, id: &str) -> Point<DevicePx, Device> {
    let pill = window.by_test_id(id).unwrap_or_else(|| panic!("{id} is drawn"));
    let bounds = window.bounds(pill).unwrap_or_else(|| panic!("{id} has a box"));
    Point::new(DevicePx(bounds.origin.x.0 + 4.0), DevicePx(bounds.origin.y.0 + bounds.size.height.0 / 2.0))
}

fn chosen_pills(window: &HeadlessWindow) -> usize {
    window
        .all_by_class("wt-search-pill")
        .into_iter()
        .filter(|pill| window.attribute(*pill, "data-chosen").is_some())
        .count()
}

/// Takes `label` from the open menu of a pill segment.
fn choose(window: &mut HeadlessWindow, label: &str) {
    let item =
        window.by_role_and_label(Role::MenuItemCheckBox, label).unwrap_or_else(|| panic!("{label} is on the menu"));
    window.click(item).unwrap_or_else(|error| panic!("{label} can be clicked: {error:?}"));
    settle(window);
}

/// A click selects a pill, a Ctrl click adds another, and the toolbar groups the two as one step.
#[test]
fn two_pills_selected_by_mouse_are_grouped() {
    let query = "map:ocean and outcome=win and build>9000000";
    let (mut window, search) = open_with_query(query);
    assert!(window.by_test_id("search-selection").is_none(), "nothing is selected");

    let first = pill_edge(&window, "search-pill-0");
    window.click_at(first);
    settle(&mut window);
    assert_eq!(chosen_pills(&window), 1);
    let group = window.by_test_id("search-selection-group-any").expect("the toolbar is shown");
    assert!(window.a11y(group).is_some_and(|state| state.disabled), "one pill makes no group");

    let second = pill_edge(&window, "search-pill-2");
    window.click_at_with(second, Modifiers::PRIMARY);
    settle(&mut window);
    assert_eq!(chosen_pills(&window), 2);

    click(&mut window, "search-selection-group-any");
    assert_eq!(search.committed.get_untracked(), "(map:ocean or outcome=win) and build>9000000");
    assert!(window.by_test_id("search-selection").is_none(), "the toolbar goes with the selection");

    window.press_character('z', Modifiers::PRIMARY);
    settle(&mut window);
    assert_eq!(search.committed.get_untracked(), query, "one undo takes the group back");
}

/// A Shift click selects through to a pill, on its segments too, without opening their menus.
#[test]
fn a_shift_click_selects_a_run_of_pills() {
    let (mut window, search) = open_with_query("map:ocean and outcome=win and build>9000000");
    let first = pill_edge(&window, "search-pill-0");
    window.click_at(first);
    settle(&mut window);

    let last = window.by_test_id("search-pill-4").expect("the last pill is drawn");
    window.click_with(last, Modifiers::SHIFT).expect("the pill can be clicked");
    settle(&mut window);
    assert_eq!(chosen_pills(&window), 3);
    assert!(window.by_test_id("search-pill-menu").is_none(), "no menu opened");

    window.press_key(NamedKey::Escape, Modifiers::NONE);
    settle(&mut window);
    assert_eq!(chosen_pills(&window), 0, "Escape lets the selection go");

    let last = pill_edge(&window, "search-pill-4");
    window.click_at(last);
    settle(&mut window);
    click(&mut window, "search-selection-delete");
    assert_eq!(search.committed.get_untracked(), "map:ocean and outcome=win");
}

/// Clicking the word between two pills flips it, in one undo step, and leaves a half-typed term
/// in the box.
#[test]
fn a_connector_flips_and_undoes() {
    let (mut window, search) = open_with_query("map:ocean and outcome=win");
    click(&mut window, "search-query");
    window.type_text("north");
    settle(&mut window);
    window.press_key(NamedKey::Escape, Modifiers::NONE);
    settle(&mut window);

    click(&mut window, "search-connector-1");
    assert_eq!(search.committed.get_untracked(), "map:ocean or outcome=win");
    assert_eq!(search.pending.get_untracked(), "north");

    window.press_character('z', Modifiers::PRIMARY);
    settle(&mut window);
    assert_eq!(search.committed.get_untracked(), "map:ocean and outcome=win");
    assert_eq!(search.pending.get_untracked(), "north");
}

/// A date's box has a calendar under it. Paging it keeps the edit open, and a day picked is
/// written.
#[test]
fn a_date_is_picked_from_the_calendar() {
    let (mut window, search) = open_with_query("date>=2026-07-01");
    click(&mut window, "search-pill-value");
    let shown = window.by_attribute("data-date", "2026-07-01").expect("the calendar opens on the pill's month");
    assert_eq!(window.attribute(shown, "data-selected").as_deref(), Some("true"), "on the pill's day");

    let next = window.by_label("Next month").expect("the calendar pages");
    window.click(next).expect("the button can be clicked");
    settle(&mut window);
    assert!(search.value_edit.get_untracked().is_some(), "paging is not moving on");

    let day = window.by_attribute("data-date", "2026-08-14").expect("August is shown");
    window.click(day).expect("the day can be clicked");
    settle(&mut window);
    assert_eq!(search.committed.get_untracked(), "date>=2026-08-14");
    assert!(window.by_test_id("search-value-calendar").is_none(), "the edit is over");
    assert!(focused(&mut window, "search-query"), "the caret is back in the query box");
}

/// A ship is found by typing part of its name in its pill, and the pill then reads the name.
#[test]
fn a_ship_is_picked_by_name_in_its_pill() {
    let (mut window, search) = open_with_query("enemy.ship=1");
    index_named_battle(AccountId(735_001_234), GameParamId::from(4_281_000_111_u64));

    click(&mut window, "search-pill-value");
    window.type_text("pill sh");
    settle_in_real_time(&mut window);
    click(&mut window, "search-value-row-0");
    settle_in_real_time(&mut window);

    assert_eq!(search.committed.get_untracked(), "enemy.ship=4281000111");
    let pills = window.texts_by_class("wt-search-pill").join(" | ");
    assert!(pills.contains("Pill Ship"), "{pills}");
}

/// Leaving the box keeps an id typed into it, and drops the start of a name.
#[test]
fn a_typed_id_is_kept_as_the_box_is_left() {
    let (mut window, search) = open_with_query("enemy.ship=1");

    click(&mut window, "search-pill-value");
    window.type_text("4281000111");
    search.leave_value_edit();
    settle(&mut window);
    assert_eq!(search.committed.get_untracked(), "enemy.ship=4281000111");

    click(&mut window, "search-pill-value");
    window.type_text("pill sh");
    search.leave_value_edit();
    settle(&mut window);
    assert_eq!(search.committed.get_untracked(), "enemy.ship=4281000111", "half a name is no value");
}

/// A field that cannot carry the pill's value asks for a new one. The query stays as it was until
/// one is chosen, Escape takes the field back, and field and value are one undo step.
#[test]
fn a_new_field_waits_for_its_value() {
    let query = "enemy.damage>100000";
    let (mut window, search) = open_with_query(query);
    index_named_battle(AccountId(735_001_234), GameParamId::from(4_281_000_111_u64));

    click(&mut window, "search-pill-field");
    choose(&mut window, "Ship");
    assert!(focused(&mut window, "search-value-input"), "the new field's box takes the caret");
    assert_eq!(search.committed.get_untracked(), query, "no value is chosen yet");
    window.press_key(NamedKey::Escape, Modifiers::NONE);
    settle(&mut window);
    let pills = window.texts_by_class("wt-search-pill").join(" | ");
    assert!(pills.contains("damage"), "the old field is back: {pills}");

    click(&mut window, "search-pill-field");
    choose(&mut window, "Ship");
    window.type_text("pill sh");
    settle_in_real_time(&mut window);
    window.press_key(NamedKey::Enter, Modifiers::NONE);
    settle(&mut window);
    assert!(search.committed.get_untracked().ends_with("4281000111"), "{}", search.committed.get_untracked());

    window.press_character('z', Modifiers::PRIMARY);
    settle(&mut window);
    assert_eq!(search.committed.get_untracked(), query);
}

/// A field whose values are a set opens their menu, and closing it with nothing picked takes the
/// field back.
#[test]
fn a_new_field_with_set_values_opens_their_menu() {
    let query = "build>9000000";
    let (mut window, search) = open_with_query(query);

    click(&mut window, "search-pill-field");
    choose(&mut window, "Result");
    assert!(window.by_test_id("search-pill-menu").is_some(), "the results are offered");
    window.press_key(NamedKey::Escape, Modifiers::NONE);
    settle(&mut window);
    assert_eq!(search.committed.get_untracked(), query);
    let pills = window.texts_by_class("wt-search-pill").join(" | ");
    assert!(pills.contains("Build"), "the old field is back: {pills}");

    click(&mut window, "search-pill-field");
    choose(&mut window, "Result");
    choose(&mut window, "Win");
    assert_eq!(search.committed.get_untracked(), "outcome=win");
}

/// The field menu of a roster pill also moves it between the enemies, the allies and the rest.
#[test]
fn a_roster_pill_moves_to_another_relation() {
    let (mut window, search) = open_with_query("enemy.damage>100000");
    click(&mut window, "search-pill-field");
    choose(&mut window, "Ally damage");
    assert_eq!(search.committed.get_untracked(), "ally.damage>100000");
}

/// Each completion row marks the letters of its label the typed fragment matched.
#[test]
fn a_completion_marks_what_was_typed() {
    let mut window = open_search(HeadlessOptions::new(REVIEW_SIZE));
    click(&mut window, "search-query");
    window.type_text("dam");
    settle(&mut window);

    let marked = window.texts_by_class(MARK_CLASS);
    assert!(!marked.is_empty(), "the damage fields are marked");
    assert!(marked.iter().any(|piece| piece.eq_ignore_ascii_case("dam")), "a run is marked whole: {marked:?}");
}

/// Typed one letter at a time, as a person types, every row ends on only the letters matched.
#[test]
fn each_completion_marks_only_the_typed_word() {
    let mut window = open_search(HeadlessOptions::new(REVIEW_SIZE));
    let search = built();
    click(&mut window, "search-query");
    for letter in "ship".chars() {
        window.type_text(&letter.to_string());
        settle(&mut window);
    }

    let offered = search.offered_untracked();
    assert!(offered.iter().any(|completion| completion.label == "Enemy ship"), "{offered:?}");
    let marked = window.texts_by_class(MARK_CLASS);
    assert_eq!(marked.len(), offered.len(), "one mark a row: {marked:?}");
    assert!(marked.iter().all(|piece| piece.eq_ignore_ascii_case("ship")), "only the typed word is marked: {marked:?}");
}

/// The palette's "Games I won" puts its query in the bar and shows the tab.
#[test]
fn the_palette_seeds_a_search() {
    let mut window = open_shell(HeadlessOptions::new(REVIEW_SIZE));
    window.press_character('k', Modifiers::PRIMARY);
    settle(&mut window);
    // Narrowed, so the entry is in view however long the root list is.
    window.type_text("won");
    settle(&mut window);
    click(&mut window, "palette-item-games-i-won");

    assert!(tab_selected(&mut window, "search"), "the Search tab is shown");
    assert_eq!(built().committed.get_untracked(), "outcome:win");
}

/// A double click opens the battle in the replays tab; the row's dots open its menu instead.
#[test]
fn double_clicking_a_result_opens_it() {
    let (mut window, _search) = open_with_hits(HeadlessOptions::new(REVIEW_SIZE), sample_hits());
    let other = window.by_attribute("data-outcome", "loss").expect("the second row's outcome cell is drawn");
    window.click(other).expect("the row can be clicked");
    settle(&mut window);
    assert!(!tab_selected(&mut window, "replay-inspector"), "one click does not open the battle");

    let row = window.by_attribute("data-outcome", "draw").expect("the third row is drawn");
    window.double_click(row).expect("the row can be double clicked");
    settle(&mut window);
    assert!(tab_selected(&mut window, "replay-inspector"), "the replays tab is shown");
}

/// A result opens beside the replay being shown, and its row menu brings the open tab forward
/// rather than opening it twice.
#[test]
fn a_result_opens_beside_the_replay_being_shown() {
    let (mut window, _search) = open_with_hits(HeadlessOptions::new(REVIEW_SIZE), sample_hits());
    let workspace = replays::BUILT.with(Cell::get).expect("the replays tab made its workspace");
    workspace.open(PathBuf::from("/replays/other.wowsreplay"), OpenTarget::ShowingTab).expect("a replay opens");
    settle(&mut window);

    let row = window.by_attribute("data-outcome", "draw").expect("the third row is drawn");
    window.double_click(row).expect("the row can be double clicked");
    settle(&mut window);
    for name in ["other", "three"] {
        assert!(window.by_role_and_label(Role::Tab, name).is_some(), "{name} has a tab");
    }

    // The missing files raise toasts, which would cover the results.
    shell().toasts().clear();
    click(&mut window, "search");
    let row = window.by_attribute("data-outcome", "draw").expect("the third row is drawn");
    window.right_click(row).expect("the row can be right clicked");
    settle(&mut window);
    let open = window.by_role_and_label(Role::MenuItem, "Open in New Tab").expect("the menu names the new tab");
    window.click(open).expect("the item can be clicked");
    settle(&mut window);
    assert!(tab_selected(&mut window, "replay-inspector"), "the replays tab is shown");
    assert_eq!(workspace.open_replays().len(), 2, "the open replay is not opened again");
}

/// Whether the tab strip shows the tab `name` as the selected one.
fn tab_selected(window: &mut HeadlessWindow, name: &str) -> bool {
    let tab = window.by_test_id(name).unwrap_or_else(|| panic!("the {name} tab is on the strip"));
    window.a11y(tab).and_then(|state| state.selected) == Some(true)
}

/// A header press re-sorts; the first press on another column starts it on its own direction.
#[test]
fn a_header_press_sorts_by_that_column() {
    let (mut window, search) = open_with_hits(HeadlessOptions::new(REVIEW_SIZE), sample_hits());
    let header = window.by_label("Map").expect("the Map header is drawn");
    window.click(header).expect("the header can be clicked");
    settle(&mut window);
    assert_eq!(search.sort.get_untracked().column, SortColumn::Map);
}

/// Pointing at a row starts its preview, and leaving the results ends it.
#[test]
fn hovering_a_row_previews_that_battle() {
    let (mut window, _search) = open_with_hits(HeadlessOptions::new(REVIEW_SIZE), sample_hits());
    let cell = window.by_attribute("data-outcome", "loss").expect("the second row is drawn");
    window.hover(cell).expect("the row can be hovered");
    settle(&mut window);
    let card = window.by_test_id("hover-preview").expect("the card is up beside the row");
    let placed = window.bounds(card).expect("the card has a box");
    let row = window.bounds(cell).expect("the cell has a box");
    let clear = placed.origin.y.0 >= row.origin.y.0 + row.size.height.0
        || placed.origin.y.0 + placed.size.height.0 <= row.origin.y.0;
    assert!(clear, "the card leaves its row uncovered: card {placed:?}, row {row:?}");

    let dots = window.by_test_id("search-row-actions-1").expect("the row carries its dots");
    window.hover(dots).expect("the dots can be hovered");
    settle(&mut window);
    let card = window.by_test_id("hover-preview").expect("the card stays up along the row");
    assert_eq!(window.bounds(card).map(|moved| moved.origin), Some(placed.origin), "the card holds still");

    let bar = window.by_test_id("search-bar").expect("the bar is drawn");
    window.hover(bar).expect("the bar can be hovered");
    settle(&mut window);
    assert!(window.by_test_id("hover-preview").is_none(), "leaving the results ends the preview");
}

/// Moving from a row to the header leaves the results' rows, and the preview with them.
#[test]
fn moving_from_a_row_to_the_header_ends_the_preview() {
    let (mut window, _search) = open_with_hits(HeadlessOptions::new(REVIEW_SIZE), sample_hits());
    let cell = window.by_attribute("data-outcome", "loss").expect("the second row is drawn");
    window.hover(cell).expect("the row can be hovered");
    settle(&mut window);
    assert!(window.by_test_id("hover-preview").is_some(), "the card is up for the row");

    let header = window.by_label("Map").expect("the Map header is drawn");
    window.hover(header).expect("the header can be hovered");
    settle(&mut window);
    assert!(window.by_test_id("hover-preview").is_none(), "the card went with the row");
}

/// A window of `width` by `height` showing `count` results, every one a loss.
fn open_with_losses(width: f32, height: f32, count: usize) -> HeadlessWindow {
    let hits = (0..count).map(|at| hit(&format!("/replays/{at}.wowsreplay"), MatchOutcome::Loss, "Ocean")).collect();
    let (window, _search) = open_with_hits(HeadlessOptions::new(WindowSize { width, height }), hits);

    window
}

/// Hovers `cell` and returns the card's box, the cell's box and the box of the cell's row past
/// its last column.
fn hover_for_card(window: &mut HeadlessWindow, cell: Element) -> (DeviceRect, DeviceRect, DeviceRect) {
    window.hover(cell).expect("the row can be hovered");
    settle(window);
    let card = window.by_test_id("hover-preview").expect("the card is up");
    let card = window.bounds(card).expect("the card has a box");
    let row = window.bounds(cell).expect("the cell has a box");
    let centre = row.origin.y.0 + row.size.height.0 / 2.0;
    let tail = window
        .all_by_class("lui-grid__filler")
        .into_iter()
        .filter_map(|filler| window.bounds(filler))
        .find(|filler| filler.origin.y.0 <= centre && centre <= filler.origin.y.0 + filler.size.height.0)
        .expect("the row has a box past its last column");

    (card, row, tail)
}

/// With room past the last column, the card starts there, under the row.
#[test]
fn the_card_starts_past_the_last_column_when_there_is_room() {
    let mut window = open_with_losses(1700.0, 900.0, 3);
    let cell = window.by_attribute("data-outcome", "loss").expect("a row is drawn");

    let (card, row, tail) = hover_for_card(&mut window, cell);

    assert!((card.origin.x.0 - tail.origin.x.0).abs() < 1.0, "card {card:?} starts at the columns' end {tail:?}");
    assert!(card.origin.y.0 >= row.origin.y.0 + row.size.height.0, "card {card:?} is under the row {row:?}");
}

/// Without that room, the card stays in the window against its right edge, still under the row.
#[test]
fn the_card_keeps_inside_the_window_when_the_columns_leave_no_room() {
    let width = 1000.0;
    let mut window = open_with_losses(width, 900.0, 3);
    let cell = window.by_attribute("data-outcome", "loss").expect("a row is drawn");

    let (card, row, tail) = hover_for_card(&mut window, cell);

    let right = card.origin.x.0 + card.size.width.0;
    assert!(card.origin.x.0 < tail.origin.x.0, "card {card:?} moved left of the columns' end {tail:?}");
    assert!(right <= width && right >= width - 12.0, "card {card:?} hugs the window's right edge");
    assert!(card.origin.y.0 >= row.origin.y.0 + row.size.height.0, "card {card:?} is under the row {row:?}");
}

/// A row at the foot of the results has its card above it.
#[test]
fn the_card_goes_above_a_row_at_the_foot_of_the_window() {
    let mut window = open_with_losses(1700.0, 1000.0, 60);
    let body = window.by_test_id("search-results").expect("the results are drawn");
    let body = window.bounds(body).expect("the results have a box");
    let foot = body.origin.y.0 + body.size.height.0;
    let cell = window
        .all_by_attribute("data-outcome", "loss")
        .into_iter()
        .filter_map(|cell| window.bounds(cell).map(|bounds| (cell, bounds)))
        .filter(|(_, bounds)| bounds.origin.y.0 + bounds.size.height.0 <= foot)
        .max_by(|(_, a), (_, b)| a.origin.y.0.total_cmp(&b.origin.y.0))
        .map(|(cell, _)| cell)
        .expect("a row sits at the foot of the results");

    let (card, row, _) = hover_for_card(&mut window, cell);

    assert!(card.origin.y.0 + card.size.height.0 <= row.origin.y.0, "card {card:?} is over the row {row:?}");
}

/// With no room for the whole card above or below its row, the map shrinks so the card stays in
/// the window without covering the row.
#[test]
fn a_card_with_no_room_either_side_shrinks_to_fit_the_window() {
    let height = 620.0;
    let mut window = open_with_losses(1700.0, height, 60);
    let body = window.by_test_id("search-results").expect("the results are drawn");
    let body = window.bounds(body).expect("the results have a box");
    let middle = body.origin.y.0 + body.size.height.0 / 2.0;
    let cell = window
        .all_by_attribute("data-outcome", "loss")
        .into_iter()
        .filter_map(|cell| window.bounds(cell).map(|bounds| (cell, bounds)))
        .min_by(|(_, a), (_, b)| (a.origin.y.0 - middle).abs().total_cmp(&(b.origin.y.0 - middle).abs()))
        .map(|(cell, _)| cell)
        .expect("a row sits in the middle of the results");

    let (card, row, _) = hover_for_card(&mut window, cell);

    let bottom = card.origin.y.0 + card.size.height.0;
    assert!(card.origin.y.0 >= 0.0 && bottom <= height, "card {card:?} stays in the window");
    let below = card.origin.y.0 >= row.origin.y.0 + row.size.height.0;
    let above = bottom <= row.origin.y.0;
    assert!(below || above, "card {card:?} leaves the row {row:?} uncovered");
    let map = window.by_class("wt-preview-map").expect("the card holds the map's square");
    let map = window.bounds(map).expect("the map has a box");
    assert!(map.size.height.0 < 384.0, "the map {map:?} gave up height");
}

#[test]
fn a_result_row_carries_the_dots_that_open_its_actions() {
    let (window, search) = open_with_hits(HeadlessOptions::new(REVIEW_SIZE), sample_hits());
    assert!(window.by_test_id("search-row-actions-0").is_some());
    assert_eq!(search.results.get().hits.len(), 3);
}

#[test]
#[ignore = "draws on the graphics device; run by hand to review the tab"]
fn the_search_tab_renders_in_dark_and_light() {
    for (appearance, name) in [(Appearance::Dark, "search-dark"), (Appearance::Light, "search-light")] {
        let (mut window, search) = open_with_hits(review_options(appearance), sample_hits());
        search.set_query_text("map:ocean outcome=win".to_owned());
        click(&mut window, "search-query");
        window.type_text("ma");
        settle_in_real_time(&mut window);
        search.show_results_for_test(sample_hits(), vec![true, true, false]);
        settle(&mut window);
        println!("{}", save_shot(&mut window, name).display());
    }
}

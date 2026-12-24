//! The stats view read over a directory on disk and over a search of the index, and its header drawn.

use std::path::Path;
use std::path::PathBuf;
use std::time::Duration;

use landaire_ui::Appearance;
use landaire_ui::ThemeRootProps;
use landaire_ui::test_support::HeadlessOptions;
use landaire_ui::test_support::HeadlessWindow;
use landaire_ui::test_support::WindowSize;
use wows_core::game_types::ArenaId;
use wows_toolkit_config::index::query;
use wows_toolkit_config::index::query_text::parse_query;
use wows_toolkit_config::index::rows::MatchOutcome;
use wows_toolkit_config::index::rows::ObjectiveMatch;
use wows_toolkit_config::index::rows::ReplayRecord;
use wows_toolkit_config::index::rows::SourceKind;
use wows_toolkit_replay_data::load::GameDataCache;
use wows_toolkit_replay_data::replay_set::ReadState;
use wows_toolkit_viewmodel::query_bar::label::NameCache;
use wows_toolkit_viewmodel::settings::ThemeChoice;
use wows_toolkit_viewmodel::stats::replay_set::ReplaySetProgress;
use wows_toolkit_viewmodel::stats::replay_set::ReplaySetSkips;
use wt_translations::t;
use zgui::reactive::Signal;
use zgui::reactive::UnsyncCallback;
use zgui::view;
use zgui::vocab::Role;

use super::ReplaySetHeaderProps;
use super::ReplaySetRead;
use super::ReplaySetStatsProps;
use crate::interaction_tests::open_shell;
use crate::interaction_tests::review_options;
use crate::interaction_tests::save_shot;
use crate::interaction_tests::shell;
use crate::services::Services;
use crate::shell::tabs::AppTab;
use crate::shell::tabs::ReplaySetSource;
use crate::shell::tabs::SearchedQuery;
use crate::shell::tabs::TabKey;
use crate::theme::SemanticTokensProps;
use crate::theme::palette_choice;

const HEADER_SIZE: WindowSize = WindowSize { width: 900.0, height: 80.0 };

/// A directory holding one file that is not a replay, a live recording and an unrelated file.
fn broken_directory() -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("a temporary directory can be made");
    std::fs::write(dir.path().join("broken.wowsreplay"), b"not a replay").expect("the file can be written");
    std::fs::write(dir.path().join("temp.wowsreplay"), b"in progress").expect("the file can be written");
    std::fs::write(dir.path().join("notes.txt"), b"unrelated").expect("the file can be written");
    dir
}

fn open_view(root: &Path) -> HeadlessWindow {
    let source = ReplaySetSource::Directory(root.to_path_buf());
    HeadlessWindow::open(HeadlessOptions::new(WindowSize { width: 1280.0, height: 800.0 }), move || {
        Services::provide(None);
        let source = source.clone();
        view! {
            ThemeRoot {
                ReplaySetStats(
                    source = source,
                    game_data = Signal::stored_local(Some(GameDataCache::without_install()))
                )
            }
        }
    })
    .expect("the view opens headlessly")
}

/// Runs frames in real time until the read has run, since it runs on other threads.
fn settle(window: &mut HeadlessWindow) {
    for _ in 0..30 {
        window.advance(Duration::from_millis(100));
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn text_of(window: &mut HeadlessWindow, id: &str) -> Option<String> {
    let element = window.by_test_id(id)?;
    window.a11y(element).and_then(|state| state.label)
}

/// A file that is not a replay is counted skipped, the live recording is left out, and the read
/// ends offering a reload.
#[test]
fn a_finished_read_reports_what_it_skipped_and_offers_a_reload() {
    let dir = broken_directory();
    let mut window = open_view(dir.path());
    settle(&mut window);

    assert!(window.by_test_id("replay-set-stats-status").is_none(), "the read has finished");
    assert!(window.by_test_id("replay-set-stats-progress").is_none());
    assert_eq!(text_of(&mut window, "replay-set-stats-skipped").as_deref(), Some("1 replay skipped"));
    let reload = window.by_test_id("replay-set-stats-reload").expect("a finished read offers a reload");

    // A replay added since is picked up by the reload.
    std::fs::write(dir.path().join("another.wowsreplay"), b"not a replay either").expect("the file can be written");
    window.click(reload).expect("the reload button is clicked");
    settle(&mut window);
    assert_eq!(text_of(&mut window, "replay-set-stats-skipped").as_deref(), Some("2 replays skipped"));
}

/// An empty directory skips nothing and shows no skipped count.
#[test]
fn an_empty_directory_shows_no_skipped_count() {
    let dir = tempfile::tempdir().expect("a temporary directory can be made");
    let mut window = open_view(dir.path());
    settle(&mut window);

    assert!(window.by_test_id("replay-set-stats-reload").is_some());
    assert!(window.by_test_id("replay-set-stats-skipped").is_none());
}

fn dock_tab_selected(window: &mut HeadlessWindow, label: &str) -> Option<bool> {
    let tab = window.by_role_and_label(Role::Tab, label)?;
    window.a11y(tab).and_then(|state| state.selected)
}

/// Choosing a dock tab of a directory opened from the replay browser shows that panel.
#[test]
fn a_dock_tab_chosen_in_a_directory_tab_is_shown() {
    let dir = broken_directory();
    let mut window = open_shell(HeadlessOptions::new(crate::interaction_tests::REVIEW_SIZE));
    shell().open_directory_stats(dir.path().to_path_buf());
    settle(&mut window);
    assert!(window.by_test_id("replay-set-stats-reload").is_some(), "the read has finished");

    let ships = t!("ui-stats-ships").into_owned();
    let tab = window.by_role_and_label(Role::Tab, &ships).expect("the Ships tab is in the dock");
    window.click(tab).expect("the Ships tab is clicked");
    settle(&mut window);
    assert_eq!(dock_tab_selected(&mut window, &ships), Some(true));
}

fn search(text: &str) -> SearchedQuery {
    SearchedQuery { expr: parse_query(text).expect("the query parses"), names: NameCache::default() }
}

/// Records one battle on `map` in the index, its replay at `path`.
fn index_battle(arena: i64, map: &str, path: PathBuf) {
    let pool = shell().services().settings.pool().expect("the settings database is open");
    let runtime = shell().services().runtime().expect("the shell has a runtime");
    runtime.block_on(async move {
        let now = jiff::Timestamp::from_second(1_700_000_000).expect("a timestamp in range");
        let root = PathBuf::from("/replay-set-stats-tests");
        let source = query::ensure_source(&pool, "Search stats", SourceKind::ImportedDir, &root, now)
            .await
            .expect("a source is recorded");
        let objective = ObjectiveMatch {
            arena_id: ArenaId::new(arena),
            timestamp: now,
            map: map.into(),
            game_mode: "Domination".into(),
            game_mode_id: None,
            game_type: "pvp".into(),
            match_group: "pvp".into(),
            version_build: None,
        };
        query::upsert_match(&pool, &objective).await.expect("a match is recorded");
        let record = ReplayRecord {
            arena_id: ArenaId::new(arena),
            source_id: source,
            replay_path: path,
            file_mtime: Some(42),
            outcome: MatchOutcome::Win,
            self_account_id: None,
            self_ship_id: None,
            self_survived: None,
            self_damage: None,
            self_kills: None,
            self_pr: None,
            self_credits: None,
            self_experience: None,
            results_available: false,
            indexed_at: now,
        };
        query::upsert_record(&pool, &record).await.expect("a record is written");
    });
}

/// A search's stats open in a tab of their own that reads the replays the query matches and no
/// other. A reload runs the query again, and closing the tab returns to the search.
#[test]
fn a_searchs_stats_read_the_replays_it_matches_in_their_own_tab() {
    let dir = tempfile::tempdir().expect("a temporary directory can be made");
    let replay = |name: &str| {
        let path = dir.path().join(name);
        std::fs::write(&path, b"not a replay").expect("the file can be written");
        path
    };
    let mut window = open_shell(HeadlessOptions::new(crate::interaction_tests::REVIEW_SIZE));
    settle(&mut window);
    index_battle(8_120_000_001, "SearchStatsMap", replay("matched.wowsreplay"));
    index_battle(8_120_000_002, "AnotherStatsMap", replay("unmatched.wowsreplay"));

    shell().open_search_stats(search("map:SearchStatsMap"));
    settle(&mut window);
    let opened = shell().selected_untracked().expect("a tab is chosen");
    assert!(matches!(opened, TabKey::ReplaySetStats(_)), "the stats are in a tab of their own: {opened:?}");
    assert!(window.by_test_id("replay-set-stats-failure").is_none(), "the query ran");
    assert_eq!(text_of(&mut window, "replay-set-stats-skipped").as_deref(), Some("1 replay skipped"));

    index_battle(8_120_000_003, "SearchStatsMap", replay("later.wowsreplay"));
    let reload = window.by_test_id("replay-set-stats-reload").expect("a finished read offers a reload");
    window.click(reload).expect("the reload button is clicked");
    settle(&mut window);
    assert_eq!(text_of(&mut window, "replay-set-stats-skipped").as_deref(), Some("2 replays skipped"));

    let TabKey::ReplaySetStats(id) = opened else { unreachable!("checked above") };
    shell().close_replay_set_stats(id);
    settle(&mut window);
    assert_eq!(shell().selected_untracked(), Some(TabKey::App(AppTab::Search)));
}

/// Each query has a tab of its own, and asking again for one already open shows that tab.
#[test]
fn a_query_already_open_shows_its_tab() {
    let mut window = open_shell(HeadlessOptions::new(crate::interaction_tests::REVIEW_SIZE));
    settle(&mut window);
    let mut open = |text: &str| {
        shell().open_search_stats(search(text));
        settle(&mut window);
        shell().selected_untracked().expect("a tab is chosen")
    };

    let ocean = open("map:ocean");
    let wins = open("outcome:win");
    assert_ne!(ocean, wins);
    assert_eq!(open("map:ocean"), ocean);
}

fn shoot_header(appearance: Appearance, source: ReplaySetSource, read: ReplaySetRead, name: &str) -> PathBuf {
    let choice = match appearance {
        Appearance::Dark => ThemeChoice::Dark,
        Appearance::Light => ThemeChoice::Light,
    };
    let options = HeadlessOptions { size: HEADER_SIZE, ..review_options(appearance) };
    let mut window = HeadlessWindow::open(options, move || {
        Services::provide(None);
        let source = source.clone();
        view! {
            ThemeRoot(choice = palette_choice(choice)) {
                SemanticTokens(choice = choice)
                ReplaySetHeader(
                    source = source,
                    read = Signal::stored_local(read),
                    failure = Signal::stored_local(None::<String>),
                    on_reload = UnsyncCallback::new(|()| {})
                )
            }
        }
    })
    .expect("the header opens headlessly");
    window.advance(Duration::from_millis(500));

    save_shot(&mut window, name)
}

#[test]
#[ignore = "draws on the graphics device; run by hand to review the header"]
fn the_header_renders_in_dark_and_light() {
    let skips = ReplaySetSkips { unreadable: 2, missing_build: 14, no_results: 1 };
    let reading = ReplaySetRead { state: ReadState::Reading(ReplaySetProgress { done: 120, total: 310 }), skips };
    let finished = ReplaySetRead { state: ReadState::Finished, skips };
    let directory = ReplaySetSource::Directory(PathBuf::from("C:/Games/World_of_Warships/replays"));
    let searched = ReplaySetSource::Search(search("map:ocean outcome:win"));
    for (appearance, theme) in [(Appearance::Dark, "dark"), (Appearance::Light, "light")] {
        for (source, kind) in [(&directory, "directory"), (&searched, "search")] {
            for (read, state) in [(reading, "reading"), (finished, "finished")] {
                let name = format!("replay-set-stats-header-{kind}-{state}-{theme}");
                let path = shoot_header(appearance, source.clone(), read, &name);
                println!("{}", path.display());
            }
        }
    }
}

use std::cell::Cell;
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::AtomicUsize;
use std::sync::atomic::Ordering;
use std::time::Duration;

use jiff::SignedDuration;
use jiff::Timestamp;
use landaire_ui::test_support::Drawing;
use landaire_ui::test_support::HeadlessOptions;
use landaire_ui::test_support::HeadlessWindow;
use landaire_ui::test_support::WindowSize;
use wows_core::pseudonym::NameDisplay;
use wows_replay_insights::battle_report::CreditEarnings;
use wows_replay_insights::battle_report::Economics;
use wows_replay_insights::battle_report::ExperienceEarnings;
use wows_replay_insights::battle_report::OperatingCosts;
use wows_replay_insights::battle_report::PremiumAccount;
use wows_replays::analyzer::battle_controller::BattleResult;
use wows_replays::analyzer::battle_controller::ChatChannel;
use wows_replays::types::Relation;
use wows_replays::types::TeamId;
use wows_toolkit_config::ReplayExportFormat;
use wows_toolkit_launcher::NativeReplayError;
use wows_toolkit_replay_data::columns::ReplayColumn;
use wows_toolkit_replay_data::error::ReplayLoadError;
use wows_toolkit_replay_data::load::GameDataCache;
use wows_toolkit_replay_data::load::parse_replay;
use wows_toolkit_replay_data::model::ChatMessage;
use wows_toolkit_replay_data::model::MatchContext;
use wows_toolkit_replay_data::model::PlayerRow;
use wows_toolkit_replay_data::model::ReplayReportModel;
use wows_toolkit_replay_data::sample::sample_model;
use wows_toolkit_replay_data::test_support::FIXTURE_PR_SHIP_ID;
use wows_toolkit_replay_data::test_support::base_row;
use wows_toolkit_replay_data::test_support::fixture_empty_battle_report;
use wows_toolkit_replay_data::test_support::fixture_personal_rating_data;
use wows_toolkit_services::settings::StartupSettings;
use wows_toolkit_viewmodel::formatting::relative_age_text;
use wows_toolkit_viewmodel::listing_row::listed_date_time;
use wows_toolkit_viewmodel::personal_rating::PersonalRatingData;
use wows_toolkit_viewmodel::rating_breakdown::MatchContributionWithheld;
use wows_toolkit_viewmodel::replay_export::Match as ExportedMatch;
use wows_toolkit_viewmodel::settings::ThemeChoice;
use wowsunpack::game_params::types::Credits;
use wowsunpack::game_params::types::Doubloons;
use wowsunpack::game_params::types::Experience;
use wowsunpack::rating_scope::RatingScope;
use wt_translations::t;
use zgui::component;
use zgui::reactive::Callable;
use zgui::reactive::LocalStorage;
use zgui::reactive::RwSignal;
use zgui::reactive::Signal;
use zgui::reactive::StoredValue;
use zgui::reactive::prelude::Get;
use zgui::reactive::prelude::GetUntracked;
use zgui::reactive::prelude::Set;
use zgui::reactive::prelude::WithUntracked;
use zgui::view;
use zgui::view::AnyView;
use zgui::view::IntoView;
use zgui::vocab::Role;
use zgui_ui::ButtonProps;

use super::ApplyCx;
use super::DebugPayloads;
use super::LoadState;
use super::Loaded;
use super::PanelEvents;
use super::PanelSetup;
use super::PanelTable;
use super::ReparseCause;
use super::ReplayPanelProps;
use super::TableSlot;
use super::apply_result;
use super::export_extension;
use super::figures::BI_TILE_ID;
use super::figures::NET_CREDITS_TILE_ID;
use super::figures::PR_TILE_ID;
use super::figures::match_contribution_label;
use super::figures::personal_rating_label;
use super::land_read;
use super::loaded_from_model;
use super::timeline::ReadEvents;
use super::timeline::TimelinePanelProps;
use super::timeline::TimelineSource;
use super::timeline::TimelineState;
use super::write_export;
use crate::shell::DialogHostProps;
use crate::shell::Shell;
use crate::shell::ShellHarnessProps;
use crate::shell::settings::tests::test_settings;
use crate::tabs::replays::player_table_slot;
use crate::tabs::replays::table::PlayerDetailCx;
use crate::tabs::replays::table::tests::sample_match_contribution;

thread_local! {
    /// The battle the next panel built on this thread shows instead of reading its replay.
    pub(super) static SEED: RefCell<Option<Loaded>> = const { RefCell::new(None) };
    /// The read [`RefusedAlt`] asked for next.
    static ASKED_AGAIN: Cell<Option<ReparseCause>> = const { Cell::new(None) };
    /// Whether [`SupersededRead`] left the battle on screen, and the read it asked for next.
    static SUPERSEDED: RefCell<Option<(bool, Option<ReparseCause>)>> = const { RefCell::new(None) };
}

/// A won battle whose self row dealt exactly the fixture's expected damage and frags, so it
/// rates 1650.
fn model_at_expected_values() -> ReplayReportModel {
    let self_row = PlayerRow {
        ship_id: Some(FIXTURE_PR_SHIP_ID.into()),
        actual_damage: Some(50_000),
        kills: Some(1),
        ..base_row(1, Relation::new(0), true)
    };
    let enemy = PlayerRow { ship_id: None, actual_damage: Some(20_000), ..base_row(2, Relation::new(2), false) };

    ReplayReportModel {
        self_team: TeamId::from(0i64),
        rows: vec![self_row, enemy],
        battle_result: Some(BattleResult::Win(0)),
        match_contribution_withheld: None,
        columns: ReplayColumn::ALL.to_vec(),
        map: "Ocean".to_string(),
        chat: Vec::new(),
        timestamp: sample_model().timestamp,
        context: MatchContext {
            clan_tag: Some("[WG]".to_string()),
            player_name: "Player".to_string(),
            player_account: None,
            game_type: "Random Battle".to_string(),
            version: "14.1.0".to_string(),
            game_mode: "Domination".to_string(),
            map: "Ocean".to_string(),
        },
        economics: None,
    }
}

fn loaded(model: ReplayReportModel, results: bool) -> Loaded {
    let export = ExportedMatch::new(&fixture_empty_battle_report(), &[], &[], true);
    let payloads = DebugPayloads {
        raw_metadata: "{\"map\": \"Ocean\"}".to_string(),
        raw_results: results.then(|| "{}".to_string()),
        mapped_results: None,
    };
    let own = wows_toolkit_replay_data::load::Perspectives::Own;
    loaded_from_model(model, export, "battle".to_string(), own, None, payloads, None)
}

/// Has the next panel built on this thread show `model` rather than read its replay.
pub(crate) fn seed_next_panel(model: ReplayReportModel) {
    SEED.with(|slot| *slot.borrow_mut() = Some(loaded(model, true)));
}

fn chat_message() -> ChatMessage {
    ChatMessage {
        clock: Default::default(),
        sender_relation: Some(Relation::new(1)),
        sender_name: "Ally".to_string(),
        sender_account: None,
        channel: ChatChannel::Team,
        message: "push B".to_string(),
        clan_tag: None,
        clan_color: None,
    }
}

/// A table that shows the self row's detail and a button that asks for a row's metadata.
fn fake_table() -> TableSlot {
    Rc::new(|table: PanelTable| {
        let PanelTable { model, detail, on_view_raw_json, .. } = table;
        let current = model.get();
        let rows: Arc<[PlayerRow]> = Arc::from(current.rows.clone());
        let row =
            Arc::new(current.rows.iter().find(|row| row.is_self).cloned().unwrap_or_else(|| current.rows[0].clone()));
        let art = crate::game_art::GameArt::new();
        let expanded: Vec<_> = [ReplayColumn::Name, ReplayColumn::Skills, ReplayColumn::ActualDamage]
            .into_iter()
            .filter_map(|column| {
                let id = crate::tabs::replays::table::RowId::from_position(0);
                detail(PlayerDetailCx { id, row: Arc::clone(&row), rows: Arc::clone(&rows), column, art })
            })
            .collect();
        AnyView::new(view! {
            column(attr:data-testid = "fake-table") {
                Button(attr:data-testid = "fake-raw", on:click = move |_| on_view_raw_json.run("{\"id\": 1}".to_string())) {"raw"}
                {expanded}
            }
        })
    })
}

struct Opened {
    window: HeadlessWindow,
}

#[derive(Default)]
struct Opening {
    seed: Option<Loaded>,
    events: PanelEvents,
    /// The table slot; a stand-in table without one.
    table: Option<TableSlot>,
    rating: Option<Signal<Option<Arc<PersonalRatingData>>, LocalStorage>>,
    theme: Option<ThemeChoice>,
    drawing: Option<Drawing>,
    size: Option<WindowSize>,
    /// What the test drives the panel through; a fresh one without one.
    control: Option<super::PanelControl>,
}

fn open(opening: Opening) -> Opened {
    let Opening { seed, events, table, rating, theme, drawing, size, control } = opening;
    let control = control.unwrap_or_else(|| super::PanelControl::new(super::TabOpening::Asked));
    let table = table.unwrap_or_else(fake_table);
    SEED.with(|slot| *slot.borrow_mut() = seed);
    let mut options = HeadlessOptions::new(size.unwrap_or(WindowSize { width: 1100.0, height: 700.0 }));
    if let Some(drawing) = drawing {
        options.drawing = drawing;
    }
    let theme = theme.unwrap_or(ThemeChoice::Dark);
    let mut window = HeadlessWindow::open(options, move || {
        let setup = PanelSetup {
            path: PathBuf::from("battle.wowsreplay"),
            columns: ReplayColumn::ALL.to_vec(),
            personal_rating: None,
        };
        let events = events.clone();
        let table = Rc::clone(&table);
        match rating {
            Some(rating) => AnyView::new(view! {
                ShellHarness(theme = theme) {
                    ReplayPanel(setup = setup, table = table, control = control, events = events, personal_rating = rating)
                }
            }),
            None => AnyView::new(view! {
                ShellHarness(theme = theme) {
                    ReplayPanel(setup = setup, table = table, control = control, events = events)
                }
            }),
        }
    })
    .expect("the panel opens");
    window.advance(Duration::from_millis(600));
    Opened { window }
}

/// Until the replay is read the panel draws the table's outline, pulsing, under a card that says
/// it is loading.
#[test]
fn a_replay_being_read_shows_that_it_is_loading() {
    let Opened { mut window } = open(Opening::default());
    assert!(window.by_test_id("replay-panel-loading").is_some(), "the outline is drawn");
    assert!(window.by_test_id("replay-table-slot").is_none());
    let card = window.by_class("lui-loading").expect("the card is drawn");
    assert_eq!(window.a11y(card).and_then(|state| state.label).as_deref(), Some("Loading..."));
    assert_eq!(window.texts_by_class("lui-loading__label"), ["Loading..."]);
    let block = window.by_class("zui-skeleton").expect("the outline is drawn");
    assert!(window.running_animations(block) > 0, "the outline pulses");
}

/// The header names the match and says when the results are missing.
#[test]
fn the_header_names_the_match_and_flags_missing_results() {
    let Opened { window } =
        open(Opening { seed: Some(loaded(model_at_expected_values(), false)), ..Opening::default() });

    assert!(window.by_test_id("replay-match-context").is_some());
    assert!(window.by_test_id("replay-incomplete-results").is_some(), "a replay without results says so");
    assert!(window.by_attribute("data-result", "win").is_some(), "the band is tinted by the result");
    assert!(window.by_test_id("replay-table-slot").is_some(), "the table is drawn under the header");

    drop(window);
    let Opened { window } =
        open(Opening { seed: Some(loaded(model_at_expected_values(), true)), ..Opening::default() });
    assert!(window.by_test_id("replay-incomplete-results").is_none());
}

/// The match line ends in the battle's date as the listing writes it, and resting on the date
/// says how long ago the battle was played.
#[test]
fn the_match_line_dates_the_battle_and_its_hover_says_how_long_ago() {
    let played_at = Timestamp::now() - SignedDuration::from_hours(75);
    let model = ReplayReportModel { timestamp: played_at, ..model_at_expected_values() };
    let Opened { mut window } = open(Opening { seed: Some(loaded(model, true)), ..Opening::default() });

    assert_eq!(window.texts_by_class("wt-rp-context__date"), [listed_date_time(played_at)]);
    let line = window.texts_by_class("wt-rp-context").concat();
    assert!(line.ends_with(&listed_date_time(played_at)), "the date ends the line: {line}");

    let date = window.by_class("wt-rp-context__date").expect("the date is drawn");
    window.hover(date).expect("the date has a box");
    window.advance(landaire_ui::TOOLTIP_DELAY + Duration::from_millis(150));
    let age = relative_age_text(played_at, Timestamp::now());
    assert_eq!(window.texts_by_class("lui-tooltip"), [t!("ui-replay-match_age", age = age).into_owned()]);
}

/// The Replays tab's table slot draws the battle's player table, whose rows open the expanded
/// detail.
#[test]
fn the_player_table_slot_draws_the_table_and_opens_a_rows_detail() {
    let model = sample_model();
    let rows = model.rows.clone();
    let with_detail = rows
        .iter()
        .find(|row| {
            let own = wows_toolkit_replay_data::load::Perspectives::Own;
            ReplayColumn::ALL
                .into_iter()
                .any(|column| super::expanded::has_column_detail(column, row, &rows, false, own))
        })
        .expect("a sample row has detail");
    let Opened { mut window } =
        open(Opening { seed: Some(loaded(model, true)), table: Some(player_table_slot()), ..Opening::default() });
    assert!(window.by_test_id("fake-table").is_none());
    let cell = crate::tabs::replays::table::tests::kills_cell(&window, with_detail.db_id.raw());
    assert!(window.by_class("wt-xr-frame").is_none(), "no row starts open");

    crate::tabs::replays::table::tests::double_click_beside_text(&mut window, cell);
    window.advance(Duration::from_millis(600));
    assert!(window.by_class("wt-xr-frame").is_some(), "the row's detail opens");
}

fn rated() -> ReplayReportModel {
    let mut model = model_at_expected_values();
    model.populate_personal_ratings(&fixture_personal_rating_data());
    model
}

/// The PR tile reads as the self row's rating.
#[test]
fn the_pr_badge_reports_the_self_rows_rating() {
    let model = rated();
    let expected = personal_rating_label(model.rows[0].personal_rating.as_ref().expect("the self row is rated"));
    let Opened { mut window } = open(Opening { seed: Some(loaded(model, true)), ..Opening::default() });

    let tile = window.by_test_id(PR_TILE_ID).expect("the PR tile is shown");
    assert_eq!(window.a11y(tile).and_then(|state| state.label), Some(expected));
}

#[test]
fn a_replay_with_no_rating_table_shows_no_pr_badge() {
    let Opened { window } =
        open(Opening { seed: Some(loaded(model_at_expected_values(), true)), ..Opening::default() });
    assert!(window.by_test_id(PR_TILE_ID).is_none());
    assert!(window.by_test_id(BI_TILE_ID).is_none(), "a battle without a match contribution has no tile");
    assert!(window.by_test_id("replay-damage-tile").is_some(), "the other figures are shown");
}

/// A battle no rating applies to stays unrated with a table loaded, and its PR tile shows a dash
/// that explains why.
#[test]
fn an_unrated_battle_shows_a_dash_in_place_of_the_pr_badge() {
    let mut model = model_at_expected_values();
    for row in &mut model.rows {
        row.rating_scope = RatingScope::Unrated;
    }
    model.populate_personal_ratings(&fixture_personal_rating_data());
    assert!(model.rows.iter().all(|row| row.personal_rating.is_none()), "an unrated battle is not rated");
    let hover = t!("ui-personal_rating-unrated_hover").into_owned();
    let Opened { mut window } = open(Opening { seed: Some(loaded(model, true)), ..Opening::default() });

    let tile = window.by_test_id(PR_TILE_ID).expect("the PR tile is shown");
    assert_eq!(window.a11y(tile).and_then(|state| state.label), Some(hover.clone()));
    assert!(
        window.texts_by_class("wt-rp-tile__value").iter().any(|text| text == "-"),
        "the tile shows a dash rather than a figure"
    );

    window.hover(tile).expect("the tile takes the pointer");
    window.advance(landaire_ui::TOOLTIP_DELAY + Duration::from_millis(150));
    assert_eq!(window.texts_by_class("lui-tooltip"), [hover]);
}

/// The MC tile reads as the self row's match contribution and lists its parts on hover, each marked
/// static or dynamic, with the marks explained under them.
#[test]
fn the_mc_badge_reports_the_self_rows_match_contribution_and_explains_it() {
    let mut model = rated();
    let match_contribution = sample_match_contribution(1_480.0);
    let expected = match_contribution_label(&match_contribution);
    model.rows[0].match_contribution = Some(match_contribution);
    let Opened { mut window } = open(Opening { seed: Some(loaded(model, true)), ..Opening::default() });

    let tile = window.by_test_id(BI_TILE_ID).expect("the MC tile is shown");
    assert_eq!(window.a11y(tile).and_then(|state| state.label), Some(expected));
    window.hover(tile).expect("the tile has a box");
    window.advance(Duration::from_millis(800));
    assert!(window.by_test_id("rating-mc-hover").is_some(), "the hover lists the parts");

    let badges = window.texts_by_class("wt-rh__basis");
    assert_eq!(badges, ["Dynamic", "Dynamic", "Dynamic", "Dynamic", "Static"], "largest part first");
    let legend = window.texts_by_class("wt-rh__legend");
    assert_eq!(legend.len(), 2, "one explanation per basis shown: {legend:?}");
    assert!(legend[0].starts_with("Dynamic:") && legend[1].starts_with("Static:"), "{legend:?}");
}

/// A battle type MC does not apply to has a dash in place of the MC figure, which says why.
#[test]
fn an_unrated_battles_mc_badge_is_a_dash_that_says_why() {
    let mut model = rated();
    model.match_contribution_withheld = Some(MatchContributionWithheld::UnratedBattle);
    let explained = t!("ui-rating-mc_unrated_battle_type").into_owned();
    let Opened { mut window } = open(Opening { seed: Some(loaded(model, true)), ..Opening::default() });

    let tile = window.by_test_id(BI_TILE_ID).expect("the MC tile is shown");
    assert_eq!(window.a11y(tile).and_then(|state| state.label), Some(explained.clone()));
    assert!(window.texts_by_class("wt-rp-tile__value").iter().any(|value| value == "-"), "the figure is a dash");
    window.hover(tile).expect("the tile has a box");
    window.advance(Duration::from_millis(800));
    assert_eq!(window.texts_by_class("wt-rp-unrated-hover"), [explained], "the hover says why");
    assert!(window.by_test_id("rating-mc-hover").is_none(), "there are no parts to list");
}

/// A rating table that lands after the battle is read still rates it.
#[test]
fn a_rating_table_arriving_after_the_parse_still_fills_the_badge_in() {
    let table = RwSignal::new_local(None);
    let Opened { mut window } = open(Opening {
        seed: Some(loaded(model_at_expected_values(), true)),
        rating: Some(table.into()),
        ..Opening::default()
    });
    assert!(window.by_test_id(PR_TILE_ID).is_none());

    table.set(Some(Arc::new(fixture_personal_rating_data())));
    window.advance(Duration::from_millis(600));
    assert!(window.by_test_id(PR_TILE_ID).is_some());
}

/// The figures count up when the battle is first shown, and tiles built again for a later read of
/// it show their figures at once.
#[test]
fn the_header_figures_count_up_once() {
    let table = RwSignal::new_local(None);
    let Opened { mut window } = open(Opening {
        seed: Some(loaded(model_at_expected_values(), true)),
        rating: Some(table.into()),
        ..Opening::default()
    });
    let damage = |window: &mut HeadlessWindow| {
        let value = window.by_class("wt-rp-tile__value").expect("the damage tile is first");
        window.a11y(value).and_then(|state| state.label).expect("the figure is announced")
    };
    assert_eq!(damage(&mut window), "50,000", "the count has ended on the figure");

    table.set(Some(Arc::new(fixture_personal_rating_data())));
    window.advance(Duration::from_millis(17));
    assert!(window.by_test_id(PR_TILE_ID).is_some(), "the tiles were built again");
    assert_eq!(damage(&mut window), "50,000", "the figure is not counted again");
}

/// The team damage line splits each side's results total.
#[test]
fn the_team_damage_split_is_drawn() {
    let Opened { window } =
        open(Opening { seed: Some(loaded(model_at_expected_values(), true)), ..Opening::default() });
    assert!(window.by_test_id("replay-team-damage").is_some());
    assert_eq!(super::figures::team_damage(&model_at_expected_values().rows), (50_000, 20_000));
}

/// The chat toggle opens the chat beside the table, and a chat-less replay cannot open it.
#[test]
fn the_chat_toggle_opens_the_chat_only_when_there_is_some() {
    let Opened { mut window } =
        open(Opening { seed: Some(loaded(model_at_expected_values(), true)), ..Opening::default() });
    let toggle = window.by_test_id("replay-chat-toggle").expect("the toggle is shown");
    assert!(window.a11y(toggle).is_some_and(|state| state.disabled), "no chat, no panel");

    let mut model = model_at_expected_values();
    model.chat = vec![chat_message()];
    drop(window);
    let Opened { mut window } = open(Opening { seed: Some(loaded(model, true)), ..Opening::default() });
    let toggle = window.by_test_id("replay-chat-toggle").expect("the toggle is shown");
    window.click(toggle).expect("the toggle is clickable");
    window.advance(Duration::from_millis(600));
    assert!(window.by_test_id("replay-chat").is_some(), "the chat slides in");
    assert!(window.by_attribute("data-selected", "").is_some(), "the toggle shows it is on");
}

/// Folding the chat hides its messages behind its caption, which counts them, and gives its width
/// back to the table. The fold is the stored replay setting, so a replay opened later starts folded.
#[test]
fn the_chat_folds_to_its_caption_and_stays_folded() {
    let chatty = || {
        let mut model = model_at_expected_values();
        model.chat = vec![chat_message(), chat_message()];
        model
    };
    let kept: Rc<Cell<Option<crate::services::Services>>> = Rc::new(Cell::new(None));
    let open_folding = |model: ReplayReportModel, chat_collapsed: bool| {
        SEED.with(|slot| *slot.borrow_mut() = Some(loaded(model, true)));
        let kept = Rc::clone(&kept);
        let options = HeadlessOptions::new(WindowSize { width: 1100.0, height: 700.0 });
        let mut window = HeadlessWindow::open(options, move || {
            let kept = Rc::clone(&kept);
            let setup = PanelSetup {
                path: PathBuf::from("battle.wowsreplay"),
                columns: ReplayColumn::ALL.to_vec(),
                personal_rating: None,
            };
            view! {
                ShellHarness(theme = ThemeChoice::Dark) {
                    ChatFoldedAt(chat_collapsed = chat_collapsed, kept = kept)
                    ReplayPanel(setup = setup, table = fake_table(), control = super::PanelControl::new(super::TabOpening::Asked))
                }
            }
        })
        .expect("the panel opens");
        window.advance(Duration::from_millis(600));
        let toggle = window.by_test_id("replay-chat-toggle").expect("the toggle is shown");
        window.click(toggle).expect("the toggle is clickable");
        window.advance(Duration::from_millis(600));
        window
    };
    let side_shown = |window: &HeadlessWindow| window.by_attribute("data-shown", "true").is_some();

    let mut window = open_folding(chatty(), false);
    assert!(window.by_test_id("replay-chat").is_some(), "the chat starts open");
    assert!(side_shown(&window), "beside the table");
    let disclosure = window.by_test_id("replay-chat-disclosure").expect("the chat has a caption");
    window.click(disclosure).expect("the caption is clickable");
    window.advance(Duration::from_millis(600));
    assert!(window.by_test_id("replay-chat-bar").is_some(), "the caption stays");
    assert!(!side_shown(&window), "the table takes the chat's width");
    assert!(window.by_test_id("replay-chat").is_none(), "the messages are hidden");
    assert_eq!(window.texts_by_class("wt-rp-chat-disclosure__count"), ["2"], "the caption counts them");
    let settings = kept.get().expect("the settings were adopted").settings;
    assert_eq!(settings.read_untracked(|settings| settings.replay.chat_collapsed), Some(true));

    let disclosure = window.by_test_id("replay-chat-disclosure").expect("the folded chat keeps its caption");
    window.click(disclosure).expect("the caption is clickable");
    window.advance(Duration::from_millis(600));
    assert!(window.by_test_id("replay-chat").is_some(), "unfolding shows the messages again");
    assert!(side_shown(&window));
    assert_eq!(settings.read_untracked(|settings| settings.replay.chat_collapsed), Some(false));
    drop(window);

    let window = open_folding(chatty(), true);
    assert!(window.by_test_id("replay-chat-bar").is_some(), "a stored fold opens folded");
    assert!(!side_shown(&window));
}

/// The chat toggle's label names it, so its tooltip only says why a chat-less replay has none.
#[test]
fn the_chat_toggle_explains_itself_only_when_off() {
    let past_delay = landaire_ui::TOOLTIP_DELAY + Duration::from_millis(150);
    let Opened { mut window } =
        open(Opening { seed: Some(loaded(model_at_expected_values(), true)), ..Opening::default() });
    let toggle = window.by_test_id("replay-chat-toggle").expect("the toggle is shown");
    window.hover(toggle).expect("the toggle takes the pointer");
    window.advance(past_delay);
    assert_eq!(window.texts_by_class("lui-tooltip"), [t!("ui-replay-no_chat").into_owned()]);

    let mut model = model_at_expected_values();
    model.chat = vec![chat_message()];
    drop(window);
    let Opened { mut window } = open(Opening { seed: Some(loaded(model, true)), ..Opening::default() });
    let toggle = window.by_test_id("replay-chat-toggle").expect("the toggle is shown");
    window.hover(toggle).expect("the toggle takes the pointer");
    window.advance(past_delay);
    assert!(window.texts_by_class("lui-tooltip").is_empty(), "an enabled toggle has no tooltip");
}

/// The table's request for a row's metadata opens it in the side panel, which has its own close.
#[test]
fn a_rows_raw_metadata_opens_in_the_side_panel_and_closes() {
    let Opened { mut window } =
        open(Opening { seed: Some(loaded(model_at_expected_values(), true)), ..Opening::default() });
    let raw = window.by_test_id("fake-raw").expect("the fake table is in the slot");
    window.click(raw).expect("clickable");
    window.advance(Duration::from_millis(600));
    assert!(window.by_test_id("replay-raw-json").is_some());

    let close = window.by_test_id("replay-side-panel-close").expect("the panel has a close");
    assert!(window.by_attribute("data-icon", "panel-right-close").is_some(), "the close shows the panel going right");
    window.hover(close).expect("the close takes the pointer");
    window.advance(landaire_ui::TOOLTIP_DELAY + Duration::from_millis(150));
    assert_eq!(window.texts_by_class("lui-tooltip"), [t!("ui-replay-close_side_panel").into_owned()]);

    window.click(close).expect("clickable");
    window.advance(Duration::from_millis(600));
    assert!(window.by_test_id("replay-side-panel-close").is_none(), "the panel is shut");
}

/// A test ship's own figures can be hidden from the menu, which takes them off the tiles.
#[test]
fn a_test_ship_s_own_figures_can_be_hidden() {
    let mut model = model_at_expected_values();
    model.rows[0].is_test_ship = true;
    let Opened { mut window } = open(Opening { seed: Some(loaded(model, true)), ..Opening::default() });
    assert!(window.by_test_id("replay-damage-tile").is_some());

    let actions = window.by_test_id("replay-actions").expect("the menu is offered");
    window.click(actions).expect("clickable");
    window.advance(Duration::from_millis(300));
    let hide = window.by_test_id("replay-hide-my-stats").expect("a test ship's figures can be hidden");
    window.click(hide).expect("clickable");
    window.advance(Duration::from_millis(300));

    assert!(window.by_test_id("replay-damage-tile").is_none(), "the hidden figures leave the tiles");
}

/// A premium battle that paid 94,000 credits after a penalty and cost 75,000 to run.
fn economics() -> Economics {
    Economics {
        premium: PremiumAccount::Warships,
        credits: Some(CreditEarnings {
            base: Credits::new(50_000),
            battle: Credits::new(75_000),
            bonuses: Credits::new(20_000),
            compensation: Credits::new(0),
            penalty: Credits::new(1_000),
            gross: Credits::new(94_000),
            costs: OperatingCosts {
                service: Credits::new(60_000),
                resupply: Credits::new(10_000),
                camouflage: Credits::new(0),
                signals: Credits::new(5_000),
                economic_bonuses: Credits::new(0),
                doubloons: Doubloons::new(0),
            },
        }),
        experience: Some(ExperienceEarnings {
            base: Experience::new(1_200),
            ship: Experience::new(1_800),
            free: Some(Experience::new(90)),
            commander: None,
        }),
    }
}

/// The Net Credits tile follows the other figures, and its hover breaks the net down, leaving out
/// what the battle neither paid nor cost.
#[test]
fn the_net_credits_tile_reports_the_net_and_breaks_it_down() {
    let model = ReplayReportModel { economics: Some(economics()), ..model_at_expected_values() };
    let Opened { mut window } = open(Opening { seed: Some(loaded(model, true)), ..Opening::default() });

    let tile = window.by_test_id(NET_CREDITS_TILE_ID).expect("the net credits tile is shown");
    assert_eq!(window.a11y(tile).and_then(|state| state.label).as_deref(), Some("19,000"));
    let first = window.by_class("wt-rp-tile__value").expect("a figure is drawn");
    assert_eq!(window.a11y(first).and_then(|state| state.label).as_deref(), Some("19,000"), "net credits leads");

    window.hover(tile).expect("the tile takes the pointer");
    window.advance(landaire_ui::TOOLTIP_DELAY + Duration::from_millis(150));
    assert!(window.by_test_id("replay-economics-hover").is_some(), "the hover lists the breakdown");
    let labels: Vec<String> = [
        "ui-replay-economics-premium",
        "ui-replay-economics-base_credits",
        "ui-replay-economics-battle_credits",
        "ui-replay-economics-bonuses",
        "ui-replay-economics-penalty",
        "ui-replay-economics-gross_credits",
        "ui-replay-economics-service",
        "ui-replay-economics-resupply",
        "ui-replay-economics-signals",
        "ui-replay-economics-battle_cost",
        "ui-replay-economics-net_credits",
        "ui-replay-economics-base_xp",
        "ui-replay-economics-ship_xp",
        "ui-replay-economics-free_xp",
    ]
    .into_iter()
    .map(|key| t!(key).into_owned())
    .collect();
    assert_eq!(window.texts_by_class("wt-rp-economics__label"), labels);
    assert_eq!(
        window.texts_by_class("wt-rp-economics__value"),
        [
            &*t!("ui-replay-economics-premium_warships"),
            "50,000",
            "75,000",
            "20,000",
            "-1,000",
            "94,000",
            "-60,000",
            "-10,000",
            "-5,000",
            "-75,000",
            "19,000",
            "1,200",
            "1,800",
            "90",
        ]
    );
}

/// A battle without economics, or one that paid no credits, has no Net Credits tile.
#[test]
fn a_battle_without_credits_has_no_net_credits_tile() {
    let Opened { window } =
        open(Opening { seed: Some(loaded(model_at_expected_values(), true)), ..Opening::default() });
    assert!(window.by_test_id(NET_CREDITS_TILE_ID).is_none());
    assert!(window.by_test_id("replay-damage-tile").is_some(), "the other figures are shown");

    drop(window);
    let unpaid = Economics { credits: None, ..economics() };
    let model = ReplayReportModel { economics: Some(unpaid), ..model_at_expected_values() };
    let Opened { window } = open(Opening { seed: Some(loaded(model, true)), ..Opening::default() });
    assert!(window.by_test_id(NET_CREDITS_TILE_ID).is_none(), "a battle that paid no credits has no net");
}

/// Each format writes its own shape.
#[test]
fn each_export_format_writes_its_own_shape() {
    let export = ExportedMatch::new(&fixture_empty_battle_report(), &[], &[], true);
    let dir = tempfile::tempdir().expect("a temporary directory");

    for format in [ReplayExportFormat::Json, ReplayExportFormat::Cbor, ReplayExportFormat::Csv] {
        let path = dir.path().join(format!("match.{}", export_extension(format)));
        write_export(&export, &path, format).expect("the export writes");
        assert!(path.is_file(), "{format:?} wrote no file");
    }

    assert!(!std::fs::read(dir.path().join("match.cbor")).expect("the CBOR exists").is_empty());
    let json: serde_json::Value =
        serde_json::from_slice(&std::fs::read(dir.path().join("match.json")).expect("the JSON exists"))
            .expect("the JSON parses back");
    assert!(json.get("metadata").is_some(), "the document keeps its metadata");
}

/// The panel with the sample battle, its chat open, in each appearance.
#[test]
#[ignore = "draws on the graphics device; run by hand to review the panel"]
fn the_replay_panel_renders_in_dark_and_light() {
    for (theme, name) in [(ThemeChoice::Dark, "replay-panel-dark"), (ThemeChoice::Light, "replay-panel-light")] {
        let mut model = sample_model();
        model.populate_personal_ratings(&fixture_personal_rating_data());
        model.battle_result = Some(BattleResult::Win(0));
        model.context = model_at_expected_values().context;
        model.chat = vec![
            chat_message(),
            ChatMessage {
                sender_relation: Some(Relation::new(2)),
                sender_name: "Enemy".to_string(),
                channel: ChatChannel::Global,
                message: "gl hf".to_string(),
                ..chat_message()
            },
        ];
        let Opened { mut window } = open(Opening {
            seed: Some(loaded(model, true)),
            theme: Some(theme),
            drawing: Some(Drawing::Device),
            size: Some(WindowSize { width: 1400.0, height: 900.0 }),
            table: Some(player_table_slot()),
            ..Opening::default()
        });
        let toggle = window.by_test_id("replay-chat-toggle").expect("the toggle is shown");
        window.click(toggle).expect("clickable");
        window.advance(Duration::from_millis(800));
        let path = crate::interaction_tests::save_shot(&mut window, name);
        println!("{}", path.display());
    }
}

/// The panel with its timeline open beside the table, in each appearance.
#[test]
#[ignore = "draws on the graphics device; run by hand to review the timeline"]
fn the_replay_timeline_renders_in_dark_and_light() {
    for (theme, name) in [(ThemeChoice::Dark, "replay-timeline-dark"), (ThemeChoice::Light, "replay-timeline-light")] {
        let cache = tempfile::tempdir().expect("a temporary directory");
        let dir = cache.path().to_string_lossy().into_owned();
        let mut model = sample_model();
        model.battle_result = Some(BattleResult::Win(0));
        let map = model.map.clone();
        SEED.with(|slot| *slot.borrow_mut() = Some(loaded(model, true)));
        let options = HeadlessOptions {
            drawing: Drawing::Device,
            ..HeadlessOptions::new(WindowSize { width: 1400.0, height: 900.0 })
        };
        let mut window = HeadlessWindow::open(options, move || {
            let path = PathBuf::from("battle.wowsreplay");
            let control = super::PanelControl::new(super::TabOpening::Asked);
            let source = TimelineSource { path: path.clone(), alts: Vec::new(), map: map.clone() };
            let (_, read) = counted_reads();
            control.timeline.read_for_test(source, read);
            let setup = PanelSetup { path, columns: ReplayColumn::ALL.to_vec(), personal_rating: None };
            let dir = dir.clone();
            view! {
                ShellHarness(theme = theme) {
                    CacheAt(dir = dir)
                    ReplayPanel(setup = setup, table = player_table_slot(), control = control)
                }
            }
        })
        .expect("the panel opens");
        window.advance(Duration::from_millis(600));
        let actions = window.by_test_id("replay-actions").expect("the menu is offered");
        window.click(actions).expect("clickable");
        window.advance(Duration::from_millis(300));
        let open = window.by_test_id("replay-timeline-open").expect("the menu offers the timeline");
        window.click(open).expect("clickable");
        crate::interaction_tests::settle_in_real_time(&mut window);
        println!("{}", crate::interaction_tests::save_shot(&mut window, name).display());
    }
}

/// A real replay's panel with the PR and MC columns, then each rating's hover open, written to
/// `target/zgui-shots`. Reads the replay named by `WT_SHOT_REPLAY`, the game data dumps under
/// `WT_SHOT_GAME_DATA` and the expected values in `WT_SHOT_EXPECTED_VALUES`.
#[test]
#[ignore = "reads a replay and game data from the machine and draws on the graphics device"]
fn a_real_replays_ratings_render_with_their_hovers() {
    let variable = |name: &str| std::env::var(name).unwrap_or_else(|_| panic!("{name} is set"));
    let replay = PathBuf::from(variable("WT_SHOT_REPLAY"));
    let cache = GameDataCache::without_install().with_cache_dir(&variable("WT_SHOT_GAME_DATA"));
    let mut table = PersonalRatingData::new();
    let bytes = std::fs::read(variable("WT_SHOT_EXPECTED_VALUES")).expect("the expected values read");
    table.load_from_bytes(&bytes).expect("the expected values parse");
    let table = Arc::new(table);
    let parsed = parse_replay(&replay, &cache, Some(&table)).expect("the replay parses");
    let seed = super::loaded_state(parsed, ReplayColumn::ALL.to_vec(), Some(Arc::clone(&table)));
    let self_row = seed.model.get_untracked().rows.iter().find(|row| row.is_self).cloned();
    let self_row = self_row.expect("the replay has a self row");
    assert!(self_row.match_contribution.is_some(), "the recording reached the battle's end");

    let Opened { mut window } = open(Opening {
        seed: Some(seed),
        theme: Some(ThemeChoice::Dark),
        drawing: Some(Drawing::Device),
        size: Some(WindowSize { width: 1700.0, height: 950.0 }),
        table: Some(player_table_slot()),
        ..Opening::default()
    });
    window.advance(Duration::from_millis(1500));
    println!("{}", crate::interaction_tests::save_shot(&mut window, "replay-table-ratings").display());

    let name = window.by_test_id(&format!("player-name-{}", self_row.db_id.raw())).expect("the name is drawn");
    let line = window.bounds(name).expect("the name has a box");
    let middle = line.origin.y.0 + line.size.height.0 / 2.0;
    for (column, shot) in
        [(ReplayColumn::MatchContribution, "replay-mc-hover"), (ReplayColumn::PersonalRating, "replay-pr-hover")]
    {
        let cell = window
            .all_by_attribute("data-column", column.storage_key())
            .into_iter()
            .find(|cell| {
                window
                    .bounds(*cell)
                    .is_some_and(|cell| cell.origin.y.0 <= middle && middle < cell.origin.y.0 + cell.size.height.0)
            })
            .expect("the self row has the cell");
        window.hover(cell).expect("the cell has a box");
        window.advance(Duration::from_millis(900));
        println!("{}", crate::interaction_tests::save_shot(&mut window, shot).display());
        window.hover_at(zgui::geom::Point::new(zgui::geom::DevicePx(1.0), zgui::geom::DevicePx(1.0)));
        window.advance(Duration::from_millis(400));
    }

    let tile = window.by_test_id(BI_TILE_ID).expect("the MC tile is shown");
    window.hover(tile).expect("the tile has a box");
    window.advance(Duration::from_millis(900));
    println!("{}", crate::interaction_tests::save_shot(&mut window, "replay-mc-tile-hover").display());
}

/// Results that land after the panel showed the battle without them reach the table's cells
/// without the reader pointing at any of them.
#[test]
fn results_that_land_later_fill_the_table() {
    let complete = sample_model();
    let received: Vec<String> = complete
        .rows
        .iter()
        .filter(|row| !row.should_hide_stats())
        .filter_map(|row| row.received_damage_text.clone())
        .collect();
    assert!(!received.is_empty(), "the sample's rows carry received damage");
    let mut pending = sample_model();
    for row in &mut pending.rows {
        row.received_damage = None;
        row.received_damage_text = None;
    }
    let control = super::PanelControl::new(super::TabOpening::Asked);
    let Opened { mut window } = open(Opening {
        seed: Some(loaded(pending, false)),
        size: Some(WindowSize { width: 1700.0, height: 950.0 }),
        table: Some(player_table_slot()),
        control: Some(control),
        ..Opening::default()
    });
    let shown = window.texts_by_class("wt-pt-text");
    assert!(!received.iter().any(|text| shown.contains(text)), "no received damage before the results");

    control.state.set(LoadState::Loaded(Rc::new(loaded(complete, true))));
    window.advance(Duration::from_millis(600));

    let shown = window.texts_by_class("wt-pt-text");
    let missing: Vec<&String> = received.iter().filter(|text| !shown.contains(text)).collect();
    assert!(missing.is_empty(), "the cells show the received damage the results brought: missing {missing:?}");
    assert!(window.by_test_id("replay-incomplete-results").is_none(), "the header drops its warning");
}

/// Lands a read, asked for with `cause`, that failed on the recording it had on trial.
#[component]
fn RefusedAlt(cause: ReparseCause, alts: RwSignal<Vec<PathBuf>, LocalStorage>) -> impl IntoView {
    let cx = ApplyCx {
        state: RwSignal::new_local(LoadState::Loaded(Rc::new(loaded(model_at_expected_values(), false)))),
        alts,
        trial: Some(PathBuf::from("alt.wowsreplay")),
        columns_now: StoredValue::new(ReplayColumn::ALL.to_vec()),
        rating_now: StoredValue::new(None),
        events: StoredValue::new_local(PanelEvents::default()),
        shell: Shell::current(),
        cause: Some(cause),
    };
    ASKED_AGAIN.set(apply_result(cx, Err(ReplayLoadError::Parse("not this battle".to_owned()))));
}

/// A refused recording is dropped and the battle read again without it, since the failed read
/// also answered the file change asked for alongside it.
#[test]
fn a_refused_recording_is_dropped_and_the_battle_read_again() {
    let alts = RwSignal::new_local(vec![PathBuf::from("alt.wowsreplay")]);
    let options = HeadlessOptions::new(WindowSize { width: 400.0, height: 300.0 });
    let _window = HeadlessWindow::open(options, move || {
        view! {
            ShellHarness(theme = ThemeChoice::Dark) {
                RefusedAlt(cause = ReparseCause::FileRewritten, alts = alts)
            }
        }
    })
    .expect("the harness opens");

    assert!(alts.get_untracked().is_empty(), "the refused recording is dropped");
    assert_eq!(ASKED_AGAIN.get(), Some(ReparseCause::FileRewritten), "the file change is read again");
}

/// Lands a failed read while another read waits behind it.
#[component]
fn SupersededRead() -> impl IntoView {
    let state = RwSignal::new_local(LoadState::Loaded(Rc::new(loaded(model_at_expected_values(), false))));
    let cx = ApplyCx {
        state,
        alts: RwSignal::new_local(Vec::new()),
        trial: None,
        columns_now: StoredValue::new(ReplayColumn::ALL.to_vec()),
        rating_now: StoredValue::new(None),
        events: StoredValue::new_local(PanelEvents::default()),
        shell: Shell::current(),
        cause: Some(ReparseCause::FileRewritten),
    };
    let queued = StoredValue::new(Some(ReparseCause::FileRewritten));
    let next = land_read(cx, queued, Err(ReplayLoadError::Parse("a half-written file".to_owned())));
    let shown = state.with_untracked(|state| matches!(state, LoadState::Loaded(_)));
    SUPERSEDED.with(|slot| *slot.borrow_mut() = Some((shown, next)));
}

/// A read the file changed under is dropped for the read queued behind it, so the panel keeps the
/// battle on screen rather than flashing the older read's answer.
#[test]
fn a_read_the_file_changed_under_gives_way_to_the_next() {
    let options = HeadlessOptions::new(WindowSize { width: 400.0, height: 300.0 });
    let _window = HeadlessWindow::open(options, move || {
        view! {
            ShellHarness(theme = ThemeChoice::Dark) {
                SupersededRead()
            }
        }
    })
    .expect("the harness opens");

    let (shown, next) = SUPERSEDED.with(|slot| slot.borrow_mut().take()).expect("the read landed");
    assert!(shown, "the battle stays on screen");
    assert_eq!(next, Some(ReparseCause::FileRewritten), "the queued read runs");
}

/// Two advantage changes, at 10 and 30 seconds.
fn two_events() -> wows_replay_insights::timeline::TimelineExtractionResult {
    use wows_replay_insights::timeline::TimelineEvent;
    use wows_replay_insights::timeline::TimelineEventKind;
    let events = [10.0, 30.0]
        .into_iter()
        .map(|seconds: f32| TimelineEvent {
            clock: wows_replays::types::ElapsedClock(seconds),
            kind: TimelineEventKind::AdvantageChanged { label: format!("at {seconds}"), is_friendly: true },
        })
        .collect();
    wows_replay_insights::timeline::TimelineExtractionResult {
        events,
        battle_start: wows_replays::types::GameClock(0.0),
        battle_end: None,
        viewer_team: None,
    }
}

/// The timeline of the battle read through `alts`, held in `state`, while `shown`, with names
/// shown as `names` says.
#[component]
fn TimelineHost(
    state: TimelineState,
    read: ReadEvents,
    shown: RwSignal<bool, LocalStorage>,
    alts: RwSignal<Vec<PathBuf>, LocalStorage>,
    names: RwSignal<NameDisplay, LocalStorage>,
) -> impl IntoView {
    move || {
        shown.get().then(|| {
            let source =
                TimelineSource { path: PathBuf::from("battle.wowsreplay"), alts: alts.get(), map: "Ocean".to_owned() };
            let names = names.get();
            AnyView::new(
                view! { TimelinePanel(state = state, source = source, read = Arc::clone(&read), names = names) },
            )
        })
    }
}

/// A timeline host and what drives it.
struct HostedTimeline {
    window: HeadlessWindow,
    state: TimelineState,
    shown: RwSignal<bool, LocalStorage>,
    alts: RwSignal<Vec<PathBuf>, LocalStorage>,
    names: RwSignal<NameDisplay, LocalStorage>,
}

fn host_timeline(read: ReadEvents) -> HostedTimeline {
    let shown = RwSignal::new_local(true);
    let alts = RwSignal::new_local(Vec::new());
    let names = RwSignal::new_local(NameDisplay::Real);
    let made = Rc::new(Cell::new(None));
    let kept = Rc::clone(&made);
    let options = HeadlessOptions::new(WindowSize { width: 600.0, height: 700.0 });
    let window = HeadlessWindow::open(options, move || {
        let read = Arc::clone(&read);
        let state = TimelineState::new();
        kept.set(Some(state));
        view! {
            ShellHarness(theme = ThemeChoice::Dark) {
                TimelineHost(state = state, read = read, shown = shown, alts = alts, names = names)
            }
        }
    })
    .expect("the harness opens");
    let state = made.take().expect("the harness made the timeline");

    HostedTimeline { window, state, shown, alts, names }
}

/// Counts the reads of a battle, each answering with [`two_events`].
fn counted_reads() -> (Arc<AtomicUsize>, ReadEvents) {
    let reads = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&reads);
    let read: ReadEvents = Arc::new(move |_: &TimelineSource| {
        counted.fetch_add(1, Ordering::SeqCst);
        Ok(two_events())
    });

    (reads, read)
}

/// A timeline that failed to read says why and reads again on Retry; a click on an event then
/// copies it.
#[test]
fn the_timeline_retries_a_failed_read_and_copies_an_event() {
    let reads = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&reads);
    let read: ReadEvents = Arc::new(move |_: &TimelineSource| match counted.fetch_add(1, Ordering::SeqCst) {
        0 => Err("not this time".to_owned()),
        _ => Ok(two_events()),
    });
    let HostedTimeline { mut window, .. } = host_timeline(read);
    crate::interaction_tests::settle_in_real_time(&mut window);

    let failed = window.texts_by_class("wt-replay-timeline__failed").concat();
    assert!(failed.contains("not this time"), "the timeline says why it read nothing: {failed:?}");
    let retry = window.by_test_id("replay-timeline-retry").expect("a failed read offers to try again");
    window.click(retry).expect("clickable");
    crate::interaction_tests::settle_in_real_time(&mut window);

    assert_eq!(reads.load(Ordering::SeqCst), 2, "Retry reads the battle again");
    assert!(window.by_test_id("replay-timeline-save").is_some(), "the events can be saved");
    let row = window.by_test_id("replay-timeline-row-1").expect("the second event is listed");
    window.click(row).expect("clickable");
    window.advance(Duration::from_millis(300));
    let toasts = window.texts_by_class("lui-toasts").concat();
    assert!(toasts.contains(&t!("ui-replay-timeline_event_copied").into_owned()), "{toasts:?}");
}

/// A filter set while the events are still being read holds once they land.
#[test]
fn a_filter_set_during_the_read_holds_once_the_events_land() {
    let (release, released) = std::sync::mpsc::channel::<()>();
    let released = std::sync::Mutex::new(released);
    let read: ReadEvents = Arc::new(move |_: &TimelineSource| {
        released.lock().expect("unpoisoned").recv().map_err(|err| err.to_string())?;
        Ok(two_events())
    });
    let HostedTimeline { mut window, .. } = host_timeline(read);
    window.advance(Duration::from_millis(300));

    let none = window.by_test_id("replay-timeline-none").expect("the filter is offered while reading");
    window.click(none).expect("clickable");
    release.send(()).expect("the read is waiting");
    crate::interaction_tests::settle_in_real_time(&mut window);

    assert!(window.by_test_id("replay-timeline-row-0").is_none(), "no kind is shown, as the reader chose");
    let all = window.by_test_id("replay-timeline-all").expect("offered");
    window.click(all).expect("clickable");
    window.advance(Duration::from_millis(300));
    assert!(window.by_test_id("replay-timeline-row-0").is_some(), "the events had landed");
}

/// A timeline opened again shows the events read before, under the filter left on them; another
/// recording merged in reads them again, still filtered.
#[test]
fn a_reopened_timeline_keeps_its_events_and_filter() {
    let (reads, read) = counted_reads();
    let HostedTimeline { mut window, shown, alts, .. } = host_timeline(read);
    crate::interaction_tests::settle_in_real_time(&mut window);
    let none = window.by_test_id("replay-timeline-none").expect("the filter is offered");
    window.click(none).expect("clickable");
    window.advance(Duration::from_millis(300));

    shown.set(false);
    window.advance(Duration::from_millis(300));
    assert!(window.by_test_id("replay-timeline").is_none(), "the timeline is closed");
    shown.set(true);
    crate::interaction_tests::settle_in_real_time(&mut window);

    assert_eq!(reads.load(Ordering::SeqCst), 1, "the battle is not read again");
    assert!(window.by_test_id("replay-timeline-row-0").is_none(), "the filter is kept");

    alts.set(vec![PathBuf::from("alt.wowsreplay")]);
    crate::interaction_tests::settle_in_real_time(&mut window);
    assert_eq!(reads.load(Ordering::SeqCst), 2, "a merged recording reads the battle again");
    assert!(window.by_test_id("replay-timeline-row-0").is_none(), "under the same filter");
    let all = window.by_test_id("replay-timeline-all").expect("offered");
    window.click(all).expect("clickable");
    window.advance(Duration::from_millis(300));
    assert!(window.by_test_id("replay-timeline-row-0").is_some(), "the events were read");
}

/// Anonymized names hide every player a row names, the support drop's recipient too, and showing
/// real names again needs no second read.
#[test]
fn the_timeline_follows_the_name_display() {
    use wows_replay_insights::timeline::TimelineEvent;
    use wows_replay_insights::timeline::TimelineEventKind;

    let reads = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&reads);
    let read: ReadEvents = Arc::new(move |_: &TimelineSource| {
        counted.fetch_add(1, Ordering::SeqCst);
        let mut read = two_events();
        read.events.push(TimelineEvent {
            clock: wows_replays::types::ElapsedClock(40.0),
            kind: TimelineEventKind::SupportConsumableUsed {
                ship_name: "New Jersey".to_owned(),
                player_name: "caster_tv".to_owned(),
                team: TeamId::new(0),
                consumable_name: "Main Battery Support".to_owned(),
                target_ship_name: "Des Moines".to_owned(),
                target_player_name: "receiver_tv".to_owned(),
            },
        });
        Ok(read)
    });
    let HostedTimeline { mut window, state, names, .. } = host_timeline(read);
    crate::interaction_tests::settle_in_real_time(&mut window);
    assert!(state.listed_text().contains("caster_tv"), "real names show by default");

    names.set(NameDisplay::Pseudonym);
    crate::interaction_tests::settle_in_real_time(&mut window);
    let listed = state.listed_text();
    assert!(!listed.contains("caster_tv") && !listed.contains("receiver_tv"), "{listed}");
    assert!(listed.contains(&wows_core::pseudonym::player_name("receiver_tv")), "{listed}");

    names.set(NameDisplay::Real);
    crate::interaction_tests::settle_in_real_time(&mut window);
    assert!(state.listed_text().contains("receiver_tv"), "the real names come back");
    assert_eq!(reads.load(Ordering::SeqCst), 1, "the battle is read once");
}

/// Points the game data cache at `dir`, with no install, so the panel offers what reads through it.
#[component]
fn CacheAt(dir: String) -> impl IntoView {
    crate::services::Services::current().game_data.adopt(crate::services::GameDataRequest {
        wows_dir: None,
        cache_dir: dir,
        locale: None,
        auto_dump: false,
    });
}

/// The Actions menu opens the timeline beside the table, which stays in use.
#[test]
fn the_actions_menu_opens_the_timeline_beside_the_table() {
    let cache = tempfile::tempdir().expect("a temporary directory");
    let dir = cache.path().to_string_lossy().into_owned();
    SEED.with(|slot| *slot.borrow_mut() = Some(loaded(model_at_expected_values(), true)));
    let options = HeadlessOptions::new(WindowSize { width: 1100.0, height: 700.0 });
    let mut window = HeadlessWindow::open(options, move || {
        let setup = PanelSetup {
            path: PathBuf::from("battle.wowsreplay"),
            columns: ReplayColumn::ALL.to_vec(),
            personal_rating: None,
        };
        let dir = dir.clone();
        view! {
            ShellHarness(theme = ThemeChoice::Dark) {
                CacheAt(dir = dir)
                ReplayPanel(setup = setup, table = fake_table())
            }
        }
    })
    .expect("the panel opens");
    window.advance(Duration::from_millis(600));

    let actions = window.by_test_id("replay-actions").expect("the menu is offered");
    window.click(actions).expect("clickable");
    window.advance(Duration::from_millis(300));
    let open = window.by_test_id("replay-timeline-open").expect("the menu offers the timeline");
    window.click(open).expect("clickable");
    window.advance(Duration::from_millis(600));

    assert!(window.by_test_id("replay-timeline").is_some(), "the timeline opens in the side panel");
    let raw = window.by_test_id("fake-raw").expect("the table is still shown");
    window.click(raw).expect("and takes clicks");
    window.advance(Duration::from_millis(600));
    let titles = window.texts_by_class("wt-rp-side__title");
    assert!(
        titles.contains(&t!("ui-replay-debug-player_metadata").into_owned()),
        "the table's row opened its metadata: {titles:?}"
    );
}

/// Takes `wows_dir` as the app's game directory, without saving it.
#[component]
fn InstallAt(wows_dir: String) -> impl IntoView {
    crate::services::Services::current().settings.adopt_unsaved(StartupSettings { wows_dir, ..test_settings() });
}

/// Takes the app's settings with the chat folded or not, without saving them, and hands them out.
#[component]
fn ChatFoldedAt(chat_collapsed: bool, kept: Rc<Cell<Option<crate::services::Services>>>) -> impl IntoView {
    let services = crate::services::Services::current();
    let mut adopted = test_settings();
    adopted.replay.chat_collapsed = chat_collapsed;
    services.settings.adopt_unsaved(adopted);
    kept.set(Some(services));
}

/// The shell's dialogs, which [`ShellHarness`] does not host.
#[component]
fn ShellDialogs() -> impl IntoView {
    view! { DialogHost(dialogs = Shell::current().dialogs) }
}

fn open_actions_menu(window: &mut HeadlessWindow) {
    let actions = window.by_test_id("replay-actions").expect("the menu is offered");
    window.click(actions).expect("clickable");
    window.advance(Duration::from_millis(300));
}

/// The Actions menu saves the whole chat to the file picked and copies it, saying so each time.
#[test]
fn the_actions_menu_saves_and_copies_the_chat() {
    let mut model = model_at_expected_values();
    model.chat = vec![chat_message(), ChatMessage { message: "gg".to_string(), ..chat_message() }];
    let log = "Ally (Team): push B\nAlly (Team): gg";
    let seed = loaded(model, true);
    let file_name = format!("{} - Game Chat.txt", seed.title);
    let Opened { mut window } = open(Opening { seed: Some(seed), ..Opening::default() });
    let dir = tempfile::tempdir().expect("a temporary directory");
    let path = dir.path().join("chat.txt");

    open_actions_menu(&mut window);
    let save = window.by_test_id("replay-save-chat").expect("the menu offers to save the chat");
    wows_toolkit_services::dialog::take_asked();
    wows_toolkit_services::dialog::pick_next(path.clone());
    window.click(save).expect("clickable");
    crate::interaction_tests::settle_in_real_time(&mut window);
    assert_eq!(
        wows_toolkit_services::dialog::take_asked(),
        [wows_toolkit_services::dialog::Asked::Save { file_name }],
        "the dialog suggests the battle's name"
    );
    assert_eq!(std::fs::read_to_string(&path).expect("the chat is written"), log);
    let toasts = window.texts_by_class("lui-toasts").concat();
    let saved = t!("ui-replay-chat_saved", path = path.display().to_string()).into_owned();
    assert!(toasts.contains(&saved), "{toasts:?}");

    open_actions_menu(&mut window);
    let copy = window.by_test_id("replay-copy-chat").expect("the menu offers to copy the chat");
    window.click(copy).expect("clickable");
    window.advance(Duration::from_millis(300));
    assert_eq!(window.clipboard_text().as_deref(), Some(log));
    let toasts = window.texts_by_class("lui-toasts").concat();
    assert!(toasts.contains(&t!("ui-replay-chat_copied").into_owned()), "{toasts:?}");
}

/// A replay without chat offers both chat entries turned off.
#[test]
fn the_actions_menu_turns_off_its_chat_entries_without_chat() {
    let Opened { mut window } =
        open(Opening { seed: Some(loaded(model_at_expected_values(), true)), ..Opening::default() });
    open_actions_menu(&mut window);

    for id in ["replay-save-chat", "replay-copy-chat"] {
        let item = window.by_test_id(id).unwrap_or_else(|| panic!("{id} is listed"));
        assert!(window.a11y(item).is_some_and(|state| state.disabled), "{id} has nothing to act on");
    }
}

/// Without a game install the menu offers Open in Game turned off, and says why.
#[test]
fn open_in_game_says_why_it_is_off_without_an_install() {
    let Opened { mut window } =
        open(Opening { seed: Some(loaded(model_at_expected_values(), true)), ..Opening::default() });
    open_actions_menu(&mut window);

    let item = window.by_test_id("replay-open-in-game").expect("the menu offers Open in Game");
    assert!(window.a11y(item).is_some_and(|state| state.disabled), "no install, no launch");
    assert!(window.by_test_id("replay-open-in-game-unavailable").is_some(), "the menu says why");
    assert!(window.by_label(&t!("ui-messages-wows_dir_not_set")).is_some());
}

/// With a game directory Open in Game asks first, then says why the game did not start.
#[test]
fn open_in_game_asks_first_and_reports_a_game_that_did_not_start() {
    let install = tempfile::tempdir().expect("a temporary directory");
    let wows_dir = install.path().to_string_lossy().into_owned();
    SEED.with(|slot| *slot.borrow_mut() = Some(loaded(model_at_expected_values(), true)));
    let options = HeadlessOptions::new(WindowSize { width: 1100.0, height: 700.0 });
    let mut window = HeadlessWindow::open(options, move || {
        let setup = PanelSetup {
            path: PathBuf::from("battle.wowsreplay"),
            columns: ReplayColumn::ALL.to_vec(),
            personal_rating: None,
        };
        let wows_dir = wows_dir.clone();
        view! {
            ShellHarness(theme = ThemeChoice::Dark) {
                InstallAt(wows_dir = wows_dir)
                ReplayPanel(setup = setup, table = fake_table())
                ShellDialogs()
            }
        }
    })
    .expect("the panel opens");
    window.advance(Duration::from_millis(600));
    open_actions_menu(&mut window);

    let item = window.by_test_id("replay-open-in-game").expect("the menu offers Open in Game");
    assert!(window.a11y(item).is_some_and(|state| !state.disabled), "an install can be asked to play");
    assert!(window.by_test_id("replay-open-in-game-unavailable").is_none());
    window.click(item).expect("clickable");
    window.advance(Duration::from_millis(300));
    let yes = window.by_role_and_label(Role::Button, &t!("ui-buttons-yes")).expect("Open in Game asks first");
    window.click(yes).expect("the confirmation has a button");
    window.advance(Duration::from_millis(300));

    let missing = NativeReplayError::ExeMissing { path: install.path().join("WorldOfWarships.exe") };
    let toasts = window.texts_by_class("lui-toasts").concat();
    assert!(toasts.contains(&missing.to_string()), "the failure is said: {toasts:?}");
    assert!(window.by_test_id("replay-controls").is_none(), "the controls wait for a game that started");
}

#[test]
fn a_saved_timeline_ends_every_line_and_a_picked_event_reads_alone() {
    let read = two_events();
    let events = wows_toolkit_replay_data::replay_render::timeline::BattleEvents::from_read(
        read.events,
        read.viewer_team,
        std::collections::HashMap::new(),
    );
    let saved = events.save_text();
    assert_eq!(saved.lines().count(), 2);
    assert!(saved.ends_with('\n'));
    assert_eq!(events.event_text(1).as_deref(), saved.lines().nth(1));
    assert_eq!(events.event_text(2), None);
}

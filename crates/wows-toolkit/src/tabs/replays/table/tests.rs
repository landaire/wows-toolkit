use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use landaire_ui::Appearance;
use landaire_ui::MotionPreference;
use landaire_ui::Scheme;
use landaire_ui::ThemeRootProps;
use landaire_ui::ToastHostProps;
use landaire_ui::test_support::Drawing;
use landaire_ui::test_support::Element;
use landaire_ui::test_support::HeadlessOptions;
use landaire_ui::test_support::HeadlessWindow;
use landaire_ui::test_support::WindowSize;
use wows_replay_insights::battle_report::ConnectionEvent;
use wows_replay_insights::battle_report::ConnectionNote;
use wows_replay_insights::battle_report::DamageInteraction;
use wows_replay_insights::battle_report::Kill;
use wows_replay_insights::match_contribution::FactorScore;
use wows_replay_insights::match_contribution::MatchContributionComponents;
use wows_replay_insights::match_contribution::MatchContributionFactor;
use wows_replay_insights::match_contribution::MatchContributionInputs;
use wows_replay_insights::match_contribution::MatchContributionResult;
use wows_replay_insights::match_contribution::MatchContributionVersion;
use wows_replay_insights::match_contribution::Ratio;
use wows_replay_insights::match_contribution::Share;
use wows_replay_insights::match_contribution::TankingRatios;
use wows_replay_insights::match_contribution::TeamDamageShare;
use wows_replay_insights::personal_rating::PersonalRatingCategory;
use wows_replay_insights::personal_rating::rate_single_battle;
use wows_replays::analyzer::battle_controller::ConnectionChangeKind;
use wows_replays::analyzer::decoder::DeathCause;
use wows_replays::types::AccountId;
use wows_replays::types::EntityId;
use wows_toolkit_config::index::rows::TwitchHistory;
use wows_toolkit_config::index::rows::TwitchLogin;
use wows_toolkit_replay_data::columns::StoredArrangement;
use wows_toolkit_replay_data::damage_mix::DamageKind;
use wows_toolkit_replay_data::damage_mix::DamageLine;
use wows_toolkit_replay_data::sample::sample_model;
use wows_toolkit_replay_data::test_support::FIXTURE_PR_SHIP_ID;
use wows_toolkit_replay_data::test_support::fixture_personal_rating_data;
use wows_toolkit_viewmodel::rating_breakdown::RatingBreakdown;
use wows_toolkit_viewmodel::replay_sort::SortColumn;
use wows_toolkit_viewmodel::settings::ThemeChoice;
use wows_toolkit_viewmodel::settings::ZoomFactor;
use wows_toolkit_viewmodel::twitch::SniperCandidate;
use wowsunpack::game_params::provider::GameMetadataProvider;
use wowsunpack::game_params::types::Species;
use wowsunpack::recognized::Recognized;
use zgui::geom::Css;
use zgui::geom::CssPx;
use zgui::geom::Device;
use zgui::geom::DevicePx;
use zgui::geom::Point;
use zgui::geom::Rect;
use zgui::geom::Size;
use zgui::reactive::Signal;
use zgui::reactive::provide_local_context;
use zgui::vocab::Modifiers;
use zgui::vocab::NamedKey;
use zgui::vocab::Role;
use zgui_image::ImageBytes;

use super::*;
use crate::services::saved_for_test;
use crate::tabs::replays::panel::expanded::SHARE_MODE;
use crate::theme::SemanticTokensProps;

/// Rows tall enough to hold the sample's players in one view.
const SIZE: WindowSize = WindowSize { width: 1280.0, height: 720.0 };

thread_local! {
    /// The open rows of the table built last on this thread.
    pub(super) static EXPANDED: Cell<Option<RwSignal<HashSet<RowId>, LocalStorage>>> = const { Cell::new(None) };
    /// The selected rows of the table built last on this thread.
    pub(super) static SELECTION: Cell<Option<RwSignal<Selection<RowId>, LocalStorage>>> = const { Cell::new(None) };
    /// The game art of the table built last on this thread.
    pub(super) static ART: Cell<Option<GameArt>> = const { Cell::new(None) };
    /// The services of the table built last on this thread.
    static SERVICES: Cell<Option<Services>> = const { Cell::new(None) };
    /// The model of the table built last on this thread.
    static MODEL: Cell<Option<RwSignal<Rc<ReplayReportModel>, LocalStorage>>> = const { Cell::new(None) };
}

/// The table over `model`, as the Replays tab holds it. With `with_detail`, each open row's detail
/// is a box naming the player and the third column drawn. With `saved_sort`, the settings are
/// read and hold that sort. With `height`, the table is held to that many pixels and scrolls.
#[component]
fn Harness(
    scheme: Scheme,
    model: Rc<ReplayReportModel>,
    with_detail: bool,
    #[prop(optional)] saved_sort: Option<SortOrder>,
    #[prop(optional)] height: Option<f32>,
    #[prop(default = MotionPreference::Full)] motion: MotionPreference,
    /// The build the battle was read through.
    #[prop(optional)]
    battle_build: Option<Arc<LoadedGameData>>,
) -> impl IntoView {
    let services = Services::provide(None);
    if let Some(replay_sort) = saved_sort {
        services.settings.adopt_unsaved(wows_toolkit_services::settings::StartupSettings {
            replay_sort,
            ..crate::shell::settings::tests::test_settings()
        });
    }
    SERVICES.with(|slot| slot.set(Some(services)));
    let model = RwSignal::new_local(model);
    MODEL.with(|slot| slot.set(Some(model)));
    let theme = match scheme {
        Scheme::Light => ThemeChoice::Light,
        _ => ThemeChoice::Dark,
    };
    provide_local_context(crate::shell::Appearance {
        theme: RwSignal::new_local(theme),
        theme_preview: RwSignal::new_local(None),
        zoom: RwSignal::new_local(ZoomFactor::DEFAULT),
        motion: RwSignal::new_local(motion),
    });
    let debug = Signal::stored_local(false);
    // Built inside the theme root, under its context.
    let table = move || {
        if !with_detail {
            let battle_build = battle_build.clone();
            return AnyView::new(view! { PlayerTable(model = model, debug = debug, battle_build = battle_build) });
        }
        let detail: PlayerDetail = Rc::new(|cx: PlayerDetailCx| {
            if !matches!(cx.column, ReplayColumn::Name | ReplayColumn::Kills) {
                return None;
            }
            let id = format!("detail-{}-{}", cx.row.db_id.raw(), cx.column.storage_key());
            let name = cx.row.display_name.clone();
            Some(AnyView::new(view! { box(attr:data-testid = id, style:padding = "8px") {{name}} }))
        });
        let battle_build = battle_build.clone();
        AnyView::new(view! { PlayerTable(model = model, debug = debug, detail = detail, battle_build = battle_build) })
    };
    let held = move || match height {
        Some(height) => {
            let table = table.clone();
            AnyView::new(view! {
                box(style = format!("display: flex; flex-direction: column; height: {height}px")) {{table}}
            })
        }
        None => table(),
    };

    view! {
        ThemeRoot(choice = Signal::stored_local(landaire_ui::ThemeChoice::Fixed(scheme))) {
            SemanticTokens(choice = Signal::stored_local(theme))
            ToastHost {
                {held}
            }
        }
    }
}

/// `model` with each player's dealt and received damage split by type, so the damage cells draw
/// their bands.
fn split_damage(mut model: ReplayReportModel) -> ReplayReportModel {
    let split = |total: u64| {
        vec![
            DamageLine { kind: DamageKind::Ap, label: "AP", amount: total / 2 },
            DamageLine { kind: DamageKind::He, label: "HE", amount: total / 4 },
            DamageLine { kind: DamageKind::Fire, label: "Fire", amount: total - total / 2 - total / 4 },
        ]
    };
    for row in &mut model.rows {
        row.actual_damage_by_type = row.actual_damage.map(split);
        row.received_damage_by_type = row.received_damage.map(split);
    }

    model
}

fn open_table(drawing: Drawing, scheme: Scheme) -> (HeadlessWindow, RwSignal<HashSet<RowId>, LocalStorage>) {
    open_table_over(drawing, scheme, split_damage(sample_model()), true)
}

fn open_table_over(
    drawing: Drawing,
    scheme: Scheme,
    model: ReplayReportModel,
    with_detail: bool,
) -> (HeadlessWindow, RwSignal<HashSet<RowId>, LocalStorage>) {
    let model = Rc::new(model);
    let options = HeadlessOptions { drawing, desktop: Some(Appearance::Dark), ..HeadlessOptions::new(SIZE) };
    let mut window = HeadlessWindow::open(options, move || {
        view! { Harness(scheme = scheme, model = Rc::clone(&model), with_detail = with_detail) }
    })
    .expect("the table opens headlessly");
    window.advance(Duration::from_millis(300));
    let expanded = EXPANDED.with(Cell::take).expect("the table was built");

    (window, expanded)
}

/// The vertical place of each player's row, top to bottom.
fn row_order(window: &HeadlessWindow) -> Vec<i64> {
    let model = sample_model();
    let mut placed: Vec<(f32, i64)> = model
        .rows
        .iter()
        .filter_map(|row| {
            let id = row.db_id.raw();
            let cell = window.by_test_id(&format!("player-name-{id}"))?;
            Some((window.bounds(cell)?.origin.y.0, id))
        })
        .collect();
    placed.sort_by(|a, b| a.0.total_cmp(&b.0));

    placed.into_iter().map(|(_, id)| id).collect()
}

fn expected_order(order: SortOrder) -> Vec<i64> {
    let mut model = sample_model();
    sort_rows(&mut model.rows, model.self_team, order, false);

    model.rows.iter().map(|row| row.db_id.raw()).collect()
}

/// The row of the sample's player `db_id`.
fn sample_row(db_id: i64) -> RowId {
    let position = sample_model().rows.iter().position(|row| row.db_id.raw() == db_id);

    RowId(position.expect("the sample has the player"))
}

/// The cell in `column` on the line `element` is drawn on.
fn cell_on_line_of(window: &HeadlessWindow, element: Element, column: ReplayColumn) -> Element {
    let line = window.bounds(element).expect("the element has a box");
    let middle = line.origin.y.0 + line.size.height.0 / 2.0;
    window
        .all_by_attribute("data-column", column.storage_key())
        .into_iter()
        .find(|cell| {
            window
                .bounds(*cell)
                .is_some_and(|cell| cell.origin.y.0 <= middle && middle < cell.origin.y.0 + cell.size.height.0)
        })
        .expect("the line has the cell")
}

/// The damage-mix bar in `column` on player `id`'s line.
fn damage_bar_element(window: &HeadlessWindow, id: i64, column: ReplayColumn) -> Option<Element> {
    let name = window.by_test_id(&format!("player-name-{id}")).expect("the player's name is drawn");
    let cell = cell_on_line_of(window, name, column);
    let cell = window.bounds(cell).expect("the damage cell has a box");
    window
        .all_by_class("wt-pt-mix")
        .into_iter()
        .find(|bar| window.bounds(*bar).is_some_and(|bar| cell.contains(bar.origin)))
}

fn damage_bar(window: &HeadlessWindow, id: i64, column: ReplayColumn) -> Rect<DevicePx, Device> {
    let bar = damage_bar_element(window, id, column).expect("the damage cell has a mix bar");
    window.bounds(bar).expect("the damage bar has a box")
}

#[test]
fn damage_bars_scale_to_the_largest_figure_on_the_players_team() {
    let (window, _) = open_table(Drawing::Recorded, Scheme::Dark);

    for column in [ReplayColumn::ActualDamage, ReplayColumn::ReceivedDamage] {
        let greatest = damage_bar(&window, 2, column).size.width.0;
        let smaller = damage_bar(&window, 4, column).size.width.0;
        let expected = greatest * 61_200.0 / 112_300.0;

        assert!((smaller - expected).abs() < 1.0, "{column:?}: {smaller} is scaled against {greatest}");
    }
}

#[test]
fn replay_settings_toggle_each_damage_bar_and_the_nation_flags() {
    let mut model = split_damage(sample_model());
    model.rows[0].ship_nation = Some("usa".to_owned());
    let (mut window, _) = open_table_over(Drawing::Recorded, Scheme::Dark, model, true);
    let art = ART.with(Cell::take).expect("the table exposed its art");
    art.insert_for_test(
        crate::game_art::ArtKey::NationFlag("usa".to_owned()),
        crate::game_art::Art::Raster(ImageBytes::new(vec![0])),
    );
    let services = SERVICES.with(Cell::take).expect("the harness ran");
    services.settings.adopt_unsaved(crate::shell::settings::tests::test_settings());
    window.advance(Duration::from_millis(100));

    assert!(damage_bar_element(&window, 1, ReplayColumn::ActualDamage).is_some());
    assert!(damage_bar_element(&window, 1, ReplayColumn::ReceivedDamage).is_some());
    assert!(window.by_class("wt-pt-flag").is_some());

    services.settings.edit(wows_toolkit_viewmodel::settings::keys::REPLAY_SETTINGS, |settings| {
        settings.replay.show_damage_dealt_bar = false;
        settings.replay.clone()
    });
    window.advance(Duration::from_millis(100));
    assert!(damage_bar_element(&window, 1, ReplayColumn::ActualDamage).is_none());
    assert!(damage_bar_element(&window, 1, ReplayColumn::ReceivedDamage).is_some());
    assert!(window.by_class("wt-pt-flag").is_some());

    services.settings.edit(wows_toolkit_viewmodel::settings::keys::REPLAY_SETTINGS, |settings| {
        settings.replay.show_damage_received_bar = false;
        settings.replay.show_nation_flags = false;
        settings.replay.clone()
    });
    window.advance(Duration::from_millis(100));
    assert!(damage_bar_element(&window, 1, ReplayColumn::ReceivedDamage).is_none());
    assert!(window.by_class("wt-pt-flag").is_none());
}

/// An old battle's class icons come from the build it was read through, before the newest build
/// is loaded.
#[test]
fn a_battles_class_icons_come_from_the_build_it_was_read_through() {
    let model = Rc::new(sample_model());
    let mut species: Vec<Species> = Vec::new();
    for row in &model.rows {
        if !species.contains(&row.ship_class) {
            species.push(row.ship_class);
        }
    }
    let icons: Vec<(Species, &str)> =
        species.iter().map(|species| (*species, crate::game_art::testing::UPRIGHT)).collect();
    let provider = GameMetadataProvider::from_params_no_specs(Vec::new()).expect("an empty provider builds");
    let battle_build = Arc::new(LoadedGameData::for_test(provider, crate::game_art::testing::class_icons(&icons), 1));
    let options = HeadlessOptions::new(SIZE);
    let mut window = HeadlessWindow::open(options, move || {
        let battle_build = Arc::clone(&battle_build);
        view! {
            Harness(scheme = Scheme::Dark, model = Rc::clone(&model), with_detail = false, battle_build = battle_build)
        }
    })
    .expect("the table opens headlessly");
    crate::interaction_tests::settle_in_real_time(&mut window);

    let rows = sample_model().rows.len();
    assert_eq!(window.all_by_class("wt-pt-class").len(), rows, "every row draws its class icon");
}

#[test]
fn bots_sharing_an_account_each_keep_their_own_row() {
    let mut model = sample_model();
    let bots = ["Bot_Alpha", "Bot_Bravo", "Bot_Charlie"];
    let enemies = model.rows.iter_mut().filter(|row| row.team_id != model.self_team);
    for (row, name) in enemies.zip(bots) {
        row.db_id = AccountId(0);
        row.is_bot = true;
        name.clone_into(&mut row.display_name);
    }
    let (mut window, expanded) = open_table_over(Drawing::Recorded, Scheme::Dark, model, true);
    let names = window.texts_by_class("wt-pt-text");
    for bot in bots {
        assert_eq!(names.iter().filter(|name| *name == bot).count(), 1, "{bot} has a row of its own");
    }

    let bravo = window.by_label("Bot_Bravo").expect("the bot's name is drawn");
    let kills = cell_on_line_of(&window, bravo, ReplayColumn::Kills);
    double_click_beside_text(&mut window, kills);
    window.advance(Duration::from_millis(400));
    assert_eq!(expanded.with_untracked(HashSet::len), 1, "only the bot pressed opens");
    assert_eq!(window.all_by_attribute("data-testid", "detail-0-name").len(), 1, "one detail is drawn");

    let bravo = window.by_label("Bot_Bravo").expect("the bot's name is drawn");
    window.right_click(bravo).expect("the name takes a right click");
    window.advance(Duration::from_millis(300));
    let heading = window.by_test_id("player-menu-name").expect("the menu names its player");
    let named = window.a11y(heading).and_then(|state| state.label);
    assert_eq!(named.as_deref(), Some("Bot_Bravo"), "the menu is the pressed bot's");
    let copy_cell = t!("ui-replay-context-copy_cell").into_owned();
    assert!(window.by_role_and_label(Role::MenuItem, &copy_cell).is_some(), "the pressed cell is the bot's");
}

#[test]
fn a_press_on_a_header_sorts_by_it_descending_first_then_ascending() {
    let (mut window, _) = open_table(Drawing::Recorded, Scheme::Dark);
    assert_eq!(row_order(&window), expected_order(SortOrder::default()), "the table opens sorted by ship class");

    let kills = ReplayColumn::Kills.label();
    let header = window.by_role_and_label(Role::ColumnHeader, &kills).expect("the Kills header is drawn");
    window.click(header).expect("the header takes a click");
    window.advance(Duration::from_millis(300));
    assert_eq!(row_order(&window), expected_order(SortOrder::Desc(SortColumn::Kills)));

    let header = window.by_role_and_label(Role::ColumnHeader, &kills).expect("the Kills header is drawn");
    window.click(header).expect("the header takes a click");
    window.advance(Duration::from_millis(300));
    assert_eq!(row_order(&window), expected_order(SortOrder::Asc(SortColumn::Kills)));
}

#[test]
fn the_sort_opens_as_saved_and_a_press_saves_it_for_every_table() {
    let model = Rc::new(split_damage(sample_model()));
    let options = HeadlessOptions { desktop: Some(Appearance::Dark), ..HeadlessOptions::new(SIZE) };
    let mut window = HeadlessWindow::open(options, move || {
        view! {
            Harness(
                scheme = Scheme::Dark,
                model = Rc::clone(&model),
                with_detail = false,
                saved_sort = SortOrder::Desc(SortColumn::Kills)
            )
        }
    })
    .expect("the table opens headlessly");
    window.advance(Duration::from_millis(300));
    assert_eq!(row_order(&window), expected_order(SortOrder::Desc(SortColumn::Kills)), "the saved sort holds");

    let kills = ReplayColumn::Kills.label();
    let header = window.by_role_and_label(Role::ColumnHeader, &kills).expect("the Kills header is drawn");
    window.click(header).expect("the header takes a click");
    window.advance(Duration::from_millis(300));

    assert_eq!(row_order(&window), expected_order(SortOrder::Asc(SortColumn::Kills)));
    let saved = saved_for_test();
    let (_, json) = saved.iter().rev().find(|(key, _)| *key == keys::REPLAY_SORT).expect("the sort is saved");
    assert_eq!(json, r#"{"Asc":"Kills"}"#, "saved in the form the egui app reads");
    let services = SERVICES.with(Cell::take).expect("the harness ran");
    let shared = services.settings.read_untracked(|settings| settings.replay_sort);
    assert_eq!(shared, Some(SortOrder::Asc(SortColumn::Kills)), "a table opened next starts from it");
}

/// The Kills cell on player `id`'s line.
pub(crate) fn kills_cell(window: &HeadlessWindow, id: i64) -> Element {
    let name = window.by_test_id(&format!("player-name-{id}")).expect("the player's name is drawn");
    let line = window.bounds(name).expect("the name has a box");
    let middle = line.origin.y.0 + line.size.height.0 / 2.0;
    let on_line = |cell: &Element| {
        window
            .bounds(*cell)
            .is_some_and(|cell| cell.origin.y.0 <= middle && middle < cell.origin.y.0 + cell.size.height.0)
    };
    window
        .all_by_attribute("data-column", ReplayColumn::Kills.storage_key())
        .into_iter()
        .find(on_line)
        .expect("the player's line has a Kills cell")
}

/// Double-clicks `cell` at its far end, beside its text.
pub(crate) fn double_click_beside_text(window: &mut HeadlessWindow, cell: Element) {
    let bounds = window.bounds(cell).expect("the cell has a box");
    let at = Point::<DevicePx, Device>::new(
        DevicePx(bounds.origin.x.0 + bounds.size.width.0 - 2.0),
        DevicePx(bounds.origin.y.0 + bounds.size.height.0 / 2.0),
    );
    window.click_at(at);
    window.click_at(at);
}

/// The text drawn in `cell`.
fn text_in(window: &HeadlessWindow, cell: Element) -> Element {
    let bounds = window.bounds(cell).expect("the cell has a box");
    window
        .all_by_class("wt-pt-text")
        .into_iter()
        .find(|text| window.bounds(*text).is_some_and(|text| bounds.contains(text.origin)))
        .expect("the cell has text")
}

#[test]
fn a_double_click_on_a_rows_text_opens_its_detail_and_the_disclosure_closes_it() {
    let (mut window, expanded) = open_table(Drawing::Recorded, Scheme::Dark);
    let figure = text_in(&window, kills_cell(&window, 2));

    window.double_click(figure).expect("the figure takes a double click");
    window.advance(Duration::from_millis(400));
    assert!(window.by_test_id("detail-2-name").is_some(), "the row's detail is open");

    let caret = window.by_test_id("player-caret-2").expect("the row has a disclosure");
    window.click(caret).expect("the disclosure takes a click");
    window.advance(Duration::from_millis(600));
    assert!(expanded.with_untracked(HashSet::is_empty), "the disclosure closed the row");
    assert!(window.by_test_id("detail-2-name").is_none(), "the detail is gone once it has closed");
}

#[test]
fn a_double_click_on_the_players_name_opens_the_row() {
    let (mut window, expanded) = open_table(Drawing::Recorded, Scheme::Dark);
    let name = window.by_test_id("player-name-text-2").expect("the second player's name is drawn");

    window.double_click(name).expect("the name takes a double click");
    window.advance(Duration::from_millis(400));
    assert_eq!(expanded.get_untracked(), HashSet::from([sample_row(2)]));
}

#[test]
fn player_table_text_can_be_selected_and_copied() {
    let (mut window, _) = open_table(Drawing::Recorded, Scheme::Dark);

    let name = window.by_test_id("player-name-text-1").expect("the player's name is drawn");
    window.double_click(name).expect("the name takes a double click");
    window.press_character('c', Modifiers::PRIMARY);
    window.advance(Duration::from_millis(100));
    assert_eq!(window.clipboard_text().as_deref(), Some("You"));

    let clan = window.by_test_id("player-clan-1").expect("the player's clan is drawn");
    window.double_click(clan).expect("the clan takes a double click");
    window.press_character('c', Modifiers::PRIMARY);
    window.advance(Duration::from_millis(100));
    assert_eq!(window.clipboard_text().as_deref(), Some("WTK"));

    let species_text = window.texts_by_class("wt-pt-species").into_iter().next().expect("a class name is drawn");
    let species = window.by_class("wt-pt-species").expect("a class name is drawn");
    window.double_click(species).expect("the class name takes a double click");
    window.press_character('c', Modifiers::PRIMARY);
    window.advance(Duration::from_millis(100));
    assert_eq!(window.clipboard_text().as_deref(), Some(species_text.as_str()));

    let team_text = window.texts_by_class("wt-pt-team__name").into_iter().next().expect("a team name is drawn");
    let team = window.by_class("wt-pt-team__name").expect("a team name is drawn");
    window.double_click(team).expect("the team name takes a double click");
    window.press_character('c', Modifiers::PRIMARY);
    window.advance(Duration::from_millis(100));
    assert_eq!(window.clipboard_text().as_deref(), Some(team_text.as_str()));

    let damage_text = window.texts_by_class("wt-pt-team__damage").into_iter().next().expect("a team's damage is drawn");
    let damage = window.by_class("wt-pt-team__damage").expect("a team's damage is drawn");
    window.click(damage).expect("the team damage takes a click");
    window.press_character('a', Modifiers::PRIMARY);
    window.press_character('c', Modifiers::PRIMARY);
    window.advance(Duration::from_millis(100));
    assert_eq!(window.clipboard_text().as_deref(), Some(damage_text.as_str()));
}

/// A double click on a control, or anywhere in an open detail, leaves the row as it is.
/// A press on a control or in the detail leaves the selection as it is.
#[test]
fn double_clicks_on_controls_and_the_detail_leave_the_row_as_it_is() {
    let mut model = split_damage(sample_model());
    let row = model.rows.iter_mut().find(|row| row.db_id.raw() == 2).expect("the sample has player 2");
    row.twitch_candidates = vec![SniperCandidate { login: "harvey635".to_owned(), minutes: vec![3] }];
    let (mut window, expanded) = open_table_over(Drawing::Recorded, Scheme::Dark, model, true);
    let selection = SELECTION.with(Cell::take).expect("the table was built");

    let chip = window.by_test_id("player-twitch").expect("the row has its Twitch chip");
    window.double_click(chip).expect("the chip takes a double click");
    window.advance(Duration::from_millis(400));
    assert!(expanded.with_untracked(HashSet::is_empty), "a double click on a chip leaves the row closed");
    assert!(selected_rows(selection).is_empty(), "a press on a chip selects nothing");

    let opened = text_in(&window, kills_cell(&window, 2));
    window.double_click(opened).expect("the figure takes a double click");
    window.advance(Duration::from_millis(400));
    window.click(kills_cell(&window, 1)).expect("the row takes a click");
    window.advance(Duration::from_millis(400));
    let detail = window.by_test_id("detail-2-name").expect("the row's detail is open");
    window.click(detail).expect("the detail takes a click");
    window.double_click(detail).expect("the detail takes a double click");
    window.advance(Duration::from_millis(600));

    assert_eq!(expanded.get_untracked(), HashSet::from([sample_row(2)]), "the detail stays open");
    assert_eq!(selected_rows(selection), HashSet::from([sample_row(1)]), "the detail leaves the selection");
}

/// A plain click selects only its row, ctrl adds a row or takes it out, and shift selects the run
/// from the row clicked before.
#[test]
fn a_plain_click_selects_only_its_row_and_ctrl_adds_another() {
    let (mut window, _) = open_table(Drawing::Recorded, Scheme::Dark);
    let selection = SELECTION.with(Cell::take).expect("the table was built");
    let order = expected_order(SortOrder::default());
    let rows = |ids: &[i64]| ids.iter().map(|id| sample_row(*id)).collect::<HashSet<_>>();

    window.click(kills_cell(&window, order[0])).expect("the row takes a click");
    window.click(kills_cell(&window, order[1])).expect("the row takes a click");
    assert_eq!(selected_rows(selection), rows(&[order[1]]), "a plain click replaces the selection");

    window.click_with(kills_cell(&window, order[3]), Modifiers::PRIMARY).expect("the row takes a click");
    assert_eq!(selected_rows(selection), rows(&[order[1], order[3]]), "ctrl adds the row");

    window.click_with(kills_cell(&window, order[1]), Modifiers::PRIMARY).expect("the row takes a click");
    assert_eq!(selected_rows(selection), rows(&[order[3]]), "ctrl again takes it out");

    window.click_with(kills_cell(&window, order[5]), Modifiers::SHIFT).expect("the row takes a click");
    assert_eq!(selected_rows(selection), rows(&order[1..=5]), "shift selects the run from the anchor");
}

#[test]
fn the_disclosure_opens_and_closes_a_row_without_selecting_it() {
    let (mut window, expanded) = open_table(Drawing::Recorded, Scheme::Dark);

    for _ in 0..2 {
        let caret = window.by_test_id("player-caret-2").expect("the row has a disclosure");
        window.click(caret).expect("the disclosure takes a click");
        window.advance(Duration::from_millis(600));
    }

    assert!(expanded.with_untracked(HashSet::is_empty), "the second press closed the row");
    let rows = window.by_role(Role::Row);
    let selected = rows.into_iter().filter(|row| window.a11y(*row).and_then(|state| state.selected) == Some(true));
    assert_eq!(selected.count(), 0, "no row is selected");
}

/// The rows `selection` holds.
fn selected_rows(selection: RwSignal<Selection<RowId>, LocalStorage>) -> HashSet<RowId> {
    selection.with_untracked(|selection| selection.keys().copied().collect())
}

/// The top of player `id`'s name.
fn name_top(window: &HeadlessWindow, id: i64) -> f32 {
    let name = window.by_test_id(&format!("player-name-{id}")).expect("the player's name is drawn");

    window.bounds(name).expect("the name has a box").origin.y.0
}

/// A column the filters hide, or a change of language, leaves the table as the reader had it:
/// scrolled as far, with the same row selected and the keyboard on it.
#[test]
fn a_column_filter_or_a_language_change_keeps_the_scroll_and_the_selection() {
    let model = Rc::new(split_damage(sample_model()));
    let options = HeadlessOptions { desktop: Some(Appearance::Dark), ..HeadlessOptions::new(SIZE) };
    let mut window = HeadlessWindow::open(options, move || {
        view! { Harness(scheme = Scheme::Dark, model = Rc::clone(&model), with_detail = true, height = 300.0) }
    })
    .expect("the table opens headlessly");
    window.advance(Duration::from_millis(300));
    let model = MODEL.with(Cell::take).expect("the table was built");
    let services = SERVICES.with(Cell::take).expect("the harness ran");
    EXPANDED.with(Cell::take);
    let selection = SELECTION.with(Cell::take).expect("the table was built");
    let only = |db_id: i64| HashSet::from([sample_row(db_id)]);

    let order = expected_order(SortOrder::default());
    // The sixth row is in view before and after the scroll.
    let (watched, next) = (order[5], order[6]);
    window.click(kills_cell(&window, watched)).expect("the row takes a click");
    window.advance(Duration::from_millis(300));
    assert_eq!(selected_rows(selection), only(watched), "a click selects the row");
    let port = window.by_class("lui-grid__port").expect("the grid scrolls");
    let unscrolled = name_top(&window, watched);
    window.wheel(port, 60.0).expect("the grid takes the wheel");
    window.advance(Duration::from_millis(300));
    let scrolled = name_top(&window, watched);
    assert!(scrolled < unscrolled, "the wheel scrolled the rows");

    let hidden = ReplayColumn::BaseXp;
    let mut filtered = split_damage(sample_model());
    assert!(filtered.columns.contains(&hidden), "the sample shows the column hidden here");
    filtered.columns.retain(|col| *col != hidden);
    model.set(Rc::new(filtered));
    window.advance(Duration::from_millis(300));
    assert!(window.by_role_and_label(Role::ColumnHeader, &hidden.label()).is_none(), "the column is hidden");
    assert_eq!(name_top(&window, watched), scrolled, "a filter change keeps the scroll");
    assert_eq!(selected_rows(selection), only(watched), "a filter change keeps the selection");

    let locale = services.locale;
    locale.choose(crate::i18n::LanguageCode::new("de"));
    window.advance(Duration::from_millis(300));
    let german = ReplayColumn::Kills.label();
    let relabelled = window.by_role_and_label(Role::ColumnHeader, &german).is_some();
    let kept_scroll = name_top(&window, watched);
    let kept_selection = selected_rows(selection);
    locale.choose(crate::i18n::LanguageCode::new("en"));
    window.advance(Duration::from_millis(300));
    assert_ne!(german, ReplayColumn::Kills.label(), "German names the column differently");
    assert!(relabelled, "the header follows the language");
    assert_eq!(kept_scroll, scrolled, "a language change keeps the scroll");
    assert_eq!(kept_selection, only(watched), "a language change keeps the selection");

    window.press_key(NamedKey::ArrowDown, Modifiers::NONE);
    window.advance(Duration::from_millis(300));
    assert_eq!(selected_rows(selection), only(next), "the keyboard moves on from the row it was on");
}

#[test]
fn two_open_tables_share_column_changes_live() {
    let model = Rc::new(sample_model());
    let options =
        HeadlessOptions { drawing: Drawing::Recorded, desktop: Some(Appearance::Dark), ..HeadlessOptions::new(SIZE) };
    let mut window = HeadlessWindow::open(options, move || {
        let services = Services::provide(None);
        provide_local_context(SharedColumns::new(services));
        provide_local_context(crate::shell::Appearance {
            theme: RwSignal::new_local(ThemeChoice::Dark),
            theme_preview: RwSignal::new_local(None),
            zoom: RwSignal::new_local(ZoomFactor::DEFAULT),
            motion: RwSignal::new_local(MotionPreference::Full),
        });
        let first = Signal::stored_local(Rc::clone(&model));
        let second = Signal::stored_local(Rc::clone(&model));
        let debug = Signal::stored_local(false);
        view! {
            ThemeRoot(choice = Signal::stored_local(landaire_ui::ThemeChoice::Fixed(Scheme::Dark))) {
                SemanticTokens(choice = Signal::stored_local(ThemeChoice::Dark))
                ToastHost {
                    column(style = "display: flex; flex-direction: column; height: 700px") {
                        box(style = "display: flex; flex-direction: column; height: 340px") {
                            PlayerTable(model = first, debug = debug, battle_build = None)
                        }
                        box(style = "display: flex; flex-direction: column; height: 340px") {
                            PlayerTable(model = second, debug = debug, battle_build = None)
                        }
                    }
                }
            }
        }
    })
    .expect("both tables open");
    window.advance(Duration::from_millis(300));

    let kills = ReplayColumn::Kills.label();
    let kills_headers = |window: &mut HeadlessWindow| -> Vec<Element> {
        window
            .by_role(Role::ColumnHeader)
            .into_iter()
            .filter(|el| window.a11y(*el).and_then(|state| state.label).as_deref() == Some(kills.as_str()))
            .collect()
    };
    let headers = kills_headers(&mut window);
    assert_eq!(headers.len(), 2, "both tables draw a Kills header");
    let before_second_x = window.bounds(headers[1]).expect("the second header has a box").origin.x.0;

    window.right_click(headers[0]).expect("the first header takes a right click");
    window.advance(Duration::from_millis(300));
    let pin = t!("ui-replay-context-pin_column").into_owned();
    let item = window.by_role_and_label(Role::MenuItem, &pin).expect("the header menu offers to pin");
    window.click(item).expect("the item takes a click");
    window.advance(Duration::from_millis(300));

    let headers = kills_headers(&mut window);
    let after_second_x = window.bounds(headers[1]).expect("the second header has a box").origin.x.0;
    assert!(after_second_x < before_second_x, "pinning in the first table moved Kills left in the second");
}

#[test]
fn merged_perspectives_show_enemy_skills_and_build_links() {
    let mut model = sample_model();
    let enemy = model.rows.iter_mut().find(|row| row.relation.is_enemy()).expect("the sample has an enemy");
    let enemy_id = enemy.db_id.raw();
    enemy.has_vehicle_entity = true;
    enemy.skill_points = 21;
    enemy.skill_label_text = "21pts (7 skills)".to_owned();
    enemy.shiptool_url = Some("https://shiptool.st/example".to_owned());
    let model = Rc::new(model);

    let options =
        HeadlessOptions { drawing: Drawing::Recorded, desktop: Some(Appearance::Dark), ..HeadlessOptions::new(SIZE) };
    let mut window = HeadlessWindow::open(options, move || {
        let _services = Services::provide(None);
        provide_local_context(crate::shell::Appearance {
            theme: RwSignal::new_local(ThemeChoice::Dark),
            theme_preview: RwSignal::new_local(None),
            zoom: RwSignal::new_local(ZoomFactor::DEFAULT),
            motion: RwSignal::new_local(MotionPreference::Full),
        });
        let model = Signal::stored_local(Rc::clone(&model));
        let debug = Signal::stored_local(false);
        view! {
            ThemeRoot(choice = Signal::stored_local(landaire_ui::ThemeChoice::Fixed(Scheme::Dark))) {
                SemanticTokens(choice = Signal::stored_local(ThemeChoice::Dark))
                ToastHost {
                    PlayerTable(model = model, debug = debug, perspectives = Perspectives::Merged, battle_build = None)
                }
            }
        }
    })
    .expect("the merged table opens");
    window.advance(Duration::from_millis(300));

    assert!(window.texts_by_class("wt-pt-text").iter().any(|text| text == "21pts (7 skills)"));

    let name = window.by_test_id(&format!("player-name-{enemy_id}")).expect("the enemy row is drawn");
    window.right_click(name).expect("the enemy row takes a right click");
    window.advance(Duration::from_millis(300));
    let shiptool = t!("ui-replay-build-open_shiptool").into_owned();
    assert!(
        window.by_role_and_label(Role::MenuItem, &shiptool).is_some(),
        "merged perspectives offer enemy build links"
    );
}

#[test]
fn pinning_a_column_from_its_header_is_saved_under_its_key() {
    let (mut window, _) = open_table(Drawing::Recorded, Scheme::Dark);
    let kills = ReplayColumn::Kills.label();
    let header = window.by_role_and_label(Role::ColumnHeader, &kills).expect("the Kills header is drawn");

    window.right_click(header).expect("the header takes a right click");
    window.advance(Duration::from_millis(300));
    let pin = t!("ui-replay-context-pin_column").into_owned();
    let item = window.by_role_and_label(Role::MenuItem, &pin).expect("the header menu offers to pin");
    window.click(item).expect("the item takes a click");
    window.advance(Duration::from_millis(300));

    let saved = saved_for_test();
    let (_, json) =
        saved.iter().rev().find(|(key, _)| *key == COLUMN_ARRANGEMENT_KEY).expect("the arrangement is saved");
    let stored: StoredArrangement = serde_json::from_str(json).expect("the saved arrangement reads back");
    assert_eq!(stored.pinned, vec!["name", "ship_name", "kills"]);
}

#[test]
fn a_column_dragged_narrow_fits_an_open_detail_and_saves_only_the_drag() {
    let (mut window, _) = open_table(Drawing::Recorded, Scheme::Dark);
    let kills = ReplayColumn::Kills.label();
    let header_width = |window: &mut HeadlessWindow| {
        let header = window.by_role_and_label(Role::ColumnHeader, &kills).expect("the Kills header is drawn");
        window.bounds(header).expect("the header has a box").size.width.0
    };
    let saved_widths = || {
        let saved = saved_for_test();
        saved.into_iter().filter(|(key, _)| *key == COLUMN_WIDTHS_KEY).map(|(_, json)| json).collect::<Vec<_>>()
    };

    let grip = window.by_role_and_label(Role::Splitter, &format!("Resize {kills}")).expect("the grip is drawn");
    let from = window.bounds(grip).expect("the grip has a box");
    let to = Point::<DevicePx, Device>::new(DevicePx(from.origin.x.0 - 40.0), from.origin.y);
    window.drag(grip, to, 8).expect("the grip has a box");
    window.advance(Duration::from_millis(300));
    let set = header_width(&mut window);
    let dragged = saved_widths();
    assert!(!dragged.is_empty(), "the drag saved the widths");

    let cell = kills_cell(&window, 2);
    double_click_beside_text(&mut window, cell);
    window.advance(Duration::from_millis(400));
    let detail = window.by_test_id("detail-2-kills").expect("the Kills detail is open");
    let needs = window.bounds(detail).expect("the detail has a box").size.width.0;
    assert!(set < needs, "the fixture needs the detail ({needs}) wider than the drag ({set})");
    assert_eq!(header_width(&mut window), needs, "the column widens to the detail");

    let cell = kills_cell(&window, 2);
    double_click_beside_text(&mut window, cell);
    window.advance(Duration::from_millis(600));
    assert_eq!(header_width(&mut window), set, "closed, the column returns to the width dragged to");
    assert_eq!(saved_widths(), dragged, "and the detail saved no width of its own");
}

#[test]
fn only_a_menu_opened_on_a_cell_offers_to_copy_that_cell() {
    let (mut window, _) = open_table(Drawing::Recorded, Scheme::Dark);
    let copy_cell = t!("ui-replay-context-copy_cell").into_owned();
    let copy_row = t!("ui-replay-context-copy_row").into_owned();

    let name = window.by_test_id("player-name-1").expect("the first player's name is drawn");
    window.right_click(name).expect("the cell takes a right click");
    window.advance(Duration::from_millis(300));
    assert!(window.by_role_and_label(Role::MenuItem, &copy_cell).is_some(), "the cell's menu copies the cell");
    assert!(window.by_role_and_label(Role::MenuItem, &copy_row).is_some());
    window.press_key(zgui::vocab::NamedKey::Escape, zgui::vocab::Modifiers::NONE);
    window.advance(Duration::from_millis(300));

    let row = window.by_test_id("player-name-1").expect("the first player's name is drawn");
    window.hover(row).expect("the row takes the pointer");
    window.advance(Duration::from_millis(100));
    let dots = window.by_test_id("player-actions-1").expect("the row has its actions");
    window.click(dots).expect("the dots take a click");
    window.advance(Duration::from_millis(300));
    assert!(window.by_role_and_label(Role::MenuItem, &copy_row).is_some(), "the dots offer the row");
    assert!(window.by_role_and_label(Role::MenuItem, &copy_cell).is_none(), "the dots stand over no cell");
}

#[test]
fn the_dots_on_a_selected_row_keep_the_whole_selection() {
    let (mut window, _) = open_table(Drawing::Recorded, Scheme::Dark);
    let name = window.by_test_id("player-name-1").expect("the first player's name is drawn");
    window.click(name).expect("the row takes a click");
    let name = window.by_test_id("player-name-2").expect("the second player's name is drawn");
    window.click_with(name, zgui::vocab::Modifiers::PRIMARY).expect("the row takes a click");
    window.advance(Duration::from_millis(100));
    let selected = |window: &mut HeadlessWindow| {
        let rows = window.by_role(Role::Row);
        rows.into_iter().filter(|row| window.a11y(*row).and_then(|state| state.selected) == Some(true)).count()
    };
    assert_eq!(selected(&mut window), 2);

    window.hover(name).expect("the row takes the pointer");
    window.advance(Duration::from_millis(100));
    let dots = window.by_test_id("player-actions-2").expect("the row has its actions");
    window.click(dots).expect("the dots take a click");
    window.advance(Duration::from_millis(300));
    let copy_row = t!("ui-replay-context-copy_row").into_owned();
    assert!(window.by_role_and_label(Role::MenuItem, &copy_row).is_some(), "the dots open the row menu");
    // Read once the menu is shut: an open menu keeps a screen reader inside it.
    window.press_key(zgui::vocab::NamedKey::Escape, zgui::vocab::Modifiers::NONE);
    window.advance(Duration::from_millis(300));
    assert_eq!(selected(&mut window), 2, "the dots leave the selection as it was");
}

#[test]
fn the_dots_name_their_menu_except_while_it_is_open() {
    let (mut window, _) = open_table(Drawing::Recorded, Scheme::Dark);
    let past_delay = landaire_ui::TOOLTIP_DELAY + Duration::from_millis(150);
    let hint = t!("ui-replay-row_actions_hint").into_owned();

    let name = window.by_test_id("player-name-1").expect("the first player's name is drawn");
    window.hover(name).expect("the row takes the pointer");
    window.advance(Duration::from_millis(100));
    let dots = window.by_test_id("player-actions-1").expect("the row has its actions");
    window.hover(dots).expect("the dots take the pointer");
    window.advance(past_delay);
    assert_eq!(window.texts_by_class("lui-tooltip"), [hint], "resting on the dots says what they do");

    window.click(dots).expect("the dots take a click");
    window.advance(Duration::from_millis(300));
    let copy_row = t!("ui-replay-context-copy_row").into_owned();
    assert!(window.by_role_and_label(Role::MenuItem, &copy_row).is_some(), "the dots open the row menu");
    window.hover(name).expect("the row takes the pointer");
    window.advance(Duration::from_millis(100));
    window.hover(dots).expect("the dots take the pointer");
    window.advance(past_delay);
    assert!(window.texts_by_class("lui-tooltip").is_empty(), "the open menu is not covered by the tip");
}

#[test]
fn each_twitch_login_in_the_menu_is_marked_as_a_copy() {
    let mut model = sample_model();
    let logins = ["harvey635", "harvey_635"];
    let row = model.rows.iter_mut().find(|row| row.db_id.raw() == 1).expect("the sample has player 1");
    row.twitch_candidates =
        logins.iter().map(|login| SniperCandidate { login: (*login).to_owned(), minutes: vec![3] }).collect();
    let (mut window, _) = open_table_over(Drawing::Recorded, Scheme::Dark, model, false);

    let chip = window.by_test_id("player-twitch").expect("the row has its Twitch chip");
    window.click(chip).expect("the chip takes a click");
    window.advance(Duration::from_millis(300));
    let copies: Vec<_> =
        window.all_by_attribute("data-icon", "copy").into_iter().filter_map(|icon| window.bounds(icon)).collect();
    for login in logins {
        let item = window.by_role_and_label(Role::MenuItem, login).expect("the menu offers each login");
        let item = window.bounds(item).expect("the item has a box");
        assert!(copies.iter().any(|icon| item.contains(icon.origin)), "{login} shows the copy icon");
    }
}

fn earlier_twitch(login: &str) -> TwitchHistory {
    TwitchHistory {
        battles: 2,
        logins: vec![TwitchLogin(login.to_owned())],
        last_seen: jiff::Timestamp::from_second(1_700_000_000).expect("a valid timestamp"),
    }
}

/// A player this battle's chat did not name, but earlier battles' chat did, carries the mark with
/// a clock, which says so on hover and copies the login as the regular mark does.
#[test]
fn a_player_seen_only_in_earlier_battles_carries_the_twitch_history_mark() {
    let mut model = sample_model();
    let row = model.rows.iter_mut().find(|row| row.db_id.raw() == 2).expect("the sample has player 2");
    row.twitch_history = Some(earlier_twitch("viewer_tv"));
    let (mut window, _) = open_table_over(Drawing::Recorded, Scheme::Dark, model, false);

    assert!(window.by_test_id("player-twitch").is_none(), "no login was in this battle's chat");
    let chip = window.by_test_id("player-twitch-history").expect("the row carries the history mark");
    assert_eq!(window.all_by_attribute("data-icon", "twitch-history").len(), 1, "drawn with its own icon");
    assert!(window.all_by_attribute("data-icon", "twitch").is_empty(), "and not the regular one");

    window.hover(chip).expect("the mark takes the pointer");
    window.advance(landaire_ui::TOOLTIP_DELAY + Duration::from_millis(150));
    let tips = window.texts_by_class("lui-tooltip");
    let not_now = t!("ui-twitch-history_not_now").into_owned();
    assert!(
        tips.iter().any(|tip| tip.contains("viewer_tv") && tip.contains("2 battles") && tip.contains(&not_now)),
        "the hover names the login, the earlier battles, and that this one's chat did not: {tips:?}"
    );

    window.click(chip).expect("the mark takes a click");
    window.advance(Duration::from_millis(100));
    assert_eq!(window.clipboard_text().as_deref(), Some("viewer_tv"), "a click copies the login");
}

/// This battle's chat naming the player keeps the regular mark, whatever earlier battles said.
#[test]
fn a_twitch_match_in_this_battle_keeps_the_regular_mark() {
    let mut model = sample_model();
    let row = model.rows.iter_mut().find(|row| row.db_id.raw() == 2).expect("the sample has player 2");
    row.twitch_candidates = vec![SniperCandidate { login: "viewer_tv".to_owned(), minutes: vec![3] }];
    row.twitch_history = Some(earlier_twitch("viewer_tv"));
    let (window, _) = open_table_over(Drawing::Recorded, Scheme::Dark, model, false);

    assert!(window.by_test_id("player-twitch").is_some(), "the regular mark is shown");
    assert!(window.by_test_id("player-twitch-history").is_none(), "and the history mark is not");
    assert_eq!(window.all_by_attribute("data-icon", "twitch").len(), 1);
}

/// A Twitch lookup that names one player changes that row alone: every other row keeps its cells.
#[test]
fn a_change_to_one_row_keeps_the_cells_of_the_others() {
    let (mut window, _) = open_table_over(Drawing::Recorded, Scheme::Dark, sample_model(), false);
    let model = MODEL.with(Cell::take).expect("the table was built");
    let kept = kills_cell(&window, 2);
    assert!(window.by_test_id("player-twitch").is_none(), "no row has a Twitch chip yet");

    let mut looked_up = sample_model();
    let row = looked_up.rows.iter_mut().find(|row| row.db_id.raw() == 1).expect("the sample has player 1");
    row.twitch_candidates = vec![SniperCandidate { login: "harvey635".to_owned(), minutes: vec![3] }];
    model.set(Rc::new(looked_up));
    window.advance(Duration::from_millis(300));

    assert!(window.by_test_id("player-twitch").is_some(), "the named row shows its chip");
    assert_eq!(kills_cell(&window, 2), kept, "another row keeps its cell");
}

#[test]
fn without_a_detail_no_row_offers_to_open() {
    let (mut window, expanded) = open_table_over(Drawing::Recorded, Scheme::Dark, sample_model(), false);
    assert!(window.by_test_id("player-caret-2").is_none(), "no disclosure without a detail");

    let cell = kills_cell(&window, 2);
    double_click_beside_text(&mut window, cell);
    window.advance(Duration::from_millis(400));
    assert!(expanded.with_untracked(HashSet::is_empty), "no row opens");
}

#[test]
fn an_open_detail_follows_a_column_pinned_after_it_opened() {
    let (mut window, _) = open_table(Drawing::Recorded, Scheme::Dark);
    let cell = kills_cell(&window, 2);
    double_click_beside_text(&mut window, cell);
    window.advance(Duration::from_millis(400));
    let kills_key = ReplayColumn::Kills.storage_key();
    let part = format!("detail-2-{kills_key}");
    assert!(window.by_test_id(&part).is_some(), "the row's detail is open");

    let kills = ReplayColumn::Kills.label();
    let header = window.by_role_and_label(Role::ColumnHeader, &kills).expect("the Kills header is drawn");
    window.right_click(header).expect("the header takes a right click");
    window.advance(Duration::from_millis(300));
    let pin = t!("ui-replay-context-pin_column").into_owned();
    let item = window.by_role_and_label(Role::MenuItem, &pin).expect("the header menu offers to pin");
    window.click(item).expect("the item takes a click");
    window.advance(Duration::from_millis(600));

    let header = window.by_role_and_label(Role::ColumnHeader, &kills).expect("the Kills header is drawn");
    let header = window.bounds(header).expect("the header has a box");
    let part = window.bounds(window.by_test_id(&part).expect("the part is drawn")).expect("the part has a box");
    assert!((part.origin.x.0 - header.origin.x.0).abs() < 4.0, "Kills' part stays under Kills");
    assert!(part.origin.y.0 > header.origin.y.0, "and below it");
}

#[test]
fn a_rows_stripe_follows_its_team_over_its_relation() {
    let mut model = sample_model();
    let self_team = model.self_team;
    let row = model.rows.iter_mut().find(|row| row.team_id == self_team && !row.is_self).expect("an ally");
    row.relation = wows_replays::types::Relation::new(2);
    let allies = model.rows.iter().filter(|row| row.team_id == self_team && !row.is_self).count();
    let enemies = model.rows.iter().filter(|row| row.team_id != self_team).count();

    let (window, _) = open_table_over(Drawing::Recorded, Scheme::Dark, model, true);
    assert_eq!(window.all_by_attribute("data-mark", "ally").len(), allies, "the stripe shows the row's team");
    assert_eq!(window.all_by_attribute("data-mark", "enemy").len(), enemies);
    assert_eq!(window.all_by_attribute("data-mark", "owner").len(), 1);
}

#[test]
fn a_rows_stripe_runs_unbroken_down_the_table() {
    let (window, _) = open_table(Drawing::Recorded, Scheme::Dark);
    let mut stripes: Vec<_> = ["owner", "ally", "enemy"]
        .into_iter()
        .flat_map(|mark| window.all_by_attribute("data-mark", mark))
        .filter_map(|stripe| window.bounds(stripe))
        .collect();
    stripes.sort_by(|a, b| a.origin.y.0.total_cmp(&b.origin.y.0));
    assert!(stripes.len() > 2, "every row has a stripe");
    let breaks: Vec<f32> = stripes
        .windows(2)
        .map(|pair| pair[1].origin.y.0 - (pair[0].origin.y.0 + pair[0].size.height.0))
        .filter(|gap| gap.abs() >= 0.5)
        .collect();
    // Only the heading over the second team stands between two stripes.
    assert!(breaks.len() <= 1, "neighbouring stripes meet: {breaks:?}");
}

#[test]
fn a_disconnect_chips_text_reads_on_its_ground_at_every_depth() {
    for scheme in [Scheme::Dark, Scheme::Light] {
        let palette = scheme.palette();
        for depth in [0.0, 0.5, 1.0] {
            let ground = cells::offline_ground(palette, depth);
            let ratio = landaire_ui::ContrastRatio::between(landaire_ui::text_on(ground), ground);
            assert!(ratio >= landaire_ui::ContrastRatio::READABLE, "{scheme:?} at {depth}: {}", ratio.value());
        }
    }
}

#[test]
fn each_team_opens_under_its_heading_while_the_sort_keeps_it_together() {
    let (mut window, _) = open_table(Drawing::Recorded, Scheme::Dark);
    let top = |window: &HeadlessWindow, id: &str| {
        let element = window.by_test_id(id).unwrap_or_else(|| panic!("{id} is drawn"));
        window.bounds(element).expect("drawn").origin.y.0
    };
    let first = format!("player-name-{}", row_order(&window)[0]);
    assert!(top(&window, "team-heading-ally") < top(&window, &first), "the first heading is over the first row");
    assert!(top(&window, "team-heading-ally") < top(&window, "team-heading-enemy"));

    let kills = ReplayColumn::Kills.label();
    let header = window.by_role_and_label(Role::ColumnHeader, &kills).expect("the Kills header is drawn");
    window.click(header).expect("the header takes a click");
    window.advance(Duration::from_millis(300));
    let mut model = sample_model();
    sort_rows(&mut model.rows, model.self_team, SortOrder::Desc(SortColumn::Kills), false);
    let together = wows_toolkit_replay_data::team_totals::team_runs(&model.rows, model.self_team).is_some();
    assert_eq!(window.by_test_id("team-heading-ally").is_some(), together, "headings only over whole teams");
}

#[test]
fn a_disconnect_chip_deepens_from_thirty_to_ninety_seconds() {
    let offline = |secs| wows_replay_insights::battle_report::TimeOffline::new(Duration::from_secs(secs));

    assert_eq!(cells::offline_depth(offline(20)), 0.0);
    assert_eq!(cells::offline_depth(offline(60)), 0.5);
    assert_eq!(cells::offline_depth(offline(120)), 1.0);
    assert_eq!(cells::offline_label(offline(72)), "1m 12s");
    assert_eq!(cells::offline_label(offline(45)), "45s");
}

#[test]
fn repeated_disconnects_show_aligned_reconnect_and_duration_columns() {
    let mut model = sample_model();
    let event = |secs, kind| ConnectionEvent { at: Duration::from_secs(secs), kind };
    let disconnected = ConnectionChangeKind::Disconnected;
    let connected = ConnectionChangeKind::Connected;
    model.rows[0].connection = Some(ConnectionNote::Interrupted {
        events: vec![
            event(62, disconnected),
            event(125, connected),
            event(312, disconnected),
            event(341, connected),
            event(487, disconnected),
        ],
        time_offline: None,
    });
    let (mut window, _) = open_table_over(Drawing::Recorded, Scheme::Dark, model, false);
    let chip = window.by_test_id("player-disconnect").expect("the disconnect chip is shown");
    window.hover(chip).expect("the chip takes the pointer");
    window.advance(Duration::from_secs(1));

    let mut position = |label| {
        let element = window.by_label(label).unwrap_or_else(|| panic!("{label} is in the tooltip"));
        window.bounds(element).expect("the tooltip cell is drawn").origin
    };
    let first = ["1:02", "2:05", "1:03"].map(&mut position);
    let second = ["5:12", "5:41", "0:29"].map(&mut position);
    let last = ["8:07", "Not recorded"].map(&mut position);
    let header = ["Disconnect", "Reconnect", "Duration"].map(position);
    assert!(first[0].x.0 < first[1].x.0 && first[1].x.0 < first[2].x.0, "three side-by-side columns");
    for column in 0..3 {
        assert_eq!(first[column].x, header[column].x, "each value is under its heading");
        assert_eq!(first[column].x, second[column].x, "the next drop keeps the same columns");
        assert!(second[column].y.0 > first[column].y.0, "each disconnect gets a new line");
    }
    assert_eq!(last[0].x, first[0].x);
    assert_eq!(last[1].x, first[1].x);
}

/// A match contribution with every part filled in, adding up to `mc`.
pub(crate) fn sample_match_contribution(mc: f64) -> MatchContributionResult {
    let score = |factor: MatchContributionFactor, share: f64| FactorScore { points: mc * share, basis: factor.basis() };
    let components = MatchContributionComponents {
        damage: score(MatchContributionFactor::Damage, 0.4),
        kills: score(MatchContributionFactor::Kills, 0.2),
        team_damage_share: Some(score(MatchContributionFactor::TeamDamageShare, 0.15)),
        tanking: Some(score(MatchContributionFactor::Tanking, 0.1)),
        spotting: Some(score(MatchContributionFactor::Spotting, 0.1)),
        objectives: Some(score(MatchContributionFactor::Objectives, 0.05)),
        anti_air: None,
        torpedo_warnings: None,
        critical_bursts: None,
    };
    let inputs = MatchContributionInputs {
        weighted_damage: 84_000.0,
        expected_damage: 61_000.0,
        kills: 2.0,
        expected_kills: 0.85,
        team_damage_share: Some(TeamDamageShare { share: Share(0.18), even: Share(0.083) }),
        potential_damage: 1_250_000,
        tanking: Some(TankingRatios { class: Ratio(1.6), class_peers: 5, team: Ratio(1.4) }),
        spotting_damage: Some(32_000),
        spotting_baseline: 21_000.0,
        ships_spotted: 2.4,
        ships_spotted_baseline: 1.8,
        objective_points: None,
        planes_killed: None,
        anti_air_damage: None,
    };

    MatchContributionResult {
        mc,
        category: PersonalRatingCategory::from_pr(mc),
        version: MatchContributionVersion::CURRENT,
        components,
        inputs,
        torpedo_detection: None,
        critical_bursts: None,
    }
}

/// The sample battle with the self row rated on both scales, each keeping its parts.
fn rated_model() -> ReplayReportModel {
    let mut model = split_damage(sample_model());
    let table = fixture_personal_rating_data();
    let row = model.rows.iter_mut().find(|row| row.is_self).expect("the sample has a self row");
    row.personal_rating = rate_single_battle(&table, FIXTURE_PR_SHIP_ID.into(), 72_000, 2, true);
    row.match_contribution = Some(sample_match_contribution(1_480.0));

    model
}

/// The self row's cell in `column`.
fn self_cell(window: &HeadlessWindow, column: ReplayColumn) -> Element {
    let id = sample_model().rows.iter().find(|row| row.is_self).expect("the sample has a self row").db_id.raw();
    let name = window.by_test_id(&format!("player-name-{id}")).expect("the player's name is drawn");
    let line = window.bounds(name).expect("the name has a box");
    let middle = line.origin.y.0 + line.size.height.0 / 2.0;
    window
        .all_by_attribute("data-column", column.storage_key())
        .into_iter()
        .find(|cell| {
            window
                .bounds(*cell)
                .is_some_and(|cell| cell.origin.y.0 <= middle && middle < cell.origin.y.0 + cell.size.height.0)
        })
        .expect("the self row has the cell")
}

#[test]
fn a_rating_cell_lists_its_parts_largest_first_on_hover() {
    let model = rated_model();
    let row = model.rows.iter().find(|row| row.is_self).cloned().expect("the sample has a self row");
    let (mut window, _) = open_table_over(Drawing::Recorded, Scheme::Dark, model, false);

    let cases = [
        (
            ReplayColumn::MatchContribution,
            "mc",
            row.match_contribution.as_ref().map(|mc| RatingBreakdown::match_contribution(mc, None)),
        ),
        (
            ReplayColumn::PersonalRating,
            "pr",
            row.personal_rating.as_ref().and_then(|pr| RatingBreakdown::personal_rating(pr, None)),
        ),
    ];
    for (column, kind, breakdown) in cases {
        let breakdown = breakdown.expect("the rating keeps its parts");
        let cell = self_cell(&window, column);
        window.hover(cell).expect("the cell has a box");
        window.advance(Duration::from_millis(800));

        assert!(window.by_test_id(&format!("rating-{kind}-hover")).is_some(), "the {kind} hover opens");
        let labels: Vec<String> = window.texts_by_class("wt-rh__label");
        let expected: Vec<String> = breakdown.lines.iter().map(|line| line.label.clone()).collect();
        assert_eq!(labels, expected, "one line per part, largest first");

        window.hover_at(Point::new(DevicePx(1.0), DevicePx(1.0)));
        window.advance(Duration::from_millis(400));
    }
}

/// The text of the plain hover over `column`'s cell on the self row.
fn plain_hover(window: &mut HeadlessWindow, column: ReplayColumn) -> Vec<String> {
    let cell = self_cell(window, column);
    window.hover(cell).expect("the cell has a box");
    window.advance(Duration::from_millis(800));

    window.texts_by_class("wt-pt-hover")
}

#[test]
fn a_hidden_rows_rating_names_only_its_band() {
    let mut model = rated_model();
    let row = model.rows.iter_mut().find(|row| row.is_self).expect("the sample has a self row");
    row.manual_stat_hide_toggle = true;
    let band = row.match_contribution.as_ref().expect("the row is rated").category.name().to_owned();
    let (mut window, _) = open_table_over(Drawing::Recorded, Scheme::Dark, model, false);

    let hover = plain_hover(&mut window, ReplayColumn::MatchContribution);
    assert!(window.by_test_id("rating-mc-hover").is_none(), "the parts would show the hidden inputs");
    assert_eq!(hover, [band]);
}

#[test]
fn a_withheld_match_contribution_says_why_it_is_missing() {
    for reason in [MatchContributionWithheld::EarlyExit, MatchContributionWithheld::UnratedBattle] {
        let mut model = sample_model();
        model.match_contribution_withheld = Some(reason);
        let (mut window, _) = open_table_over(Drawing::Recorded, Scheme::Dark, model, false);

        let hover = plain_hover(&mut window, ReplayColumn::MatchContribution);
        assert_eq!(hover, [reason.explanation()], "{reason:?}");
    }
}

/// The sample battle with the self row's Shimakaze sinking Enemy_Delta's Yamato with torpedoes and
/// Enemy_Echo's Gearing with a cause the game did not name, and Ally_Bravo running aground.
fn kills_model() -> ReplayReportModel {
    let kill = |killer: Option<i64>, victim: i64, cause: Option<DeathCause>, secs: u64| Kill {
        killer: killer.map(|id| EntityId::from(id as u32)),
        victim: EntityId::from(victim as u32),
        cause: cause.map(Recognized::Known),
        at: Some(Duration::from_secs(secs)),
    };
    let sinking_yamato = kill(Some(1), 5, Some(DeathCause::Torpedo), 462);
    let sinking_gearing = kill(Some(1), 6, None, 65);
    let aground = kill(None, 3, Some(DeathCause::Terrain), 30);

    let mut model = sample_model();
    for row in &mut model.rows {
        match row.db_id.raw() {
            1 => row.frags = vec![sinking_yamato.clone(), sinking_gearing.clone()],
            3 => row.death = Some(aground.clone()),
            5 => row.death = Some(sinking_yamato.clone()),
            6 => row.death = Some(sinking_gearing.clone()),
            _ => {}
        }
    }

    model
}

/// Whether `parts` appear in `text` in this order.
fn reads_in_order(text: &str, parts: &[&str]) -> bool {
    let mut rest = text;
    parts.iter().all(|part| match rest.find(part) {
        Some(at) => {
            rest = &rest[at + part.len()..];
            true
        }
        None => false,
    })
}

#[test]
fn the_kills_hover_lists_each_victim_in_kill_order() {
    let (mut window, _) = open_table_over(Drawing::Recorded, Scheme::Dark, kills_model(), false);

    let cell = self_cell(&window, ReplayColumn::Kills);
    window.hover(cell).expect("the cell has a box");
    window.advance(Duration::from_millis(800));

    assert!(window.by_test_id("kills-hover").is_some(), "the victims are listed");
    let grid = window.texts_by_class("wt-pt-kill-grid").concat();
    let in_order = ["Yamato", "[RED] Enemy_Delta", "Torpedoes", "7:42", "Gearing", "Enemy_Echo", "-", "1:05"];
    assert!(reads_in_order(&grid, &in_order), "ship, player, armament and time per kill: {grid}");
}

#[test]
fn a_player_without_kills_keeps_the_plain_kills_hover() {
    let (mut window, _) = open_table_over(Drawing::Recorded, Scheme::Dark, kills_model(), false);

    let name = window.by_test_id("player-name-2").expect("the player's name is drawn");
    let cell = cell_on_line_of(&window, name, ReplayColumn::Kills);
    window.hover(cell).expect("the cell has a box");
    window.advance(Duration::from_millis(800));

    assert!(window.by_test_id("kills-hover").is_none());
    assert!(window.texts_by_class("wt-pt-hover").is_empty(), "the Kills cell has no hover of its own");
}

/// Wide enough that every column of the table is on screen.
const WIDE: WindowSize = WindowSize { width: 2400.0, height: 720.0 };

fn open_wide(model: ReplayReportModel) -> HeadlessWindow {
    let model = Rc::new(model);
    let options = HeadlessOptions { desktop: Some(Appearance::Dark), ..HeadlessOptions::new(WIDE) };
    let mut window = HeadlessWindow::open(options, move || {
        view! { Harness(scheme = Scheme::Dark, model = Rc::clone(&model), with_detail = false) }
    })
    .expect("the table opens headlessly");
    window.advance(Duration::from_millis(300));

    window
}

/// The sample battle with the self row's damage split by type, `interactions` as the ships it
/// traded damage with.
fn interacting_model(interactions: impl IntoIterator<Item = (i64, DamageInteraction)>) -> ReplayReportModel {
    let mut model = split_damage(sample_model());
    let row = model.rows.iter_mut().find(|row| row.is_self).expect("the sample has a self row");
    row.damage_interactions = Some(interactions.into_iter().map(|(id, other)| (AccountId(id), other)).collect());

    model
}

#[test]
fn the_damage_hovers_list_each_ship_by_amount_under_the_split_by_type() {
    let gearing = DamageInteraction {
        damage_dealt: 18_000,
        damage_dealt_percentage: 24.2,
        damage_received: 12_000,
        damage_received_percentage: 38.1,
        ..Default::default()
    };
    let yamato = DamageInteraction {
        damage_dealt: 42_000,
        damage_dealt_percentage: 56.4,
        damage_received: 6_500,
        damage_received_percentage: 20.6,
        ..Default::default()
    };
    let mut window = open_wide(interacting_model([(6, gearing), (5, yamato)]));

    let dealt = plain_hover(&mut window, ReplayColumn::ActualDamage).concat();
    let ships =
        ["Fire", "Yamato", "Gearing", "Enemy_Delta", "Enemy_Echo", "42,000", "18,000", "56%", "24%", "Hold Alt"];
    assert!(reads_in_order(&dealt, &ships), "{dealt}");

    let received = plain_hover(&mut window, ReplayColumn::ReceivedDamage).concat();
    let ships = ["Fire", "Gearing", "Yamato", "Enemy_Echo", "Enemy_Delta", "12,000", "6,500", "38%", "21%", "Hold Alt"];
    assert!(reads_in_order(&received, &ships), "{received}");
}

#[test]
fn the_spotting_hover_lists_each_spotted_ship_by_amount() {
    let spotted = |spotting_damage, share| DamageInteraction {
        spotting_damage,
        spotting_damage_percentage: Some(share),
        ..Default::default()
    };
    let mut window = open_wide(interacting_model([(6, spotted(3_000, 25.0)), (5, spotted(9_000, 75.0))]));

    let hover = plain_hover(&mut window, ReplayColumn::SpottingDamage).concat();
    let ships = ["Yamato", "Gearing", "Enemy_Delta", "Enemy_Echo", "9,000", "3,000", "75%", "25%"];
    assert!(reads_in_order(&hover, &ships), "{hover}");
    assert!(!hover.contains("Hold Alt"), "a spotting share has no inverse: {hover}");
}

#[test]
fn a_hidden_rows_damage_hover_names_no_ship() {
    let dealt = DamageInteraction { damage_dealt: 42_000, ..Default::default() };
    let mut model = interacting_model([(5, dealt)]);
    let row = model.rows.iter_mut().find(|row| row.is_self).expect("the sample has a self row");
    row.manual_stat_hide_toggle = true;
    let mut window = open_wide(model);

    plain_hover(&mut window, ReplayColumn::ActualDamage);
    assert!(window.by_test_id("hover-ships").is_none(), "the ships would show the hidden figure");
}

#[test]
fn a_damage_hover_over_a_full_enemy_team_fits_the_window() {
    let ids = 20..32;
    let mut model = interacting_model(
        ids.clone().map(|id| (id, DamageInteraction { damage_dealt: 1_000 * id as u64, ..Default::default() })),
    );
    let enemy = model.rows.iter().find(|row| row.db_id.raw() == 5).cloned().expect("the sample has the enemy");
    model.rows.retain(|row| !row.relation.is_enemy());
    model.rows.extend(ids.map(|id| PlayerRow {
        db_id: AccountId(id),
        display_name: format!("Enemy_With_A_Long_Name_{id}"),
        ..enemy.clone()
    }));
    let mut window = open_wide(model);

    let hover = plain_hover(&mut window, ReplayColumn::ActualDamage).concat();
    assert_eq!(hover.matches("Enemy_With_A_Long_Name_").count(), 12, "every ship has its line: {hover}");
    let listed = window.by_test_id("damage-hover").expect("the hover is shown");
    let listed = window.bounds(listed).expect("the hover has a box");
    assert!(listed.origin.y.0 >= 0.0 && listed.origin.y.0 + listed.size.height.0 <= WIDE.height, "{listed:?}");
}

/// Holding Alt over an open damage hover turns each share into the other ship's, until released.
#[test]
fn alt_inverts_the_shares_of_an_open_damage_hover() {
    let yamato = DamageInteraction {
        damage_dealt: 42_000,
        damage_dealt_percentage: 56.4,
        damage_dealt_inverse_percentage: 71.2,
        ..Default::default()
    };
    let mut window = crate::interaction_tests::open_shell(HeadlessOptions::new(WIDE));
    crate::tabs::replays::panel::tests::seed_next_panel(interacting_model([(5, yamato)]));
    let request = crate::shell::ReplayRequest::OpenReplay(PathBuf::from("battle.wowsreplay"));
    crate::interaction_tests::shell().request_replay(request);
    crate::interaction_tests::settle_in_real_time(&mut window);
    let ships = |window: &HeadlessWindow| window.texts_by_class("wt-pt-ships").concat();

    plain_hover(&mut window, ReplayColumn::ActualDamage);
    let own = ships(&window);
    assert!(own.contains("56%") && !own.contains("71%"), "the share is of the row's own damage: {own}");

    window.hold_key(NamedKey::Alt, Modifiers::ALT);
    window.advance(Duration::from_millis(100));
    let inverse = ships(&window);
    assert!(inverse.contains("71%") && !inverse.contains("56%"), "the share is of the Yamato's: {inverse}");
    assert!(inverse.contains(&*t!(SHARE_MODE.name_key)), "the hover says what the share is of: {inverse}");

    window.release_key(NamedKey::Alt, Modifiers::NONE);
    window.advance(Duration::from_millis(100));
    assert!(ships(&window).contains("56%"), "releasing Alt brings the row's own share back");
}

/// The hover over `id`'s name, as one text, or `None` when it shows no death.
fn death_hover_text(window: &mut HeadlessWindow, id: i64) -> Option<String> {
    let name = window.by_test_id(&format!("player-name-text-{id}")).expect("the player's name is drawn");
    window.hover(name).expect("the name has a box");
    window.advance(Duration::from_millis(800));
    let shown = window.by_test_id("death-hover").map(|_| window.texts_by_class("wt-pt-hover").concat());
    window.hover_at(Point::new(DevicePx(1.0), DevicePx(1.0)));
    window.advance(Duration::from_millis(400));

    shown
}

#[test]
fn a_players_name_says_who_destroyed_them_or_only_how() {
    let (mut window, _) = open_table_over(Drawing::Recorded, Scheme::Dark, kills_model(), false);

    let sunk = death_hover_text(&mut window, 5).expect("the Yamato was sunk");
    let said = ["Destroyed by", "Shimakaze", "[WTK] You", "Torpedoes", "7:42"];
    assert!(reads_in_order(&sunk, &said), "{sunk}");

    let aground = death_hover_text(&mut window, 3).expect("the Montana ran aground");
    assert!(reads_in_order(&aground, &["Destroyed", "Terrain", "0:30"]), "{aground}");
    assert!(!aground.contains("Destroyed by"), "no ship did it: {aground}");

    assert_eq!(death_hover_text(&mut window, 2), None, "a survivor's name says nothing of a death");
}

/// Incremental scrolling must leave the damage bars and scrollbar gutters as a full repaint does.
#[test]
#[ignore = "needs a graphics device"]
fn scrolling_damage_bars_matches_a_full_repaint() {
    // The arrangement cache is thread-local and has no reset operation.
    std::thread::spawn(|| {
        let shown = [ReplayColumn::Name, ReplayColumn::ActualDamage, ReplayColumn::ReceivedDamage];
        let mut columns = arrangement::Columns::new();
        for column in shown {
            columns.widths[column as usize] = Some(landaire_ui::ColumnWidth(200.0));
        }
        arrangement::remember(&columns);

        let mut model = split_damage(sample_model());
        model.columns = shown.to_vec();
        for (index, row) in model.rows.iter_mut().enumerate() {
            let amount = 100_000;
            let ap = if index % 2 == 0 { 80_000 } else { 20_000 };
            let bands = vec![
                DamageLine { kind: DamageKind::Ap, label: "AP", amount: ap },
                DamageLine { kind: DamageKind::Fire, label: "Fire", amount: amount - ap },
            ];
            row.actual_damage = Some(amount);
            row.received_damage = Some(amount);
            row.actual_damage_by_type = Some(bands.clone());
            row.received_damage_by_type = Some(bands);
        }
        let watched = model.rows[2].db_id.raw();
        let model = Rc::new(model);
        let options = HeadlessOptions {
            drawing: Drawing::Device,
            desktop: Some(Appearance::Dark),
            ..HeadlessOptions::new(WindowSize { width: 500.0, height: 260.0 })
        };
        let mut window = HeadlessWindow::open(options, move || {
            view! {
                Harness(
                    scheme = Scheme::Dark,
                    model = Rc::clone(&model),
                    with_detail = false,
                    saved_sort = SortOrder::default(),
                    height = 220.0,
                    motion = MotionPreference::Reduced,
                )
            }
        })
        .expect("the table opens on the graphics device");
        window.advance(Duration::from_millis(600));

        let port = window.by_class("lui-grid__port").expect("the table has a scrollport");
        let port_bounds = window.bounds(port).expect("the scrollport has a box");
        let name = window.by_test_id(&format!("player-name-{watched}")).expect("the watched player is drawn");
        let received = cell_on_line_of(&window, name, ReplayColumn::ReceivedDamage);
        let received_bounds = window.bounds(received).expect("the last column has a box");
        let right = port_bounds.origin.x.0 + port_bounds.size.width.0;
        assert!(received_bounds.origin.x.0 > port_bounds.origin.x.0 + 390.0, "received damage is the last column");
        assert!(received_bounds.origin.x.0 < right, "received damage is partly visible");
        assert!(
            received_bounds.origin.x.0 + received_bounds.size.width.0 > right,
            "received damage crosses the right gutter"
        );
        assert!(damage_bar(&window, watched, ReplayColumn::ReceivedDamage).size.width.0 > 100.0);
        window.pixels().expect("the initial frame is fully painted");

        let steps: [Size<CssPx, Css>; 4] = [
            Size::new(CssPx(0.0), CssPx(15.0)),
            Size::new(CssPx(0.0), CssPx(-15.0)),
            Size::new(CssPx(25.0), CssPx(0.0)),
            Size::new(CssPx(-25.0), CssPx(0.0)),
        ];
        for delta in steps {
            let before = window.bounds(received).expect("the last column has a box");
            window.trackpad_scroll(port, &[delta]).expect("the table accepts instant trackpad scrolling");
            let after = window.bounds(received).expect("the last column has a box");
            assert!(
                (after.origin.x.0 - before.origin.x.0 + delta.width.0).abs() < 1.0,
                "the horizontal scroll moved by {delta:?}"
            );
            assert!(
                (after.origin.y.0 - before.origin.y.0 + delta.height.0).abs() < 1.0,
                "the vertical scroll moved by {delta:?}"
            );

            let painted = window.painted_pixels().expect("the incremental frame is available");
            let repainted = window.pixels().expect("the same scroll position can be fully repainted");
            assert_eq!(window.bounds(received), Some(after), "the full repaint does not advance scrolling");
            assert_eq!(painted.size(), repainted.size());
            let size = painted.size();
            let mut differences = 0usize;
            let mut first = None;
            for y in 0..size.height {
                for x in 0..size.width {
                    if painted.rgba(x, y) != repainted.rgba(x, y) {
                        differences += 1;
                        first.get_or_insert(Point::<i32, Device>::new(x, y));
                    }
                }
            }
            assert_eq!(differences, 0, "scroll {delta:?} left stale pixels; first difference at {first:?}");
        }
    })
    .join()
    .expect("the isolated graphics regression completes");
}

/// Writes the table in both appearances, with one row open, and the row part way open as its
/// detail fades in, to `target/zgui-shots`.
#[test]
#[ignore = "needs a graphics device"]
fn the_player_table_renders_in_dark_and_light() {
    let shots = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/zgui-shots");
    for (scheme, name) in [(Scheme::Dark, "player-table-dark"), (Scheme::Light, "player-table-light")] {
        let (mut window, expanded) = open_table(Drawing::Device, scheme);
        expanded.set(HashSet::from([sample_row(1)]));
        window.advance(Duration::from_millis(600));

        window.save_png(&shots.join(format!("{name}.png"))).expect("the window is drawn to a PNG");
    }

    let (mut window, expanded) = open_table(Drawing::Device, Scheme::Dark);
    expanded.set(HashSet::from([sample_row(1)]));
    window.advance(Duration::from_millis(80));
    window.save_png(&shots.join("player-table-opening-dark.png")).expect("the window is drawn to a PNG");
}

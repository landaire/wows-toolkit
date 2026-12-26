use std::rc::Rc;
use std::sync::Arc;

use landaire_ui::test_support::HeadlessOptions;
use landaire_ui::test_support::HeadlessWindow;
use landaire_ui::test_support::WindowSize;
use wows_replay_insights::battle_report::AchievementResult;
use wows_replay_insights::battle_report::ConsumableResult;
use wows_replay_insights::battle_report::DamageInteraction;
use wows_replay_insights::battle_report::Kill;
use wows_replay_insights::battle_report::ReceivedSupport;
use wows_replay_insights::battle_report::RibbonResult;
use wows_replays::analyzer::decoder::DeathCause;
use wows_replays::types::AccountId;
use wows_replays::types::EntityId;
use wows_replays::types::GameParamId;
use wows_replays::types::Relation;
use wows_toolkit_replay_data::columns::ReplayColumn;
use wows_toolkit_replay_data::load::Perspectives;
use wows_toolkit_replay_data::model::PlayerRow;
use wows_toolkit_replay_data::test_support::base_row;
use wows_toolkit_replay_data::test_support::named_fire_chance;
use wows_toolkit_viewmodel::breakdown::BreakdownRow;
use wows_toolkit_viewmodel::settings::ThemeChoice;
use wowsunpack::game_types::ChargeCount;
use wowsunpack::recognized::Recognized;
use wt_translations::t;
use zgui::reactive::RwSignal;
use zgui::reactive::prelude::Get;
use zgui::reactive::prelude::Set;
use zgui::view;
use zgui::view::AnyView;
use zgui_image::ImageBytes;

use super::ColumnDetailProps;
use super::DamageDirection;
use super::ShareRows;
use super::anti_air_parts;
use super::damage_event_rows;
use super::damage_interactions;
use super::group_ribbons;
use super::has_column_detail;
use super::interaction_amount;
use super::interaction_percentage;
use super::plane_kill_parts;
use super::reorder_bulge_after_main_caliber;
use super::share_text;
use super::shows_damage_shares;
use super::spotting_target_rows;
use crate::game_art::Art;
use crate::game_art::ArtKey;
use crate::game_art::GameArt;
use crate::shell::ShellHarnessProps;
use crate::tabs::replays::table::RowId;

/// The block expands under Name, after the damage events; Kills has nothing of its own for a row
/// that destroyed no ship.
#[test]
fn the_fire_chance_block_expands_under_the_name_column() {
    let mut row = base_row(1, Relation::new(0), true);
    row.fire_chance = Some(named_fire_chance());

    let own = Perspectives::Own;
    assert!(has_column_detail(ReplayColumn::Name, &row, &[], false, own), "the Name column carries it");
    assert!(!has_column_detail(ReplayColumn::Kills, &row, &[], false, own), "and the Kills column does not");
}

/// Each target ship reads by the build's name for it, with its rate beside the expected rate, and
/// the copied breakdown names the ship and the formula's sources as the screen does.
#[test]
fn the_fire_chance_names_its_ships_and_states_their_rates() {
    let mut row = base_row(1, Relation::new(0), true);
    let fire_chance = named_fire_chance();
    row.fire_chance = Some(fire_chance.clone());

    let (mut window, _) = open_detail(row, vec![ReplayColumn::Name], false);

    assert!(window.by_label("Yamato").is_some(), "the ship reads by its name");
    assert!(window.by_label("PJSB018_Yamato_1944").is_none(), "not by its id");
    assert!(window.by_label("12.5%").is_some(), "one fire in eight hits");
    let expected = format!("{} 25.0%", t!("ui-replay-sections-fire_chance_expected"));
    assert!(window.by_label(&expected).is_some(), "two expected in eight hits");

    let copied = super::fire_chance_copy_text(&fire_chance);
    assert!(copied.contains("Yamato") && copied.contains("Victor Lima"), "{copied}");
    assert!(!copied.contains("PJSB018") && !copied.contains("PCEF003"), "{copied}");
}

/// The grid draws a line per kind of damage event the battle produced, and none for the rest.
#[test]
fn the_damage_event_grid_lists_only_the_events_a_row_recorded() {
    let mut row = base_row(1, Relation::new(1), false);
    row.fires = Some(4);
    row.citadels = Some(2);

    let rows = damage_event_rows(&row);

    assert_eq!(rows.len(), 2, "got {rows:?}");
    assert_eq!(rows[1].value, "2", "the counts read as numbers: {rows:?}");
}

fn ribbon(name: &str) -> RibbonResult {
    RibbonResult {
        name: name.to_string(),
        display_name: name.to_string(),
        description: None,
        icon_key: name.to_string(),
        is_subribbon: false,
        count: 1,
    }
}

/// Ribbons that stand alone come first; a ribbon with sub-ribbons is kept with them.
#[test]
fn ribbons_with_sub_ribbons_follow_the_standalone_ones() {
    let sub = |name: &str| RibbonResult { is_subribbon: true, ..ribbon(name) };
    let (fire, main, pen, ricochet, spotted, bulge) = (
        ribbon("RIBBON_BURN"),
        ribbon("RIBBON_MAIN_CALIBER"),
        sub("RIBBON_MAIN_CALIBER_PENETRATION"),
        sub("RIBBON_MAIN_CALIBER_RICOCHET"),
        ribbon("RIBBON_SPOTTED"),
        sub("RIBBON_BULGE"),
    );
    let groups = group_ribbons(vec![&fire, &main, &pen, &bulge, &ricochet, &spotted]);
    let names = |ribbons: &[&RibbonResult]| ribbons.iter().map(|r| r.name.clone()).collect::<Vec<_>>();
    assert_eq!(names(&groups.standalone), ["RIBBON_BURN", "RIBBON_SPOTTED"]);
    assert_eq!(groups.families.len(), 1);
    assert_eq!(
        names(&groups.families[0]),
        ["RIBBON_MAIN_CALIBER", "RIBBON_MAIN_CALIBER_PENETRATION", "RIBBON_BULGE", "RIBBON_MAIN_CALIBER_RICOCHET"]
    );
}

#[test]
fn the_bulge_ribbon_follows_the_main_caliber_one_wherever_it_started() {
    let bulge = ribbon("RIBBON_BULGE");
    let main = ribbon("RIBBON_MAIN_CALIBER");
    let other = ribbon("RIBBON_CITADEL");
    let names = |ribbons: &[&RibbonResult]| ribbons.iter().map(|r| r.name.as_str().to_owned()).collect::<Vec<_>>();

    let mut before = vec![&bulge, &main, &other];
    reorder_bulge_after_main_caliber(&mut before);
    assert_eq!(names(&before), ["RIBBON_MAIN_CALIBER", "RIBBON_BULGE", "RIBBON_CITADEL"]);

    let mut after = vec![&main, &other, &bulge];
    reorder_bulge_after_main_caliber(&mut after);
    assert_eq!(names(&after), ["RIBBON_MAIN_CALIBER", "RIBBON_BULGE", "RIBBON_CITADEL"]);

    let mut absent = vec![&other, &main];
    reorder_bulge_after_main_caliber(&mut absent);
    assert_eq!(names(&absent), ["RIBBON_CITADEL", "RIBBON_MAIN_CALIBER"], "nothing moves without a bulge ribbon");
}

fn interaction(dealt: u64, dealt_pct: f64, received: u64, received_pct: f64) -> DamageInteraction {
    DamageInteraction {
        damage_dealt: dealt,
        damage_dealt_percentage: dealt_pct,
        damage_received: received,
        damage_received_percentage: received_pct,
        ..Default::default()
    }
}

#[test]
fn each_direction_reads_its_own_amount_and_share_and_alt_inverts_the_share() {
    let mut i = interaction(42_000, 56.4, 12_000, 38.1);
    i.damage_dealt_inverse_percentage = 71.2;
    i.damage_received_inverse_percentage = 9.4;

    assert_eq!(interaction_amount(&i, DamageDirection::Dealt), 42_000);
    assert_eq!(interaction_amount(&i, DamageDirection::Received), 12_000);
    assert!((interaction_percentage(&i, DamageDirection::Dealt, false) - 56.4).abs() < 1e-9);
    assert!((interaction_percentage(&i, DamageDirection::Received, false) - 38.1).abs() < 1e-9);
    assert!((interaction_percentage(&i, DamageDirection::Dealt, true) - 71.2).abs() < 1e-9);
    assert!((interaction_percentage(&i, DamageDirection::Received, true) - 9.4).abs() < 1e-9);
}

/// Each ship's line carries that ship's own damage split for the direction shown.
#[test]
fn a_damage_line_splits_its_amount_by_type() {
    let mut row = base_row(1, Relation::new(0), true);
    let target = base_row(2, Relation::new(2), false);
    let mut i = interaction(15_638, 10.0, 4_000, 5.0);
    i.damage_dealt_by_type_full = [("damage_main_ap".to_owned(), 8_910), ("damage_atba_cs".to_owned(), 6_728)].into();
    i.damage_received_by_type_full = [("damage_main_he".to_owned(), 4_000)].into();
    row.damage_interactions = Some([(target.db_id, i)].into_iter().collect());
    let rows = [row.clone(), target];

    let split = |direction| -> Vec<(&'static str, u64)> {
        let lines = damage_interactions(&row, &rows, direction);
        assert_eq!(lines.len(), 1);
        lines[0].by_type.iter().map(|line| (line.label, line.amount)).collect()
    };
    assert_eq!(split(DamageDirection::Dealt), [("AP", 8_910), ("SAP Sec", 6_728)]);
    assert_eq!(split(DamageDirection::Received), [("HE", 4_000)]);
}

/// Each mode says whose total the share is of, and the hint says how to reach the other mode.
#[test]
fn a_damage_share_explains_itself_in_each_mode() {
    wt_translations::set_language(wt_translations::Language::ENGLISH);
    let said = |direction, inverted| share_text(direction, inverted, 34.4, "Yamato", "Iowa");

    assert_eq!(
        said(DamageDirection::Dealt, false),
        "34% of the damage Yamato dealt went to Iowa.\nHold Alt to invert."
    );
    assert_eq!(
        said(DamageDirection::Dealt, true),
        "34% of the damage Iowa received came from Yamato.\nRelease Alt to invert back."
    );
    assert_eq!(
        said(DamageDirection::Received, false),
        "34% of the damage Yamato received came from Iowa.\nHold Alt to invert."
    );
    assert_eq!(
        said(DamageDirection::Received, true),
        "34% of the damage Iowa dealt went to Yamato.\nRelease Alt to invert back."
    );
}

/// Largest share first; a victim with no spotting damage, or one no row names, gets no line.
#[test]
fn spotting_lines_list_named_victims_by_amount() {
    let spotted = |spotting_damage: u64, spotting_damage_percentage: Option<f64>| DamageInteraction {
        spotting_damage,
        spotting_damage_percentage,
        ..Default::default()
    };
    let mut row = base_row(1, Relation::new(0), true);
    row.damage_interactions = Some(
        [
            (AccountId(2), spotted(1_000, Some(20.0))),
            (AccountId(3), spotted(4_000, Some(80.0))),
            (AccountId(4), spotted(0, None)),
            (AccountId(9), spotted(500, Some(10.0))),
        ]
        .into_iter()
        .collect(),
    );
    let named =
        |id: i64, ship: &str| PlayerRow { ship_name: ship.to_string(), ..base_row(id, Relation::new(2), false) };

    assert_eq!(
        spotting_target_rows(&row, &[named(2, "Low"), named(3, "High"), named(4, "None")]),
        vec![
            BreakdownRow { label: "High".to_string(), value: "4,000 (80%)".to_string() },
            BreakdownRow { label: "Low".to_string(), value: "1,000 (20%)".to_string() },
        ]
    );

    // Without a spotting total there is no share to show.
    row.damage_interactions = Some([(AccountId(3), spotted(4_000, None))].into_iter().collect());
    assert_eq!(
        spotting_target_rows(&row, &[named(3, "High")]),
        vec![BreakdownRow { label: "High".to_string(), value: "4,000".to_string() }]
    );
}

/// Each figure is split by its own parts, then by the ship the aircraft came from, largest first.
/// An enemy no row names gets no line, and neither does one whose aircraft were not hit.
#[test]
fn anti_air_damage_and_plane_kills_list_the_ships_the_aircraft_came_from() {
    let hit = |anti_air_damage: u64, planes_killed: u64| DamageInteraction {
        anti_air_damage: Some(anti_air_damage),
        planes_killed: Some(planes_killed),
        ..Default::default()
    };
    let line = |label: &str, value: &str| BreakdownRow { label: label.to_owned(), value: value.to_owned() };
    let mut row = base_row(1, Relation::new(0), true);
    row.anti_air_damage = Some(8_000);
    row.anti_air_damage_breakdown = Some(vec![line("Bombers", "8,000")]);
    row.planes_killed = Some(5);
    row.planes_killed_by_kind = Some(vec![line("Bombers", "5")]);
    row.damage_interactions = Some(
        [
            (AccountId(2), hit(2_000, 0)),
            (AccountId(3), hit(6_000, 5)),
            (AccountId(4), hit(0, 0)),
            (AccountId(9), hit(1, 1)),
        ]
        .into_iter()
        .collect(),
    );
    let named =
        |id: i64, ship: &str| PlayerRow { ship_name: ship.to_string(), ..base_row(id, Relation::new(2), false) };
    let rows = [named(2, "Midway"), named(3, "Hakuryu"), named(4, "Yamato")];

    assert_eq!(
        anti_air_parts(&row, &rows),
        vec![vec![line("Bombers", "8,000")], vec![line("Hakuryu", "6,000 (75%)"), line("Midway", "2,000 (25%)")]]
    );
    assert_eq!(plane_kill_parts(&row, &rows), vec![vec![line("Bombers", "5")], vec![line("Hakuryu", "5 (100%)")]]);

    let idle = PlayerRow { anti_air_damage: Some(0), planes_killed: Some(0), ..base_row(5, Relation::new(1), false) };
    let detail = |row: &PlayerRow, col| has_column_detail(col, row, &rows, false, Perspectives::Own);
    for col in [ReplayColumn::AntiAirDamage, ReplayColumn::PlanesKilled] {
        assert!(detail(&row, col), "{col:?} has parts to show");
        assert!(!detail(&idle, col), "{col:?} has nothing to split");
    }
}

fn open_detail(
    row: PlayerRow,
    columns: Vec<ReplayColumn>,
    debug: bool,
) -> (HeadlessWindow, RwSignal<bool, zgui::reactive::LocalStorage>) {
    open_detail_with(row, columns, debug, Perspectives::Own, Rc::new(std::cell::Cell::new(None)))
}

/// Each of `columns`' parts of `row`'s detail, of a battle read from `perspectives`. `art` is
/// handed the art the parts draw from.
fn open_detail_with(
    row: PlayerRow,
    columns: Vec<ReplayColumn>,
    debug: bool,
    perspectives: Perspectives,
    art: Rc<std::cell::Cell<Option<GameArt>>>,
) -> (HeadlessWindow, RwSignal<bool, zgui::reactive::LocalStorage>) {
    open_detail_among(row, Vec::new(), columns, debug, perspectives, art)
}

/// As `open_detail_with`, in a battle where `others` play beside `row`.
fn open_detail_among(
    row: PlayerRow,
    others: Vec<PlayerRow>,
    columns: Vec<ReplayColumn>,
    debug: bool,
    perspectives: Perspectives,
    art: Rc<std::cell::Cell<Option<GameArt>>>,
) -> (HeadlessWindow, RwSignal<bool, zgui::reactive::LocalStorage>) {
    let alt = Rc::new(std::cell::Cell::new(None));
    let handed = Rc::clone(&alt);
    let window = HeadlessWindow::open(HeadlessOptions::new(WindowSize { width: 900.0, height: 600.0 }), move || {
        let alt_held = RwSignal::new_local(false);
        handed.set(Some(alt_held));
        let row = Arc::new(row.clone());
        let rows: super::Rows = std::iter::once((*row).clone()).chain(others.iter().cloned()).collect();
        let shared = GameArt::new();
        art.set(Some(shared));
        let parts: Vec<AnyView> = columns
            .iter()
            .map(|column| {
                AnyView::new(view! {
                    ColumnDetail(
                        column = *column,
                        id = RowId::from_position(0),
                        row = Arc::clone(&row),
                        rows = Arc::clone(&rows),
                        debug = debug,
                        alt_held = alt_held,
                        art = shared,
                        perspectives = perspectives
                    )
                })
            })
            .collect();
        view! {
            ShellHarness(theme = ThemeChoice::Dark) {{parts}}
        }
    })
    .expect("the detail opens");
    (window, alt.get().expect("the view was built"))
}

/// Each achievement is one tile, and only one earned more than once carries a count.
#[test]
fn achievements_are_tiles_counted_only_above_one() {
    let achievement = |name: &str, count| AchievementResult {
        name: name.to_string(),
        display_name: name.to_string(),
        description: String::new(),
        icon_key: name.to_string(),
        count,
    };
    let mut row = base_row(1, Relation::new(0), true);
    row.achievements = vec![achievement("Kraken", 1), achievement("Fireproof", 3)];

    let (window, _) = open_detail(row, vec![ReplayColumn::Name], false);

    assert!(window.by_test_id("replay-achievement").is_some());
    assert!(window.by_attribute("data-count-of", "Fireproof").is_some(), "a repeated award has a count");
    assert!(window.by_attribute("data-count-of", "Kraken").is_none(), "a single award has none");
}

/// An enemy's build stays hidden unless debug mode lifts it or another recording of the battle
/// merged in shows it.
#[test]
fn an_enemy_build_shows_only_in_debug_mode_or_once_merged() {
    let mut row = base_row(2, Relation::new(2), false);
    row.skill_hover_text = Some("Captain".to_string());

    let (window, _) = open_detail(row.clone(), vec![ReplayColumn::Skills], false);
    assert!(window.by_test_id("replay-build").is_none());
    assert!(!has_column_detail(ReplayColumn::Skills, &row, &[], false, Perspectives::Own));

    drop(window);
    let (window, _) = open_detail(row.clone(), vec![ReplayColumn::Skills], true);
    assert!(window.by_test_id("replay-build").is_some(), "debug mode shows it");

    drop(window);
    let unread = Rc::new(std::cell::Cell::new(None));
    let (window, _) = open_detail_with(row.clone(), vec![ReplayColumn::Skills], false, Perspectives::Merged, unread);
    assert!(window.by_test_id("replay-build").is_some(), "a merged recording shows it");
    assert!(has_column_detail(ReplayColumn::Skills, &row, &[], false, Perspectives::Merged));
}

/// A consumable's long name wraps inside its own column rather than running under the counts.
#[test]
fn a_long_consumable_name_stays_clear_of_the_counts() {
    let mut row = base_row(1, Relation::new(0), true);
    row.consumables = vec![ConsumableResult {
        // One word wider than the column: a word that cannot fit is broken rather than overflowing.
        display_name: "AuxiliaryAndTorpedoWeaponryCoordination".to_string(),
        description: String::new(),
        icon_key: "PCY045_CallFightersPremium".to_string(),
        charges_used: 1,
        total_charges: ChargeCount::Finite(3),
        recipients: Vec::new(),
    }];

    let (window, _) = open_detail(row, vec![ReplayColumn::Skills], false);

    let label = window.by_class("wt-xr-table__label").expect("the consumable is named");
    let label = window.bounds(label).expect("the name has a box");
    let count = window.by_class("wt-xr-table__count").expect("the counts have a column");
    let count = window.bounds(count).expect("the count has a box");
    assert!(
        label.origin.x.0 + label.size.width.0 <= count.origin.x.0,
        "the name {label:?} ends before the counts {count:?}"
    );
    assert!(label.size.height.0 > count.size.height.0, "the name takes a second line");
}

/// A player with no consumables of their own still lists the support consumables they received,
/// each naming who sent it, under the total.
#[test]
fn received_support_consumables_name_their_sender() {
    let support = |name: &str, ship: &str, count: u32| ReceivedSupport {
        display_name: name.to_string(),
        description: String::new(),
        icon_key: format!("PCY_{name}"),
        caster_entity_id: EntityId::from(9u32),
        caster_ship_id: GameParamId::from(4_181_669_840u64),
        caster_ship_name: Some(ship.to_string()),
        caster_player_name: "caster".to_string(),
        count,
    };
    let mut row = base_row(1, Relation::new(0), true);
    row.supports_received =
        [support("Main Battery Support", "New Jersey", 2), support("Repair Party Support", "New Jersey", 1)]
            .into_iter()
            .collect();

    let (mut window, _) = open_detail(row, vec![ReplayColumn::Skills], false);

    let heading = t!("ui-replay-sections-supports_received", total = 3).into_owned();
    assert!(window.by_label(&heading).is_some(), "the total is shown");
    let twice = t!(
        "ui-replay-consumable_received_from",
        consumable = "Main Battery Support",
        ship = "New Jersey",
        player = "caster",
        count = 2
    )
    .into_owned();
    assert!(window.by_label(&twice).is_some(), "{twice:?} is listed");
    let once = t!(
        "ui-replay-consumable_received_from",
        consumable = "Repair Party Support",
        ship = "New Jersey",
        player = "caster",
        count = 1
    )
    .into_owned();
    assert!(window.by_label(&once).is_some(), "{once:?} is listed");
}

/// A row whose figures are under NDA shows the NDA line under its damage, not the breakdown.
#[test]
fn a_hidden_row_shows_no_damage_breakdown() {
    let mut row = base_row(2, Relation::new(2), false);
    row.is_test_ship = true;
    row.damage_interactions = Some([(AccountId(1), interaction(1_000, 10.0, 0, 0.0))].into_iter().collect());

    let (window, _) = open_detail(row, vec![ReplayColumn::ActualDamage], false);

    assert!(window.by_attribute("data-column", "ActualDamage").is_some(), "the column still shows its line");
    assert!(window.by_test_id("replay-damage-interactions").is_none());
}

/// Alt changes something only where a shown damage column draws a share line: a nonzero amount, to
/// a player the table names, on a row whose figures may be shown.
#[test]
fn alt_names_a_mode_only_over_damage_shares_on_screen() {
    let mut open = base_row(1, Relation::new(0), true);
    open.damage_interactions = Some([(AccountId(2), interaction(1_000, 10.0, 0, 0.0))].into_iter().collect());
    let other = base_row(2, Relation::new(2), false);
    let rows = [open.clone(), other];
    let bare = PlayerRow { damage_interactions: Some(Default::default()), ..base_row(3, Relation::new(1), false) };
    let hidden = PlayerRow { manual_stat_hide_toggle: true, ..open.clone() };
    let dealt = [ReplayColumn::Name, ReplayColumn::ActualDamage];

    assert!(shows_damage_shares(&open, &rows, &dealt, false));
    assert!(!shows_damage_shares(&open, &rows, &[ReplayColumn::Name, ReplayColumn::Kills], false), "no damage column");
    assert!(!shows_damage_shares(&open, &rows, &[ReplayColumn::ReceivedDamage], false), "nothing was received");
    assert!(!shows_damage_shares(&open, &rows[..1], &dealt, false), "the other player is not in the table");
    assert!(!shows_damage_shares(&bare, &rows, &dealt, false), "the row has no shares");
    assert!(!shows_damage_shares(&hidden, &rows, &dealt, false), "the row's figures are under NDA");
    assert!(shows_damage_shares(&hidden, &rows, &dealt, true), "unless debug mode lifts it");
}

/// An open row tells its panel it lists damage shares while its damage column's part is built,
/// and stops when the part goes.
#[test]
fn an_open_row_reports_its_shares_while_a_damage_column_is_shown() {
    let mut row = base_row(1, Relation::new(0), true);
    row.damage_interactions = Some([(AccountId(2), interaction(1_000, 10.0, 0, 0.0))].into_iter().collect());
    let handed = Rc::new(std::cell::Cell::new(None));
    let built = Rc::clone(&handed);
    let mut window =
        HeadlessWindow::open(HeadlessOptions::new(WindowSize { width: 900.0, height: 600.0 }), move || {
            let shown = RwSignal::new_local(true);
            let share_rows = ShareRows::new();
            built.set(Some((shown, share_rows)));
            let row = Arc::new(row.clone());
            let rows: super::Rows = Arc::from(vec![(*row).clone(), base_row(2, Relation::new(2), false)]);
            let art = GameArt::new();
            let part = move || {
                shown.get().then(|| {
                    AnyView::new(view! {
                        ColumnDetail(
                            column = ReplayColumn::ActualDamage,
                            id = RowId::from_position(0),
                            row = Arc::clone(&row),
                            rows = Arc::clone(&rows),
                            debug = false,
                            alt_held = false,
                            art = art,
                            perspectives = Perspectives::Own,
                            share_rows = share_rows
                        )
                    })
                })
            };
            view! {
                ShellHarness(theme = ThemeChoice::Dark) {{part}}
            }
        })
        .expect("the detail opens");
    let (shown, share_rows) = handed.get().expect("the view was built");
    assert!(share_rows.any(), "the damage column lists the row's shares");

    shown.set(false);
    window.advance(std::time::Duration::from_millis(32));
    assert!(!share_rows.any(), "with no damage column shown there is nothing for Alt to flip");
}

/// A game icon read from the build replaces the name the tile shows until then.
#[test]
fn an_achievement_draws_its_icon_once_read() {
    let mut row = base_row(1, Relation::new(0), true);
    row.achievements = vec![AchievementResult {
        name: "Kraken".to_string(),
        display_name: "Kraken".to_string(),
        description: String::new(),
        icon_key: "kraken".to_string(),
        count: 1,
    }];
    let art = Rc::new(std::cell::Cell::new(None));
    let (mut window, _) = open_detail_with(row, vec![ReplayColumn::Name], false, Perspectives::Own, Rc::clone(&art));
    assert!(window.by_class("wt-game-icon").is_none(), "the name stands in until the icon is read");

    let art: GameArt = art.get().expect("the view was built");
    art.insert_for_test(ArtKey::Achievement("kraken".to_string()), Art::Raster(ImageBytes::new(pixel_png())));
    window.advance(std::time::Duration::from_millis(32));
    assert!(window.by_class("wt-game-icon").is_some(), "the icon is drawn");
}

/// A one-pixel PNG.
fn pixel_png() -> Vec<u8> {
    let mut png = Vec::new();
    image::RgbaImage::new(1, 1)
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .expect("a pixel encodes");
    png
}

/// Holding Alt flips every share to the other player's total.
#[test]
fn alt_flips_the_shares_shown() {
    let mut row = base_row(1, Relation::new(0), true);
    let mut shared = interaction(1_000, 10.0, 0, 0.0);
    shared.damage_dealt_inverse_percentage = 90.0;
    row.damage_interactions = Some([(AccountId(1), shared)].into_iter().collect());

    let (mut window, alt) = open_detail(row, vec![ReplayColumn::ActualDamage], false);
    assert!(window.by_label("1,000 (10%)").is_some(), "the plain share is of this row's total");

    alt.set(true);
    window.advance(std::time::Duration::from_millis(16));
    assert!(window.by_label("1,000 (90%)").is_some(), "Alt shows the other player's share");
}

/// The Kills column lists each ship the row destroyed in kill order, by ship, armament and time,
/// with the player on the ship's hover; a kill whose cause the game did not name shows a dash.
#[test]
fn the_kills_column_lists_the_ships_destroyed() {
    let kill = |victim: u32, cause: Option<DeathCause>, secs: u64| Kill {
        killer: Some(EntityId::from(1u32)),
        victim: EntityId::from(victim),
        cause: cause.map(Recognized::Known),
        at: Some(std::time::Duration::from_secs(secs)),
    };
    let mut row = base_row(1, Relation::new(0), true);
    let yamato = PlayerRow {
        ship_name: "Yamato".to_string(),
        clan_tag: Some("[RED]".to_string()),
        ..base_row(5, Relation::new(2), false)
    };
    let gearing = PlayerRow { ship_name: "Gearing".to_string(), ..base_row(6, Relation::new(2), false) };
    let own = Perspectives::Own;
    assert!(!has_column_detail(ReplayColumn::Kills, &row, &[], false, own), "nothing destroyed, nothing to open");

    row.frags = vec![kill(5, Some(DeathCause::DiveBomber), 300), kill(6, None, 410)];
    assert!(has_column_detail(ReplayColumn::Kills, &row, &[], false, own));

    let unread = Rc::new(std::cell::Cell::new(None));
    let (mut window, _) = open_detail_among(row, vec![yamato, gearing], vec![ReplayColumn::Kills], false, own, unread);

    assert!(window.by_test_id("replay-kill-lines").is_some());
    let tops = |window: &mut HeadlessWindow, labels: &[&str]| -> Vec<f32> {
        labels
            .iter()
            .map(|label| {
                let element = window.by_label(label).unwrap_or_else(|| panic!("{label} is listed"));
                window.bounds(element).expect("the line is drawn").origin.y.0
            })
            .collect()
    };
    let first = tops(&mut window, &["Yamato", "Bombs", "5:00"]);
    let second = tops(&mut window, &["Gearing", "-", "6:50"]);
    assert!(first.iter().all(|top| *top == first[0]), "one line per kill: {first:?}");
    assert!(second.iter().all(|top| *top == second[0]), "a dash holds the missing cause's place: {second:?}");
    assert!(first[0] < second[0], "in kill order");

    let ship = window.by_label("Yamato").expect("the victim is listed");
    window.hover(ship).expect("the ship has a box");
    window.advance(std::time::Duration::from_millis(800));
    assert!(window.by_label("[RED] Player5").is_some(), "the ship's hover names its player");
}

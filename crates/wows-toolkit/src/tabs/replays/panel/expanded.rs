//! A player row's expanded detail, each column's part under its own header: achievements,
//! ribbons, damage events and the effective fire chance under Name, the build under Skills, the
//! ships destroyed under Kills, and the damage, potential, hits and spotting breakdowns under their
//! own columns.
//!
//! Game icons are drawn from the build's files once read, and as their names until then or where
//! the build has none.

use std::borrow::Borrow;
use std::cmp::Reverse;
use std::collections::HashSet;
use std::rc::Rc;
use std::sync::Arc;

use wows_replay_insights::battle_report::AchievementResult;
use wows_replay_insights::battle_report::ConsumableResult;
use wows_replay_insights::battle_report::DAMAGE_DESCRIPTIONS;
use wows_replay_insights::battle_report::DamageInteraction;
use wows_replay_insights::battle_report::ReceivedSupports;
use wows_replay_insights::battle_report::RibbonResult;
use wows_replay_insights::fire_chance::analysis::PerShipFireChance;
use wows_replays::types::AccountId;
use wows_toolkit_replay_data::columns::NDA;
use wows_toolkit_replay_data::columns::ReplayColumn;
use wows_toolkit_replay_data::damage_mix::DamageLine;
use wows_toolkit_replay_data::fire_chance::FireChance;
use wows_toolkit_replay_data::fire_chance::FireChanceNames;
use wows_toolkit_replay_data::kills::frag_lines;
use wows_toolkit_replay_data::load::Perspectives;
use wows_toolkit_replay_data::model::PlayerRow;
use wows_toolkit_replay_data::model::separate_number;
use wows_toolkit_viewmodel::breakdown::BreakdownRow;
use wows_toolkit_viewmodel::fire_chance;
use wowsunpack::game_types::ChargeCount;
use wt_translations::t;
use zgui::component;
use zgui::css;
use zgui::reactive::LocalStorage;
use zgui::reactive::RenderEffect;
use zgui::reactive::RwSignal;
use zgui::reactive::Signal;
use zgui::reactive::on_cleanup_local;
use zgui::reactive::prelude::Get;
use zgui::reactive::prelude::Update;
use zgui::reactive::prelude::With;
use zgui::reactive::prelude::WithUntracked;
use zgui::reactive::use_local_context;
use zgui::view;
use zgui::view::AnyView;
use zgui::view::IntoView;
use zgui::view::install_stylesheet;
use zgui_ui::ButtonProps;
use zgui_ui::ButtonSize;
use zgui_ui::ButtonVariant;

use crate::build_view;
use crate::build_view::BuildSections;
use crate::build_view::heading;
use crate::build_view::ruled;
use crate::build_view::separator;
use crate::build_view::text;
use crate::build_view::text_row;
use crate::game_art::ArtKey;
use crate::game_art::GameArt;
use crate::game_icon::Backdrop;
use crate::game_icon::Icon;
use crate::game_icon::icon_tip;
use crate::game_icon::with_tip;
use crate::icons::AppIconProps;
use crate::shell::Shell;
use crate::shell::tabs::ModeHint;
use crate::shell::tabs::ModifierKey;
use crate::tabs::replays::table::RowId;

const SHEET: &str = "wt-replay-expanded";

/// Sub-ribbons are drawn larger than the build icons.
const LARGE_ICON_SIZE: f32 = 32.0;
const RIBBON_ICON_SIZE: f32 = 64.0;
const CONSUMABLE_ICON_SIZE: f32 = 20.0;
const RIBBON_TILE_GAP: f32 = 6.0;
/// A tile grid never asks for less than this many tiles a line, so a narrow Name column still
/// lays them out as a grid.
const RIBBON_GRID_MIN_TILES: usize = 4;

const CSS: &str = css!(
    ".wt-xr-frame {
        display: flex;
        flex-direction: column;
        padding: 4px 2px 0 2px;
    }
    .wt-xr-well {
        display: flex;
        flex-direction: column;
        gap: 4px;
        padding: 4px;
        font-size: 12px;
        line-height: 15px;
        border: 1px solid var(--lui-color-border-bright);
        background-color: rgba(0, 0, 0, 0.05);
        box-shadow: inset 0 1px 0 0 rgba(0, 0, 0, 0.14), inset 0 2px 0 0 rgba(0, 0, 0, 0.07),
            inset 0 -1px 0 0 rgba(255, 255, 255, 0.7);
    }
    .wt-pt-grid .lui-grid__detail-fade {
        background: linear-gradient(to right, transparent, color-mix(in srgb, black 5%, var(--lui-grid-ground)));
    }
    @media (prefers-color-scheme: dark) {
        .wt-xr-well {
            background-color: rgba(0, 0, 0, 0.18);
            box-shadow: inset 0 1px 0 0 rgba(0, 0, 0, 0.45), inset 0 2px 0 0 rgba(0, 0, 0, 0.22),
                inset 0 -1px 0 0 rgba(255, 255, 255, 0.07);
        }
        .wt-pt-grid .lui-grid__detail-fade {
            background: linear-gradient(to right, transparent, color-mix(in srgb, black 18%, var(--lui-grid-ground)));
        }
    }
    .wt-xr-col {
        display: flex;
        flex-direction: column;
        gap: 3px;
        min-width: 0;
        font-size: 12px;
    }
    .wt-xr-col--name { gap: 2px; padding-left: 8px; }
    .wt-xr-dim { color: var(--wt-color-text-dim); }
    .wt-xr-faint { color: var(--wt-color-text-faint); }
    .wt-xr-grid {
        display: flex;
        flex-direction: row;
        align-items: flex-start;
        gap: 8px;
        font-size: 12px;
    }
    .wt-xr-grid__col { display: flex; flex-direction: column; gap: 1px; }
    .wt-xr-grid__col--end { align-items: flex-end; }
    .wt-xr-key { display: flex; flex-direction: row; align-items: center; gap: 4px; }
    .wt-xr-swatch { flex: none; width: 8px; height: 8px; }
    .wt-xr-tiles {
        display: flex;
        flex-direction: row;
        flex-wrap: wrap;
        align-items: flex-start;
        gap: 6px;
        min-width: 100%;
    }
    .wt-xr-tiles--end { align-items: flex-end; }
    .wt-xr-ribbons { display: flex; flex-direction: column; gap: 12px; }
    .wt-xr-tile {
        display: flex;
        flex-direction: column;
        align-items: center;
        flex: none;
        gap: 2px;
        width: 64px;
        text-align: center;
        font-size: 12px;
    }
    .wt-xr-table { display: flex; flex-direction: column; gap: 2px; }
    .wt-xr-table__row { display: flex; flex-direction: row; align-items: center; gap: 8px; }
    .wt-xr-table__name { display: flex; flex-direction: row; align-items: center; gap: 4px; flex: none; width: 170px; }
    .wt-xr-table__label { flex: 1 1 auto; min-width: 0; white-space: normal; overflow-wrap: anywhere; }
    .wt-xr-table__count { flex: none; width: 64px; }
    .wt-xr-table__head { font-weight: 600; }
    .wt-xr-table__recipient { padding-left: 28px; }
    .wt-xr-fire__headline { display: flex; flex-direction: row; align-items: center; gap: 8px; }
    .wt-xr-fire__counts {
        display: flex;
        flex-direction: row;
        align-items: center;
        gap: 4px;
        font-weight: 600;
    }
    .wt-xr-mono { font-family: monospace; display: flex; flex-direction: column; }
    .wt-xr-tally { display: flex; flex-direction: column; gap: 1px; }
    .wt-xr-tally__row { display: flex; flex-direction: row; align-items: flex-start; gap: 8px; }
    .wt-xr-tally__count { flex: none; width: 44px; text-align: right; }
    .wt-xr-ship { display: flex; flex-direction: column; gap: 1px; }
    .wt-xr-ship__line { display: flex; flex-direction: row; align-items: center; gap: 8px; }
    .wt-xr-ship__name { flex: none; width: 160px; white-space: normal; overflow-wrap: anywhere; }
    .wt-xr-ship__rate { flex: none; min-width: 44px; text-align: right; }
    .wt-xr-ship__counts { padding-left: 168px; }"
);

/// Whether a damage line is damage this row dealt, or damage it received.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DamageDirection {
    Dealt,
    Received,
}

impl DamageDirection {
    /// What `column`'s figure counts, for the columns whose ships' shares Alt inverts.
    fn of(column: ReplayColumn) -> Option<Self> {
        match column {
            ReplayColumn::ActualDamage => Some(Self::Dealt),
            ReplayColumn::ReceivedDamage => Some(Self::Received),
            _ => None,
        }
    }
}

/// The rows a table shows, shared by every row's detail.
pub type Rows = Arc<[PlayerRow]>;

/// The mode Alt puts the damage breakdowns in, as the status bar names it.
pub const SHARE_MODE: ModeHint = ModeHint { key: ModifierKey::Alt, name_key: "ui-replay-damage_share-mode" };

/// Whether Alt changes anything in `row`'s detail: a shown damage column draws at least one share
/// line, which takes a nonzero amount to a player `rows` names.
pub fn shows_damage_shares(row: &PlayerRow, rows: &[PlayerRow], columns: &[ReplayColumn], debug: bool) -> bool {
    let Some(interactions) = row.damage_interactions.as_ref() else { return false };
    if row.should_hide_stats() && !debug {
        return false;
    }

    columns.iter().filter_map(|column| DamageDirection::of(*column)).any(|direction| {
        interactions.iter().any(|(account_id, interaction)| {
            interaction_amount(interaction, direction) > 0 && rows.iter().any(|other| other.db_id == *account_id)
        })
    })
}

/// The damage columns of one panel's open rows whose part lists damage shares.
#[derive(Clone, Copy)]
pub struct ShareRows(RwSignal<HashSet<(RowId, ReplayColumn)>, LocalStorage>);

impl ShareRows {
    pub fn new() -> Self {
        Self(RwSignal::new_local(HashSet::new()))
    }

    pub(super) fn mark(self, row: RowId, column: ReplayColumn, shows: bool) {
        // `try_`, as a row's cleanup can run after the panel's control is gone.
        let part = (row, column);
        if self.0.try_with_untracked(|parts| parts.contains(&part) != shows) != Some(true) {
            return;
        }
        self.0.update(|parts| {
            if shows {
                parts.insert(part);
            } else {
                parts.remove(&part);
            }
        });
    }

    /// Whether any part lists them. Reactive.
    pub fn any(self) -> bool {
        self.0.with(|parts| !parts.is_empty())
    }
}

impl Default for ShareRows {
    fn default() -> Self {
        Self::new()
    }
}

/// Whether `column` has detail to draw for `row`, so a table knows which cells grow.
/// `perspectives` says whose recordings the battle was read from.
pub fn has_column_detail(
    column: ReplayColumn,
    row: &PlayerRow,
    rows: &[PlayerRow],
    debug: bool,
    perspectives: Perspectives,
) -> bool {
    let hidden = row.should_hide_stats() && !debug;
    match column {
        ReplayColumn::Name => {
            !row.achievements.is_empty()
                || !row.ribbons.is_empty()
                || has_damage_events(row)
                || row.fire_chance.is_some()
        }
        ReplayColumn::Skills => build_has_content(row, debug, perspectives),
        ReplayColumn::ActualDamage => {
            hidden || row.actual_damage_by_type.is_some() || row.damage_interactions.is_some()
        }
        ReplayColumn::ReceivedDamage => {
            hidden || row.received_damage_by_type.is_some() || row.damage_interactions.is_some()
        }
        ReplayColumn::PotentialDamage => hidden || row.potential_damage_breakdown.is_some(),
        ReplayColumn::Hits => hidden || row.hits_breakdown.is_some(),
        ReplayColumn::SpottingDamage => {
            row.spotting_damage_breakdown.is_some() || !spotting_target_rows(row, rows).is_empty()
        }
        ReplayColumn::Kills => !row.frags.is_empty(),
        ReplayColumn::AntiAirDamage => hidden || !anti_air_parts(row, rows).is_empty(),
        ReplayColumn::PlanesKilled => !plane_kill_parts(row, rows).is_empty(),
        _ => false,
    }
}

/// One column's part of `row`'s detail, in a sunk well under the column's own header; nothing
/// when the column has none. A damage column's part tells `share_rows` while it lists damage
/// shares.
#[allow(clippy::too_many_arguments, reason = "each prop is a named field of the props builder")]
#[component]
pub fn ColumnDetail(
    column: ReplayColumn,
    id: RowId,
    row: Arc<PlayerRow>,
    rows: Rows,
    #[prop(into)] debug: Signal<bool, LocalStorage>,
    #[prop(into)] alt_held: Signal<bool, LocalStorage>,
    art: GameArt,
    /// Whose recordings the battle was read from.
    perspectives: Perspectives,
    #[prop(optional)] share_rows: Option<ShareRows>,
) -> impl IntoView {
    build_view::install();
    install_stylesheet(SHEET, CSS);
    let shell = use_local_context::<Shell>();

    if let Some(share_rows) = share_rows
        && matches!(column, ReplayColumn::ActualDamage | ReplayColumn::ReceivedDamage)
    {
        let marked = Arc::clone(&row);
        let named = Arc::clone(&rows);
        let marking = RenderEffect::new(move |_| {
            share_rows.mark(id, column, shows_damage_shares(&marked, &named, &[column], debug.get()));
        });
        on_cleanup_local(move || {
            drop(marking);
            share_rows.mark(id, column, false);
        });
    }

    move || {
        let debug = debug.get();
        let hidden = row.should_hide_stats() && !debug;
        match column {
            ReplayColumn::Name => name_section(&row, debug, shell, art),
            ReplayColumn::Skills => build_section(&row, debug, perspectives, art),
            ReplayColumn::ActualDamage | ReplayColumn::ReceivedDamage if hidden => Some(nda_text()),
            ReplayColumn::ActualDamage => damage_section(&row, &rows, DamageDirection::Dealt, alt_held),
            ReplayColumn::ReceivedDamage => damage_section(&row, &rows, DamageDirection::Received, alt_held),
            ReplayColumn::PotentialDamage if hidden => Some(nda_text()),
            ReplayColumn::PotentialDamage => row.potential_damage_breakdown.as_deref().map(breakdown_grid),
            ReplayColumn::Hits if hidden => Some(nda_text()),
            ReplayColumn::Hits => row.hits_breakdown.as_deref().map(breakdown_grid),
            ReplayColumn::SpottingDamage => spotting_section(&row, &rows),
            ReplayColumn::Kills => kills_section(&row, &rows),
            ReplayColumn::AntiAirDamage if hidden => Some(nda_text()),
            ReplayColumn::AntiAirDamage => breakdown_section(&anti_air_parts(&row, &rows)),
            ReplayColumn::PlanesKilled => breakdown_section(&plane_kill_parts(&row, &rows)),
            _ => None,
        }
        .map(|content| {
            AnyView::new(view! {
                box(class = "wt-xr-frame", attr:data-column = format!("{column:?}")) {
                    column(class = "wt-xr-well") {{content}}
                }
            })
        })
    }
}

fn classed_text(class: &'static str, text: impl Into<String>) -> AnyView {
    let text = text.into();
    AnyView::new(view! { text(class = class) {{text}} })
}

fn nda_text() -> AnyView {
    text(NDA)
}

/// A label-and-value listing: labels in one column and values in another, so the two line up.
fn breakdown_grid(rows: &[BreakdownRow]) -> AnyView {
    let labels: Vec<AnyView> = rows.iter().map(|row| text(row.label.clone())).collect();
    let values: Vec<AnyView> = rows.iter().map(|row| text(row.value.clone())).collect();
    AnyView::new(view! {
        row(class = "wt-xr-grid") {
            column(class = "wt-xr-grid__col") {{labels}}
            column(class = "wt-xr-grid__col wt-xr-grid__col--end") {{values}}
        }
    })
}

/// The per-type damage listing, each type with the colour key its stretch of the cell's bar uses.
fn damage_lines_grid(lines: &[DamageLine]) -> AnyView {
    let keys: Vec<AnyView> = lines
        .iter()
        .map(|line| {
            let [r, g, b] = line.kind.rgb();
            // The theme's `--wt-damage-<kind>`, which darkens the key on light themes.
            let kind = format!("{:?}", line.kind).to_lowercase();
            let color = format!("var(--wt-damage-{kind}, rgb({r}, {g}, {b}))");
            let label = line.label.to_owned();
            AnyView::new(view! {
                row(class = "wt-xr-key") {
                    box(class = "wt-xr-swatch", style:background-color = color)
                    text {{label}}
                }
            })
        })
        .collect();
    let values: Vec<AnyView> = lines.iter().map(|line| text(separate_number(line.amount))).collect();
    AnyView::new(view! {
        row(class = "wt-xr-grid", attr:data-testid = "replay-damage-lines") {
            column(class = "wt-xr-grid__col") {{keys}}
            column(class = "wt-xr-grid__col wt-xr-grid__col--end") {{values}}
        }
    })
}

fn has_damage_events(row: &PlayerRow) -> bool {
    row.fires.is_some() || row.floods.is_some() || row.citadels.is_some() || row.crits.is_some()
}

/// Name's detail: achievements, ribbons, damage events, then the effective fire chance.
fn name_section(row: &PlayerRow, debug: bool, shell: Option<Shell>, art: GameArt) -> Option<AnyView> {
    let has_achievements = !row.achievements.is_empty();
    let has_ribbons = !row.ribbons.is_empty();
    let has_events = has_damage_events(row);
    let fire = fire_chance_section(row, debug, shell);
    if !has_achievements && !has_ribbons && !has_events && fire.is_none() {
        return None;
    }

    let mut parts: Vec<AnyView> = Vec::new();
    if has_achievements {
        parts.push(heading(t!("ui-replay-sections-achievements").into_owned()));
        parts.push(achievements_view(&row.achievements, art));
    }
    if has_ribbons {
        if has_achievements {
            parts.push(separator());
        }
        parts.push(heading(t!("ui-replay-sections-ribbons").into_owned()));
        let mut ribbons: Vec<&RibbonResult> = row.ribbons.iter().collect();
        ribbons.sort_by(|a, b| a.name.cmp(&b.name));
        reorder_bulge_after_main_caliber(&mut ribbons);
        parts.push(ribbons_view(ribbons, art));
    }
    if has_events {
        if has_achievements || has_ribbons {
            parts.push(separator());
        }
        parts.push(heading(t!("ui-replay-sections-damage_events").into_owned()));
        parts.push(if row.should_hide_stats() && !debug {
            nda_text()
        } else {
            breakdown_grid(&damage_event_rows(row))
        });
    }
    if let Some(fire) = fire {
        if has_achievements || has_ribbons || has_events {
            parts.push(separator());
        }
        parts.push(fire);
    }

    Some(AnyView::new(view! { column(class = "wt-xr-col wt-xr-col--name") {{parts}} }))
}

/// The damage events a row records: one line per event kind the battle produced.
fn damage_event_rows(row: &PlayerRow) -> Vec<BreakdownRow> {
    [
        (t!("ui-replay-column-fires"), row.fires),
        (t!("ui-replay-column-floods"), row.floods),
        (t!("ui-replay-column-citadels"), row.citadels),
        (t!("ui-replay-column-crits"), row.crits),
    ]
    .into_iter()
    .filter_map(|(label, count)| {
        count.map(|count| BreakdownRow { label: label.into_owned(), value: separate_number(count) })
    })
    .collect()
}

/// RIBBON_BULGE goes immediately after RIBBON_MAIN_CALIBER when both
/// are present.
fn reorder_bulge_after_main_caliber(ribbons: &mut Vec<&RibbonResult>) {
    let Some(main_caliber) = ribbons.iter().position(|r| r.name == "RIBBON_MAIN_CALIBER") else {
        return;
    };
    let Some(bulge_at) = ribbons.iter().position(|r| r.name == "RIBBON_BULGE") else {
        return;
    };
    let bulge = ribbons.remove(bulge_at);
    let insert_at = if bulge_at < main_caliber { main_caliber } else { main_caliber + 1 };
    ribbons.insert(insert_at, bulge);
}

/// Ribbons split for display: those with no sub-ribbons, and each ribbon that has some followed
/// by them.
struct RibbonGroups<'a> {
    standalone: Vec<&'a RibbonResult>,
    families: Vec<Vec<&'a RibbonResult>>,
}

/// The name order already places each sub-ribbon after its parent, so a sub-ribbon belongs to the
/// nearest ribbon before it that is not one.
fn group_ribbons(ordered: Vec<&RibbonResult>) -> RibbonGroups<'_> {
    let mut runs: Vec<Vec<&RibbonResult>> = Vec::new();
    for ribbon in ordered {
        match runs.last_mut() {
            Some(run) if ribbon.is_subribbon => run.push(ribbon),
            _ => runs.push(vec![ribbon]),
        }
    }
    let mut standalone = Vec::new();
    let mut families = Vec::new();
    for run in runs {
        match run.as_slice() {
            [only] if !only.is_subribbon => standalone.push(*only),
            _ => families.push(run),
        }
    }
    RibbonGroups { standalone, families }
}

/// Achievement tiles in a grid that wraps to the column, top-aligned: only some carry a count.
fn achievements_view(achievements: &[AchievementResult], art: GameArt) -> AnyView {
    let tiles: Vec<AnyView> = achievements.iter().map(|achievement| achievement_tile(achievement, art)).collect();
    let width = format!("{}px", tile_grid_width(achievements.len()));
    AnyView::new(view! { row(class = "wt-xr-tiles", style:width = width) {{tiles}} })
}

/// Standalone ribbons first; each ribbon with sub-ribbons then starts a line of its own, so a
/// family reads as one block. Bottom-aligned, so the counts of one line agree.
fn ribbons_view(ribbons: Vec<&RibbonResult>, art: GameArt) -> AnyView {
    let RibbonGroups { standalone, families } = group_ribbons(ribbons);
    let grid = |tiles: Vec<&RibbonResult>| {
        let width = format!("{}px", tile_grid_width(tiles.len()));
        let tiles: Vec<AnyView> = tiles.into_iter().map(|ribbon| ribbon_tile(ribbon, art)).collect();
        AnyView::new(view! { row(class = "wt-xr-tiles wt-xr-tiles--end", style:width = width) {{tiles}} })
    };
    let mut lines = Vec::new();
    if !standalone.is_empty() {
        lines.push(grid(standalone));
    }
    lines.extend(families.into_iter().map(grid));
    AnyView::new(view! { column(class = "wt-xr-ribbons") {{lines}} })
}

/// What a tile grid asks of its column: `RIBBON_GRID_MIN_TILES` tiles a line, or fewer when there
/// are fewer. A wider column fits more, since the grid wraps to it.
fn tile_grid_width(tiles: usize) -> f32 {
    let tiles = tiles.min(RIBBON_GRID_MIN_TILES) as f32;
    if tiles == 0.0 {
        return 0.0;
    }
    tiles * RIBBON_ICON_SIZE + (tiles - 1.0) * RIBBON_TILE_GAP
}

/// An achievement's icon, or its name until the icon is read, over "xN" when earned more than once.
fn achievement_tile(achievement: &AchievementResult, art: GameArt) -> AnyView {
    let name = achievement.display_name.clone();
    let count = (achievement.count > 1).then(|| format!("x{}", achievement.count));
    let icon = Icon::new(ArtKey::Achievement(achievement.icon_key.clone()), RIBBON_ICON_SIZE, Backdrop::Bare);
    let shown = icon.clone();
    let label = name.clone();
    let tile = AnyView::new(view! {
        column(class = "wt-xr-tile", attr:data-testid = "replay-achievement", attr:data-name = name.clone()) {
            {move || shown.view(art, false).unwrap_or_else(|| text(label.clone()))}
            {count.map(|count| view! { text(attr:data-testid = "replay-achievement-count", attr:data-count-of = name.clone()) {{count}} })}
        }
    });
    with_tip(tile, icon_tip(achievement.display_name.clone(), Some(&achievement.description), Some((art, icon))))
}

/// A ribbon's icon, or its name until the icon is read, over its count. The count reads "x20"
/// rather than "20" so it is read as a multiplier on the ribbon.
fn ribbon_tile(ribbon: &RibbonResult, art: GameArt) -> AnyView {
    let name = ribbon.display_name.clone();
    let count = format!("x{}", ribbon.count);
    let icon = match ribbon.is_subribbon {
        true => Icon::new(ArtKey::SubRibbon(ribbon.icon_key.clone()), LARGE_ICON_SIZE, Backdrop::Bare),
        false => Icon::new(ArtKey::Ribbon(ribbon.icon_key.clone()), RIBBON_ICON_SIZE, Backdrop::Bare),
    };
    let shown = icon.clone();
    let tile = AnyView::new(view! {
        column(class = "wt-xr-tile", attr:data-testid = "replay-ribbon", attr:data-name = name.clone()) {
            {move || shown.view(art, false).unwrap_or_else(|| text(name.clone()))}
            text {{count}}
        }
    });
    with_tip(tile, icon_tip(ribbon.display_name.clone(), ribbon.description.as_deref(), Some((art, icon))))
}

/// Whether Skills has anything to draw. Never for an enemy, unless `debug` or another recording of
/// the battle merged in shows it.
fn build_has_content(row: &PlayerRow, debug: bool, perspectives: Perspectives) -> bool {
    if row.relation.is_enemy() && !debug && perspectives == Perspectives::Own {
        return false;
    }
    row.skill_hover_text.is_some()
        || row.translated_build.is_some()
        || !row.consumables.is_empty()
        || !row.supports_received.is_empty()
}

/// Skills' detail: the skill-tier text, the build the replay observed, then the consumables and
/// the support consumables the player received.
fn build_section(row: &PlayerRow, debug: bool, perspectives: Perspectives, art: GameArt) -> Option<AnyView> {
    if !build_has_content(row, debug, perspectives) {
        return None;
    }

    let mut parts: Vec<AnyView> = Vec::new();
    if let Some(hover) = row.skill_hover_text.as_ref() {
        parts.push(text(hover.clone()));
    }

    if let Some(build) = row.translated_build.as_ref() {
        if !parts.is_empty() {
            parts.push(separator());
        }
        let BuildSections { upgrades, signals, loadout, skills } = BuildSections::of(build, art);
        parts.extend(ruled([upgrades, signals, loadout, skills]));
    }

    if !row.consumables.is_empty() {
        if !parts.is_empty() {
            parts.push(separator());
        }
        parts.push(heading(t!("ui-replay-sections-consumables").into_owned()));
        parts.push(consumables_view(&row.consumables, art));
    } else if let Some(build) = row.translated_build.as_ref()
        && !build.abilities.is_empty()
    {
        parts.push(separator());
        parts.push(heading(t!("ui-replay-sections-consumables").into_owned()));
        for ability in &build.abilities {
            if let Some(name) = ability.name.as_ref() {
                parts.push(text_row(name.clone(), None));
            }
        }
    }

    if !row.supports_received.is_empty() {
        if !parts.is_empty() {
            parts.push(separator());
        }
        parts.push(heading(
            t!("ui-replay-sections-supports_received", total = row.supports_received.total()).into_owned(),
        ));
        parts.push(supports_received_view(&row.supports_received, art));
    }

    Some(AnyView::new(view! { column(class = "wt-xr-col", attr:data-testid = "replay-build") {{parts}} }))
}

/// Consumable / Remaining / Total. An unlimited consumable shows its activations under Remaining
/// and the infinity mark under Total.
fn consumables_view(consumables: &[ConsumableResult], art: GameArt) -> AnyView {
    let rows: Vec<AnyView> = consumables.iter().map(|consumable| consumable_row(consumable, art)).collect();
    let remaining = t!("ui-replay-consumable_header_remaining").into_owned();
    let total = t!("ui-replay-consumable_header_total").into_owned();
    AnyView::new(view! {
        column(class = "wt-xr-table") {
            row(class = "wt-xr-table__row wt-xr-table__head") {
                box(class = "wt-xr-table__name")
                text(class = "wt-xr-table__count") {{remaining}}
                text(class = "wt-xr-table__count") {{total}}
            }
            {rows}
        }
    })
}

/// What a consumable's counts read as: remaining, total, and the sentence its tooltip says.
fn consumable_counts(consumable: &ConsumableResult) -> (String, String, String) {
    match consumable.total_charges {
        ChargeCount::Unlimited => (
            consumable.charges_used.to_string(),
            t!("ui-replay-consumable_charges_infinite").into_owned(),
            t!("ui-replay-consumable_charges_unlimited", used = consumable.charges_used).into_owned(),
        ),
        ChargeCount::Finite(total) => {
            let remaining = total.saturating_sub(consumable.charges_used);
            (
                remaining.to_string(),
                total.to_string(),
                t!("ui-replay-consumable_charges_remaining", remaining = remaining, total = total).into_owned(),
            )
        }
    }
}

fn consumable_row(consumable: &ConsumableResult, art: GameArt) -> AnyView {
    let (remaining, total, said) = consumable_counts(consumable);
    let name = consumable.display_name.clone();
    let icon = Icon::new(ArtKey::Consumable(consumable.icon_key.clone()), CONSUMABLE_ICON_SIZE, Backdrop::DarkTile);
    let shown = icon.clone();
    let line = AnyView::new(view! {
        row(class = "wt-xr-table__row", attr:data-testid = "replay-consumable") {
            row(class = "wt-xr-table__name") {
                {move || shown.view(art, false)}
                text(class = "wt-xr-table__label") {{name}}
            }
            text(class = "wt-xr-table__count") {{remaining}}
            text(class = "wt-xr-table__count") {{total}}
        }
    });
    let line = with_tip(line, icon_tip(consumable.display_name.clone(), Some(&said), Some((art, icon))));
    if consumable.recipients.is_empty() {
        return line;
    }

    let recipients: Vec<AnyView> = consumable
        .recipients
        .iter()
        .map(|recipient| {
            let sent = t!(
                "ui-replay-consumable_sent_to",
                ship = recipient.ship_display_name(),
                player = recipient.player_name.clone(),
                count = recipient.count
            )
            .into_owned();
            classed_text("wt-xr-dim wt-xr-table__recipient", sent)
        })
        .collect();
    AnyView::new(view! {
        column(attr:data-testid = "replay-consumable-recipients") {
            {line}
            {recipients}
        }
    })
}

/// Each support consumable the player received: the consumable, who sent it, and how many times.
fn supports_received_view(supports: &ReceivedSupports, art: GameArt) -> AnyView {
    let rows: Vec<AnyView> = supports
        .iter()
        .map(|support| {
            let label = t!(
                "ui-replay-consumable_received_from",
                consumable = support.display_name.clone(),
                ship = support.caster_ship_display_name(),
                player = support.caster_player_name.clone(),
                count = support.count
            )
            .into_owned();
            let icon =
                Icon::new(ArtKey::Consumable(support.icon_key.clone()), CONSUMABLE_ICON_SIZE, Backdrop::DarkTile);
            let shown = icon.clone();
            let line = AnyView::new(view! {
                row(class = "wt-xr-table__row", attr:data-testid = "replay-support-received") {
                    row(class = "wt-xr-table__name") {
                        {move || shown.view(art, false)}
                        text(class = "wt-xr-table__label") {{label}}
                    }
                }
            });
            with_tip(line, icon_tip(support.display_name.clone(), Some(&support.description), Some((art, icon))))
        })
        .collect();
    AnyView::new(view! { column(class = "wt-xr-table") {{rows}} })
}

/// The effective-fire-chance block. Only the recording player's row carries one.
fn fire_chance_section(row: &PlayerRow, debug: bool, shell: Option<Shell>) -> Option<AnyView> {
    let shown = row.fire_chance.as_ref()?;
    let FireChance { analysis: fire_chance, names } = shown;

    let mut parts = vec![heading(t!("ui-replay-sections-fire_chance").into_owned())];
    if row.should_hide_stats() && !debug {
        parts.push(text(t!("ui-replay-nda").into_owned()));
        return Some(fire_column(parts));
    }
    if fire_chance.eligible_hits == 0 {
        // A total with nothing behind it would read as a real zero.
        parts.push(classed_text("wt-xr-dim", t!("ui-replay-sections-fire_chance_no_eligible_hits").into_owned()));
        return Some(fire_column(parts));
    }

    // Observed and expected sit together: comparing them is the point of the statistic.
    let counts = fire_chance::counts_text(fire_chance.fires, fire_chance.eligible_hits);
    let expected = fire_chance::expected_fires_text(fire_chance);
    let copy = copy_breakdown_button(fire_chance_copy_text(shown), shell);
    parts.push(AnyView::new(view! {
        row(class = "wt-xr-fire__headline", attr:data-testid = "replay-fire-chance") {
            row(class = "wt-xr-fire__counts") {
                AppIcon(glyph = wows_toolkit_icons::Glyph::Flame)
                text {{counts}}
            }
            {expected.map(|expected| view! { text(class = "wt-xr-dim") {{expected}} })}
            {copy}
        }
    }));
    parts.push(classed_text("wt-xr-dim", fire_chance::ships_text(fire_chance).into_owned()));

    // Monospace, because the formula's columns are padded to line up.
    let formula = fire_chance::fire_chance_formula_lines(fire_chance, &|source| names.source(source));
    if !formula.is_empty() {
        let lines: Vec<AnyView> = formula.into_iter().map(text).collect();
        parts.push(separator());
        parts.push(AnyView::new(view! { column(class = "wt-xr-mono") {{lines}} }));
    }

    parts.push(separator());
    parts.push(tally_block(&fire_chance::fire_chance_battle_tally_rows(fire_chance)));
    let ribbons = fire_chance::fire_chance_ribbon_rows(fire_chance);
    if !ribbons.is_empty() {
        parts.push(tally_block(&ribbons));
    }

    // A rate only means something inside a single victim, whose fire resistance is fixed.
    let ships = fire_chance::sorted_per_ship(fire_chance);
    if !ships.is_empty() {
        parts.push(separator());
        parts.push(heading(t!("ui-replay-sections-fire_chance_per_ship").into_owned()));
        for ship in ships {
            parts.push(per_ship_line(ship, names));
        }
        if let Some(line) = fire_chance::no_target_ship_line(fire_chance) {
            parts.push(classed_text("wt-xr-faint", line));
        }
    }

    Some(fire_column(parts))
}

/// One target ship's line: its name, its rate and the expected rate, with the counts behind the
/// rate under it.
fn per_ship_line(ship: &PerShipFireChance, names: &FireChanceNames) -> AnyView {
    let name = names.ship(ship);
    let rate = match ship.rate() {
        Some(rate) => format!("{:.1}%", rate * 100.0),
        None => t!("ui-replay-sections-fire_chance_no_eligible_hits").into_owned(),
    };
    let expected = ship.expected_rate().map(|expected| {
        let label = t!("ui-replay-sections-fire_chance_expected");
        let text = format!("{label} {:.1}%", expected * 100.0);
        AnyView::new(view! { text(class = "wt-xr-dim") {{text}} })
    });
    // Without a rate there is nothing for the counts to explain.
    let counts = ship.rate().map(|_| {
        let counts = fire_chance::counts_text(ship.fires, ship.eligible_hits);
        AnyView::new(view! { text(class = "wt-xr-dim wt-xr-ship__counts") {{counts}} })
    });

    AnyView::new(view! {
        column(class = "wt-xr-ship", attr:data-testid = "replay-fire-chance-ship") {
            row(class = "wt-xr-ship__line") {
                text(class = "wt-xr-ship__name") {{name}}
                text(class = "wt-xr-ship__rate") {{rate}}
                {expected}
            }
            {counts}
        }
    })
}

fn fire_column(parts: Vec<AnyView>) -> AnyView {
    AnyView::new(view! { column(class = "wt-xr-col", style:gap = "3px") {{parts}} })
}

/// Counts in a column of their own, labels indented by their depth.
fn tally_block(rows: &[fire_chance::TallyRow]) -> AnyView {
    let lines: Vec<AnyView> = rows
        .iter()
        .map(|row| {
            let count = separate_number(row.count);
            let label = row.label.to_string();
            let indent = format!("{}px", row.depth * 12);
            let class = if row.depth > 0 { "wt-xr-dim" } else { "" };
            AnyView::new(view! {
                row(class = "wt-xr-tally__row") {
                    text(class = "wt-xr-tally__count") {{count}}
                    text(class = class, style:padding-left = indent) {{label}}
                }
            })
        })
        .collect();
    AnyView::new(view! { column(class = "wt-xr-tally") {{lines}} })
}

/// The whole breakdown as plain text, with the build's names in it, which
/// the headline copies when clicked.
fn fire_chance_copy_text(fire_chance: &FireChance) -> String {
    let names = &fire_chance.names;

    fire_chance::copy_text(&fire_chance.analysis, &|source| names.source(source), &|ship| names.ship(ship))
}

/// Puts `copied` on the clipboard.
fn copy_breakdown_button(copied: String, shell: Option<Shell>) -> AnyView {
    let tip = t!("ui-replay-sections-fire_chance_click_to_copy").into_owned();
    let button = AnyView::new(view! {
        Button(
            variant = ButtonVariant::Ghost,
            size = ButtonSize::IconSm,
            attr:data-testid = "replay-fire-chance-copy",
            a11y:label = tip.clone(),
            on:click = move |_| {
                if let Some(shell) = shell {
                    shell.copy_text(copied.clone());
                    shell.toasts().ok(t!("ui-replay-sections-fire_chance_copied").into_owned());
                }
            }
        ) {
            AppIcon(glyph = wows_toolkit_icons::Glyph::Copy)
        }
    });
    with_tip(button, move || text(tip.clone()))
}

/// A player as a share tooltip names them: by player and ship, as two rows can be in the same
/// ship.
#[derive(Clone, Debug, PartialEq)]
pub struct Party {
    pub player: String,
    pub ship: String,
}

impl Party {
    fn of(row: &PlayerRow) -> Self {
        Self { player: row.display_name.clone(), ship: row.ship_name.clone() }
    }

    fn named(&self) -> String {
        format!("{} ({})", self.player, self.ship)
    }
}

/// One ship this row dealt damage to or took it from.
#[derive(Clone, Debug, PartialEq)]
pub struct InteractionLine {
    pub other: Party,
    pub amount: u64,
    /// Percent of this row's total.
    share: f64,
    /// Percent of the other player's total.
    inverse_share: f64,
    /// The amount split by damage type.
    by_type: Vec<DamageLine>,
}

impl InteractionLine {
    /// The share in percent: normally of this row's total, `inverted` of the other player's.
    pub fn shown_share(&self, inverted: bool) -> f64 {
        if inverted { self.inverse_share } else { self.share }
    }

    fn value(&self, inverted: bool) -> String {
        format!("{} ({:.0}%)", separate_number(self.amount), self.shown_share(inverted))
    }
}

fn interaction_amount(interaction: &DamageInteraction, direction: DamageDirection) -> u64 {
    match direction {
        DamageDirection::Dealt => interaction.damage_dealt,
        DamageDirection::Received => interaction.damage_received,
    }
}

/// Normally the share of this row's own total; with Alt down, of the other player's, which
/// answers "how much of what they took was me".
fn interaction_percentage(interaction: &DamageInteraction, direction: DamageDirection, inverted: bool) -> f64 {
    match (direction, inverted) {
        (DamageDirection::Dealt, false) => interaction.damage_dealt_percentage,
        (DamageDirection::Dealt, true) => interaction.damage_dealt_inverse_percentage,
        (DamageDirection::Received, false) => interaction.damage_received_percentage,
        (DamageDirection::Received, true) => interaction.damage_received_inverse_percentage,
    }
}

fn row_of<R>(rows: &[R], account: AccountId) -> Option<&PlayerRow>
where
    R: Borrow<PlayerRow>,
{
    rows.iter().map(Borrow::borrow).find(|row| row.db_id == account)
}

/// Whether `row` dealt any ship damage, or took any from one.
pub fn has_damage_interactions(row: &PlayerRow, direction: DamageDirection) -> bool {
    row.damage_interactions
        .as_ref()
        .is_some_and(|interactions| interactions.values().any(|other| interaction_amount(other, direction) > 0))
}

/// One line per ship this row dealt damage to or took it from, largest first, skipping zero
/// amounts and players `rows` does not name.
pub fn damage_interactions<R>(row: &PlayerRow, rows: &[R], direction: DamageDirection) -> Vec<InteractionLine>
where
    R: Borrow<PlayerRow>,
{
    let Some(interactions) = row.damage_interactions.as_ref() else {
        return Vec::new();
    };
    let mut entries: Vec<_> = interactions.iter().collect();
    // The map has no order of its own, so the account settles equal amounts.
    entries
        .sort_by_key(|(account_id, interaction)| (Reverse(interaction_amount(interaction, direction)), **account_id));
    entries
        .into_iter()
        .filter_map(|(account_id, interaction)| {
            let amount = interaction_amount(interaction, direction);
            if amount == 0 {
                return None;
            }
            let other = row_of(rows, *account_id)?;
            let by_type_full = match direction {
                DamageDirection::Dealt => &interaction.damage_dealt_by_type_full,
                DamageDirection::Received => &interaction.damage_received_by_type_full,
            };
            // Both maps are keyed by the attacker's `DAMAGE_*` keys and hold only nonzero types,
            // so an absent key is none.
            let by_type =
                DamageLine::from_results(&DAMAGE_DESCRIPTIONS, |key| by_type_full.get(key).copied().unwrap_or(0));
            Some(InteractionLine {
                other: Party::of(other),
                amount,
                share: interaction_percentage(interaction, direction, false),
                inverse_share: interaction_percentage(interaction, direction, true),
                by_type,
            })
        })
        .collect()
}

/// What a damage line's share means in the mode it is shown in, then how to see the other one.
/// While inverted the key is already down, so the hint says to let it go.
fn share_text(direction: DamageDirection, inverted: bool, share: f64, this: &str, other: &str) -> String {
    let key = ModifierKey::Alt.label();
    let pct = format!("{share:.0}%");
    let said = match (direction, inverted) {
        (DamageDirection::Dealt, false) => t!("ui-replay-damage_share-dealt", pct = pct, ship = this, other = other),
        (DamageDirection::Dealt, true) => {
            t!("ui-replay-damage_share-dealt_inverse", pct = pct, ship = this, other = other)
        }
        (DamageDirection::Received, false) => {
            t!("ui-replay-damage_share-received", pct = pct, ship = this, other = other)
        }
        (DamageDirection::Received, true) => {
            t!("ui-replay-damage_share-received_inverse", pct = pct, ship = this, other = other)
        }
    };
    let hint = if inverted {
        t!("ui-replay-damage_share-release", key = key)
    } else {
        t!("ui-replay-damage_share-hold", key = key)
    };
    format!("{said}\n{hint}")
}

/// ActualDamage / ReceivedDamage: the per-type breakdown, then one line per ship at the share Alt
/// selects. The caller has already applied the NDA gate.
fn damage_section(
    row: &PlayerRow,
    rows: &[PlayerRow],
    direction: DamageDirection,
    alt_held: Signal<bool, LocalStorage>,
) -> Option<AnyView> {
    let breakdown = match direction {
        DamageDirection::Dealt => row.actual_damage_by_type.as_deref(),
        DamageDirection::Received => row.received_damage_by_type.as_deref(),
    };
    let has_interactions = row.damage_interactions.is_some();
    if breakdown.is_none() && !has_interactions {
        return None;
    }

    let mut parts = Vec::new();
    if let Some(lines) = breakdown {
        parts.push(damage_lines_grid(lines));
        if has_interactions {
            parts.push(separator());
        }
    }
    if has_interactions {
        let this = Party::of(row);
        parts.push(interaction_grid(damage_interactions(row, rows, direction), direction, this, alt_held));
    }
    Some(AnyView::new(view! { column(class = "wt-xr-col") {{parts}} }))
}

/// The per-ship lines; each explains its share and lists its damage types on hover, and Alt flips
/// every share.
fn interaction_grid(
    lines: Vec<InteractionLine>,
    direction: DamageDirection,
    this: Party,
    alt_held: Signal<bool, LocalStorage>,
) -> AnyView {
    let lines = Rc::new(lines);
    let this = Rc::new(this);
    let labels: Vec<AnyView> = lines.iter().map(|line| text(line.other.ship.clone())).collect();
    let values: Vec<AnyView> = (0..lines.len())
        .map(|at| {
            let value_lines = Rc::clone(&lines);
            let tip_lines = Rc::clone(&lines);
            let this = Rc::clone(&this);
            let value = AnyView::new(view! {
                text(attr:data-testid = "replay-damage-share") {{move || value_lines[at].value(alt_held.get())}}
            });
            let tip = move || {
                let line = &tip_lines[at];
                let share_lines = Rc::clone(&tip_lines);
                let this = Rc::clone(&this);
                let mut parts = vec![AnyView::new(view! {
                    text(class = "wt-icon-tip__text") {{move || {
                        let line = &share_lines[at];
                        let inverted = alt_held.get();
                        share_text(direction, inverted, line.shown_share(inverted), &this.named(), &line.other.named())
                    }}}
                })];
                if !line.by_type.is_empty() {
                    parts.push(separator());
                    parts.push(damage_lines_grid(&line.by_type));
                }
                AnyView::new(view! { column(class = "wt-xr-col") {{parts}} })
            };
            with_tip(value, tip)
        })
        .collect();
    AnyView::new(view! {
        row(class = "wt-xr-grid", attr:data-testid = "replay-damage-interactions") {
            column(class = "wt-xr-grid__col") {{labels}}
            column(class = "wt-xr-grid__col wt-xr-grid__col--end") {{values}}
        }
    })
}

/// SpottingDamage: the per-type split, then one line per spotted victim. Not NDA-gated: the
/// figure is damage allies dealt, which says nothing about this row's ship.
fn spotting_section(row: &PlayerRow, rows: &[PlayerRow]) -> Option<AnyView> {
    let breakdown = row.spotting_damage_breakdown.as_deref();
    let per_ship = spotting_target_rows(row, rows);
    if breakdown.is_none() && per_ship.is_empty() {
        return None;
    }

    let mut parts = Vec::new();
    if let Some(breakdown) = breakdown {
        parts.push(breakdown_grid(breakdown));
        if !per_ship.is_empty() {
            parts.push(separator());
        }
    }
    if !per_ship.is_empty() {
        parts.push(breakdown_grid(&per_ship));
    }
    Some(AnyView::new(view! { column(class = "wt-xr-col") {{parts}} }))
}

/// One ship allies damaged while this row spotted it.
#[derive(Clone, Debug, PartialEq)]
pub struct SpottingLine {
    pub other: Party,
    pub amount: u64,
    /// Percent of this row's spotting damage. `None` when the results carry no total to divide by.
    pub share: Option<f64>,
}

/// Whether allies damaged any ship while `row` spotted it.
pub fn has_spotting_targets(row: &PlayerRow) -> bool {
    row.damage_interactions
        .as_ref()
        .is_some_and(|interactions| interactions.values().any(|other| other.spotting_damage > 0))
}

/// One line per spotted victim `rows` names, largest first.
pub fn spotting_lines<R>(row: &PlayerRow, rows: &[R]) -> Vec<SpottingLine>
where
    R: Borrow<PlayerRow>,
{
    let Some(interactions) = row.damage_interactions.as_ref() else {
        return Vec::new();
    };
    let mut entries: Vec<_> = interactions.iter().filter(|(_, interaction)| interaction.spotting_damage > 0).collect();
    entries.sort_by_key(|(account_id, interaction)| (Reverse(interaction.spotting_damage), **account_id));
    entries
        .into_iter()
        .filter_map(|(account_id, interaction)| {
            Some(SpottingLine {
                other: Party::of(row_of(rows, *account_id)?),
                amount: interaction.spotting_damage,
                share: interaction.spotting_damage_percentage,
            })
        })
        .collect()
}

/// The spotted victims as the detail lists them, the share left off where there is none.
fn spotting_target_rows(row: &PlayerRow, rows: &[PlayerRow]) -> Vec<BreakdownRow> {
    spotting_lines(row, rows)
        .into_iter()
        .map(|line| {
            let amount = separate_number(line.amount);
            let value = match line.share {
                Some(share) => format!("{amount} ({share:.0}%)"),
                None => amount,
            };
            BreakdownRow { label: line.other.ship, value }
        })
        .collect()
}

/// AntiAirDamage: the damage by aircraft kind, then by the ship the aircraft came from. Empty
/// parts are left out. The caller applies the NDA gate.
fn anti_air_parts(row: &PlayerRow, rows: &[PlayerRow]) -> Vec<Vec<BreakdownRow>> {
    let by_kind = row.anti_air_damage_breakdown.clone();
    let by_ship = aircraft_owner_rows(row, rows, row.anti_air_damage, |interaction| interaction.anti_air_damage);

    by_kind.into_iter().chain([by_ship]).filter(|part| !part.is_empty()).collect()
}

/// PlanesKilled: the aircraft by kind, by what shot them down, then by the ship they came from.
/// Empty parts are left out.
fn plane_kill_parts(row: &PlayerRow, rows: &[PlayerRow]) -> Vec<Vec<BreakdownRow>> {
    let by_kind = row.planes_killed_by_kind.clone();
    let by_source = row.planes_killed_by_source.clone();
    let by_ship = aircraft_owner_rows(row, rows, row.planes_killed, |interaction| interaction.planes_killed);

    by_kind.into_iter().chain(by_source).chain([by_ship]).filter(|part| !part.is_empty()).collect()
}

/// One line per ship whose aircraft `amount` counts something for, largest first, with its share
/// of `total`. Players `rows` does not name are skipped.
fn aircraft_owner_rows(
    row: &PlayerRow,
    rows: &[PlayerRow],
    total: Option<u64>,
    amount: impl Fn(&DamageInteraction) -> Option<u64>,
) -> Vec<BreakdownRow> {
    let (Some(interactions), Some(total)) = (row.damage_interactions.as_ref(), total.filter(|total| *total > 0)) else {
        return Vec::new();
    };
    let mut owners: Vec<(&PlayerRow, u64)> = interactions
        .iter()
        .filter_map(|(account_id, interaction)| {
            let amount = amount(interaction).filter(|amount| *amount > 0)?;
            Some((rows.iter().find(|other| other.db_id == *account_id)?, amount))
        })
        .collect();
    // The map has no order of its own, so the account settles equal amounts.
    owners.sort_by_key(|(owner, amount)| (Reverse(*amount), owner.db_id));

    owners
        .into_iter()
        .map(|(owner, amount)| {
            let share = amount as f64 * 100.0 / total as f64;
            BreakdownRow { label: owner.ship_name.clone(), value: format!("{} ({share:.0}%)", separate_number(amount)) }
        })
        .collect()
}

/// The parts one under another with a rule between them. `None` when there is none.
fn breakdown_section(parts: &[Vec<BreakdownRow>]) -> Option<AnyView> {
    let mut drawn = Vec::new();
    for part in parts {
        if !drawn.is_empty() {
            drawn.push(separator());
        }
        drawn.push(breakdown_grid(part));
    }

    (!drawn.is_empty()).then(|| AnyView::new(view! { column(class = "wt-xr-col") {{drawn}} }))
}

/// Kills: one line per ship the row destroyed, in kill order, with the armament and the time.
/// The player is named on the ship's hover, as on the damage lines.
fn kills_section(row: &PlayerRow, rows: &[PlayerRow]) -> Option<AnyView> {
    let lines = frag_lines(row, rows);
    if lines.is_empty() {
        return None;
    }

    // A dash keeps a part the replay does not know on its line.
    let dash = || "-".to_owned();
    let ships: Vec<AnyView> = lines
        .iter()
        .map(|line| match &line.other {
            Some(other) => {
                let player = other.player.clone();
                with_tip(text(other.ship.clone()), move || text(player.clone()))
            }
            None => text(dash()),
        })
        .collect();
    let causes: Vec<AnyView> = lines.iter().map(|line| text(line.cause.clone().unwrap_or_else(dash))).collect();
    let times: Vec<AnyView> = lines.iter().map(|line| text(line.at.clone().unwrap_or_else(dash))).collect();

    Some(AnyView::new(view! {
        row(class = "wt-xr-grid", attr:data-testid = "replay-kill-lines") {
            column(class = "wt-xr-grid__col") {{ships}}
            column(class = "wt-xr-grid__col") {{causes}}
            column(class = "wt-xr-grid__col wt-xr-grid__col--end") {{times}}
        }
    }))
}

#[cfg(test)]
mod tests;

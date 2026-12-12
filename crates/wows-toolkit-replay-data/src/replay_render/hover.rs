//! What a pointer resting on a frame reads: a roster's consumable icon, a
//! support badge on a roster or on the map, the advantage label, or where a
//! ship is aiming and what consumables it has.

use wows_minimap_renderer::draw_command::ChargeCount;
use wows_minimap_renderer::draw_command::ConsumableAvailability;
use wows_minimap_renderer::draw_command::ConsumableLines;
use wows_minimap_renderer::draw_command::DrawCommand;
use wows_minimap_renderer::draw_command::RosterBadge;
use wows_minimap_renderer::draw_command::SupportBuff;
use wows_minimap_renderer::draw_command::TargetCertainty;
use wows_minimap_renderer::draw_command::consumable_lines;
use wows_minimap_renderer::drawing::DrawnRegion;
use wows_minimap_renderer::drawing::RegionKind;
use wows_minimap_renderer::panel_math::roster::slot_label_forms;
use wows_replays::types::EntityId;
use wt_translations::t;

/// What a hover over a roster's consumable icon reads, and whose it is.
pub struct ConsumableHover {
    pub player: String,
    pub lines: ConsumableLines,
}

impl ConsumableHover {
    /// Whether two hovers read the same icon, which is when the app can
    /// leave the reading on screen as it is.
    pub fn is_same_icon(&self, other: &Self) -> bool {
        self.player == other.player && self.lines.name == other.lines.name
    }
}

/// What the roster icon at `at`, a canvas point, reads as, if it is on one.
///
/// `regions` are what the frame showing `commands` drew that a pointer can
/// rest on. The region says which row and which of its icons; the rest is read
/// off the roster command the frame already holds, so a reading cannot drift
/// from what was drawn.
pub fn consumable_at(regions: &[DrawnRegion], commands: &[DrawCommand], at: (f32, f32)) -> Option<ConsumableHover> {
    let (entity_id, index) =
        regions.iter().filter(|region| region.contains(at)).find_map(|region| match region.kind {
            RegionKind::RosterConsumable { entity_id, index } => Some((entity_id, index)),
            RegionKind::RosterRow { .. }
            | RegionKind::RosterSupport { .. }
            | RegionKind::MapSupport { .. }
            | RegionKind::RosterPin { .. } => None,
        })?;
    for command in commands {
        let DrawCommand::TeamRoster { rows, .. } = command else { continue };
        let Some(row) = rows.iter().find(|row| row.entity_id == entity_id) else { continue };
        let Some(consumable) = row.consumables.get(index) else { continue };
        return Some(ConsumableHover { player: row.player_name.to_string(), lines: consumable_lines(consumable) });
    }

    None
}

/// Whether the consumable reading under the pointer changed.
pub fn hover_changed(was: Option<&ConsumableHover>, now: Option<&ConsumableHover>) -> bool {
    match (was, now) {
        (Some(was), Some(now)) => !was.is_same_icon(now),
        (None, None) => false,
        _ => true,
    }
}

/// The ship whose support badge, on a roster or on the map, is at `at`, a
/// canvas point.
///
/// The latest region drawn is the one on top, so a badge wins over the row it
/// sits in, and the nearer of two overlapping map badges wins.
pub fn support_badge_at(regions: &[DrawnRegion], at: (f32, f32)) -> Option<EntityId> {
    regions.iter().rev().filter(|region| region.contains(at)).find_map(|region| match region.kind {
        RegionKind::RosterSupport { entity_id } | RegionKind::MapSupport { entity_id } => Some(entity_id),
        RegionKind::RosterConsumable { .. } | RegionKind::RosterRow { .. } | RegionKind::RosterPin { .. } => None,
    })
}

/// One support working on a ship, as a hover over its badges reads it.
#[derive(Clone, Debug, PartialEq)]
pub struct SupportReading {
    /// Consumable icon key (e.g. "PCY082_SupportMG").
    pub icon_key: String,
    pub name: String,
    /// Who sent it: "from <ship> (<player>)".
    pub from: String,
    /// The caster's color.
    pub color: [u8; 3],
    /// How long its buff has left.
    pub remaining: String,
    /// The in-game tooltip text. Empty when there is none.
    pub description: String,
}

/// Every support working on `entity_id`'s ship in a frame's `commands`,
/// soonest-ending first.
///
/// Read off the ship's roster row, which lists them whether or not the map
/// shows the ship, else off its map badge when the rosters are not drawn.
pub fn ship_supports(commands: &[DrawCommand], entity_id: EntityId) -> Vec<SupportReading> {
    let from_roster = commands.iter().find_map(|command| match command {
        DrawCommand::TeamRoster { rows, .. } => rows.iter().find(|row| row.entity_id == entity_id).map(|row| {
            row.badges
                .iter()
                .filter_map(|badge| match badge {
                    RosterBadge::Support(support) => Some(support),
                    RosterBadge::PingMark { .. } => None,
                })
                .collect::<Vec<_>>()
        }),
        _ => None,
    });
    let mut supports = from_roster.unwrap_or_else(|| {
        commands
            .iter()
            .find_map(|command| match command {
                DrawCommand::SupportBadge { entity_id: ship, active, .. } if *ship == entity_id => {
                    Some(active.iter().collect())
                }
                _ => None,
            })
            .unwrap_or_default()
    });
    let ends_in = |support: &SupportBuff| support.remaining.map_or(f32::INFINITY, |left| left.value());
    supports.sort_by(|left, right| ends_in(left).total_cmp(&ends_in(right)));

    supports.into_iter().map(support_reading).collect()
}

fn support_reading(support: &SupportBuff) -> SupportReading {
    let remaining = match support.remaining {
        Some(left) => {
            t!("ui-renderer-support-remaining", seconds = format!("{:.0}", left.value().max(0.0))).into_owned()
        }
        None => t!("ui-renderer-support-no_limit").into_owned(),
    };

    SupportReading {
        icon_key: support.icon_key.to_string(),
        name: support.name.to_string(),
        from: t!(
            "ui-renderer-support-from",
            ship = support.caster_ship.to_string(),
            player = support.caster_player.to_string()
        )
        .into_owned(),
        color: support.color,
        remaining,
        description: support.description.to_string(),
    }
}

/// What the advantage reads, one line each, for a frame's commands.
///
/// The label itself is drawn into the frame by the renderer, so there is no
/// element of its own to rest a pointer on; the strip it sits in is what the
/// reader hovers instead. `None` when the frame carries no advantage.
pub fn advantage_hover(commands: &[DrawCommand]) -> Option<Vec<String>> {
    let breakdown = commands.iter().find_map(|command| match command {
        DrawCommand::TeamAdvantage { level: Some(_), breakdown, .. } => Some(breakdown),
        _ => None,
    })?;

    let mut lines = vec![t!("ui-renderer-advantage-breakdown").into_owned()];
    match wows_minimap_renderer::advantage::breakdown_rows(breakdown) {
        None => lines.push(t!("ui-renderer-advantage-team_eliminated").into_owned()),
        Some(rows) => {
            for row in rows {
                lines.push(format!("{}  {}", t!(row.label_key), row.contribution));
            }
            if !breakdown.hp_data_reliable {
                lines.push(t!("ui-renderer-advantage-hp_incomplete").into_owned());
            }
        }
    }

    Some(lines)
}

/// What a hover over a ship reads about its aim.
#[derive(Clone, Debug, PartialEq)]
pub struct AimReading {
    /// "Aiming at <ship> (<player>)", or that no ship is near the aim point.
    pub title: String,
    /// "Locked" when the weapon is locked on or the target is the recorder's own lock.
    pub locked: Option<String>,
    /// "Estimated from aim point" when the target was inferred.
    pub estimated: Option<String>,
    pub distance: String,
}

/// What `aim`, a [`DrawCommand::ShipAim`], reads as, naming its target as
/// `commands`, the frame it was drawn in, names that ship. `None` for any
/// other command.
pub fn aim_reading(commands: &[DrawCommand], aim: &DrawCommand) -> Option<AimReading> {
    let DrawCommand::ShipAim { locked, distance, target, .. } = aim else { return None };
    let title = match target.as_ref().and_then(|target| ship_names(commands, target.entity_id)) {
        Some((ship, player)) => t!("ui-renderer-aim-target", ship = ship, player = player).into_owned(),
        None => t!("ui-renderer-aim-no_target").into_owned(),
    };
    let certainty = target.as_ref().map(|target| target.certainty);
    let locked =
        (*locked || certainty == Some(TargetCertainty::Locked)).then(|| t!("ui-renderer-aim-locked").into_owned());
    let estimated =
        (certainty == Some(TargetCertainty::Estimated)).then(|| t!("ui-renderer-aim-estimated").into_owned());
    let km = format!("{:.1}", distance.value() / 1000.0);

    Some(AimReading { title, locked, estimated, distance: t!("ui-renderer-aim-distance", km = km).into_owned() })
}

/// One of a ship's consumable slots, as the card over a hovered or pinned ship shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct ConsumableSlotReading {
    /// Consumable icon key (e.g. "PCY009_CrashCrewPremium").
    pub icon_key: String,
    /// The time left while it runs, else the charges left out of its total. `None` for a
    /// consumable without a cap.
    pub label: Option<String>,
    pub running: bool,
    /// No charge can be used: out of charges, reloading, or the ship is sunk.
    pub spent: bool,
}

/// `entity_id`'s consumable slots as its roster row in `commands` reads them, as the roster draws
/// them. `None` when the frame has no roster row for the ship.
pub fn ship_consumables(commands: &[DrawCommand], entity_id: EntityId) -> Option<Vec<ConsumableSlotReading>> {
    let row = commands.iter().find_map(|command| match command {
        DrawCommand::TeamRoster { rows, .. } => rows.iter().find(|row| row.entity_id == entity_id),
        _ => None,
    })?;
    let slots = row
        .consumables
        .iter()
        .map(|consumable| {
            let exhausted = consumable.total_charges.remaining(consumable.charges_used) == ChargeCount::Finite(0);
            let running = !row.is_dead && consumable.active_remaining_secs.is_some();
            ConsumableSlotReading {
                icon_key: consumable.icon_key.to_string(),
                label: slot_label_forms(consumable, row.is_dead).into_iter().next(),
                running,
                spent: row.is_dead
                    || exhausted
                    || (!running && consumable.availability == ConsumableAvailability::Unavailable),
            }
        })
        .collect();

    Some(slots)
}

/// The ship and player names `commands` draw `entity_id` with: its icon's
/// labels, else its roster row.
fn ship_names(commands: &[DrawCommand], entity_id: EntityId) -> Option<(String, String)> {
    commands.iter().find_map(|command| match command {
        DrawCommand::Ship { entity_id: drawn, ship_name: Some(ship), player_name: Some(player), .. }
            if *drawn == entity_id =>
        {
            Some((ship.to_string(), player.to_string()))
        }
        DrawCommand::TeamRoster { rows, .. } => rows
            .iter()
            .find(|row| row.entity_id == entity_id)
            .map(|row| (row.ship_name.to_string(), row.player_name.to_string())),
        _ => None,
    })
}

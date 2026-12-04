//! The battles grouped by ship, tier, class, nation, map and opposing clan.

use std::cmp::Reverse;
use std::collections::BTreeMap;

use wows_toolkit_config::index::query_ast::ShipClass;
use wowsunpack::game_params::types::Species;
use wt_translations::t;

use crate::query_bar::label::class_label;
use crate::stats::card::CardBattle;
use crate::stats::card::mean;
use crate::stats::record::Record;

/// The battles of one group.
#[derive(Debug, Clone, PartialEq)]
pub struct GroupRow {
    pub label: String,
    pub battles: usize,
    pub record: Record,
    /// Damage per battle, over the battles the results report. `None` when none are.
    pub damage: Option<f64>,
}

impl GroupRow {
    fn new(label: String, battles: &[&CardBattle]) -> Self {
        let damage = mean(battles.iter().filter_map(|battle| battle.reported()).map(|game| game.damage as f64));
        let record = Record::from_games(battles.iter().map(|battle| &battle.game));

        Self { label, battles: battles.len(), record, damage }
    }
}

/// The name a ship class is shown by. A species no class list names is shown by its own name.
pub fn class_name(species: Species) -> String {
    let class = match species {
        Species::AirCarrier => ShipClass::AirCarrier,
        Species::Battleship => ShipClass::Battleship,
        Species::Cruiser => ShipClass::Cruiser,
        Species::Destroyer => ShipClass::Destroyer,
        Species::Submarine => ShipClass::Submarine,
        Species::Auxiliary => ShipClass::Auxiliary,
        other => return other.name().to_owned(),
    };

    class_label(class)
}

pub(super) fn by_ship(battles: &[CardBattle]) -> Vec<GroupRow> {
    most_played(group(battles, |battle| Some((battle.game.ship_id, battle.game.ship_name.clone()))))
}

/// Highest tier first.
pub(super) fn by_tier(battles: &[CardBattle]) -> Vec<GroupRow> {
    let tiers = group(battles, |battle| {
        let tier = battle.ship.tier?;
        Some((Reverse(tier), t!("ui-stats-card-tier", tier = tier.to_string()).into_owned()))
    });

    tiers.into_values().collect()
}

pub(super) fn by_class(battles: &[CardBattle]) -> Vec<GroupRow> {
    most_played(group(battles, |battle| Some((battle.ship.class, class_name(battle.ship.class)))))
}

pub(super) fn by_nation(battles: &[CardBattle]) -> Vec<GroupRow> {
    most_played(group(battles, |battle| Some((battle.ship.nation.clone(), battle.ship.nation_name.clone()))))
}

pub(super) fn by_map(battles: &[CardBattle]) -> Vec<GroupRow> {
    most_played(group(battles, |battle| Some((battle.map.clone(), battle.map.clone()))))
}

/// The opposing clans, most often faced first, and how many battles named none.
pub(super) fn by_opponent(battles: &[CardBattle]) -> (Vec<GroupRow>, usize) {
    let named = group(battles, |battle| battle.opponent.as_ref().map(|clan| (clan.clone(), clan.to_string())));
    let unnamed = battles.iter().filter(|battle| battle.opponent.is_none()).count();

    (most_played(named), unnamed)
}

/// One row per key `key` gives, in key order. A battle `key` gives `None` for is in no group.
fn group<K: Ord>(battles: &[CardBattle], key: impl Fn(&CardBattle) -> Option<(K, String)>) -> BTreeMap<K, GroupRow> {
    let mut grouped: BTreeMap<K, (String, Vec<&CardBattle>)> = BTreeMap::new();
    for battle in battles {
        let Some((key, label)) = key(battle) else { continue };
        grouped.entry(key).or_insert_with(|| (label, Vec::new())).1.push(battle);
    }

    grouped.into_iter().map(|(key, (label, battles))| (key, GroupRow::new(label, &battles))).collect()
}

/// Most battles first, then by name.
fn most_played<K>(rows: BTreeMap<K, GroupRow>) -> Vec<GroupRow> {
    let mut rows: Vec<GroupRow> = rows.into_values().collect();
    rows.sort_by(|a, b| b.battles.cmp(&a.battles).then_with(|| a.label.cmp(&b.label)));

    rows
}

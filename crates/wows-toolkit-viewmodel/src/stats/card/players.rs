//! Each reported player's figures across the battles: damage, spotting and potential damage, and
//! how the damage they dealt and took measures against their own ship's hit points.

use std::collections::BTreeMap;
use std::collections::HashMap;
use std::collections::HashSet;

use wows_replays::types::AccountId;
use wowsunpack::game_params::types::Species;

use crate::stats::PerGameStat;
use crate::stats::card::CardBattle;
use crate::stats::card::CardPlayer;
use crate::stats::card::mean;
use crate::stats::record::Record;

/// One player's figures across the battles they appear in.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerRow {
    pub account: AccountId,
    pub name: String,
    pub battles: usize,
    /// Battles this player recorded.
    pub recorded: usize,
    pub record: Record,
    /// Per battle, over the battles whose results report it. `None` when none do.
    pub damage: Option<f64>,
    pub spotting_damage: Option<f64>,
    pub potential_damage: Option<f64>,
    /// Damage dealt over the player's own starting hit points, totalled over the battles that
    /// report both. `None` when none do.
    pub hp_dealt: Option<f64>,
    /// Damage taken over the player's own starting hit points, on the same rule.
    pub hp_received: Option<f64>,
    /// Distinct enemy ships damaged per battle, over the battles with per-target figures.
    pub enemies_damaged: Option<f64>,
    /// Damage dealt to each enemy class over the same battles, most first.
    pub damage_by_class: Vec<(Species, u64)>,
    /// Battles whose results carry this player's per-target figures.
    pub targeted_battles: usize,
}

/// The players the battles report, the most-recording first.
pub(super) fn rows(battles: &[CardBattle]) -> Vec<PlayerRow> {
    let mut appearances: HashMap<AccountId, Vec<(&CardPlayer, &PerGameStat)>> = HashMap::new();
    for battle in battles {
        for player in &battle.players {
            appearances.entry(player.account).or_default().push((player, &battle.game));
        }
    }

    let mut rows: Vec<PlayerRow> =
        appearances.into_iter().map(|(account, appearances)| row(account, &appearances)).collect();
    rows.sort_by(|a, b| {
        b.recorded
            .cmp(&a.recorded)
            .then_with(|| b.battles.cmp(&a.battles))
            .then_with(|| a.name.cmp(&b.name))
            .then_with(|| a.account.cmp(&b.account))
    });

    rows
}

fn row(account: AccountId, appearances: &[(&CardPlayer, &PerGameStat)]) -> PlayerRow {
    let players = || appearances.iter().map(|(player, _)| *player);
    let figure = |read: fn(&CardPlayer) -> Option<u64>| mean(players().filter_map(read).map(|value| value as f64));
    let ratio = |read: fn(&CardPlayer) -> Option<u64>| {
        let (amount, health) = players()
            .filter_map(|player| Some((read(player)?, player.figures.max_health.filter(|health| *health > 0)?)))
            .fold((0u64, 0u64), |(amount, health), (more, hp)| (amount + more, health + hp));
        (health > 0).then(|| amount as f64 / health as f64)
    };

    let mut damage_by_class: BTreeMap<Species, u64> = BTreeMap::new();
    let mut enemies = Vec::new();
    for targets in players().filter_map(|player| player.targets.as_ref()) {
        let distinct: HashSet<AccountId> = targets.iter().map(|target| target.target).collect();
        enemies.push(distinct.len() as f64);
        for target in targets {
            *damage_by_class.entry(target.class).or_default() += target.damage;
        }
    }
    let mut damage_by_class: Vec<(Species, u64)> = damage_by_class.into_iter().collect();
    damage_by_class.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

    let (latest, _) = appearances.last().expect("a player is listed from their first appearance");
    let name = latest.name.clone();

    PlayerRow {
        account,
        name,
        battles: appearances.len(),
        recorded: players().filter(|player| player.recorded).count(),
        record: Record::from_games(appearances.iter().map(|(_, game)| *game)),
        damage: figure(|player| player.figures.damage),
        spotting_damage: figure(|player| player.figures.spotting_damage),
        potential_damage: figure(|player| player.figures.potential_damage),
        hp_dealt: ratio(|player| player.figures.damage),
        hp_received: ratio(|player| player.figures.received_damage),
        targeted_battles: enemies.len(),
        enemies_damaged: mean(enemies.into_iter()),
        damage_by_class,
    }
}

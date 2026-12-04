//! A stats card over a chosen set of battles: the record, how and how fast the battles ended,
//! breakdowns by ship, map and opposing clan, and per-player figures, for viewing in the app and
//! exporting as an image.

pub mod endings;
pub mod groups;
pub mod image;
pub mod lengths;
pub mod players;
pub mod sections;

use std::cmp::Reverse;
use std::collections::HashMap;
use std::fmt;
use std::time::Duration;

use wows_core::game_types::ArenaId;
use wows_replays::types::AccountId;
use wowsunpack::game_params::types::Species;
use wt_translations::t;

use crate::stats::GameDay;
use crate::stats::PerGameStat;
use crate::stats::card::endings::Ending;
use crate::stats::card::endings::EndingTally;
use crate::stats::card::endings::MarginTally;
use crate::stats::card::groups::GroupRow;
use crate::stats::card::lengths::LengthStats;
use crate::stats::card::players::PlayerRow;
use crate::stats::record::Record;
use crate::stats::replay_set::ReplaySetSkips;

/// A clan's tag as the game sends it, without brackets.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ClanTag(String);

impl ClanTag {
    /// `None` for the empty tag the game sends for a player outside any clan.
    pub fn new(tag: &str) -> Option<Self> {
        let tag = tag.trim();
        if tag.is_empty() {
            return None;
        }

        Some(Self(tag.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ClanTag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}]", self.0)
    }
}

/// A ship's tier, I to XI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ShipTier(pub u32);

impl fmt::Display for ShipTier {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(wowsunpack::game_params::types::tier_roman(self.0))
    }
}

/// The ship the recording player sailed.
#[derive(Debug, Clone, PartialEq)]
pub struct CardShip {
    /// `None` when the replay's vehicle carries no tier.
    pub tier: Option<ShipTier>,
    pub class: Species,
    /// The nation as the game data keys it, such as `usa`.
    pub nation: String,
    /// The nation's name in the build's language.
    pub nation_name: String,
}

/// Each team's points when the battle ended, from the recording player's side.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FinalScore {
    pub own: i64,
    pub enemy: i64,
}

impl FinalScore {
    /// How far apart the two teams finished, whichever side led.
    pub fn margin(self) -> i64 {
        (self.own - self.enemy).abs()
    }
}

/// What a player's battle results report for them. Each is `None` when the results omit it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PlayerFigures {
    pub damage: Option<u64>,
    pub spotting_damage: Option<u64>,
    pub potential_damage: Option<u64>,
    pub received_damage: Option<u64>,
    /// The ship's hit points at the start of the battle.
    pub max_health: Option<u64>,
}

/// Damage a player dealt to one enemy ship.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TargetDamage {
    pub target: AccountId,
    pub class: Species,
    pub damage: u64,
}

/// One player of a battle the card reports figures for: the recording player, and the clan
/// mates on their team.
#[derive(Debug, Clone, PartialEq)]
pub struct CardPlayer {
    pub account: AccountId,
    pub name: String,
    /// Whether this player recorded the battle.
    pub recorded: bool,
    pub ship_name: String,
    pub figures: PlayerFigures,
    /// Damage dealt to each enemy ship damaged. `None` when the results carry no per-target
    /// figures for this player.
    pub targets: Option<Vec<TargetDamage>>,
}

/// Where a battle's figures come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BattleSource {
    /// The server's battle results, which every figure is read from.
    Results,
    /// The packet stream alone, as on builds whose replays carry no battle results: the outcome,
    /// ending, length and scores are known; damage, frags, spotting and XP are not.
    PacketsOnly,
}

/// One battle on the card, as its recording player saw it.
#[derive(Debug, Clone, PartialEq)]
pub struct CardBattle {
    pub arena_id: ArenaId,
    /// The figures of [`BattleSource::PacketsOnly`] battles that only results carry hold zero
    /// here; read them through [`Self::reported`].
    pub game: PerGameStat,
    pub source: BattleSource,
    /// Translated against the battle's own build.
    pub map: String,
    /// Random Battle, Clan Battle and so on, translated.
    pub battle_type: String,
    /// The tag every enemy player carries, which names the opposing clan in a clan battle.
    pub opponent: Option<ClanTag>,
    pub ship: CardShip,
    /// From battle start to battle end. `None` when the stream does not reach the end.
    pub duration: Option<Duration>,
    /// The battle's time limit. `None` when the replay names none.
    pub time_limit: Option<Duration>,
    pub ending: Ending,
    /// `None` when the stream carries no score for one of the teams.
    pub score: Option<FinalScore>,
    pub players: Vec<CardPlayer>,
}

impl CardBattle {
    /// The game, when the battle results report its damage, frags, spotting and XP.
    pub fn reported(&self) -> Option<&PerGameStat> {
        (self.source == BattleSource::Results).then_some(&self.game)
    }

    /// The recording player's own entry.
    pub fn recorder(&self) -> Option<&CardPlayer> {
        self.players.iter().find(|player| player.recorded)
    }
}

/// What reading one replay for the card produced.
#[derive(Debug, Clone, PartialEq)]
pub enum CardRead {
    Battle(Box<CardBattle>),
    /// Parsed, but the battle results never arrived, or nobody was recording.
    NoResults,
    /// Recorded on a build this machine has no game data for.
    MissingBuild,
    Unreadable,
}

/// Per-battle averages over the battles on the card.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CardAverages {
    /// Over the battles the results report. `None` when none are.
    pub damage: Option<f64>,
    pub frags: Option<f64>,
    pub spotting_damage: Option<f64>,
    /// `None` when no reported battle recorded base XP.
    pub base_xp: Option<f64>,
    /// `None` when no battle recorded potential damage.
    pub potential_damage: Option<f64>,
    /// Percentage survived, over the battles that recorded whether the ship survived.
    pub survival_rate: Option<f64>,
}

impl CardAverages {
    /// `None` for an empty set, which has nothing to average.
    fn from_battles(battles: &[CardBattle]) -> Option<Self> {
        if battles.is_empty() {
            return None;
        }

        let games = || battles.iter().map(|battle| &battle.game);
        let reported = || battles.iter().filter_map(CardBattle::reported);
        let damage = mean(reported().map(|game| game.damage as f64));
        let frags = mean(reported().map(|game| game.frags as f64));
        let spotting_damage = mean(reported().map(|game| game.spotting_damage as f64));
        // A game stores absent base XP as zero, so a set where every battle is zero recorded none.
        let base_xp = reported()
            .any(|game| game.base_xp != 0)
            .then(|| mean(reported().map(|game| game.base_xp as f64)))
            .flatten();
        let potential_damage = mean(games().filter_map(|game| game.details.potential_damage.map(|value| value as f64)));
        let survival_rate =
            mean(games().filter_map(|game| game.details.survived.map(|survived| if survived { 100.0 } else { 0.0 })));

        Some(Self { damage, frags, spotting_damage, base_xp, potential_damage, survival_rate })
    }
}

/// The first and last day the battles were played on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DayRange {
    pub first: GameDay,
    pub last: GameDay,
}

impl DayRange {
    /// `2026-10-29`, or `2026-10-29 - 2026-11-02` across days.
    pub fn label(self) -> String {
        if self.first == self.last {
            return self.first.0.to_string();
        }

        t!("ui-stats-card-date_range", first = self.first.0.to_string(), last = self.last.0.to_string()).into_owned()
    }
}

/// Everything the card reports.
#[derive(Debug, Clone, PartialEq)]
pub struct StatsCard {
    /// One per battle, in the order they were played.
    pub battles: Vec<CardBattle>,
    pub record: Record,
    /// `None` when no battle was read.
    pub averages: Option<CardAverages>,
    /// `None` when no battle's time reads as a date.
    pub days: Option<DayRange>,
    /// Replays that put no battle on the card, by why.
    pub skipped: ReplaySetSkips,
    /// Further recordings of a battle already on the card, such as a clan mate's replay of it.
    pub merged: usize,
    /// Battles read from the packet stream alone, whose damage and XP figures are unknown.
    pub unreported: usize,
    pub endings: EndingTally,
    pub margins: MarginTally,
    /// `None` when no battle recorded its length.
    pub lengths: Option<LengthStats>,
    pub ships: Vec<GroupRow>,
    pub tiers: Vec<GroupRow>,
    pub classes: Vec<GroupRow>,
    pub nations: Vec<GroupRow>,
    pub maps: Vec<GroupRow>,
    /// One row per opposing clan, most often faced first.
    pub opponents: Vec<GroupRow>,
    /// Battles whose enemy team shared no single clan tag.
    pub unnamed_opponents: usize,
    pub players: Vec<PlayerRow>,
}

impl StatsCard {
    /// The card over every read. Recordings sharing an arena are one battle, seen by the player
    /// who recorded the most of the set, so a clan mate's replay of the same battle does not count
    /// twice or flip the result to the other team's view.
    pub fn from_reads(reads: impl IntoIterator<Item = CardRead>) -> Self {
        let mut read_battles: Vec<CardBattle> = Vec::new();
        let mut skipped = ReplaySetSkips::default();
        for read in reads {
            match read {
                CardRead::Battle(battle) => read_battles.push(*battle),
                CardRead::NoResults => skipped.no_results += 1,
                CardRead::MissingBuild => skipped.missing_build += 1,
                CardRead::Unreadable => skipped.unreadable += 1,
            }
        }

        let mut recorded: HashMap<i64, usize> = HashMap::new();
        for battle in &read_battles {
            *recorded.entry(battle.game.player_id).or_default() += 1;
        }
        // The player id breaks a tie, so the choice does not depend on the order reads landed in.
        let preference = |battle: &CardBattle| (recorded[&battle.game.player_id], Reverse(battle.game.player_id));
        let read_count = read_battles.len();
        let mut by_arena: HashMap<ArenaId, CardBattle> = HashMap::new();
        for battle in read_battles {
            match by_arena.get(&battle.arena_id) {
                Some(held) if preference(held) >= preference(&battle) => {}
                _ => {
                    by_arena.insert(battle.arena_id, battle);
                }
            }
        }
        let mut battles: Vec<CardBattle> = by_arena.into_values().collect();
        battles.sort_by(|a, b| a.game.sort_key.cmp(&b.game.sort_key).then_with(|| a.arena_id.cmp(&b.arena_id)));
        let merged = read_count - battles.len();

        let record = Record::from_games(battles.iter().map(|battle| &battle.game));
        let averages = CardAverages::from_battles(&battles);
        let mut days = battles.iter().filter_map(|battle| battle.game.day());
        let days = days.next().map(|day| {
            let (first, last) = days.fold((day, day), |(first, last), day| (first.min(day), last.max(day)));
            DayRange { first, last }
        });
        let (opponents, unnamed_opponents) = groups::by_opponent(&battles);

        let unreported = battles.iter().filter(|battle| battle.source == BattleSource::PacketsOnly).count();

        Self {
            record,
            averages,
            days,
            skipped,
            merged,
            unreported,
            endings: EndingTally::from_battles(&battles),
            margins: MarginTally::from_battles(&battles),
            lengths: LengthStats::from_battles(&battles),
            ships: groups::by_ship(&battles),
            tiers: groups::by_tier(&battles),
            classes: groups::by_class(&battles),
            nations: groups::by_nation(&battles),
            maps: groups::by_map(&battles),
            opponents,
            unnamed_opponents,
            players: players::rows(&battles),
            battles,
        }
    }

    /// The battle type every battle on the card shares. `None` for a mix, or no battles.
    pub fn battle_type(&self) -> Option<&str> {
        let (first, rest) = self.battles.split_first()?;
        rest.iter().all(|battle| battle.battle_type == first.battle_type).then_some(first.battle_type.as_str())
    }

    /// Whether any battle names its opposing clan.
    pub fn names_opponents(&self) -> bool {
        self.battles.iter().any(|battle| battle.opponent.is_some())
    }

    /// The battle type and the days, such as `Clan Battle 2026-10-29`.
    pub fn default_title(&self) -> String {
        let kind = match self.battle_type() {
            Some(kind) => kind.to_owned(),
            None => t!("ui-stats-card-battles").into_owned(),
        };
        let Some(days) = self.days else { return kind };

        t!("ui-stats-card-default_title", kind = kind, dates = days.label()).into_owned()
    }
}

/// The mean of `values`. `None` when there are none.
pub(crate) fn mean(values: impl Iterator<Item = f64>) -> Option<f64> {
    let (sum, count) = values.fold((0.0, 0usize), |(sum, count), value| (sum + value, count + 1));

    (count > 0).then(|| sum / count as f64)
}

#[cfg(test)]
mod tests;

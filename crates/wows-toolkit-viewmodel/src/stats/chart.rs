//! Turning session games into chart series.
//!
//! A line chart walks the games in order; a bar chart compares per-ship
//! averages. Which statistic either plots is listed here.

use std::collections::HashMap;

use serde::Deserialize;
use serde::Serialize;
use wows_replays::types::GameParamId;
use wt_translations::t;

use super::PerGameStat;
use super::PerformanceInfo;
use crate::personal_rating::PersonalRatingData;
use crate::personal_rating::ShipBattleStats;

/// A statistic a chart can plot.
///
/// Saved by variant name, so a variant is never renamed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChartableStat {
    #[default]
    Damage,
    SpottingDamage,
    Frags,
    RawXp,
    BaseXp,
    WinRate,
    PersonalRating,
    MatchContribution,
    PotentialDamage,
    ReceivedDamage,
    Hits,
    Fires,
    Floods,
    Citadels,
    Crits,
    DistanceTraveled,
    CapturePoints,
    PlanesKilled,
    AntiAirDamage,
    TimeLived,
    SurvivalRate,
    TorpedoesSpotted,
    Heals,
    FreeXp,
    NetCredits,
}

impl ChartableStat {
    /// Every statistic, alphabetical by name.
    pub const ALL: [ChartableStat; 25] = [
        Self::AntiAirDamage,
        Self::BaseXp,
        Self::CapturePoints,
        Self::Citadels,
        Self::Crits,
        Self::Damage,
        Self::DistanceTraveled,
        Self::Fires,
        Self::Floods,
        Self::Frags,
        Self::FreeXp,
        Self::Heals,
        Self::Hits,
        Self::MatchContribution,
        Self::NetCredits,
        Self::PersonalRating,
        Self::PlanesKilled,
        Self::PotentialDamage,
        Self::RawXp,
        Self::ReceivedDamage,
        Self::SpottingDamage,
        Self::SurvivalRate,
        Self::TimeLived,
        Self::TorpedoesSpotted,
        Self::WinRate,
    ];

    /// The variant name, as the settings row saves it.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Damage => "Damage",
            Self::SpottingDamage => "SpottingDamage",
            Self::Frags => "Frags",
            Self::RawXp => "RawXp",
            Self::BaseXp => "BaseXp",
            Self::WinRate => "WinRate",
            Self::PersonalRating => "PersonalRating",
            Self::MatchContribution => "MatchContribution",
            Self::PotentialDamage => "PotentialDamage",
            Self::ReceivedDamage => "ReceivedDamage",
            Self::Hits => "Hits",
            Self::Fires => "Fires",
            Self::Floods => "Floods",
            Self::Citadels => "Citadels",
            Self::Crits => "Crits",
            Self::DistanceTraveled => "DistanceTraveled",
            Self::CapturePoints => "CapturePoints",
            Self::PlanesKilled => "PlanesKilled",
            Self::AntiAirDamage => "AntiAirDamage",
            Self::TimeLived => "TimeLived",
            Self::SurvivalRate => "SurvivalRate",
            Self::TorpedoesSpotted => "TorpedoesSpotted",
            Self::Heals => "Heals",
            Self::FreeXp => "FreeXp",
            Self::NetCredits => "NetCredits",
        }
    }

    /// The statistic saved as `name`.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|stat| stat.name() == name)
    }

    /// A distinct position below `ALL.len()`, for tables kept per statistic.
    pub const fn index(self) -> usize {
        self as usize
    }

    /// The catalogue key this statistic's name lives under, so both front
    /// ends name it the same way and in the reader's own language.
    pub const fn translation_key(self) -> &'static str {
        match self {
            Self::Damage => "stat-damage",
            Self::SpottingDamage => "stat-spotting_damage",
            Self::Frags => "stat-frags",
            Self::RawXp => "stat-raw_xp",
            Self::BaseXp => "stat-base_xp",
            Self::WinRate => "stat-win_rate",
            Self::PersonalRating => "stat-personal_rating",
            Self::MatchContribution => "stat-match_contribution",
            Self::PotentialDamage => "ui-replay-column-potential_damage",
            Self::ReceivedDamage => "ui-replay-column-received_damage",
            Self::Hits => "ui-replay-column-hits",
            Self::Fires => "ui-replay-column-fires",
            Self::Floods => "ui-replay-column-floods",
            Self::Citadels => "ui-replay-column-citadels",
            Self::Crits => "ui-replay-column-crits",
            Self::DistanceTraveled => "ui-replay-column-distance_traveled",
            Self::CapturePoints => "stat-capture_points",
            Self::PlanesKilled => "stat-planes_shot_down",
            Self::AntiAirDamage => "stat-anti_air_damage",
            Self::TimeLived => "ui-replay-column-time_lived",
            Self::SurvivalRate => "stat-survival_rate",
            Self::TorpedoesSpotted => "stat-torpedoes_spotted",
            Self::Heals => "ui-replay-column-heals",
            Self::FreeXp => "stat-free_xp",
            Self::NetCredits => "stat-net_credits",
        }
    }

    pub fn label(self) -> String {
        t!(self.translation_key()).into_owned()
    }

    /// Whether plotting this needs the expected-values table that personal
    /// rating is computed against. A caller without that table leaves the
    /// statistic out of its picker rather than plotting zeroes.
    pub fn requires_personal_rating(self) -> bool {
        matches!(self, Self::PersonalRating)
    }

    /// Whether a single game carries this statistic.
    ///
    /// A rate over one game is either 0 or 100, which plots as noise, so
    /// the line chart has nothing to draw for it; the bar chart, comparing
    /// ships over many games, does.
    pub fn is_per_game(self) -> bool {
        !matches!(self, Self::WinRate | Self::SurvivalRate | Self::PersonalRating)
    }

    /// Whether the value is a percentage of games.
    pub fn is_rate(self) -> bool {
        matches!(self, Self::WinRate | Self::SurvivalRate)
    }

    /// This game's value. Absent when the statistic is not a per-game one, and when the game did
    /// not record it: match contribution outside Random and Ranked, credits in a battle type that
    /// pays none, or a figure an older row or replay lacks.
    pub fn of_game(self, game: &PerGameStat) -> Option<f64> {
        let details = &game.details;
        let count = |value: Option<u64>| value.map(|value| value as f64);

        match self {
            Self::Damage => Some(game.damage as f64),
            Self::SpottingDamage => Some(game.spotting_damage as f64),
            Self::Frags => Some(game.frags as f64),
            Self::RawXp => Some(game.raw_xp as f64),
            Self::BaseXp => Some(game.base_xp as f64),
            Self::MatchContribution => {
                game.match_contribution.filter(|_| game.rating_scope().is_rated()).map(|mc| mc as f64)
            }
            Self::PotentialDamage => count(details.potential_damage),
            Self::ReceivedDamage => count(details.received_damage),
            Self::Hits => count(details.hits),
            Self::Fires => count(details.fires),
            Self::Floods => count(details.floods),
            Self::Citadels => count(details.citadels),
            Self::Crits => count(details.crits),
            Self::DistanceTraveled => details.distance.map(|km| f64::from(km.value())),
            Self::CapturePoints => count(details.capture_points),
            Self::PlanesKilled => count(details.planes_killed),
            Self::AntiAirDamage => count(details.anti_air_damage),
            Self::TimeLived => details.time_lived.map(|time| time.as_secs_f64()),
            Self::TorpedoesSpotted => count(details.torpedoes_spotted),
            Self::Heals => details.heals.map(f64::from),
            Self::FreeXp => details.free_xp.map(|experience| experience.value() as f64),
            Self::NetCredits => details.net_credits.map(|credits| credits.value() as f64),
            Self::WinRate | Self::SurvivalRate | Self::PersonalRating => None,
        }
    }

    /// What one game adds to this statistic's mean: its value, or for survival rate 100 for a
    /// game survived and 0 for one not, so the mean is the percentage survived. Win rate and
    /// personal rating are not means of per-game figures, so have none.
    pub(super) fn tally(self, game: &PerGameStat) -> Option<f64> {
        match self {
            Self::SurvivalRate => game.details.survived.map(|survived| if survived { 100.0 } else { 0.0 }),
            _ => self.of_game(game),
        }
    }

    /// This ship's value over the games it played, absent when no game recorded it. Win rate
    /// counts its Random and Ranked games alone, and is absent without one.
    pub fn of_ship(self, info: &PerformanceInfo) -> Option<f64> {
        match self {
            Self::WinRate => info.rated_win_rate(),
            Self::PersonalRating => None,
            _ => info.mean(self),
        }
    }
}

/// How a chart draws its series.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChartMode {
    /// The statistic per game, in the order they were played.
    #[default]
    Line,
    /// The statistic averaged per ship.
    Bar,
}

impl ChartMode {
    pub const ALL: [ChartMode; 2] = [Self::Line, Self::Bar];

    pub fn label(self) -> &'static str {
        match self {
            Self::Line => "Line",
            Self::Bar => "Bar",
        }
    }

    /// The catalogue key this mode's name lives under.
    pub const fn translation_key(self) -> &'static str {
        match self {
            Self::Line => "ui-stats-chart_line",
            Self::Bar => "ui-stats-chart_bar",
        }
    }
}

/// One plotted value with the label its axis shows.
#[derive(Debug, Clone, PartialEq)]
pub struct SeriesPoint {
    pub label: String,
    pub value: f64,
}

/// The statistic per game, oldest first.
///
/// Games the statistic does not apply to contribute no point rather than a
/// zero, so a gap in the data does not read as a run of bad games.
pub fn line_series(games: &[&PerGameStat], stat: ChartableStat) -> Vec<SeriesPoint> {
    games
        .iter()
        .filter_map(|game| stat.of_game(game).map(|value| SeriesPoint { label: game.game_time.clone(), value }))
        .collect()
}

/// Smooths a series over a trailing window.
///
/// A window of one, or wider than the series, returns it unchanged; the
/// rolling average is a reading aid, not a filter that can empty the chart.
pub fn rolling_average(points: &[SeriesPoint], window: usize) -> Vec<SeriesPoint> {
    let window = window.max(1);
    if window <= 1 {
        return points.to_vec();
    }

    points
        .iter()
        .enumerate()
        .map(|(index, point)| {
            let start = (index + 1).saturating_sub(window);
            let span = &points[start..=index];
            let mean = span.iter().map(|point| point.value).sum::<f64>() / span.len() as f64;
            SeriesPoint { label: point.label.clone(), value: mean }
        })
        .collect()
}

/// The statistic per ship, highest first, so the tallest bar leads.
pub fn bar_series(ships: &[(String, PerformanceInfo)], stat: ChartableStat) -> Vec<SeriesPoint> {
    let mut points: Vec<SeriesPoint> = ships
        .iter()
        .filter_map(|(ship, info)| stat.of_ship(info).map(|value| SeriesPoint { label: ship.clone(), value }))
        .collect();
    points.sort_by(|a, b| b.value.partial_cmp(&a.value).unwrap_or(std::cmp::Ordering::Equal));
    points
}

/// A colour on a chart, eight bits per channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

/// The colour drawn for one ship.
///
/// Hue from the identifier's hash, at a fixed saturation and value, so a ship
/// keeps the same colour across sessions. Two
/// ships can still hash near each other; what a chart draws goes through
/// [`spread_colors`], which pulls those apart.
pub fn ship_color(id: GameParamId) -> Rgb {
    use std::hash::Hash;
    use std::hash::Hasher;
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    id.hash(&mut hasher);
    hue_color((hasher.finish() % 360) as f32)
}

/// The colour at `hue` degrees, at the saturation and value every series is
/// drawn at.
fn hue_color(hue: f32) -> Rgb {
    let hue = hue.rem_euclid(360.0);
    let (saturation, value) = (0.7f32, 0.9f32);
    let c = value * saturation;
    let x = c * (1.0 - ((hue / 60.0) % 2.0 - 1.0).abs());
    let m = value - c;
    let (r, g, b) = match (hue / 60.0) as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    Rgb { r: ((r + m) * 255.0) as u8, g: ((g + m) * 255.0) as u8, b: ((b + m) * 255.0) as u8 }
}

/// This ship's hue, before any spreading.
fn ship_hue(id: GameParamId) -> f32 {
    use std::hash::Hash;
    use std::hash::Hasher;
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    id.hash(&mut hasher);
    (hasher.finish() % 360) as f32
}

/// How far apart two lines' hues have to be to read as different colours.
const HUE_SEPARATION: f32 = 40.0;

/// One colour per ship, far enough apart to tell the lines on one chart apart.
///
/// A hash gives a ship a stable hue but says nothing about the other ships
/// being drawn beside it, and a session played in five ships that all hash
/// into the reds is five lines nobody can follow. Each ship keeps its own hue
/// where it can; where two fall within [`HUE_SEPARATION`] the later one is
/// moved on to the next free slot. The result depends only on the set and its
/// order, so a chart redrawn with the same ships keeps the same colours.
pub fn spread_colors(ships: &[GameParamId]) -> Vec<Rgb> {
    let mut taken: Vec<f32> = Vec::with_capacity(ships.len());
    // With more ships than the circle has room for, the requirement is
    // relaxed rather than abandoned: every hue is still as far from its
    // neighbours as the circle allows.
    let spacing = HUE_SEPARATION.min(360.0 / ships.len().max(1) as f32);

    ships
        .iter()
        .map(|id| {
            let wanted = ship_hue(*id);
            let mut hue = wanted;
            let mut step = 0.0;
            while taken.iter().any(|other| hue_distance(*other, hue) < spacing) && step < 360.0 {
                step += spacing;
                hue = wanted + step;
            }
            let hue = hue.rem_euclid(360.0);
            taken.push(hue);
            hue_color(hue)
        })
        .collect()
}

/// The shorter way round the colour circle between two hues.
fn hue_distance(a: f32, b: f32) -> f32 {
    let gap = (a - b).abs().rem_euclid(360.0);
    gap.min(360.0 - gap)
}

/// The colour of the one line drawn when the ships are combined.
pub const COMBINED_COLOR: Rgb = Rgb { r: 100, g: 180, b: 255 };

/// One plotted line: what the legend calls it, the colour it is drawn in, and
/// its points in play order.
#[derive(Debug, Clone, PartialEq)]
pub struct ChartSeries {
    pub name: String,
    pub color: Rgb,
    pub points: Vec<SeriesPoint>,
}

/// The ships the games were played in, in the order first played.
///
/// The chart's ship filter lists these, and a filter that has never been
/// touched selects all of them.
pub fn ships_played(games: &[&PerGameStat]) -> Vec<(GameParamId, String)> {
    let mut seen: Vec<(GameParamId, String)> = Vec::new();
    for game in games {
        if !seen.iter().any(|(id, _)| *id == game.ship_id) {
            seen.push((game.ship_id, game.ship_name.clone()));
        }
    }
    seen
}

/// The lines a line chart draws.
///
/// `combined` collapses every selected ship into one line; otherwise each
/// ship is its own line, in its own colour. `running` replaces each point
/// with the average of everything up to it, which is what makes win rate and
/// personal rating plottable at all: both are meaningless over a single game
/// (a win is 0 or 100), and both are accumulated rather than averaged.
pub fn line_chart_series(
    games: &[&PerGameStat],
    stat: ChartableStat,
    selected: &[GameParamId],
    rating: Option<&PersonalRatingData>,
    running: bool,
    combined: bool,
) -> Vec<ChartSeries> {
    let chosen: Vec<&PerGameStat> = games.iter().copied().filter(|game| selected.contains(&game.ship_id)).collect();
    if chosen.is_empty() {
        return Vec::new();
    }

    if combined {
        let points = accumulated_points(&chosen, stat, rating);
        if points.is_empty() {
            return Vec::new();
        }
        return vec![ChartSeries { name: t!("chart-combined").into_owned(), color: COMBINED_COLOR, points }];
    }

    let played = ships_played(&chosen);
    let ids: Vec<GameParamId> = played.iter().map(|(id, _)| *id).collect();
    let colors = spread_colors(&ids);
    played
        .into_iter()
        .zip(colors)
        .filter_map(|((ship_id, name), color)| {
            let ship_games: Vec<&PerGameStat> = chosen.iter().copied().filter(|game| game.ship_id == ship_id).collect();
            let points =
                if running { accumulated_points(&ship_games, stat, rating) } else { line_series(&ship_games, stat) };
            (!points.is_empty()).then_some(ChartSeries { name, color, points })
        })
        .collect()
}

/// Each game's value averaged over every game up to it.
///
/// Win rate counts the wins so far over the games so far, and personal rating
/// is recomputed from everything played so far rather than averaged, since a
/// rating is not the mean of the ratings it is made of. Both count Random and
/// Ranked games alone: any other game adds no point and moves neither. Every
/// other statistic, survival rate included, is the mean of the games so far
/// that recorded it; a game that did not adds no point and moves nothing.
fn accumulated_points(
    games: &[&PerGameStat],
    stat: ChartableStat,
    rating: Option<&PersonalRatingData>,
) -> Vec<SeriesPoint> {
    match stat {
        ChartableStat::WinRate => {
            let mut wins = 0u64;
            games
                .iter()
                .filter(|game| game.rating_scope().is_rated())
                .enumerate()
                .map(|(index, game)| {
                    wins += u64::from(game.is_win);
                    SeriesPoint { label: game.game_time.clone(), value: wins as f64 / (index + 1) as f64 * 100.0 }
                })
                .collect()
        }
        ChartableStat::PersonalRating => {
            let Some(table) = rating else { return Vec::new() };
            let mut played: HashMap<GameParamId, ShipBattleStats> = HashMap::new();
            games
                .iter()
                .filter(|game| game.rating_scope().is_rated())
                .filter_map(|game| {
                    let entry = played.entry(game.ship_id).or_insert(ShipBattleStats {
                        ship_id: game.ship_id,
                        battles: 0,
                        damage: 0,
                        wins: 0,
                        frags: 0,
                    });
                    entry.battles += 1;
                    entry.damage += game.damage;
                    entry.wins += u32::from(game.is_win);
                    entry.frags += game.frags;

                    let stats: Vec<ShipBattleStats> = played.values().cloned().collect();
                    let value = table.calculate_pr(&stats)?.pr;
                    Some(SeriesPoint { label: game.game_time.clone(), value })
                })
                .collect()
        }
        _ => {
            let mut sum = 0.0;
            let mut counted = 0u32;
            games
                .iter()
                .filter_map(|game| {
                    sum += stat.tally(game)?;
                    counted += 1;
                    Some(SeriesPoint { label: game.game_time.clone(), value: sum / f64::from(counted) })
                })
                .collect()
        }
    }
}

/// One bar: the ship it is drawn for, in that ship's colour.
#[derive(Debug, Clone, PartialEq)]
pub struct ChartBar {
    pub label: String,
    pub value: f64,
    pub color: Rgb,
}

/// The bars a bar chart draws, for the selected ships only.
///
/// In the order `ships` are given, which is the order the ships table lists
/// them in, so a ship sits in the same place on both.
pub fn bar_chart_series(
    ships: &[(String, PerformanceInfo)],
    stat: ChartableStat,
    selected: &[GameParamId],
    rating: Option<&PersonalRatingData>,
) -> Vec<ChartBar> {
    let drawn: Vec<&(String, PerformanceInfo)> =
        ships.iter().filter(|(_, info)| info.ship_id().is_none_or(|id| selected.contains(&id))).collect();
    let ids: Vec<GameParamId> = drawn.iter().filter_map(|(_, info)| info.ship_id()).collect();
    let mut colors = spread_colors(&ids).into_iter();

    drawn
        .into_iter()
        .filter_map(|(ship, info)| {
            // Taken in step with `ids`, which skipped the ships the index has
            // no id for; those are drawn in the one colour a line uses when it
            // stands for more than one ship.
            let color = match info.ship_id() {
                Some(_) => colors.next().unwrap_or(COMBINED_COLOR),
                None => COMBINED_COLOR,
            };
            // A ship's rating is computed from its whole rated record, not
            // averaged out of its games, so it is not one of `of_ship`'s
            // aggregates.
            let value = match stat {
                ChartableStat::PersonalRating => info.personal_rating(rating?).map(|result| result.pr)?,
                _ => stat.of_ship(info)?,
            };
            Some(ChartBar { label: ship.clone(), value, color })
        })
        .collect()
}

/// Distinguishes one chart pane from another, in its saved settings and its dock panel.
pub type ChartId = usize;

/// One chart pane as a settings row remembers it.
///
/// The games themselves are not here: they come from the session, and a
/// chart is a way of looking at them rather than a copy.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChartSettings {
    #[serde(default)]
    pub id: Option<ChartId>,
    #[serde(default)]
    pub stat: ChartableStat,
    #[serde(default)]
    pub mode: ChartMode,
    #[serde(default)]
    pub running: bool,
    #[serde(default)]
    pub combined: bool,
    #[serde(default)]
    pub show_values: bool,
    /// The chart's own narrowing, when it was taken off the tab's.
    #[serde(default)]
    pub own_filters: Option<super::StatsFilters>,
    /// The ships plotted, when the reader picked them. Empty follows the
    /// session in older settings rows.
    #[serde(default)]
    pub selected_ships: Vec<u64>,
    /// Distinguishes an explicit empty selection from an older empty list.
    #[serde(default)]
    pub selection_touched: bool,
}

/// Statistics a chart drawn this way can plot.
///
/// Personal rating is offered only with the expected-values table to rate against. Win rate and
/// personal rating carry no meaning for a single game, so a line plots them only as a running
/// figure.
pub fn selectable_stats(mode: ChartMode, running: bool, combined: bool, personal_rating: bool) -> Vec<ChartableStat> {
    ChartableStat::ALL
        .into_iter()
        .filter(|stat| !stat.requires_personal_rating() || personal_rating)
        .filter(|stat| mode == ChartMode::Bar || stat.is_per_game() || running || combined)
        .collect()
}

/// What the value axis is called: the statistic, plus how it is being read when that is not the
/// raw per-game figure.
pub fn value_axis_label(stat: ChartableStat, mode: ChartMode, running: bool, combined: bool) -> String {
    if mode == ChartMode::Bar {
        return t!("ui-stats-series_average", stat = stat.label()).into_owned();
    }
    if running || combined {
        return t!("ui-stats-series_running", stat = stat.label()).into_owned();
    }

    stat.label()
}

#[cfg(test)]
mod tests {
    use wows_replay_insights::battle_report::NetCredits;

    use super::super::BattleDetails;
    use super::super::PerGameStat;
    use super::super::per_ship_performance;
    use super::ChartMode;
    use super::ChartableStat;
    use super::SeriesPoint;
    use super::bar_series;
    use super::line_series;
    use super::rolling_average;

    /// A chart comes back set up the way it was left, override and ship
    /// selection included.
    #[test]
    fn a_chart_round_trips_through_the_settings_row() {
        use super::super::DivisionFilter;
        use super::super::GameLimit;
        use super::super::StatsFilters;
        use super::ChartSettings;

        let saved = ChartSettings {
            id: Some(7),
            stat: ChartableStat::Frags,
            mode: ChartMode::Bar,
            running: true,
            combined: true,
            show_values: true,
            own_filters: Some(StatsFilters {
                limit: GameLimit::Recent(25),
                division: DivisionFilter::DivOnly,
                game_modes: ["RandomBattle".to_string()].into_iter().collect(),
                ..StatsFilters::default()
            }),
            selected_ships: vec![4288575440, 3541279184],
            selection_touched: true,
        };

        let json = serde_json::to_string(&saved).expect("a chart serializes");
        let read: ChartSettings = serde_json::from_str(&json).expect("and reads back");
        assert_eq!(read, saved);

        // A row written before a field existed still reads, on the defaults.
        let older: ChartSettings = serde_json::from_str("{}").expect("an empty row reads");
        assert_eq!(older, ChartSettings::default());
    }

    fn game(ship: &str, time: &str, damage: u64, frags: i64, win: bool) -> PerGameStat {
        PerGameStat {
            ship_name: ship.to_string(),
            ship_id: 1u64.into(),
            game_time: time.to_string(),
            sort_key: time.to_string(),
            player_id: 1,
            damage,
            spotting_damage: damage / 10,
            frags,
            raw_xp: damage as i64 / 100,
            base_xp: damage as i64 / 200,
            is_win: win,
            is_loss: !win,
            is_draw: false,
            is_div: false,
            match_group: "pvp".to_string(),
            achievements: Vec::new(),
            match_contribution: None,
            details: BattleDetails::default(),
        }
    }

    #[test]
    fn a_line_series_follows_the_games_in_order() {
        let games = [game("Yamato", "t1", 10_000, 1, true), game("Yamato", "t2", 30_000, 0, false)];
        let refs: Vec<&PerGameStat> = games.iter().collect();

        let points = line_series(&refs, ChartableStat::Damage);

        assert_eq!(points.len(), 2);
        assert_eq!(points[0], SeriesPoint { label: "t1".into(), value: 10_000.0 });
        assert_eq!(points[1].value, 30_000.0);
    }

    #[test]
    fn a_statistic_with_no_per_game_meaning_plots_no_line_points() {
        let games = [game("Yamato", "t1", 10_000, 1, true)];
        let refs: Vec<&PerGameStat> = games.iter().collect();

        assert!(line_series(&refs, ChartableStat::WinRate).is_empty());
        assert!(line_series(&refs, ChartableStat::PersonalRating).is_empty());
        assert!(!ChartableStat::WinRate.is_per_game());
        assert!(ChartableStat::Damage.is_per_game());
    }

    #[test]
    fn a_bar_series_averages_each_ship_and_leads_with_the_tallest() {
        let games = [
            game("Yamato", "t1", 10_000, 1, true),
            game("Yamato", "t2", 20_000, 1, true),
            game("Shimakaze", "t3", 50_000, 2, false),
        ];
        let refs: Vec<&PerGameStat> = games.iter().collect();
        let ships = per_ship_performance(&refs);

        let points = bar_series(&ships, ChartableStat::Damage);

        assert_eq!(points.len(), 2);
        assert_eq!(points[0].label, "Shimakaze", "50k leads 15k");
        assert_eq!(points[0].value, 50_000.0);
        assert_eq!(points[1].value, 15_000.0, "Yamato averages its two games");
    }

    #[test]
    fn a_bar_series_can_plot_win_rate_even_though_a_line_cannot() {
        let games = [game("Yamato", "t1", 1, 0, true), game("Yamato", "t2", 1, 0, false)];
        let refs: Vec<&PerGameStat> = games.iter().collect();
        let ships = per_ship_performance(&refs);

        let points = bar_series(&ships, ChartableStat::WinRate);

        assert_eq!(points.len(), 1);
        assert_eq!(points[0].value, 50.0);
    }

    #[test]
    fn a_rolling_average_smooths_over_a_trailing_window() {
        let points = vec![
            SeriesPoint { label: "t1".into(), value: 0.0 },
            SeriesPoint { label: "t2".into(), value: 10.0 },
            SeriesPoint { label: "t3".into(), value: 20.0 },
        ];

        let smoothed = rolling_average(&points, 2);

        assert_eq!(smoothed[0].value, 0.0, "the first point has only itself");
        assert_eq!(smoothed[1].value, 5.0);
        assert_eq!(smoothed[2].value, 15.0);
        assert_eq!(smoothed[2].label, "t3", "labels are preserved");
    }

    #[test]
    fn a_rolling_window_of_one_or_wider_than_the_series_changes_nothing_structural() {
        let points =
            vec![SeriesPoint { label: "t1".into(), value: 4.0 }, SeriesPoint { label: "t2".into(), value: 8.0 }];

        assert_eq!(rolling_average(&points, 1), points);
        assert_eq!(rolling_average(&points, 0), points, "a zero window is treated as one");
        assert_eq!(rolling_average(&points, 99).len(), 2, "a wide window still yields every point");
    }

    #[test]
    fn personal_rating_is_marked_as_needing_data_the_series_builders_do_not_hold() {
        assert!(ChartableStat::PersonalRating.requires_personal_rating());
        assert!(!ChartableStat::Damage.requires_personal_rating());
    }

    #[test]
    fn a_line_is_drawn_per_ship_in_that_ship_s_own_colour() {
        let mut yamato = game("Yamato", "t1", 10_000, 1, true);
        yamato.ship_id = 7u64.into();
        let mut shima = game("Shimakaze", "t2", 50_000, 2, false);
        shima.ship_id = 9u64.into();
        let games = [yamato, shima];
        let refs: Vec<&PerGameStat> = games.iter().collect();
        let selected: Vec<_> = super::ships_played(&refs).into_iter().map(|(id, _)| id).collect();

        let series = super::line_chart_series(&refs, ChartableStat::Damage, &selected, None, false, false);

        assert_eq!(series.len(), 2, "one line per ship");
        assert_eq!(series[0].name, "Yamato", "in the order first played");
        assert_ne!(series[0].color, series[1].color, "each ship is told apart by its colour");
        assert_eq!(series[0].color, super::ship_color(7u64.into()), "the first keeps its own hue");
    }

    #[test]
    fn an_unselected_ship_is_not_drawn() {
        let mut yamato = game("Yamato", "t1", 10_000, 1, true);
        yamato.ship_id = 7u64.into();
        let mut shima = game("Shimakaze", "t2", 50_000, 2, false);
        shima.ship_id = 9u64.into();
        let games = [yamato, shima];
        let refs: Vec<&PerGameStat> = games.iter().collect();

        let series = super::line_chart_series(&refs, ChartableStat::Damage, &[7u64.into()], None, false, false);

        assert_eq!(series.len(), 1);
        assert_eq!(series[0].name, "Yamato");
    }

    #[test]
    fn combining_the_ships_draws_one_running_line() {
        let mut first = game("Yamato", "t1", 10_000, 1, true);
        first.ship_id = 7u64.into();
        let mut second = game("Shimakaze", "t2", 30_000, 2, false);
        second.ship_id = 9u64.into();
        let games = [first, second];
        let refs: Vec<&PerGameStat> = games.iter().collect();
        let selected = [7u64.into(), 9u64.into()];

        let series = super::line_chart_series(&refs, ChartableStat::Damage, &selected, None, false, true);

        assert_eq!(series.len(), 1);
        assert_eq!(series[0].name, wt_translations::t!("chart-combined").as_ref());
        assert_eq!(series[0].points[0].value, 10_000.0);
        assert_eq!(series[0].points[1].value, 20_000.0, "the average of both games, not the second's own figure");
    }

    /// A win is 0 or 100 over one game, so the line plots the rate so far.
    #[test]
    fn a_running_win_rate_counts_the_wins_so_far() {
        let games = [game("Yamato", "t1", 1, 0, true), game("Yamato", "t2", 1, 0, false)];
        let refs: Vec<&PerGameStat> = games.iter().collect();

        let series = super::line_chart_series(&refs, ChartableStat::WinRate, &[1u64.into()], None, true, false);

        assert_eq!(series.len(), 1);
        assert_eq!(series[0].points[0].value, 100.0);
        assert_eq!(series[0].points[1].value, 50.0);
    }

    #[test]
    fn a_ship_keeps_one_colour_and_two_ships_rarely_share_it() {
        assert_eq!(super::ship_color(3u64.into()), super::ship_color(3u64.into()));
        assert_ne!(super::ship_color(3u64.into()), super::ship_color(4u64.into()));
    }

    #[test]
    fn a_bar_is_drawn_per_selected_ship_in_the_order_the_ships_table_lists_them() {
        let mut first = game("Yamato", "t1", 10_000, 1, true);
        first.ship_id = 7u64.into();
        let mut second = game("Shimakaze", "t2", 50_000, 2, false);
        second.ship_id = 9u64.into();
        let games = [first, second];
        let refs: Vec<&PerGameStat> = games.iter().collect();
        let ships = per_ship_performance(&refs);

        let bars = super::bar_chart_series(&ships, ChartableStat::Damage, &[7u64.into(), 9u64.into()], None);
        assert_eq!(bars.len(), 2);
        let names: Vec<&str> = bars.iter().map(|bar| bar.label.as_str()).collect();
        let listed: Vec<&str> = ships.iter().map(|(ship, _)| ship.as_str()).collect();
        assert_eq!(names, listed);
        let colors: std::collections::HashSet<_> = bars.iter().map(|bar| bar.color).collect();
        assert_eq!(colors.len(), 2, "each ship's bar is its own colour");

        let bars = super::bar_chart_series(&ships, ChartableStat::Damage, &[7u64.into()], None);
        assert_eq!(bars.len(), 1, "an unselected ship has no bar");
        assert_eq!(bars[0].label, "Yamato");
    }

    /// Five ships that all hash into one corner of the circle still draw as
    /// five colours anyone can tell apart.
    #[test]
    fn the_colours_of_one_chart_are_pulled_apart() {
        let ids: Vec<wows_replays::types::GameParamId> = (1u64..=8).map(Into::into).collect();

        let colors = super::spread_colors(&ids);

        assert_eq!(colors.len(), ids.len());
        let unique: std::collections::HashSet<_> = colors.iter().collect();
        assert_eq!(unique.len(), ids.len(), "no two lines share a colour");
    }

    #[test]
    fn a_ship_drawn_on_its_own_keeps_the_hue_its_id_gives_it() {
        let id: wows_replays::types::GameParamId = 3u64.into();
        assert_eq!(super::spread_colors(&[id]), vec![super::ship_color(id)]);
    }

    /// More ships than the circle has room for at full separation: the
    /// spacing closes up rather than the rule being dropped.
    #[test]
    fn a_session_in_many_ships_still_spaces_them_evenly() {
        let ids: Vec<wows_replays::types::GameParamId> = (1u64..=30).map(Into::into).collect();

        let colors = super::spread_colors(&ids);

        assert_eq!(colors.len(), 30);
        let unique: std::collections::HashSet<_> = colors.iter().collect();
        assert!(unique.len() >= 24, "got {} distinct colours for 30 ships", unique.len());
    }

    #[test]
    fn every_stat_and_mode_is_labelled() {
        assert!(
            ChartableStat::ALL.iter().all(|stat| !stat.label().ends_with(stat.translation_key())),
            "every statistic has a translated name"
        );
        assert_eq!(ChartMode::ALL.len(), 2);
        assert!(ChartMode::ALL.iter().all(|mode| !mode.label().is_empty()));
    }

    /// The name a picker passes around is the one the settings row saves, and each statistic
    /// has its own slot in a table kept per statistic.
    #[test]
    fn every_stat_is_listed_once_under_its_saved_name() {
        for stat in ChartableStat::ALL {
            let saved = serde_json::to_string(&stat).expect("a statistic serializes");
            assert_eq!(saved, format!("\"{}\"", stat.name()));
            assert_eq!(ChartableStat::from_name(stat.name()), Some(stat));
        }

        let mut slots: Vec<usize> = ChartableStat::ALL.iter().map(|stat| stat.index()).collect();
        slots.sort_unstable();
        assert_eq!(slots, (0..ChartableStat::ALL.len()).collect::<Vec<_>>());
    }

    /// A game that did not record a figure leaves a gap in that statistic rather than a zero: no
    /// point on the line, no weight in the running mean or the ship's average.
    #[test]
    fn a_game_without_a_figure_is_left_out_of_its_series() {
        let recorded = |time: &str, fires: u64| PerGameStat {
            details: BattleDetails { fires: Some(fires), ..BattleDetails::default() },
            ..game("Yamato", time, 1, 0, true)
        };
        let games = [recorded("t1", 2), game("Yamato", "t2", 1, 0, true), recorded("t3", 4)];
        let refs: Vec<&PerGameStat> = games.iter().collect();

        let line = line_series(&refs, ChartableStat::Fires);
        assert_eq!(line.iter().map(|point| point.label.as_str()).collect::<Vec<_>>(), ["t1", "t3"]);

        let running = super::line_chart_series(&refs, ChartableStat::Fires, &[1u64.into()], None, true, false);
        let values: Vec<f64> = running[0].points.iter().map(|point| point.value).collect();
        assert_eq!(values, [2.0, 3.0], "the mean of the two games that recorded fires");

        let ships = per_ship_performance(&refs);
        assert_eq!(bar_series(&ships, ChartableStat::Fires)[0].value, 3.0);
        assert!(bar_series(&ships, ChartableStat::Floods).is_empty(), "no game recorded floods");
    }

    /// Survival is 0 or 100 over one game, so like win rate it is plotted as the rate so far, over
    /// the games that say whether the ship survived.
    #[test]
    fn survival_rate_is_the_share_of_games_survived_so_far() {
        let ended = |time: &str, survived: Option<bool>| PerGameStat {
            details: BattleDetails { survived, ..BattleDetails::default() },
            ..game("Yamato", time, 1, 0, true)
        };
        let games = [ended("t1", Some(true)), ended("t2", None), ended("t3", Some(false)), ended("t4", Some(false))];
        let refs: Vec<&PerGameStat> = games.iter().collect();

        assert!(line_series(&refs, ChartableStat::SurvivalRate).is_empty(), "no per-game line");
        let running = super::line_chart_series(&refs, ChartableStat::SurvivalRate, &[1u64.into()], None, true, false);
        let points: Vec<(&str, f64)> =
            running[0].points.iter().map(|point| (point.label.as_str(), point.value)).collect();
        assert_eq!(points, [("t1", 100.0), ("t3", 50.0), ("t4", 100.0 / 3.0)]);

        let ships = per_ship_performance(&refs);
        assert_eq!(bar_series(&ships, ChartableStat::SurvivalRate)[0].value, 100.0 / 3.0);
    }

    /// A battle that cost more than it earned plots below zero, and pulls the ship's average down.
    #[test]
    fn net_credits_plot_a_loss_as_a_negative_value() {
        let paid = |time: &str, net: i64| PerGameStat {
            details: BattleDetails { net_credits: Some(NetCredits::new(net)), ..BattleDetails::default() },
            ..game("Yamato", time, 1, 0, true)
        };
        let games = [paid("t1", 40_000), game("Yamato", "t2", 1, 0, true), paid("t3", -60_000)];
        let refs: Vec<&PerGameStat> = games.iter().collect();

        let line: Vec<f64> = line_series(&refs, ChartableStat::NetCredits).iter().map(|point| point.value).collect();
        assert_eq!(line, [40_000.0, -60_000.0]);

        let ships = per_ship_performance(&refs);
        assert_eq!(bar_series(&ships, ChartableStat::NetCredits)[0].value, -10_000.0);
    }

    /// Match contribution rates Random and Ranked battles alone, so another battle's stored
    /// figure is not plotted.
    #[test]
    fn match_contribution_is_plotted_for_rated_games_alone() {
        let rated = PerGameStat { match_contribution: Some(1_200), ..game("Yamato", "t1", 1, 0, true) };
        let coop = PerGameStat {
            match_contribution: Some(900),
            match_group: "cooperative".to_string(),
            ..game("Yamato", "t2", 1, 0, true)
        };
        let games = [rated, coop];
        let refs: Vec<&PerGameStat> = games.iter().collect();

        assert_eq!(line_series(&refs, ChartableStat::MatchContribution).len(), 1);
        let ships = per_ship_performance(&refs);
        assert_eq!(bar_series(&ships, ChartableStat::MatchContribution)[0].value, 1_200.0);
    }

    #[test]
    fn a_plain_line_offers_only_per_game_statistics() {
        let line = super::selectable_stats(ChartMode::Line, false, false, true);
        assert!(!line.contains(&ChartableStat::WinRate) && !line.contains(&ChartableStat::PersonalRating));

        let running = super::selectable_stats(ChartMode::Line, true, false, true);
        assert!(running.contains(&ChartableStat::WinRate) && running.contains(&ChartableStat::PersonalRating));
        assert_eq!(super::selectable_stats(ChartMode::Line, false, true, true), running, "combining is a running line");

        let unrated = super::selectable_stats(ChartMode::Bar, false, false, false);
        assert!(unrated.contains(&ChartableStat::WinRate));
        assert!(!unrated.contains(&ChartableStat::PersonalRating), "no table, no rating");
    }
}

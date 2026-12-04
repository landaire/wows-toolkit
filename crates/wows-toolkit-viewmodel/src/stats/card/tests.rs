use std::time::Duration;

use wows_core::game_types::ArenaId;
use wows_replays::types::AccountId;
use wowsunpack::game_params::types::Species;

use super::*;
use crate::stats::BattleDetails;
use crate::stats::card::endings::Ending;
use crate::stats::card::endings::EndingTally;
use crate::stats::card::endings::MarginTally;

/// A battle as the tests describe it.
struct Played {
    arena: i64,
    recorder: i64,
    minute: &'static str,
    outcome: char,
    ending: Ending,
    seconds: Option<u64>,
    score: Option<(i64, i64)>,
    ship: (&'static str, u32, Species, &'static str),
    map: &'static str,
    opponent: Option<&'static str>,
    damage: u64,
}

const CRUISER: (&str, u32, Species, &str) = ("Hindenburg", 11, Species::Cruiser, "Germany");
const BATTLESHIP: (&str, u32, Species, &str) = ("Yamato", 10, Species::Battleship, "Japan");
const DESTROYER: (&str, u32, Species, &str) = ("Halland", 10, Species::Destroyer, "Europe");

fn battle(played: Played) -> CardRead {
    let time = format!("29.10.2026 {}:00", played.minute);
    let (ship_name, tier, class, nation) = played.ship;
    let game = PerGameStat {
        ship_name: ship_name.to_owned(),
        ship_id: u64::from(tier * 100 + class as u32).into(),
        game_time: time.clone(),
        sort_key: crate::stats::sortable_game_time(&time),
        player_id: played.recorder,
        damage: played.damage,
        spotting_damage: played.damage / 2,
        frags: (played.damage / 50_000) as i64,
        raw_xp: 0,
        base_xp: 0,
        is_win: played.outcome == 'W',
        is_loss: played.outcome == 'L',
        is_draw: played.outcome == 'D',
        is_div: false,
        match_group: "clan".to_owned(),
        achievements: Vec::new(),
        match_contribution: None,
        details: BattleDetails::default(),
    };
    // The recorder dealt their damage to two enemies; a clan mate on their team reports no
    // per-target figures.
    let recorder = CardPlayer {
        account: AccountId::from(played.recorder),
        name: format!("Player{}", played.recorder),
        recorded: true,
        ship_name: ship_name.to_owned(),
        figures: PlayerFigures {
            damage: Some(played.damage),
            spotting_damage: Some(played.damage / 2),
            potential_damage: Some(played.damage * 8),
            received_damage: Some(30_000),
            max_health: Some(60_000),
        },
        targets: Some(vec![
            TargetDamage { target: AccountId::from(900), class: Species::Battleship, damage: played.damage * 3 / 4 },
            TargetDamage { target: AccountId::from(901), class: Species::Destroyer, damage: played.damage / 4 },
        ]),
    };
    let mate = CardPlayer {
        account: AccountId::from(50),
        name: "Mate".to_owned(),
        recorded: false,
        ship_name: "Smaland".to_owned(),
        figures: PlayerFigures { damage: Some(40_000), max_health: None, ..PlayerFigures::default() },
        targets: None,
    };

    CardRead::Battle(Box::new(CardBattle {
        arena_id: ArenaId::new(played.arena),
        game,
        source: BattleSource::Results,
        map: played.map.to_owned(),
        battle_type: "Clan Battle".to_owned(),
        opponent: played.opponent.and_then(ClanTag::new),
        ship: CardShip {
            tier: Some(ShipTier(tier)),
            class,
            nation: nation.to_lowercase(),
            nation_name: nation.to_owned(),
        },
        duration: played.seconds.map(Duration::from_secs),
        time_limit: Some(Duration::from_secs(20 * 60)),
        ending: played.ending,
        score: played.score.map(|(own, enemy)| FinalScore { own, enemy }),
        players: vec![recorder, mate],
    }))
}

#[derive(Debug)]
#[allow(dead_code, reason = "read through the snapshot's Debug output")]
struct Summary {
    title: String,
    record: String,
    skipped: ReplaySetSkips,
    merged: usize,
    endings: Vec<(Ending, usize, usize)>,
    margins: MarginTally,
    lengths: Option<LengthStats>,
    ships: Vec<GroupRow>,
    tiers: Vec<GroupRow>,
    classes: Vec<GroupRow>,
    nations: Vec<GroupRow>,
    maps: Vec<GroupRow>,
    opponents: Vec<GroupRow>,
    unnamed_opponents: usize,
    players: Vec<PlayerRow>,
}

fn endings(tally: &EndingTally) -> Vec<(Ending, usize, usize)> {
    Ending::ALL.into_iter().map(|ending| (ending, tally.wins(ending), tally.losses(ending))).collect()
}

/// Every ending the card groups, wins and losses both, with stomps and close finishes on each
/// side; a clan mate's recording of one battle counts once from the main recorder's view; replays
/// that put no battle on the card are tallied.
#[test]
fn the_card_breaks_the_battles_down_by_ending_length_group_and_player() {
    let reads = vec![
        // A stomp: eliminated them in four and a half minutes.
        battle(Played {
            arena: 1,
            recorder: 7,
            minute: "20:00",
            outcome: 'W',
            ending: Ending::Elimination,
            seconds: Some(270),
            score: Some((640, 300)),
            ship: CRUISER,
            map: "Hotspot",
            opponent: Some("RAIN"),
            damage: 120_000,
        }),
        // Close on points: reached the limit 60 points ahead.
        battle(Played {
            arena: 2,
            recorder: 7,
            minute: "20:30",
            outcome: 'W',
            ending: Ending::PointsLimit,
            seconds: Some(1010),
            score: Some((1000, 940)),
            ship: CRUISER,
            map: "Hotspot",
            opponent: Some("RAIN"),
            damage: 90_000,
        }),
        // Lost on time, 80 points behind: a close loss.
        battle(Played {
            arena: 3,
            recorder: 7,
            minute: "21:00",
            outcome: 'L',
            ending: Ending::Timeout,
            seconds: Some(1200),
            score: Some((710, 790)),
            ship: BATTLESHIP,
            map: "Trap",
            opponent: Some("KSD"),
            damage: 75_000,
        }),
        // Eliminated in the final half minute of the clock: a close loss.
        battle(Played {
            arena: 4,
            recorder: 7,
            minute: "21:30",
            outcome: 'L',
            ending: Ending::Elimination,
            seconds: Some(1170),
            score: Some((500, 900)),
            ship: BATTLESHIP,
            map: "Neighbors",
            opponent: Some("RAIN"),
            damage: 60_000,
        }),
        // Stomped by points running out.
        battle(Played {
            arena: 5,
            recorder: 7,
            minute: "22:00",
            outcome: 'L',
            ending: Ending::PointsDepleted,
            seconds: Some(290),
            score: Some((0, 820)),
            ship: DESTROYER,
            map: "Trap",
            opponent: None,
            damage: 20_000,
        }),
        battle(Played {
            arena: 6,
            recorder: 7,
            minute: "22:30",
            outcome: 'W',
            ending: Ending::BaseCaptured,
            seconds: Some(1010),
            score: None,
            ship: DESTROYER,
            map: "Neighbors",
            opponent: Some("O7"),
            damage: 35_000,
        }),
        battle(Played {
            arena: 7,
            recorder: 7,
            minute: "23:00",
            outcome: 'W',
            ending: Ending::Other,
            seconds: Some(1010),
            score: None,
            ship: CRUISER,
            map: "Trap",
            opponent: None,
            damage: 50_000,
        }),
        // No end reason and no length: counted as unknown, not guessed.
        battle(Played {
            arena: 8,
            recorder: 7,
            minute: "23:30",
            outcome: 'L',
            ending: Ending::Unknown,
            seconds: None,
            score: None,
            ship: CRUISER,
            map: "Hotspot",
            opponent: Some("KSD"),
            damage: 45_000,
        }),
        // A clan mate's recording of arena 2.
        battle(Played {
            arena: 2,
            recorder: 9,
            minute: "20:30",
            outcome: 'W',
            ending: Ending::PointsLimit,
            seconds: Some(1010),
            score: Some((1000, 940)),
            ship: BATTLESHIP,
            map: "Hotspot",
            opponent: Some("RAIN"),
            damage: 10_000,
        }),
        CardRead::NoResults,
        CardRead::Unreadable,
    ];

    let card = StatsCard::from_reads(reads);
    let summary = Summary {
        title: card.default_title(),
        record: card.record.label(),
        skipped: card.skipped,
        merged: card.merged,
        endings: endings(&card.endings),
        margins: card.margins,
        lengths: card.lengths,
        ships: card.ships,
        tiers: card.tiers,
        classes: card.classes,
        nations: card.nations,
        maps: card.maps,
        opponents: card.opponents,
        unnamed_opponents: card.unnamed_opponents,
        players: card.players,
    };

    insta::assert_debug_snapshot!(summary);
}

/// A set that read nothing still says why, and its title is the bare battle kind.
#[test]
fn a_card_with_no_battles_has_no_averages_and_a_plain_title() {
    let card = StatsCard::from_reads([CardRead::MissingBuild, CardRead::NoResults]);

    assert_eq!(card.averages, None);
    assert_eq!(card.lengths, None);
    assert_eq!(card.skipped.total(), 2);
    assert_eq!(card.default_title(), t!("ui-stats-card-battles"));
}

/// A battle read from its packets alone counts in the record, the endings and the lengths, but
/// not in the damage averages, whose zeros are figures it never had.
#[test]
fn a_battle_without_results_counts_everywhere_but_the_result_figures() {
    let played = |arena: i64, minute: &'static str, outcome: char, damage: u64| Played {
        arena,
        recorder: 7,
        minute,
        outcome,
        ending: Ending::Elimination,
        seconds: Some(600),
        score: Some((800, 300)),
        ship: CRUISER,
        map: "Hotspot",
        opponent: None,
        damage,
    };
    let CardRead::Battle(mut legacy) = battle(played(2, "21:00", 'L', 0)) else { unreachable!("a battle") };
    legacy.source = BattleSource::PacketsOnly;

    let card = StatsCard::from_reads([battle(played(1, "20:00", 'W', 90_000)), CardRead::Battle(legacy)]);

    assert_eq!(card.record.label(), "1W/1L");
    assert_eq!(card.unreported, 1);
    assert_eq!(card.endings.losses(Ending::Elimination), 1);
    assert_eq!(card.lengths.map(|lengths| lengths.measured), Some(2));
    assert_eq!(card.averages.and_then(|averages| averages.damage), Some(90_000.0));
    assert_eq!(card.ships.first().and_then(|ship| ship.damage), Some(90_000.0));
}

/// Battles all of one tier, as clan battles are, have no tier breakdown; battles across tiers do.
#[test]
fn the_tier_section_shows_only_across_tiers() {
    use wows_toolkit_config::StatsCardSection;

    use crate::stats::card::sections::section_view;

    let played = |arena: i64, minute: &'static str, ship| Played {
        arena,
        recorder: 7,
        minute,
        outcome: 'W',
        ending: Ending::Elimination,
        seconds: Some(600),
        score: None,
        ship,
        map: "Hotspot",
        opponent: None,
        damage: 50_000,
    };
    let one_tier = StatsCard::from_reads([battle(played(1, "20:00", CRUISER)), battle(played(2, "20:30", CRUISER))]);
    let two_tiers =
        StatsCard::from_reads([battle(played(1, "20:00", CRUISER)), battle(played(2, "20:30", BATTLESHIP))]);

    assert_eq!(section_view(&one_tier, StatsCardSection::Tiers, None), None);
    let rows = section_view(&two_tiers, StatsCardSection::Tiers, None)
        .and_then(|view| view.table)
        .map(|table| table.rows.len());
    assert_eq!(rows, Some(2));
}

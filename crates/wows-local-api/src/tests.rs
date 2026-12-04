use jiff::Timestamp;
use wows_core::game_types::AccountId;
use wows_core::game_types::ArenaId;
use wows_core::game_types::EntityId;
use wows_core::game_types::GameParamId;
use wows_core::game_types::TeamId;

use crate::ApiError;
use crate::ErrorBody;
use crate::ErrorCode;
use crate::current_match::Build;
use crate::current_match::Clan;
use crate::current_match::CurrentMatch;
use crate::current_match::MatchId;
use crate::current_match::Player;
use crate::current_match::PlayerStats;
use crate::current_match::Relation;
use crate::current_match::SelfPlayer;
use crate::current_match::SelfShip;
use crate::current_match::ShipRef;
use crate::current_match::StatsStatus;
use crate::current_match::Team;
use crate::current_match::TwitchCandidate;
use crate::current_match::TwitchHistory;
use crate::feed::FeedMessage;
use crate::feed::transition;
use crate::ship::Ship;
use crate::ship::ShipImages;
use crate::ship::ShipIndex;

fn yamato() -> ShipRef {
    let index = ShipIndex::new("PJSB018");

    ShipRef {
        id: GameParamId::from(4_179_605_456u64),
        images: Some(ShipImages::for_ship(&index)),
        index: Some(index),
        name: Some("Yamato".to_owned()),
        name_key: Some("IDS_PJSB018".to_owned()),
        tier: Some(10),
        class: Some("Battleship".to_owned()),
        class_name: Some("Battleship".to_owned()),
        class_name_key: Some("IDS_Battleship".to_owned()),
        nation: Some("Japan".to_owned()),
    }
}

fn battle(started_second: i64, in_progress: bool) -> CurrentMatch {
    let recorder = Player {
        name: "Recorder".to_owned(),
        relation: Relation::SelfPlayer,
        is_self: true,
        ship: yamato(),
        account_id: Some(AccountId(500_100)),
        entity_id: Some(EntityId::from(640_215u32)),
        team_id: Some(TeamId::new(0)),
        division_id: None,
        realm: Some("EU".to_owned()),
        clan: Some(Clan { id: Some(500_200_300), tag: "TAG".to_owned(), color: Some(0xCC_E5_FF) }),
        is_bot: Some(false),
        met_before: Some(AccountId(500_100)),
        twitch_candidates: vec![TwitchCandidate { login: "recorder_tv".to_owned(), minutes: vec![-3, 1] }],
        twitch_history: None,
        stats: Some(PlayerStats {
            status: "ok".to_owned(),
            battles: Some(4210),
            win_rate: Some(54.5),
            average_damage: Some(71_000),
            personal_rating: Some(1650.0),
            ship_battles: Some(312),
            ship_win_rate: Some(57.1),
            ship_average_damage: Some(98_500),
            ship_personal_rating: Some(1820.0),
        }),
    };
    let enemy = Player {
        name: "Unscanned".to_owned(),
        relation: Relation::Enemy,
        is_self: false,
        ship: ShipRef {
            id: GameParamId::from(3_751_786_480u64),
            index: None,
            images: None,
            name: None,
            name_key: None,
            tier: None,
            class: None,
            class_name: None,
            class_name_key: None,
            nation: None,
        },
        account_id: None,
        entity_id: None,
        team_id: None,
        division_id: None,
        realm: None,
        clan: None,
        is_bot: None,
        met_before: None,
        twitch_candidates: Vec::new(),
        twitch_history: Some(TwitchHistory {
            logins: vec!["unscanned_tv".to_owned()],
            battles: 2,
            last_seen: Timestamp::from_second(1_779_900_000).expect("a valid timestamp"),
        }),
        stats: None,
    };

    CurrentMatch {
        match_id: MatchId::new(started_second),
        self_player: Some(SelfPlayer {
            name: Some("Recorder".to_owned()),
            account_id: Some(AccountId(500_100)),
            entity_id: Some(EntityId::from(640_215u32)),
            team_id: Some(TeamId::new(0)),
            ship: Some(SelfShip {
                id: GameParamId::from(4_179_605_456u64),
                index: Some(ShipIndex::new("PJSB018")),
                images: Some(ShipImages::for_ship(&ShipIndex::new("PJSB018"))),
            }),
        }),
        started_at: Timestamp::from_second(started_second).unwrap(),
        in_progress,
        arena_id: Some(ArenaId::new(3_315_901_204_224_771)),
        build: Some(Build::new(13_699_633)),
        language: Some("en".to_owned()),
        map_id: "spaces/16_OC_bees_to_honey".to_owned(),
        map: Some("Shards".to_owned()),
        map_key: "IDS_SPACES/16_OC_BEES_TO_HONEY".to_owned(),
        scenario_id: "Domination".to_owned(),
        scenario: Some("Domination".to_owned()),
        scenario_key: "IDS_SCENARIO_DOMINATION".to_owned(),
        battle_type: Some("RandomBattle".to_owned()),
        match_group: Some("pvp".to_owned()),
        rated: true,
        game_data_loaded: true,
        stats: StatsStatus::Ready,
        friendly: Team { average_win_rate: Some(54.5), average_personal_rating: Some(1650.0), players: vec![recorder] },
        enemy: Team { average_win_rate: None, average_personal_rating: None, players: vec![enemy] },
    }
}

fn message_types(messages: &[FeedMessage]) -> Vec<&'static str> {
    messages
        .iter()
        .map(|message| match message {
            FeedMessage::Snapshot { .. } => "snapshot",
            FeedMessage::MatchStarted { .. } => "match_started",
            FeedMessage::MatchEnded { .. } => "match_ended",
        })
        .collect()
}

#[test]
fn current_match_serializes() {
    insta::assert_yaml_snapshot!(battle(1_780_000_000, true));
}

#[test]
fn feed_messages_are_tagged_by_type() {
    let started = FeedMessage::MatchStarted { match_id: MatchId::new(1_780_000_000) };
    let empty = FeedMessage::snapshot(None);
    let failed = StatsStatus::Failed { reason: "the service refused the lookup".to_owned() };

    // Serialized as they are rather than through `serde_json::Value`, whose key order depends on
    // the features another crate enables.
    insta::assert_yaml_snapshot!((started, empty, failed));
}

#[test]
fn error_bodies_carry_a_code() {
    let body = ErrorBody { error: ApiError::new(ErrorCode::NoMatch, "no match has been observed") };

    insta::assert_yaml_snapshot!(body);
}

#[test]
fn ship_details_serialize() {
    let index = ShipIndex::new("PJSB018");
    let ship = Ship {
        id: GameParamId::from(4_179_605_456u64),
        images: ShipImages::for_ship(&index),
        index,
        param_name: "PJSB018_Yamato_1944".to_owned(),
        build: Build::new(13_699_633),
        language: Some("de".to_owned()),
        name: Some("Yamato".to_owned()),
        name_key: "IDS_PJSB018".to_owned(),
        full_name: Some("Yamato".to_owned()),
        full_name_key: "IDS_PJSB018_FULL".to_owned(),
        tier: 10,
        class: Some("Battleship".to_owned()),
        class_name: Some("Schlachtschiff".to_owned()),
        class_name_key: Some("IDS_Battleship".to_owned()),
        nation: "Japan".to_owned(),
        group: "upgradeable".to_owned(),
        is_test_ship: false,
        series: None,
        replica_of: None,
    };

    insta::assert_yaml_snapshot!(ship);
}

#[test]
fn a_new_battle_is_announced_before_its_snapshot() {
    let first = battle(1_780_000_000, true);

    assert_eq!(message_types(&transition(None, Some(&first))), ["match_started", "snapshot"]);
    assert!(transition(Some(&first), Some(&first)).is_empty());
}

#[test]
fn returning_to_port_ends_the_battle_and_clears_the_snapshot() {
    let running = battle(1_780_000_000, true);
    let finished = battle(1_780_000_000, false);

    let messages = transition(Some(&running), Some(&finished));

    assert_eq!(message_types(&messages), ["match_ended", "snapshot"]);
    assert_eq!(messages[0], FeedMessage::MatchEnded { match_id: running.match_id });
    assert_eq!(messages[1], FeedMessage::Snapshot { current: None });
    assert!(transition(Some(&finished), Some(&battle(1_780_000_000, false))).is_empty());
}

#[test]
fn a_battle_replacing_one_in_progress_ends_it_first() {
    let first = battle(1_780_000_000, true);
    let second = battle(1_780_001_200, true);

    let messages = transition(Some(&first), Some(&second));

    assert_eq!(message_types(&messages), ["match_ended", "match_started", "snapshot"]);
    assert_eq!(messages[0], FeedMessage::MatchEnded { match_id: first.match_id });
    assert_eq!(messages[1], FeedMessage::MatchStarted { match_id: second.match_id });
}

#[test]
fn a_roster_update_sends_only_the_snapshot() {
    let before = battle(1_780_000_000, true);
    let mut after = before.clone();
    after.stats = StatsStatus::Fetching;

    assert_eq!(message_types(&transition(Some(&before), Some(&after))), ["snapshot"]);
}

#[test]
fn a_battle_that_began_and_ended_between_updates_is_still_announced() {
    let finished = battle(1_780_000_000, false);

    let messages = transition(None, Some(&finished));

    assert_eq!(message_types(&messages), ["match_started", "match_ended"]);
    assert_eq!(messages[1], FeedMessage::MatchEnded { match_id: finished.match_id });
}

#[test]
fn a_running_battle_replaced_by_one_already_over_ends_both() {
    let first = battle(1_780_000_000, true);
    let second = battle(1_780_001_200, false);

    let messages = transition(Some(&first), Some(&second));

    assert_eq!(message_types(&messages), ["match_ended", "match_started", "match_ended", "snapshot"]);
    assert_eq!(messages[0], FeedMessage::MatchEnded { match_id: first.match_id });
    assert_eq!(messages[2], FeedMessage::MatchEnded { match_id: second.match_id });
}

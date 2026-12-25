use std::path::Path;
use std::path::PathBuf;

use jiff::Timestamp;
use sqlx::sqlite::SqlitePoolOptions;
use wows_core::game_types::AccountId;
use wows_core::game_types::ArenaId;
use wows_core::game_types::GameParamId;
use wows_toolkit_config::index::query;
use wows_toolkit_config::index::query::SortColumn;
use wows_toolkit_config::index::query::SortDirection;
use wows_toolkit_config::index::query::SortSpec;
use wows_toolkit_config::index::query::sql_for_sort;
use wows_toolkit_config::index::query_ast::Expr;
use wows_toolkit_config::index::query_sql::CompileCtx;
use wows_toolkit_config::index::rows::IndexedVehicleRow;
use wows_toolkit_config::index::rows::MatchOutcome;
use wows_toolkit_config::index::rows::ObjectiveMatch;
use wows_toolkit_config::index::rows::ReplayRecord;
use wows_toolkit_config::index::rows::SourceKind;
use wows_toolkit_config::index::rows::VehicleRelation;

async fn mem_pool() -> sqlx::SqlitePool {
    let pool = SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await.unwrap();
    sqlx::migrate!("./migrations").run(&pool).await.unwrap();
    pool
}

#[tokio::test]
async fn ensure_default_source_is_idempotent() {
    let pool = mem_pool().await;
    let now = Timestamp::from_second(1_700_000_000).unwrap();
    let a = query::ensure_default_source(&pool, Path::new("C:/wows/replays"), now).await.unwrap();
    let b = query::ensure_default_source(&pool, Path::new("C:/wows/replays"), now).await.unwrap();
    assert_eq!(a, b, "second call must return the same source id");

    let sources = query::list_sources(&pool).await.unwrap();
    assert_eq!(sources.len(), 1);
    assert_eq!(sources[0].kind, SourceKind::Live);
    assert_eq!(sources[0].id, a);
}

fn sample_match(arena: i64) -> ObjectiveMatch {
    ObjectiveMatch {
        arena_id: ArenaId::new(arena),
        timestamp: Timestamp::from_second(1_700_000_000).unwrap(),
        map: "Ocean".into(),
        game_mode: "Domination".into(),
        game_mode_id: None,
        game_type: "pvp".into(),
        match_group: "pvp".into(),
        version_build: Some(1234),
    }
}

fn sample_record(arena: i64, source: wows_toolkit_config::index::rows::SourceId, path: &str) -> ReplayRecord {
    ReplayRecord {
        arena_id: ArenaId::new(arena),
        source_id: source,
        replay_path: PathBuf::from(path),
        file_mtime: Some(42),
        outcome: MatchOutcome::Win,
        self_account_id: Some(AccountId(7)),
        self_ship_id: Some(GameParamId::from(999u64)),
        self_survived: Some(true),
        self_damage: Some(123_456),
        self_kills: Some(2),
        self_pr: Some(1500.0),
        self_credits: None,
        self_experience: None,
        results_available: true,
        indexed_at: Timestamp::from_second(1_700_000_100).unwrap(),
    }
}

#[tokio::test]
#[allow(clippy::cloned_ref_to_slice_refs)]
async fn upserts_are_idempotent_and_ledger_tracks_arena() {
    let pool = mem_pool().await;
    let now = Timestamp::from_second(1_700_000_000).unwrap();
    let src = query::ensure_default_source(&pool, Path::new("C:/wows/replays"), now).await.unwrap();

    query::upsert_match(&pool, &sample_match(100)).await.unwrap();
    query::upsert_match(&pool, &sample_match(100)).await.unwrap(); // idempotent

    let veh = IndexedVehicleRow {
        arena_id: ArenaId::new(100),
        account_id: AccountId(7),
        player_name: "Me".into(),
        clan: "CLAN".into(),
        realm: Some("na".into()),
        ship_id: GameParamId::from(999u64),
        ship_index: "PJSD018".into(),
        ship_name: "Harugumo".into(),
        nation: "japan".into(),
        species: "Destroyer".into(),
        tier: 10,
        relation: VehicleRelation::SelfPlayer,
        division_id: None,
        survived: Some(true),
        damage: Some(123_456),
        kills: Some(2),
        spotting: Some(50_000),
        potential: Some(1_000_000),
        received: Some(10_000),
        planes_killed: None,
        anti_air_damage: None,
        pr: Some(1500.0),
        is_test_ship: false,
        disconnected: Some(false),
        is_stream_sniper: None,
        sniper_twitch_login: None,
        mc: None,
        mc_version: None,
        mc_torpedoes_observed: false,
    };
    query::upsert_vehicles(&pool, &[veh.clone()]).await.unwrap();
    query::upsert_vehicles(&pool, &[veh]).await.unwrap(); // idempotent

    query::upsert_record(&pool, &sample_record(100, src, "a.wowsreplay")).await.unwrap();
    query::upsert_record(&pool, &sample_record(100, src, "a.wowsreplay")).await.unwrap(); // idempotent

    let ledger = query::arena_ids_in_source(&pool, src).await.unwrap();
    assert_eq!(ledger.len(), 1);
    assert!(ledger.contains(&ArenaId::new(100)));

    // Exactly one row survived each idempotent upsert.
    let (matches,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM indexed_match").fetch_one(&pool).await.unwrap();
    let (vehicles,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM indexed_vehicle").fetch_one(&pool).await.unwrap();
    let (records,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM replay_record").fetch_one(&pool).await.unwrap();
    assert_eq!((matches, vehicles, records), (1, 1, 1));
}

#[tokio::test]
async fn record_paths_in_source_returns_recorded_paths() {
    let pool = mem_pool().await;
    let now = Timestamp::from_second(1_700_000_000).unwrap();
    let src = query::ensure_default_source(&pool, Path::new("C:/wows/replays"), now).await.unwrap();

    query::upsert_match(&pool, &sample_match(100)).await.unwrap();
    query::upsert_match(&pool, &sample_match(200)).await.unwrap();
    query::upsert_record(&pool, &sample_record(100, src, "a.wowsreplay")).await.unwrap();
    query::upsert_record(&pool, &sample_record(200, src, "b.wowsreplay")).await.unwrap();
    // Re-recording the same path is idempotent (keyed on source + path).
    query::upsert_record(&pool, &sample_record(100, src, "a.wowsreplay")).await.unwrap();

    let paths = query::record_paths_in_source(&pool, src, None).await.unwrap();
    assert_eq!(paths.len(), 2, "two distinct paths recorded, idempotent on re-record");
    assert!(paths.contains("a.wowsreplay"));
    assert!(paths.contains("b.wowsreplay"));
}

async fn seed_two_matches(pool: &sqlx::SqlitePool) -> wows_toolkit_config::index::rows::SourceId {
    let now = Timestamp::from_second(1_700_000_000).unwrap();
    let src = query::ensure_default_source(pool, Path::new("C:/wows/replays"), now).await.unwrap();

    // arena 100: win, Ocean, ts 1000, self_damage 120k
    let mut m1 = sample_match(100);
    m1.map = "Ocean".into();
    m1.timestamp = Timestamp::from_second(1000).unwrap();
    query::upsert_match(pool, &m1).await.unwrap();
    let mut r1 = sample_record(100, src, "a.wowsreplay");
    r1.outcome = MatchOutcome::Win;
    r1.self_damage = Some(120_000);
    r1.self_survived = Some(true);
    query::upsert_record(pool, &r1).await.unwrap();

    // arena 200: loss, Trap, ts 2000, self_damage 40k
    let mut m2 = sample_match(200);
    m2.map = "Trap".into();
    m2.timestamp = Timestamp::from_second(2000).unwrap();
    query::upsert_match(pool, &m2).await.unwrap();
    let mut r2 = sample_record(200, src, "b.wowsreplay");
    r2.outcome = MatchOutcome::Loss;
    r2.self_damage = Some(40_000);
    r2.self_survived = Some(false);
    query::upsert_record(pool, &r2).await.unwrap();

    src
}

#[tokio::test]
async fn search_matches_applies_match_level_predicates() {
    use wows_toolkit_config::index::rows::MatchFilter;
    let pool = mem_pool().await;
    seed_two_matches(&pool).await;

    // No filter: both, newest first.
    let all = query::search_matches(&pool, &MatchFilter::default()).await.unwrap();
    assert_eq!(all.iter().map(|h| h.arena_id.raw()).collect::<Vec<_>>(), vec![200, 100]);

    // Outcome = loss.
    let losses = query::search_matches(&pool, &MatchFilter { outcome: Some(MatchOutcome::Loss), ..Default::default() })
        .await
        .unwrap();
    assert_eq!(losses.iter().map(|h| h.arena_id.raw()).collect::<Vec<_>>(), vec![200]);

    // Map = Ocean.
    let ocean =
        query::search_matches(&pool, &MatchFilter { map: Some("Ocean".into()), ..Default::default() }).await.unwrap();
    assert_eq!(ocean.iter().map(|h| h.arena_id.raw()).collect::<Vec<_>>(), vec![100]);

    // self_damage >= 100k.
    let big = query::search_matches(&pool, &MatchFilter { self_damage_min: Some(100_000), ..Default::default() })
        .await
        .unwrap();
    assert_eq!(big.iter().map(|h| h.arena_id.raw()).collect::<Vec<_>>(), vec![100]);

    // survived = false.
    let died =
        query::search_matches(&pool, &MatchFilter { self_survived: Some(false), ..Default::default() }).await.unwrap();
    assert_eq!(died.iter().map(|h| h.arena_id.raw()).collect::<Vec<_>>(), vec![200]);

    // recent capped to 1 returns newest.
    let recent = query::recent_matches(&pool, &MatchFilter::default(), 1).await.unwrap();
    assert_eq!(recent.len(), 1);
    assert_eq!(recent[0].arena_id.raw(), 200);
    assert_eq!(recent[0].outcome, MatchOutcome::Loss);
    assert_eq!(recent[0].self_damage, Some(40_000));
}

async fn seed_rosters(pool: &sqlx::SqlitePool) {
    // arena 100: self Harugumo (id 999, damage 50k), enemy Yamato (id 111, account
    // 501, damage 90k), bot (account 0, damage 1, survived=false).
    // arena 200: self Harugumo (damage 30k), enemy Shimakaze (account 777, damage 20k).
    // Damage is distinct per row so subject-scoped stat predicates (self/any/specific
    // player) are provably non-vacuous and arena-scoped.
    for (arena, acct, ship_id, idx, name, species, rel, damage) in [
        (100i64, 7i64, 999u64, "PJSD018", "Harugumo", "Destroyer", VehicleRelation::SelfPlayer, 50_000u64),
        (100, 501, 111, "PJSB018", "Yamato", "Battleship", VehicleRelation::Enemy, 90_000),
        (200, 7, 999, "PJSD018", "Harugumo", "Destroyer", VehicleRelation::SelfPlayer, 30_000),
        (200, 777, 222, "PJSD718", "Shimakaze", "Destroyer", VehicleRelation::Enemy, 20_000),
        (100, 0, 333, "PABOT", "Bot", "Cruiser", VehicleRelation::Enemy, 1),
    ] {
        // Yamato (arena 100, account 501) gets a distinguishing pr; the bot
        // (arena 100, account 0) gets survived=false, so the two arenas differ
        // on both fields and the any-player predicates are provably non-vacuous.
        let pr = if acct == 501 { Some(1000.0) } else { None };
        let survived = if acct == 0 { Some(false) } else { Some(true) };
        // Self row in arena 100 is explicitly connected; Yamato (account 501, arena
        // 100) explicitly disconnected. Arena 200 rows stay NULL (unknown), so
        // `Is false` on the self row only matches arena 100, never a NULL row.
        let disconnected = if arena == 100 && acct == 7 {
            Some(false)
        } else if arena == 100 && acct == 501 {
            Some(true)
        } else {
            None
        };
        let v = IndexedVehicleRow {
            arena_id: ArenaId::new(arena),
            account_id: AccountId(acct),
            player_name: format!("p{acct}"),
            clan: String::new(),
            realm: None,
            ship_id: GameParamId::from(ship_id),
            ship_index: idx.into(),
            ship_name: name.into(),
            nation: "japan".into(),
            species: species.into(),
            tier: 10,
            relation: rel,
            division_id: None,
            survived,
            damage: Some(damage),
            kills: Some(0),
            spotting: Some(0),
            potential: Some(0),
            received: Some(0),
            planes_killed: None,
            anti_air_damage: None,
            pr,
            is_test_ship: false,
            disconnected,
            is_stream_sniper: None,
            sniper_twitch_login: None,
            mc: None,
            mc_version: None,
            mc_torpedoes_observed: false,
        };
        query::upsert_vehicles(pool, &[v]).await.unwrap();
    }
}

#[tokio::test]
async fn exists_predicates_and_helpers() {
    use wows_toolkit_config::index::rows::MatchFilter;
    let pool = mem_pool().await;
    seed_two_matches(&pool).await;
    seed_rosters(&pool).await;

    // enemy_ship = Yamato (111) -> only arena 100
    let f = MatchFilter { enemy_ship: Some(GameParamId::from(111u64)), ..Default::default() };
    let hits = query::search_matches(&pool, &f).await.unwrap();
    assert_eq!(hits.iter().map(|h| h.arena_id.raw()).collect::<Vec<_>>(), vec![100]);

    // player_present = account 777 -> only arena 200
    let f = MatchFilter { player_present: Some(AccountId(777)), ..Default::default() };
    let hits = query::search_matches(&pool, &f).await.unwrap();
    assert_eq!(hits.iter().map(|h| h.arena_id.raw()).collect::<Vec<_>>(), vec![200]);

    // matches_with_player convenience
    let hits = query::matches_with_player(&pool, AccountId(501), &MatchFilter::default()).await.unwrap();
    assert_eq!(hits.iter().map(|h| h.arena_id.raw()).collect::<Vec<_>>(), vec![100]);

    // matches_with_ship: Yamato as enemy -> arena 100
    let hits = query::matches_with_ship(
        &pool,
        GameParamId::from(111u64),
        Some(VehicleRelation::Enemy),
        &MatchFilter::default(),
    )
    .await
    .unwrap();
    assert_eq!(hits.iter().map(|h| h.arena_id.raw()).collect::<Vec<_>>(), vec![100]);
}

#[tokio::test]
async fn self_account_ids_returns_distinct_self_accounts() {
    use wows_toolkit_config::index::rows::MatchFilter;
    let pool = mem_pool().await;
    let src = seed_two_matches(&pool).await;

    // Both seeded records use self_account_id 7 (from sample_record).
    let ids = query::self_account_ids(&pool, &MatchFilter::default()).await.unwrap();
    assert_eq!(ids.len(), 1);
    assert!(ids.contains(&AccountId(7)));

    // Source scoping: an unrelated source id excludes everything.
    let other_src = wows_toolkit_config::index::rows::SourceId(src.0 + 1);
    let scoped =
        query::self_account_ids(&pool, &MatchFilter { source_ids: Some(vec![other_src]), ..Default::default() })
            .await
            .unwrap();
    assert!(scoped.is_empty());

    let scoped = query::self_account_ids(&pool, &MatchFilter { source_ids: Some(vec![src]), ..Default::default() })
        .await
        .unwrap();
    assert_eq!(scoped.len(), 1);
    assert!(scoped.contains(&AccountId(7)));
}

#[tokio::test]
async fn facets_list_players_and_self_ships() {
    use wows_toolkit_config::index::rows::MatchFilter;
    let pool = mem_pool().await;
    seed_two_matches(&pool).await;
    seed_rosters(&pool).await;

    let players = query::distinct_players(&pool, &MatchFilter::default()).await.unwrap();
    // account 7 appears in both arenas; 501 and 777 once each. Bot account 0 excluded.
    let by_id: std::collections::HashMap<i64, i64> =
        players.iter().map(|p| (p.account_id.raw(), p.match_count)).collect();
    assert_eq!(by_id.get(&7), Some(&2));
    assert_eq!(by_id.get(&501), Some(&1));
    assert!(!by_id.contains_key(&0));

    let ships = query::distinct_self_ships(&pool, &MatchFilter::default()).await.unwrap();
    // self played Harugumo (999) in both arenas.
    let haru = ships.iter().find(|s| s.ship_id.raw() == 999).unwrap();
    assert_eq!(haru.match_count, 2);
    assert_eq!(haru.ship_name, "Harugumo");
}

#[tokio::test]
async fn bounded_search_players_and_ships() {
    let pool = mem_pool().await;
    seed_two_matches(&pool).await;
    seed_rosters(&pool).await;

    // Case-insensitive substring: "P5" matches p501 (name lowercased in DB is "p501").
    let players = query::search_players(&pool, "P5", 50).await.unwrap();
    assert!(players.iter().any(|p| p.account_id.raw() == 501));
    assert!(!players.iter().any(|p| p.account_id.raw() == 0)); // bots excluded

    // limit respected.
    let capped = query::search_players(&pool, "p", 1).await.unwrap();
    assert_eq!(capped.len(), 1);

    // Needle "p" matches every seeded name, including the bot's "p0" (account 0, from
    // seed_rosters). This genuinely exercises the `account_id <> 0` filter: unlike the
    // "P5" search above, the bot's name is NOT already excluded by the LIKE predicate.
    let all = query::search_players(&pool, "p", 50).await.unwrap();
    assert!(all.iter().any(|p| p.account_id.raw() == 7), "real player present");
    assert!(!all.iter().any(|p| p.account_id.raw() == 0), "bot excluded despite matching needle");

    // self-ships: "haru" -> Harugumo.
    let ships = query::search_self_ships(&pool, "haru", 50).await.unwrap();
    assert!(ships.iter().any(|s| s.ship_id.raw() == 999));
}

/// The query bar offers ship values for `enemy.ship:` as readily as for
/// `self.ship:`, so the lookup behind it must span the whole roster. Yamato was
/// only ever an enemy in the seed, which is what separates this from
/// `search_self_ships`.
#[tokio::test]
async fn ship_search_spans_the_whole_roster_not_just_ships_the_user_played() {
    let pool = mem_pool().await;
    seed_two_matches(&pool).await;
    seed_rosters(&pool).await;

    let enemy_only = query::search_ships(&pool, "yamato", 50).await.unwrap();
    assert_eq!(enemy_only.iter().map(|s| s.ship_id.raw()).collect::<Vec<_>>(), vec![111]);
    assert_eq!(enemy_only[0].ship_name, "Yamato");
    assert!(
        query::search_self_ships(&pool, "yamato", 50).await.unwrap().is_empty(),
        "the self-scoped search is what this one has to differ from"
    );

    // Harugumo is one ship played across two arenas, so it must come back once
    // with a count of two rather than once per roster row.
    let played = query::search_ships(&pool, "haru", 50).await.unwrap();
    assert_eq!(played.len(), 1);
    assert_eq!(played[0].match_count, 2);

    assert_eq!(query::search_ships(&pool, "", 1).await.unwrap().len(), 1, "the limit is respected");
}

/// The lookups rank these rows themselves, so every player and ship comes
/// back, most-met first, and a player renamed since is listed under both
/// names with the latest name and clan shown.
#[tokio::test]
async fn named_players_and_distinct_ships_list_the_whole_roster() {
    let pool = mem_pool().await;
    seed_two_matches(&pool).await;
    seed_rosters(&pool).await;
    let renamed = IndexedVehicleRow {
        arena_id: ArenaId::new(200),
        account_id: AccountId(501),
        player_name: "renamed".into(),
        clan: "NEW".into(),
        realm: None,
        ship_id: GameParamId::from(111u64),
        ship_index: "PJSB018".into(),
        ship_name: "Yamato".into(),
        nation: "japan".into(),
        species: "Battleship".into(),
        tier: 10,
        relation: VehicleRelation::Enemy,
        division_id: None,
        survived: None,
        damage: None,
        kills: None,
        spotting: None,
        potential: None,
        received: None,
        planes_killed: None,
        anti_air_damage: None,
        pr: None,
        is_test_ship: false,
        disconnected: None,
        is_stream_sniper: None,
        sniper_twitch_login: None,
        mc: None,
        mc_version: None,
        mc_torpedoes_observed: false,
    };
    query::upsert_vehicles(&pool, &[renamed]).await.unwrap();

    let players = query::named_players(&pool).await.unwrap();
    let listed: Vec<(i64, &str, &str, i64, Vec<&str>)> = players
        .iter()
        .map(|player| {
            (
                player.facet.account_id.raw(),
                player.facet.latest_name.as_str(),
                player.facet.clan.as_str(),
                player.facet.match_count,
                player.names.iter().map(String::as_str).collect(),
            )
        })
        .collect();
    assert_eq!(
        listed,
        vec![
            (7, "p7", "", 2, vec!["p7"]),
            (501, "renamed", "NEW", 2, vec!["renamed", "p501"]),
            (777, "p777", "", 1, vec!["p777"]),
        ]
    );

    let ships = query::distinct_ships(&pool).await.unwrap();
    let listed: Vec<(u64, &str, i64)> =
        ships.iter().map(|ship| (ship.ship_id.raw(), ship.ship_name.as_str(), ship.match_count)).collect();
    assert_eq!(listed, vec![(111, "Yamato", 2), (999, "Harugumo", 2), (222, "Shimakaze", 1), (333, "Bot", 1)]);
}

/// The `map:` dropdown reads from here, so the names must be the ones the index
/// holds and each must appear once however many matches used it.
#[tokio::test]
async fn distinct_maps_lists_each_map_once_most_played_first() {
    let pool = mem_pool().await;
    let src = seed_two_matches(&pool).await;

    // A third match on Ocean, so Ocean outweighs Trap and the ordering claim is
    // about play counts rather than about insertion order.
    let mut m3 = sample_match(300);
    m3.map = "Ocean".into();
    m3.timestamp = Timestamp::from_second(3000).unwrap();
    query::upsert_match(&pool, &m3).await.unwrap();
    query::upsert_record(&pool, &sample_record(300, src, "c.wowsreplay")).await.unwrap();

    let maps = query::distinct_maps(&pool, 50).await.unwrap();
    assert_eq!(maps, vec!["Ocean".to_string(), "Trap".to_string()]);
    assert_eq!(query::distinct_maps(&pool, 1).await.unwrap(), vec!["Ocean".to_string()]);
}

#[tokio::test]
async fn player_name_resolves_seeded_account_and_none_for_unknown() {
    let pool = mem_pool().await;
    seed_two_matches(&pool).await;
    seed_rosters(&pool).await;

    let name = query::player_name(&pool, AccountId(501)).await.unwrap();
    assert_eq!(name, Some("p501".to_string()));

    let unknown = query::player_name(&pool, AccountId(999_999)).await.unwrap();
    assert_eq!(unknown, None);
}

#[tokio::test]
async fn ship_name_resolves_seeded_ship_and_none_for_unknown() {
    let pool = mem_pool().await;
    seed_two_matches(&pool).await;
    seed_rosters(&pool).await;

    let name = query::ship_name(&pool, GameParamId::from(111u64)).await.unwrap();
    assert_eq!(name, Some("Yamato".to_string()));

    let unknown = query::ship_name(&pool, GameParamId::from(987_654u64)).await.unwrap();
    assert_eq!(unknown, None);
}

#[tokio::test]
async fn twitch_observations_round_trip_window_and_dedup() {
    let pool = mem_pool().await;

    query::record_twitch_observations(
        &pool,
        &[("streamer_a".to_string(), 1000), ("streamer_b".to_string(), 1500), ("streamer_a".to_string(), 2000)],
    )
    .await
    .unwrap();
    // Duplicate (login, seen_at) pair: must dedup to one row, not error.
    query::record_twitch_observations(&pool, &[("streamer_a".to_string(), 1000)]).await.unwrap();

    let (count,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM twitch_observation").fetch_one(&pool).await.unwrap();
    assert_eq!(count, 3, "duplicate (login, seen_at) must not insert a second row");

    // Window [900, 1600] catches streamer_a@1000 and streamer_b@1500, not streamer_a@2000.
    let mut window = query::observations_in_window(&pool, 900, 1600).await.unwrap();
    window.sort();
    assert_eq!(window, vec![("streamer_a".to_string(), 1000), ("streamer_b".to_string(), 1500)]);

    // Out-of-window bounds exclude everything.
    let none = query::observations_in_window(&pool, 5000, 6000).await.unwrap();
    assert!(none.is_empty());

    // Prune rows older than 1600: removes streamer_a@1000 and streamer_b@1500, keeps streamer_a@2000.
    let pruned = query::prune_twitch_observations(&pool, 1600).await.unwrap();
    assert_eq!(pruned, 2);
    let remaining = query::observations_in_window(&pool, 0, 10_000).await.unwrap();
    assert_eq!(remaining, vec![("streamer_a".to_string(), 2000)]);
}

/// A roster row of account `account` in `arena` with the given Twitch flag
/// and login.
fn twitch_vehicle(arena: i64, account: i64, ship: u64, flag: Option<bool>, login: Option<&str>) -> IndexedVehicleRow {
    IndexedVehicleRow {
        arena_id: ArenaId::new(arena),
        account_id: AccountId(account),
        player_name: format!("Player{account}"),
        clan: String::new(),
        realm: Some("na".into()),
        ship_id: GameParamId::from(ship),
        ship_index: "PJSB018".into(),
        ship_name: "Yamato".into(),
        nation: "japan".into(),
        species: "Battleship".into(),
        tier: 10,
        relation: VehicleRelation::Enemy,
        division_id: None,
        survived: Some(true),
        damage: Some(50_000),
        kills: Some(1),
        spotting: Some(0),
        potential: Some(0),
        received: Some(0),
        planes_killed: None,
        anti_air_damage: None,
        pr: Some(1200.0),
        is_test_ship: false,
        disconnected: None,
        is_stream_sniper: flag,
        sniper_twitch_login: login.map(str::to_owned),
        mc: None,
        mc_version: None,
        mc_torpedoes_observed: false,
    }
}

/// Arena 100 (ts 1000) and arena 200 (ts 2000), both recorded by account 7.
/// Account 501 is matched in both, under a different login each time and on
/// two ships in arena 100; 7 is matched against itself, as a broadcaster in
/// their own chat is; 777 ran detection without a match, 888 never ran it,
/// 999 is flagged without a login, and the bot account 0 is matched.
async fn twitch_pool() -> sqlx::SqlitePool {
    let pool = mem_pool().await;
    seed_two_matches(&pool).await;

    let vehicle = twitch_vehicle;
    query::upsert_vehicles(
        &pool,
        &[
            IndexedVehicleRow { relation: VehicleRelation::SelfPlayer, ..vehicle(100, 7, 999, Some(true), Some("me")) },
            vehicle(100, 501, 111, Some(true), Some("viewer_a")),
            vehicle(100, 501, 112, Some(true), Some("viewer_a")),
            vehicle(200, 501, 111, Some(true), Some("viewer_b")),
            vehicle(100, 777, 111, Some(false), None),
            vehicle(200, 888, 111, None, None),
            vehicle(200, 999, 111, Some(true), None),
            vehicle(200, 0, 111, Some(true), Some("bot")),
        ],
    )
    .await
    .unwrap();

    pool
}

#[tokio::test]
async fn twitch_sightings_count_flagged_battles_per_account_without_the_recorder() {
    use wows_toolkit_config::index::rows::MatchFilter;
    use wows_toolkit_config::index::rows::TwitchLogin;
    use wows_toolkit_config::index::rows::TwitchSightings;

    let pool = twitch_pool().await;
    let sightings = query::twitch_sightings(&pool, &MatchFilter::default()).await.unwrap();

    assert_eq!(
        sightings.keys().copied().collect::<Vec<_>>(),
        vec![AccountId(501)],
        "the recorder, unmatched, never-checked, login-less and bot rows are left out"
    );
    assert_eq!(
        sightings[&AccountId(501)],
        TwitchSightings { battles: 2, logins: vec![TwitchLogin("viewer_a".into()), TwitchLogin("viewer_b".into())] },
        "two ships in one battle count that battle once"
    );
}

#[tokio::test]
async fn twitch_sightings_honour_the_date_range() {
    use wows_toolkit_config::index::rows::MatchFilter;
    use wows_toolkit_config::index::rows::TwitchLogin;

    let pool = twitch_pool().await;
    let filter = MatchFilter { date_from: Some(Timestamp::from_second(1500).unwrap()), ..Default::default() };
    let sightings = query::twitch_sightings(&pool, &filter).await.unwrap();

    let account = &sightings[&AccountId(501)];
    assert_eq!(account.battles, 1, "only arena 200 falls inside the range");
    assert_eq!(account.logins, vec![TwitchLogin("viewer_b".into())]);
}

fn detection(account: i64, login: &str, battle_at: i64) -> wows_toolkit_config::index::rows::TwitchDetection {
    wows_toolkit_config::index::rows::TwitchDetection {
        account_id: AccountId(account),
        login: wows_toolkit_config::index::rows::TwitchLogin(login.to_owned()),
        battle_at: Timestamp::from_second(battle_at).unwrap(),
    }
}

/// The live match records its matches on every chat poll, so the same match
/// arrives many times and is kept once.
#[tokio::test]
async fn live_twitch_detections_are_kept_once_per_account_battle_and_login() {
    let pool = mem_pool().await;
    query::record_twitch_detections(&pool, &[detection(501, "viewer_a", 3000), detection(501, "viewer_c", 3000)])
        .await
        .unwrap();
    query::record_twitch_detections(&pool, &[detection(501, "viewer_a", 3000)]).await.unwrap();

    let (count,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM twitch_detection").fetch_one(&pool).await.unwrap();
    assert_eq!(count, 2, "a repeated match is not stored twice");
}

/// [`twitch_pool`] plus live matches: 501 again in arena 200's battle (ts
/// 2000) under the login the index stored, and in a battle at ts 3000 that
/// was never indexed; the bot account 0 and 502, who is not asked about, at
/// ts 3000 too.
async fn twitch_history_pool() -> sqlx::SqlitePool {
    let pool = twitch_pool().await;
    query::record_twitch_detections(
        &pool,
        &[
            detection(501, "viewer_b", 2000),
            detection(501, "viewer_c", 3000),
            detection(0, "bot", 3000),
            detection(502, "other", 3000),
        ],
    )
    .await
    .unwrap();

    pool
}

#[tokio::test]
async fn twitch_history_merges_the_index_and_live_matches() {
    use wows_toolkit_config::index::rows::TwitchHistory;
    use wows_toolkit_config::index::rows::TwitchLogin;

    let pool = twitch_history_pool().await;
    let asked = [AccountId(501), AccountId(7), AccountId(0), AccountId(777), AccountId(888), AccountId(999)];
    let history = query::twitch_history(&pool, &asked, Timestamp::from_second(5000).unwrap()).await.unwrap();

    assert_eq!(
        history.keys().copied().collect::<Vec<_>>(),
        vec![AccountId(501)],
        "the recorder, bot, unmatched, never-checked and login-less accounts are left out, and 502 was not asked"
    );
    assert_eq!(
        history[&AccountId(501)],
        TwitchHistory {
            battles: 3,
            logins: vec![
                TwitchLogin("viewer_a".into()),
                TwitchLogin("viewer_b".into()),
                TwitchLogin("viewer_c".into())
            ],
            last_seen: Timestamp::from_second(3000).unwrap(),
        },
        "a battle both the index and the live match recorded counts once"
    );
}

#[tokio::test]
async fn twitch_history_leaves_out_the_battle_being_viewed() {
    use wows_toolkit_config::index::rows::TwitchLogin;

    let pool = twitch_history_pool().await;
    let asked = [AccountId(501)];

    let indexed = query::twitch_history(&pool, &asked, Timestamp::from_second(2000).unwrap()).await.unwrap();
    let account = &indexed[&AccountId(501)];
    assert_eq!(account.battles, 2, "arena 200 is left out of both sources");
    assert_eq!(account.logins, vec![TwitchLogin("viewer_a".into()), TwitchLogin("viewer_c".into())]);

    let live = query::twitch_history(&pool, &asked, Timestamp::from_second(3000).unwrap()).await.unwrap();
    let account = &live[&AccountId(501)];
    assert_eq!(account.battles, 2, "the live battle is left out");
    assert_eq!(account.last_seen, Timestamp::from_second(2000).unwrap());

    let nobody = query::twitch_history(&pool, &[], Timestamp::from_second(5000).unwrap()).await.unwrap();
    assert!(nobody.is_empty());
}

/// With two recording accounts, each is left out of its own battles only. 7
/// recorded arena 100, where its own chat named it; 501 recorded arena 300
/// (ts 3000), where its own chat named it and 7 was an opponent whose name
/// matched another login.
#[tokio::test]
async fn twitch_history_keeps_a_recorder_met_in_another_accounts_battle() {
    use wows_toolkit_config::index::rows::TwitchLogin;

    let pool = twitch_pool().await;
    let now = Timestamp::from_second(1_700_000_000).unwrap();
    let src = query::ensure_default_source(&pool, Path::new("C:/wows/replays"), now).await.unwrap();
    let mut arena = sample_match(300);
    arena.timestamp = Timestamp::from_second(3000).unwrap();
    query::upsert_match(&pool, &arena).await.unwrap();
    let mut record = sample_record(300, src, "c.wowsreplay");
    record.self_account_id = Some(AccountId(501));
    query::upsert_record(&pool, &record).await.unwrap();
    query::upsert_vehicles(
        &pool,
        &[
            IndexedVehicleRow {
                relation: VehicleRelation::SelfPlayer,
                ..twitch_vehicle(300, 501, 111, Some(true), Some("viewer_self"))
            },
            twitch_vehicle(300, 7, 999, Some(true), Some("seven_tv")),
        ],
    )
    .await
    .unwrap();

    let asked = [AccountId(7), AccountId(501)];
    let history = query::twitch_history(&pool, &asked, Timestamp::from_second(5000).unwrap()).await.unwrap();

    let seven = &history[&AccountId(7)];
    assert_eq!(seven.battles, 1, "7 is kept as 501's opponent, and left out of the battle it recorded");
    assert_eq!(seven.logins, vec![TwitchLogin("seven_tv".into())]);
    let other = &history[&AccountId(501)];
    assert_eq!(other.battles, 2, "501 is kept in 7's battles and left out of the one it recorded");
    assert_eq!(other.logins, vec![TwitchLogin("viewer_a".into()), TwitchLogin("viewer_b".into())]);
}

/// Two matches for account 501: arena 100 as RAIN, then the later arena 101 as
/// WOLF. WOLF is therefore the account's latest clan and arena 100 the only
/// encounter whose clan differs from it.
async fn seeded_pool() -> sqlx::SqlitePool {
    let pool = mem_pool().await;

    let clan_vehicle = |arena: i64, clan: &str| IndexedVehicleRow {
        arena_id: ArenaId::new(arena),
        account_id: AccountId(501),
        player_name: "Wanderer".into(),
        clan: clan.into(),
        realm: Some("na".into()),
        ship_id: GameParamId::from(111u64),
        ship_index: "PJSB018".into(),
        ship_name: "Yamato".into(),
        nation: "japan".into(),
        species: "Battleship".into(),
        tier: 10,
        relation: VehicleRelation::Enemy,
        division_id: None,
        survived: Some(true),
        damage: Some(50_000),
        kills: Some(1),
        spotting: Some(0),
        potential: Some(0),
        received: Some(0),
        planes_killed: None,
        anti_air_damage: None,
        pr: Some(1200.0),
        is_test_ship: false,
        disconnected: None,
        is_stream_sniper: None,
        sniper_twitch_login: None,
        mc: None,
        mc_version: None,
        mc_torpedoes_observed: false,
    };

    for (arena, second, clan) in [(100, 1_700_000_100, "RAIN"), (101, 1_700_000_200, "WOLF")] {
        let objective = ObjectiveMatch {
            arena_id: ArenaId::new(arena),
            timestamp: Timestamp::from_second(second).unwrap(),
            map: "Ocean".into(),
            game_mode: "Domination".into(),
            game_mode_id: None,
            game_type: "pvp".into(),
            match_group: "pvp".into(),
            version_build: Some(1234),
        };
        query::upsert_match(&pool, &objective).await.unwrap();
        query::upsert_vehicles(&pool, &[clan_vehicle(arena, clan)]).await.unwrap();
    }

    pool
}

#[tokio::test]
async fn clan_history_corrections_returns_only_rows_that_differ_from_the_latest_clan() {
    use wows_toolkit_config::index::rows::MatchFilter;

    let pool = seeded_pool().await;
    // Account 501 played arena 100 as RAIN and the later arena 101 as WOLF.
    // Only the RAIN row is a correction, because WOLF is the latest clan.
    let corrections = query::clan_history_corrections(&pool, &MatchFilter::default()).await.unwrap();

    assert_eq!(corrections.len(), 1);
    assert_eq!(corrections[0].account_id, AccountId(501));
    assert_eq!(corrections[0].arena_id, ArenaId::new(100));
    assert_eq!(corrections[0].clan, "RAIN");
    assert_eq!(corrections[0].timestamp, Timestamp::from_second(1_700_000_100).unwrap());
}

/// One match seen from account 7's perspective: 9 shares the self player's
/// division, 8 is in a division of its own, and 501 is a solo enemy.
async fn division_pool() -> sqlx::SqlitePool {
    let pool = mem_pool().await;
    let now = Timestamp::from_second(1_700_000_000).unwrap();
    let src = query::ensure_default_source(&pool, Path::new("C:/wows/replays"), now).await.unwrap();

    let vehicle = |account: i64, division: Option<i64>| IndexedVehicleRow {
        arena_id: ArenaId::new(100),
        account_id: AccountId(account),
        player_name: format!("Player{account}"),
        clan: "CLAN".into(),
        realm: Some("na".into()),
        ship_id: GameParamId::from(111u64),
        ship_index: "PJSB018".into(),
        ship_name: "Yamato".into(),
        nation: "japan".into(),
        species: "Battleship".into(),
        tier: 10,
        relation: VehicleRelation::Enemy,
        division_id: division,
        survived: Some(true),
        damage: Some(50_000),
        kills: Some(1),
        spotting: Some(0),
        potential: Some(0),
        received: Some(0),
        planes_killed: None,
        anti_air_damage: None,
        pr: Some(1200.0),
        is_test_ship: false,
        disconnected: None,
        is_stream_sniper: None,
        sniper_twitch_login: None,
        mc: None,
        mc_version: None,
        mc_torpedoes_observed: false,
    };

    query::upsert_match(&pool, &sample_match(100)).await.unwrap();
    query::upsert_vehicles(
        &pool,
        &[
            IndexedVehicleRow { relation: VehicleRelation::SelfPlayer, ..vehicle(7, Some(3)) },
            vehicle(9, Some(3)),
            vehicle(8, Some(4)),
            vehicle(501, None),
        ],
    )
    .await
    .unwrap();
    // `sample_record` records account 7 as the self player.
    query::upsert_record(&pool, &sample_record(100, src, "a.wowsreplay")).await.unwrap();

    pool
}

#[tokio::test]
async fn division_mate_encounters_returns_only_accounts_that_shared_the_self_division() {
    use wows_toolkit_config::index::rows::MatchFilter;

    let pool = division_pool().await;
    let mates = query::division_mate_encounters(&pool, &MatchFilter::default()).await.unwrap();

    let accounts: Vec<AccountId> = mates.iter().map(|encounter| encounter.account_id).collect();
    assert!(accounts.contains(&AccountId(9)), "an account in the self player's division is a mate");
    assert!(!accounts.contains(&AccountId(8)), "another division's id must not pair with the self player's");
    assert!(!accounts.contains(&AccountId(501)), "a player in no division is never a mate");
    assert!(!accounts.contains(&AccountId(7)), "the self player is not their own division mate");
    assert_eq!(mates.len(), 1);

    // Both keys a consumer dedups encounters under have to come back, or it can
    // only mark half of what it counts.
    assert_eq!(mates[0].arena_id, ArenaId::new(100));
    assert_eq!(mates[0].timestamp, sample_match(100).timestamp);
}

/// The same account can be a division mate in one match and an opponent in the
/// next. Only the match you divisioned in comes back, which is what lets a
/// consumer hide that battle and keep the other.
#[tokio::test]
async fn division_mate_encounters_covers_the_division_match_alone() {
    use wows_toolkit_config::index::rows::MatchFilter;

    let pool = division_pool().await;
    let src = query::ensure_default_source(&pool, Path::new("C:/wows/replays"), Timestamp::from_second(1).unwrap())
        .await
        .unwrap();

    // A second match, where account 9 is a solo opponent instead.
    let later = ObjectiveMatch { timestamp: Timestamp::from_second(1_700_009_999).unwrap(), ..sample_match(200) };
    query::upsert_match(&pool, &later).await.unwrap();

    let vehicle = |account: i64, relation: VehicleRelation| IndexedVehicleRow {
        arena_id: ArenaId::new(200),
        account_id: AccountId(account),
        player_name: format!("Player{account}"),
        clan: "CLAN".into(),
        realm: Some("na".into()),
        ship_id: GameParamId::from(111u64),
        ship_index: "PJSB018".into(),
        ship_name: "Yamato".into(),
        nation: "japan".into(),
        species: "Battleship".into(),
        tier: 10,
        relation,
        division_id: None,
        survived: Some(true),
        damage: Some(50_000),
        kills: Some(1),
        spotting: Some(0),
        potential: Some(0),
        received: Some(0),
        planes_killed: None,
        anti_air_damage: None,
        pr: Some(1200.0),
        is_test_ship: false,
        disconnected: None,
        is_stream_sniper: None,
        sniper_twitch_login: None,
        mc: None,
        mc_version: None,
        mc_torpedoes_observed: false,
    };
    query::upsert_vehicles(&pool, &[vehicle(7, VehicleRelation::SelfPlayer), vehicle(9, VehicleRelation::Enemy)])
        .await
        .unwrap();
    query::upsert_record(&pool, &sample_record(200, src, "b.wowsreplay")).await.unwrap();

    let mates = query::division_mate_encounters(&pool, &MatchFilter::default()).await.unwrap();

    assert_eq!(mates.len(), 1, "the match they fought you in is not a division encounter");
    assert_eq!(mates[0].account_id, AccountId(9));
    assert_eq!(mates[0].arena_id, ArenaId::new(100), "only the arena they divisioned with you in");
    assert_eq!(mates[0].timestamp, sample_match(100).timestamp);
}

/// A player who was never in a division has a NULL `division_id`, and NULL never
/// equals NULL in SQL. Pinning that: if the self player's own division were
/// NULL, every other soloist would otherwise pair with them.
#[tokio::test]
async fn division_mate_encounters_is_empty_when_the_self_player_had_no_division() {
    use wows_toolkit_config::index::rows::MatchFilter;

    let pool = mem_pool().await;
    let now = Timestamp::from_second(1_700_000_000).unwrap();
    let src = query::ensure_default_source(&pool, Path::new("C:/wows/replays"), now).await.unwrap();

    let vehicle = |account: i64, relation: VehicleRelation| IndexedVehicleRow {
        arena_id: ArenaId::new(100),
        account_id: AccountId(account),
        player_name: format!("Player{account}"),
        clan: "CLAN".into(),
        realm: Some("na".into()),
        ship_id: GameParamId::from(111u64),
        ship_index: "PJSB018".into(),
        ship_name: "Yamato".into(),
        nation: "japan".into(),
        species: "Battleship".into(),
        tier: 10,
        relation,
        division_id: None,
        survived: Some(true),
        damage: Some(50_000),
        kills: Some(1),
        spotting: Some(0),
        potential: Some(0),
        received: Some(0),
        planes_killed: None,
        anti_air_damage: None,
        pr: Some(1200.0),
        is_test_ship: false,
        disconnected: None,
        is_stream_sniper: None,
        sniper_twitch_login: None,
        mc: None,
        mc_version: None,
        mc_torpedoes_observed: false,
    };

    query::upsert_match(&pool, &sample_match(100)).await.unwrap();
    query::upsert_vehicles(&pool, &[vehicle(7, VehicleRelation::SelfPlayer), vehicle(501, VehicleRelation::Enemy)])
        .await
        .unwrap();
    query::upsert_record(&pool, &sample_record(100, src, "a.wowsreplay")).await.unwrap();

    let mates = query::division_mate_encounters(&pool, &MatchFilter::default()).await.unwrap();
    assert!(mates.is_empty(), "a solo self player has no division mates");
}

/// One record per arena, each with its own damage and rating, seeded in the
/// order given so a sort that merely returned insertion order would be caught.
/// Timestamps ascend with the arena id, so the default newest-first ordering is
/// a different sequence again.
async fn seeded_db(rows: &[(u64, Option<f64>)]) -> sqlx::SqlitePool {
    let pool = mem_pool().await;
    let now = Timestamp::from_second(1_700_000_000).unwrap();
    let src = query::ensure_default_source(&pool, Path::new("C:/wows/replays"), now).await.unwrap();
    for (i, (damage, pr)) in rows.iter().enumerate() {
        let arena = i as i64 + 1;
        let mut m = sample_match(arena);
        m.timestamp = Timestamp::from_second(1_700_000_000 + arena).unwrap();
        query::upsert_match(&pool, &m).await.unwrap();
        let mut record = sample_record(arena, src, &format!("{arena}.wowsreplay"));
        record.self_damage = Some(*damage);
        record.self_pr = *pr;
        query::upsert_record(&pool, &record).await.unwrap();
    }
    pool
}

async fn test_db_with_damages(damages: &[u64]) -> sqlx::SqlitePool {
    let rows: Vec<(u64, Option<f64>)> = damages.iter().map(|damage| (*damage, Some(1000.0))).collect();
    seeded_db(&rows).await
}

async fn test_db_with_prs(prs: &[Option<f64>]) -> sqlx::SqlitePool {
    let rows: Vec<(u64, Option<f64>)> = prs.iter().map(|pr| (50_000, *pr)).collect();
    seeded_db(&rows).await
}

/// A hit reduced to the columns these tests order on, plus the identity that
/// says which seeded row it is.
struct SortedHit {
    arena: i64,
    damage: u64,
    pr: Option<f64>,
}

async fn search_sorted(pool: &sqlx::SqlitePool, column: SortColumn, direction: SortDirection) -> Vec<SortedHit> {
    let ctx = CompileCtx::default();
    query::search_by_ast(pool, &Expr::All(vec![]), &ctx, 100, SortSpec { column, direction })
        .await
        .unwrap()
        .into_iter()
        .map(|hit| SortedHit {
            arena: hit.arena_id.raw(),
            damage: hit.self_damage.expect("every seeded row records a damage"),
            pr: hit.self_pr,
        })
        .collect()
}

#[test]
fn a_sort_column_reaches_the_query_rather_than_reordering_the_page() {
    // Sorting the returned page would sort the wrong rows entirely: the page
    // is the first N by the query's own order, not the first N by the
    // column the user picked.
    let sql = sql_for_sort(SortColumn::Damage, SortDirection::Descending);
    assert!(sql.contains("ORDER BY"), "got {sql}");
    assert!(sql.to_uppercase().contains("DESC"), "got {sql}");
}

#[test]
fn every_offered_sort_column_produces_valid_sql() {
    // A column offered in the header must be one the query can order by.
    for column in SortColumn::ALL {
        for direction in [SortDirection::Ascending, SortDirection::Descending] {
            let sql = sql_for_sort(column, direction);
            assert!(sql.contains("ORDER BY"), "{column:?} {direction:?}: {sql}");
        }
    }
}

#[tokio::test]
async fn sorting_by_damage_returns_the_highest_first() {
    let db = test_db_with_damages(&[100, 900, 500]).await;
    let hits = search_sorted(&db, SortColumn::Damage, SortDirection::Descending).await;
    assert_eq!(hits.iter().map(|h| h.damage).collect::<Vec<_>>(), vec![900, 500, 100]);
}

#[tokio::test]
async fn reversing_the_direction_reverses_the_order() {
    let db = test_db_with_damages(&[100, 900, 500]).await;
    let hits = search_sorted(&db, SortColumn::Damage, SortDirection::Ascending).await;
    assert_eq!(hits.iter().map(|h| h.damage).collect::<Vec<_>>(), vec![100, 500, 900]);
}

#[tokio::test]
async fn sorting_by_mode_orders_by_game_mode() {
    let pool = mem_pool().await;
    let now = Timestamp::from_second(1_700_000_000).unwrap();
    let source = query::ensure_default_source(&pool, Path::new("/replays"), now).await.unwrap();
    // Choose game_type and game_mode in opposite alphabetical orders so ordering by game_type
    // would invert the result.
    for (arena, game_mode, game_type) in
        [(1, "Standard", "CooperativeBattle"), (2, "Arms Race", "RandomBattle"), (3, "Domination", "RankedBattle")]
    {
        let mut objective = sample_match(arena);
        objective.timestamp = Timestamp::from_second(1_700_000_000 + arena).unwrap();
        objective.game_mode = game_mode.to_owned();
        objective.game_type = game_type.to_owned();
        query::upsert_match(&pool, &objective).await.unwrap();
        let record = sample_record(arena, source, &format!("/replays/{arena}.wowsreplay"));
        query::upsert_record(&pool, &record).await.unwrap();
    }

    let asc = search_sorted(&pool, SortColumn::Mode, SortDirection::Ascending).await;
    assert_eq!(asc.iter().map(|h| h.arena).collect::<Vec<_>>(), vec![2, 3, 1]);
    let desc = search_sorted(&pool, SortColumn::Mode, SortDirection::Descending).await;
    assert_eq!(desc.iter().map(|h| h.arena).collect::<Vec<_>>(), vec![1, 3, 2]);
}

#[tokio::test]
async fn a_null_sorts_last_in_both_directions() {
    // PR and damage are nullable. A NULL must not masquerade as the best or
    // the worst result depending on which way the user sorted.
    let db = test_db_with_prs(&[Some(1500.0), None, Some(900.0)]).await;
    let desc = search_sorted(&db, SortColumn::Pr, SortDirection::Descending).await;
    let asc = search_sorted(&db, SortColumn::Pr, SortDirection::Ascending).await;
    assert_eq!(desc.last().map(|h| h.pr), Some(None), "a NULL sorted above a real PR");
    assert_eq!(asc.last().map(|h| h.pr), Some(None), "a NULL sorted below a real PR");
}

/// Every sortable column must actually run against the schema, not merely
/// render. A key naming a column that does not exist, or an alias the outer
/// query does not define, only fails when SQLite parses it.
#[tokio::test]
async fn every_offered_sort_column_runs_against_the_schema() {
    let db = test_db_with_damages(&[100, 900, 500]).await;
    let ctx = CompileCtx::default();
    for column in SortColumn::ALL {
        for direction in [SortDirection::Ascending, SortDirection::Descending] {
            let spec = SortSpec { column, direction };
            let hits = query::search_by_ast(&db, &Expr::All(vec![]), &ctx, 100, spec).await;
            assert!(hits.is_ok(), "{column:?} {direction:?}: {:?}", hits.err());
        }
    }
}

/// The ordering has to be a total one. Rows tied on the chosen column fall
/// back to newest first, so the table does not appear to shuffle rows that
/// compare equal.
#[tokio::test]
async fn rows_tied_on_the_sorted_column_fall_back_to_newest_first() {
    let db = test_db_with_damages(&[500, 500, 500]).await;
    let hits = search_sorted(&db, SortColumn::Damage, SortDirection::Descending).await;
    assert_eq!(hits.iter().map(|h| h.arena).collect::<Vec<_>>(), vec![3, 2, 1], "seeded timestamps ascend with arena");
}

#[tokio::test]
async fn roster_reads_one_arena_with_allies_first() {
    let pool = mem_pool().await;
    seed_two_matches(&pool).await;
    seed_rosters(&pool).await;

    let roster = query::roster(&pool, ArenaId::new(100)).await.unwrap();
    let names: Vec<&str> = roster.iter().map(|row| row.player_name.as_str()).collect();
    assert_eq!(names, ["p7", "p0", "p501"], "the recording player, then enemies by ship index");

    let yamato = &roster[2];
    assert_eq!(yamato.relation, VehicleRelation::Enemy);
    assert_eq!(yamato.ship_id, GameParamId::from(111u64));
    assert_eq!(yamato.damage, Some(90_000));
    assert_eq!(yamato.pr, Some(1000.0));
    assert_eq!(yamato.disconnected, Some(true));

    assert!(query::roster(&pool, ArenaId::new(300)).await.unwrap().is_empty());
}

#[tokio::test]
async fn replay_path_for_arena_prefers_a_record_seen_on_disk() {
    let pool = mem_pool().await;
    let src = seed_two_matches(&pool).await;
    let mut unseen = sample_record(100, src, "newer-but-missing.wowsreplay");
    unseen.file_mtime = None;
    unseen.indexed_at = Timestamp::from_second(1_800_000_000).unwrap();
    query::upsert_record(&pool, &unseen).await.unwrap();

    let path = query::replay_path_for_arena(&pool, ArenaId::new(100)).await.unwrap();
    assert_eq!(path, Some(PathBuf::from("a.wowsreplay")));
    assert_eq!(query::replay_path_for_arena(&pool, ArenaId::new(300)).await.unwrap(), None);
}

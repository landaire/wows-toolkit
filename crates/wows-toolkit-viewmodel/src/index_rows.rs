//! Turning a parsed battle into the rows the replay index stores.
//!
//! Reads [`NormalizedBattleReport`], which the app already builds, so the
//! index holds the same figures the tables show. The damage fallbacks live on
//! [`NormalizedPlayer`] itself, so a row here and a cell on screen come from
//! one place.

use std::collections::BTreeSet;
use std::path::PathBuf;

use jiff::Timestamp;
use wows_replay_insights::battle_report::ConnectionNote;
use wows_replay_insights::battle_report::CreditEarnings;
use wows_replay_insights::battle_report::ExperienceEarnings;
use wows_replay_insights::battle_report::NormalizedBattleReport;
use wows_replay_insights::battle_report::NormalizedPlayer;
use wows_replay_insights::match_contribution::MatchContributionVersion;
use wows_replay_insights::personal_rating::PersonalRatingData;
use wows_replay_insights::personal_rating::rate_single_battle;
use wows_replays::analyzer::battle_controller::BattleResult;
use wows_replays::types::ArenaId;
use wows_replays::types::GameParamId;
use wows_replays::types::Relation;
use wows_toolkit_config::index::rows::Credits;
use wows_toolkit_config::index::rows::Experience;
use wows_toolkit_config::index::rows::IndexedVehicleRow;
use wows_toolkit_config::index::rows::MatchOutcome;
use wows_toolkit_config::index::rows::NetCredits;
use wows_toolkit_config::index::rows::ObjectiveMatch;
use wows_toolkit_config::index::rows::PrGap;
use wows_toolkit_config::index::rows::PrInputs;
use wows_toolkit_config::index::rows::PrRepair;
use wows_toolkit_config::index::rows::RecordCredits;
use wows_toolkit_config::index::rows::RecordExperience;
use wows_toolkit_config::index::rows::ReplayRecord;
use wows_toolkit_config::index::rows::SourceId;
use wows_toolkit_config::index::rows::VehicleRelation;
use wowsunpack::rating_scope::RatingScope;

use crate::twitch::ComparedName;

/// Whether the constants file matches the build the replay was recorded on.
///
/// Results resolved against the wrong constants are wrong rather than merely
/// stale, so a mismatch blanks them instead of storing them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConstantsFit {
    /// The constants are for the build the replay was recorded on.
    Matched,
    /// They are not, so the keys the results are read through may have moved.
    Mismatched,
}

/// The release a constants file declares itself to be for.
///
/// `PATCH` absent reads as zero, which is what the published manifest's own
/// default does with it.
fn declared_version(constants: &serde_json::Value) -> Option<wowsunpack::data::Version> {
    let block = constants.get("VERSION")?;
    let version = block.get("VERSION")?.as_str()?;
    let patch = block.get("PATCH").and_then(serde_json::Value::as_f64).unwrap_or(0.0) as u32;
    let build = block.get("BUILD").and_then(serde_json::Value::as_u64).and_then(|build| u32::try_from(build).ok());
    wowsunpack::data::Version::from_constants_block(version, patch, build)
}

/// Judges `constants` against the build they are about to decode.
///
/// An exact build number settles it. Otherwise they fit when they name the same
/// release, which is how a regional client is paired with another region's file
/// for the same release. Anything else is a mismatch, including the nearest older
/// file used when nothing better is published: still worth decoding with, never
/// worth storing results from.
pub fn constants_fit(
    constants: &serde_json::Value,
    build: u32,
    version: Option<wowsunpack::data::Version>,
) -> ConstantsFit {
    let Some(declared) = declared_version(constants) else {
        return ConstantsFit::Mismatched;
    };
    if declared.build_number() == Some(build) {
        return ConstantsFit::Matched;
    }
    match version {
        Some(version) if declared.same_release(&version) => ConstantsFit::Matched,
        _ => ConstantsFit::Mismatched,
    }
}

/// Picks the constants a build decodes with, and judges them.
///
/// Preference order is what the app reads from disk: the build's dump-local
/// copy, then the versioned storage cache, then the copy embedded in this
/// executable. The first of them that fits wins. A dump can serve a newer
/// build it was not taken from, and its mapping must not shadow a fitting one
/// fetched into the cache: the mapping service judges only the cache, so the
/// two would disagree for as long as that dump is installed. With none that
/// fits, the first one present is used. Approximate constants still decode
/// stable result fields, but their positional roster maps are removed so the
/// replay parser uses its version-specific layout instead.
pub fn resolve_replay_constants(
    dump_constants: Option<serde_json::Value>,
    cached_constants: Option<serde_json::Value>,
    fallback: &serde_json::Value,
    build: u32,
    version: Option<wowsunpack::data::Version>,
) -> (serde_json::Value, ConstantsFit) {
    let fits = |constants: &serde_json::Value| constants_fit(constants, build, version) == ConstantsFit::Matched;

    let fitting = match (dump_constants, cached_constants) {
        (Some(dump), _) if fits(&dump) => Ok(dump),
        (_, Some(cached)) if fits(&cached) => Ok(cached),
        (dump, cached) => Err(dump.or(cached)),
    };
    let mut chosen = match fitting {
        Ok(constants) => return (constants, ConstantsFit::Matched),
        Err(_) if fits(fallback) => return (fallback.clone(), ConstantsFit::Matched),
        Err(Some(constants)) => constants,
        Err(None) => fallback.clone(),
    };

    if let Some(constants) = chosen.as_object_mut() {
        constants.remove("PLAYER_NUM_MEMBER_MAP");
        constants.remove("BOT_NUM_MEMBER_MAP");
    }
    (chosen, ConstantsFit::Mismatched)
}

/// What a replay carries that its normalized report does not.
pub struct IndexContext {
    pub arena_id: ArenaId,
    /// The game mode's numeric id, when the table recognises it. `None` for
    /// one it does not, which reads the same as a row indexed before the
    /// column existed; the re-index hint counts exactly those.
    pub game_mode_id: Option<i32>,
    /// The build the replay was recorded on. `None` when the version carries
    /// no build number.
    pub version_build: Option<u32>,
    pub source_id: SourceId,
    pub replay_path: PathBuf,
    /// The file's modification time, for noticing a replay rewritten in
    /// place. `None` when it could not be read.
    pub file_mtime: Option<i64>,
    /// The ship the recording player was in.
    pub self_ship_id: Option<GameParamId>,
    /// Whether the server results are still to come, which is the ordinary
    /// state of a replay of a battle that has only just ended.
    pub results_pending: bool,
    pub indexed_at: Timestamp,
    pub fit: ConstantsFit,
}

/// The three row sets one replay produces, and whether a rating applies to
/// its battle, which decides what the write keeps of a stored MC.
pub struct MappedRows {
    pub objective: ObjectiveMatch,
    pub vehicles: Vec<IndexedVehicleRow>,
    pub record: ReplayRecord,
    pub rating_scope: RatingScope,
}

/// The verdict as the index stores it.
pub fn outcome_from(result: Option<&BattleResult>) -> MatchOutcome {
    match result {
        Some(BattleResult::Win(_)) => MatchOutcome::Win,
        Some(BattleResult::Loss(_)) => MatchOutcome::Loss,
        Some(BattleResult::Draw) => MatchOutcome::Draw,
        None => MatchOutcome::Unknown,
    }
}

/// Which side a player was on, as the index stores it.
pub fn relation_from(rel: Relation) -> VehicleRelation {
    if rel.is_self() {
        VehicleRelation::SelfPlayer
    } else if rel.is_enemy() {
        VehicleRelation::Enemy
    } else {
        VehicleRelation::Ally
    }
}

/// Whether a player dropped mid-battle while still alive.
///
/// A drop that came with a death is how a sinking ends, not a connection
/// fault, and a player who never joined is a no-show rather than a
/// disconnect; [`ConnectionNote`] already draws both distinctions.
pub fn disconnected(player: &NormalizedPlayer) -> bool {
    matches!(player.connection, Some(ConnectionNote::Interrupted { .. }))
}

/// The credit totals the index stores for one battle.
fn record_credits(credits: &CreditEarnings) -> RecordCredits {
    RecordCredits {
        base: Credits::new(credits.base.value()),
        gross: Credits::new(credits.gross.value()),
        battle_cost: Credits::new(credits.battle_cost().value()),
        net: NetCredits::new(credits.net().value()),
    }
}

/// The experience totals the index stores for one battle.
fn record_experience(experience: &ExperienceEarnings) -> RecordExperience {
    RecordExperience {
        ship: Experience::new(experience.ship.value()),
        free: experience.free.map(|free| Experience::new(free.value())),
    }
}

/// Builds every row one replay contributes.
pub fn map_rows(report: &NormalizedBattleReport, context: &IndexContext) -> MappedRows {
    let arena_id = context.arena_id;
    let metadata = &report.metadata;

    let objective = ObjectiveMatch {
        arena_id,
        timestamp: metadata.timestamp,
        map: metadata.map.clone(),
        game_mode: metadata.game_mode.clone(),
        game_mode_id: context.game_mode_id,
        game_type: metadata.game_type.clone(),
        match_group: metadata.match_group.clone(),
        version_build: context.version_build,
    };

    // Bots are not people to meet again, so the index does not carry them.
    let humans = || report.players.iter().filter(|player| !player.is_bot);

    let vehicles: Vec<IndexedVehicleRow> = humans()
        .map(|player| IndexedVehicleRow {
            arena_id,
            account_id: player.db_id,
            // The raw username, not the display name: a bot's translated name
            // is not an identity, and a human's two are the same anyway.
            player_name: player.name.clone(),
            clan: player.clan.clone(),
            realm: player.realm.clone(),
            ship_id: player.ship_id,
            ship_index: player.ship_index.clone(),
            ship_name: player.ship_display_name(),
            nation: player.ship_nation.clone(),
            species: format!("{:?}", player.ship_class),
            // A ship whose vehicle ref carries no tier stores zero, which is
            // what this column has always held for one.
            tier: player.ship_tier.unwrap_or(0),
            relation: relation_from(player.relation),
            division_id: player.division_id.map(i64::from),
            survived: player.survived,
            damage: player.server_results.as_ref().and_then(|results| results.damage),
            kills: player.server_results.as_ref().and_then(|results| results.kills),
            spotting: player.spotting_damage(),
            potential: player.potential_damage(),
            received: player.server_results.as_ref().map(|results| results.received_damage),
            planes_killed: player
                .server_results
                .as_ref()
                .and_then(|results| results.planes_killed.map(|planes| planes.total())),
            anti_air_damage: player.server_results.as_ref().and_then(|results| results.anti_air_damage),
            pr: player.personal_rating.as_ref().map(|rating| rating.pr),
            mc: player.match_contribution.as_ref().map(|rating| rating.mc),
            mc_version: report.match_contribution_version,
            mc_torpedoes_observed: player
                .match_contribution
                .as_ref()
                .is_some_and(|rating| rating.torpedo_detection.is_some()),
            is_test_ship: player.is_test_ship,
            disconnected: Some(disconnected(player)),
            is_stream_sniper: None,
            sniper_twitch_login: None,
        })
        .collect();

    let self_player = humans().find(|player| player.is_self);
    let record = ReplayRecord {
        arena_id,
        source_id: context.source_id,
        replay_path: context.replay_path.clone(),
        file_mtime: context.file_mtime,
        outcome: outcome_from(metadata.resolved_battle_result().as_ref()),
        self_account_id: self_player.map(|player| player.db_id),
        self_ship_id: context.self_ship_id,
        self_survived: self_player.and_then(|player| player.survived),
        self_damage: self_player.and_then(|player| player.server_results.as_ref().and_then(|r| r.damage)),
        self_kills: self_player.and_then(|player| player.server_results.as_ref().and_then(|r| r.kills)),
        self_pr: self_player.and_then(|player| player.personal_rating.as_ref().map(|rating| rating.pr)),
        self_credits: report.economics.and_then(|economics| economics.credits.as_ref().map(record_credits)),
        self_experience: report.economics.and_then(|economics| economics.experience.as_ref().map(record_experience)),
        results_available: !context.results_pending,
        indexed_at: context.indexed_at,
    };

    let mut rows = MappedRows { objective, vehicles, record, rating_scope: metadata.rating_scope() };
    if context.fit == ConstantsFit::Mismatched {
        suppress_untrusted_results(&mut rows);
    }
    rows
}

/// Blanks every figure that came from the server results, and marks the
/// record as carrying none.
///
/// Used when the constants do not match the build: the keys the results are
/// read through moved, so the numbers would be wrong rather than missing.
/// `mc_version` stays: a reparse through the same constants could not supply a
/// MC either, so the row is not left stale.
pub fn suppress_untrusted_results(rows: &mut MappedRows) {
    for vehicle in &mut rows.vehicles {
        vehicle.damage = None;
        vehicle.kills = None;
        vehicle.spotting = None;
        vehicle.potential = None;
        vehicle.received = None;
        vehicle.planes_killed = None;
        vehicle.anti_air_damage = None;
        vehicle.pr = None;
        vehicle.mc = None;
        vehicle.mc_torpedoes_observed = false;
    }
    rows.record.self_damage = None;
    rows.record.self_kills = None;
    rows.record.self_pr = None;
    rows.record.self_credits = None;
    rows.record.self_experience = None;
    rows.record.results_available = false;
}

/// Flags each real player in `vehicles` whose name a login in `observations`,
/// the Twitch chat seen around the battle as (login, seen_at) pairs, plausibly
/// names.
///
/// No observations leaves every row unknown rather than flagging nobody: no
/// Twitch data covered the battle. Bots carry account id 0, which no login
/// can name, and are left unknown as well.
pub fn apply_sniper_flags(vehicles: &mut [IndexedVehicleRow], observations: &[(String, i64)]) {
    if observations.is_empty() {
        return;
    }

    // Every poll observes everyone in chat again.
    let distinct: BTreeSet<&str> = observations.iter().map(|(login, _)| login.as_str()).collect();
    let logins: Vec<ComparedName<'_>> = distinct.into_iter().map(ComparedName::new).collect();

    for vehicle in vehicles.iter_mut() {
        if vehicle.account_id.raw() == 0 {
            continue;
        }
        let player = ComparedName::new(&vehicle.player_name);
        let matched = logins.iter().find(|login| login.matches(&player)).map(|login| login.name().to_owned());
        vehicle.is_stream_sniper = Some(matched.is_some());
        vehicle.sniper_twitch_login = matched;
    }
}

/// The MC revision an indexing pass rating against `table` writes, or `None`
/// when it has no expected values to rate with. Handed to the replay index's
/// staleness queries, so MC only marks a replay stale for a pass that can fill it.
pub fn rateable_match_contribution(table: Option<&PersonalRatingData>) -> Option<MatchContributionVersion> {
    table.filter(|table| table.is_loaded()).map(|_| MatchContributionVersion::CURRENT)
}

/// The single-battle rating for one stored row's worth of stats, or `None` when
/// the expected values carry nothing for that ship.
///
/// The same calculation `NormalizedBattleReport::populate_personal_ratings`
/// makes at parse time: one battle, damage and frags as recorded, and a win
/// counted from the battle's outcome. A repaired row and a freshly indexed one
/// therefore agree.
pub fn single_battle_pr(pr_data: &PersonalRatingData, inputs: &PrInputs) -> Option<f64> {
    rate_single_battle(pr_data, inputs.ship_id, inputs.damage, inputs.kills, inputs.is_win).map(|result| result.pr)
}

/// The ratings `pr_data` gives the rows in `gaps`. A gap whose ship the table
/// does not rate is left out, so its row stays NULL.
pub fn pr_repairs(gaps: &[PrGap], pr_data: &PersonalRatingData) -> Vec<PrRepair> {
    gaps.iter()
        .filter_map(|gap| single_battle_pr(pr_data, &gap.inputs).map(|pr| PrRepair { target: gap.target, pr }))
        .collect()
}

#[cfg(test)]
mod constants_fit_tests {
    use serde_json::json;
    use wowsunpack::data::Version;

    use super::ConstantsFit;
    use super::constants_fit;

    fn declared(version: &str, patch: u32, build: u32) -> serde_json::Value {
        json!({ "VERSION": { "VERSION": version, "PATCH": patch, "BUILD": build } })
    }

    /// The build settles it: a mapping dumped for this build fits it whatever
    /// else it says.
    #[test]
    fn the_build_number_settles_it() {
        let mapping = declared("15.2", 0, 9_876_543);
        assert_eq!(constants_fit(&mapping, 9_876_543, None), ConstantsFit::Matched);
        assert_eq!(constants_fit(&mapping, 1, None), ConstantsFit::Mismatched);
    }

    /// Failing that, the release does: this is how one region's client is paired
    /// with another region's mapping for the same release.
    #[test]
    fn a_mapping_from_the_same_release_fits_another_regions_build() {
        let mapping = declared("15.2", 0, 9_876_543);
        let other_region = Version::from_client_exe("15,2,0,9999999");

        assert_eq!(constants_fit(&mapping, 9_999_999, Some(other_region)), ConstantsFit::Matched);

        let next_release = Version::from_client_exe("15,3,0,9999999");
        assert_eq!(
            constants_fit(&mapping, 9_999_999, Some(next_release)),
            ConstantsFit::Mismatched,
            "the nearest older mapping is still worth decoding with, never worth storing results from"
        );
    }

    /// A file that declares nothing cannot be shown to fit, so it does not.
    #[test]
    fn a_mapping_that_names_no_version_does_not_fit() {
        assert_eq!(constants_fit(&json!({}), 1, None), ConstantsFit::Mismatched);
        assert_eq!(constants_fit(&json!({ "VERSION": {} }), 1, None), ConstantsFit::Mismatched);
    }

    /// A positional roster map from another release shifts fields such as the
    /// ship id. Removing it lets the parser's replay-version map decode the
    /// roster while unrelated approximate constants remain available.
    #[test]
    fn mismatched_constants_do_not_override_the_replay_roster_layout() {
        let fallback = json!({
            "VERSION": { "VERSION": "15.2", "PATCH": 0, "BUILD": 9_876_543 },
            "PLAYER_NUM_MEMBER_MAP": { "33": "shipId" },
            "BOT_NUM_MEMBER_MAP": { "23": "shipId" },
            "CONSUMABLE_IDS": { "DAMAGE_CONTROL": 1 }
        });
        let replay_version = Version::from_client_exe("15,9,0,13357625");

        let (chosen, fit) = super::resolve_replay_constants(None, None, &fallback, 13_357_625, Some(replay_version));

        assert_eq!(fit, ConstantsFit::Mismatched);
        assert!(chosen.get("PLAYER_NUM_MEMBER_MAP").is_none());
        assert!(chosen.get("BOT_NUM_MEMBER_MAP").is_none());
        assert_eq!(chosen["CONSUMABLE_IDS"]["DAMAGE_CONTROL"], 1);
    }

    /// A dump that serves a newer build than it was taken from must not shadow
    /// a fitting mapping fetched into the cache.
    #[test]
    fn a_fitting_cached_mapping_wins_over_a_stale_dump() {
        let stale_dump = declared("15.8", 0, 12_000_000);
        let fetched = declared("15.9", 0, 13_357_625);
        let replay_version = Version::from_client_exe("15,9,0,13357625");

        let (chosen, fit) = super::resolve_replay_constants(
            Some(stale_dump),
            Some(fetched.clone()),
            &json!({}),
            13_357_625,
            Some(replay_version),
        );

        assert_eq!(fit, ConstantsFit::Matched);
        assert_eq!(chosen, fetched);
    }
}

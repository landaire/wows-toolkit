//! The replay export: one match as a serializable document.
//!
//! ShipBuilds.com reads this, so the shape is fixed and lives in one place.

use std::collections::BTreeMap;
use std::collections::HashMap;

use escaper::decode_html;
use jiff::Timestamp;
use serde::Serialize;
use serde::Serializer;
use wows_replay_insights::battle_report::ANTI_AIR_DAMAGE_OTHER;
use wows_replay_insights::battle_report::Damage;
use wows_replay_insights::battle_report::Economics;
use wows_replay_insights::battle_report::Hits;
use wows_replay_insights::battle_report::NormalizedBattleReport;
use wows_replay_insights::battle_report::NormalizedPlayer;
use wows_replay_insights::battle_report::PlaneKillSources;
use wows_replay_insights::battle_report::PlanesKilled;
use wows_replay_insights::battle_report::PotentialDamage;
use wows_replay_insights::battle_report::SkillInfo;
use wows_replay_insights::battle_report::TranslatedBuild;
use wows_replay_insights::personal_rating::PersonalRatingResult;
use wows_replays::Rc as ReplayRc;
use wows_replays::analyzer::battle_controller::BattleResult;
use wows_replays::analyzer::battle_controller::ChatChannel;
use wows_replays::analyzer::battle_controller::GameMessage;
use wows_replays::analyzer::battle_controller::Player;
use wows_replays::types::AccountId;
use wows_replays::types::EntityId;
use wows_replays::types::Relation;
use wowsunpack::data::Version;
use wowsunpack::data::ship_config::ShipConfig;
use wowsunpack::game_params::types::Species;

#[derive(Clone, Serialize)]
pub struct Match {
    pub vehicles: Vec<Vehicle>,
    pub metadata: Metadata,
    pub game_chat: Vec<Message>,
    /// The recording player's credits and experience. Kept in a stripped
    /// export: it is the recorder's own data.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub economics: Option<Economics>,
}

impl Match {
    /// The match `normalized` describes.
    ///
    /// `players` is the battle report's own player list. Normalized rows may
    /// have been reordered for display, so raw player data is joined by entity
    /// ID rather than by position. The raw player carries the entity details
    /// (ship config, captain) that normalization does not keep.
    ///
    /// `is_debug_mode` keeps the fields an ordinary export strips: enemy
    /// builds, and test-ship results for anyone but the recording player.
    pub fn new(
        normalized: &NormalizedBattleReport,
        players: &[ReplayRc<Player>],
        game_chat: &[GameMessage],
        is_debug_mode: bool,
    ) -> Self {
        let metadata = Metadata {
            map: normalized.metadata.map.clone(),
            game_mode: normalized.metadata.game_mode.clone(),
            game_type: normalized.metadata.game_type.clone(),
            match_group: normalized.metadata.match_group.clone(),
            version: normalized.metadata.version,
            max_duration: normalized.metadata.max_duration,
            played_duration: normalized.metadata.played_duration,
            extra_duration: normalized.metadata.extra_duration,
            timestamp: normalized.metadata.timestamp,
            battle_result: normalized.metadata.battle_result,
        };

        assert_eq!(
            normalized.players.len(),
            players.len(),
            "the normalized roster and the battle report's own must be the same players"
        );
        let mut players_by_entity_id = roster_by_entity_id(players, |player| player.initial_state().entity_id());

        let vehicles: Vec<Vehicle> = normalized
            .players
            .iter()
            .map(|np| {
                let player = players_by_entity_id.remove(&np.entity_id).unwrap_or_else(|| {
                    panic!("normalized player has no unmatched entity in the battle report: {:?}", np.entity_id)
                });

                Vehicle::new(np, player)
            })
            .collect();
        assert!(
            players_by_entity_id.is_empty(),
            "the battle report contains entities absent from the normalized roster"
        );

        let match_data = Match {
            vehicles,
            metadata,
            game_chat: game_chat
                .iter()
                .filter(|message| message.sender_relation.is_some())
                .filter_map(Message::from_game_message)
                .collect(),
            economics: normalized.economics,
        };

        if is_debug_mode { match_data } else { match_data.stripped() }
    }

    /// Fills any missing personal ratings from `ratings`. Bots can share an
    /// account, but no battle type with bots is rated.
    pub fn populate_personal_ratings(&mut self, ratings: &HashMap<AccountId, &PersonalRatingResult>) {
        for vehicle in &mut self.vehicles {
            if vehicle.personal_rating.is_none()
                && let Some(pr) = ratings.get(&vehicle.player.db_id)
            {
                vehicle.personal_rating = Some(pr.pr);
                vehicle.personal_rating_category = Some(pr.category.name().to_string());
            }
        }
    }

    /// The same match with everything an ordinary export leaves out: enemy
    /// builds, and test-ship results for anyone but the recording player.
    ///
    /// Separate from [`Self::new`] so a caller can hold the full document and
    /// strip a copy at write time, which is what a runtime debug toggle
    /// needs.
    pub fn stripped(mut self) -> Self {
        for vehicle in &mut self.vehicles {
            if vehicle.is_enemy {
                vehicle.translated_build = None;
                vehicle.raw_config = None;
                vehicle.skill_meta_info = None;
            }

            if vehicle.is_test_ship && !vehicle.player.is_replay_perspective {
                vehicle.server_results = None;
                vehicle.observed_results = None;
            }
        }

        self
    }
}

fn roster_by_entity_id<T>(values: &[T], entity_id: impl Fn(&T) -> EntityId) -> HashMap<EntityId, &T> {
    let values_by_entity_id: HashMap<_, _> = values.iter().map(|value| (entity_id(value), value)).collect();
    assert_eq!(values_by_entity_id.len(), values.len(), "the battle report roster contains duplicate entity IDs");

    values_by_entity_id
}

#[derive(Clone, Serialize)]
pub struct Metadata {
    map: String,
    game_mode: String,
    game_type: String,
    match_group: String,
    version: Version,
    #[serde(default)]
    max_duration: u32,
    #[serde(default)]
    played_duration: Option<f32>,
    #[serde(default)]
    extra_duration: Option<f32>,
    timestamp: Timestamp,
    battle_result: Option<BattleResult>,
}

#[derive(Clone, Serialize)]
pub struct ExportPlayer {
    /// WG database ID
    db_id: AccountId,
    /// Which server this player is on
    realm: Option<String>,
    /// Player name
    name: String,
    clan: String,
    /// Clan color corresponding to the clan's league (hurricane, typhoon,
    /// etc.), as the game sent it. `0` for a clanless player. `None` when the
    /// replay carries no clan color.
    clan_color_rgb: Option<u32>,
    /// ID that can be used to find who is in the same division. This is `None` if the player is not in a division.
    division_id: Option<u32>,
    /// Team assignment
    team_id: u32,
    /// Whether or not this is who the replay is from
    is_replay_perspective: bool,
}

impl From<&NormalizedPlayer> for ExportPlayer {
    fn from(value: &NormalizedPlayer) -> Self {
        Self {
            db_id: value.db_id,
            realm: value.realm.clone(),
            name: value.name.clone(),
            clan: value.clan.clone(),
            clan_color_rgb: value.clan_color_rgb,
            division_id: value.division_id,
            team_id: value.team_id,
            is_replay_perspective: value.is_self,
        }
    }
}

fn serialize_option_vec<S>(opt_vec: &Option<Vec<String>>, serializer: S) -> Result<S::Ok, S::Error>
where
    S: Serializer,
{
    match opt_vec {
        Some(vec) => {
            let joined = vec.join(",");
            serializer.serialize_str(&joined)
        }
        None => serializer.serialize_none(),
    }
}

#[derive(Clone, Serialize)]
pub struct DamageInteraction {
    damage_dealt: u64,
    damage_dealt_percentage: f64,
    /// % of the victim's total received damage that came from this player
    damage_dealt_inverse_percentage: f64,
    damage_received: u64,
    damage_received_percentage: f64,
    /// % of the attacker's total dealt damage that went to this player
    damage_received_inverse_percentage: f64,
    /// Damage this player's anti-air dealt to the other player's aircraft.
    /// `None`, like `planes_killed`, for a build whose results do not carry it.
    anti_air_damage: Option<u64>,
    /// The other player's aircraft this player shot down
    planes_killed: Option<u64>,
}

impl From<&wows_replay_insights::battle_report::DamageInteraction> for DamageInteraction {
    fn from(value: &wows_replay_insights::battle_report::DamageInteraction) -> Self {
        DamageInteraction {
            damage_dealt: value.damage_dealt,
            damage_dealt_percentage: value.damage_dealt_percentage,
            damage_dealt_inverse_percentage: value.damage_dealt_inverse_percentage,
            damage_received: value.damage_received,
            damage_received_percentage: value.damage_received_percentage,
            damage_received_inverse_percentage: value.damage_received_inverse_percentage,
            anti_air_damage: value.anti_air_damage,
            planes_killed: value.planes_killed,
        }
    }
}

/// A ship's anti-air damage by the kind of aircraft hit, continuous damage
/// apart from flak. The kinds are named as [`PlanesKilled`] names them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct AntiAirDamage {
    rocket_planes: u64,
    rocket_planes_flak: u64,
    bombers: u64,
    bombers_flak: u64,
    torpedo_bombers: u64,
    torpedo_bombers_flak: u64,
    skip_bombers: u64,
    skip_bombers_flak: u64,
    consumable_planes: u64,
    consumable_planes_flak: u64,
    /// Aircraft the results name no kind for
    other: u64,
}

impl AntiAirDamage {
    fn from_by_type(by_type: &BTreeMap<String, u64>) -> Self {
        // The map lists only kinds that took damage, so an absent one is zero.
        let part = |key: &str| by_type.get(key).copied().unwrap_or(0);

        Self {
            rocket_planes: part("damage_fighters_const"),
            rocket_planes_flak: part("damage_fighters_bubble"),
            bombers: part("damage_bombers_const"),
            bombers_flak: part("damage_bombers_bubble"),
            torpedo_bombers: part("damage_tbombers_const"),
            torpedo_bombers_flak: part("damage_tbombers_bubble"),
            skip_bombers: part("damage_skipbombers_const"),
            skip_bombers_flak: part("damage_skipbombers_bubble"),
            consumable_planes: part("damage_abilityplanes_const"),
            consumable_planes_flak: part("damage_abilityplanes_bubble"),
            other: part(ANTI_AIR_DAMAGE_OTHER),
        }
    }
}

#[derive(Clone, Serialize)]
pub struct ExportAchievement {
    name: String,
    count: usize,
}

#[derive(Clone, Serialize)]
pub struct ExportRibbon {
    name: String,
    display_name: String,
    count: u64,
}

fn relation_to_string(relation: Relation) -> String {
    if relation.is_self() {
        "self".to_string()
    } else if relation.is_enemy() {
        "enemy".to_string()
    } else {
        "ally".to_string()
    }
}

#[derive(Clone, Serialize)]
pub struct FlattenedVehicle {
    player_name: String,
    player_clan: String,
    player_id: AccountId,
    player_realm: Option<String>,
    /// Ship index that can be mapped to a GameParam
    index: String,
    /// Ship name in the app's language. `None` when the build's translations
    /// do not name the ship.
    ship_name: Option<String>,
    /// Ship nation as GameParams names it (e.g. "USA", "Pan_Asia")
    ship_nation: String,
    /// Ship class
    ship_class: Species,
    /// Ship tier
    ship_tier: Option<u32>,
    /// Whether this is a test ship
    is_test_ship: bool,
    /// Whether this is an enemy
    pub is_enemy: bool,
    #[serde(serialize_with = "serialize_option_vec")]
    modules: Option<Vec<String>>,
    #[serde(serialize_with = "serialize_option_vec")]
    abilities: Option<Vec<String>>,
    /// Captain ID that can be mapped to a GameParam
    captain_id: Option<String>,
    #[serde(serialize_with = "serialize_option_vec")]
    captain_skills: Option<Vec<String>>,
    xp: Option<i64>,
    raw_xp: Option<i64>,
    damage: Option<u64>,
    ap: Option<u64>,
    sap: Option<u64>,
    he: Option<u64>,
    he_secondaries: Option<u64>,
    sap_secondaries: Option<u64>,
    torps: Option<u64>,
    deep_water_torps: Option<u64>,
    fire: Option<u64>,
    flooding: Option<u64>,
    hits_ap: Option<u64>,
    hits_sap: Option<u64>,
    hits_he: Option<u64>,
    hits_he_secondaries: Option<u64>,
    hits_sap_secondaries: Option<u64>,
    hits_ap_secondaries_manual: Option<u64>,
    hits_he_secondaries_manual: Option<u64>,
    hits_sap_secondaries_manual: Option<u64>,
    hits_torps: Option<u64>,
    spotting_damage: Option<u64>,
    potential_damage: Option<u64>,
    potential_damage_artillery: Option<u64>,
    potential_damage_torpedoes: Option<u64>,
    potential_damage_planes: Option<u64>,
    received_damage: Option<u64>,
    received_damage_ap: Option<u64>,
    received_damage_sap: Option<u64>,
    received_damage_he: Option<u64>,
    received_damage_he_secondaries: Option<u64>,
    received_damage_sap_secondaries: Option<u64>,
    received_damage_torps: Option<u64>,
    received_damage_deep_water_torps: Option<u64>,
    received_damage_fire: Option<u64>,
    received_damage_flooding: Option<u64>,
    planes_killed: Option<u64>,
    planes_killed_rocket_planes: Option<u64>,
    planes_killed_bombers: Option<u64>,
    planes_killed_torpedo_bombers: Option<u64>,
    planes_killed_skip_bombers: Option<u64>,
    planes_killed_consumable_fighters: Option<u64>,
    planes_killed_scouts: Option<u64>,
    planes_killed_by_anti_air: Option<u64>,
    planes_killed_by_aircraft: Option<u64>,
    anti_air_damage: Option<u64>,
    anti_air_damage_rocket_planes: Option<u64>,
    anti_air_damage_rocket_planes_flak: Option<u64>,
    anti_air_damage_bombers: Option<u64>,
    anti_air_damage_bombers_flak: Option<u64>,
    anti_air_damage_torpedo_bombers: Option<u64>,
    anti_air_damage_torpedo_bombers_flak: Option<u64>,
    anti_air_damage_skip_bombers: Option<u64>,
    anti_air_damage_skip_bombers_flak: Option<u64>,
    anti_air_damage_consumable_planes: Option<u64>,
    anti_air_damage_consumable_planes_flak: Option<u64>,
    anti_air_damage_other: Option<u64>,
    fires_dealt: Option<u64>,
    floods_dealt: Option<u64>,
    citadels_dealt: Option<u64>,
    crits_dealt: Option<u64>,
    distance_traveled: Option<f64>,
    kills: Option<i64>,
    observed_damage: Option<u64>,
    observed_kills: Option<i64>,
    skill_points_allocated: Option<usize>,
    num_skills: Option<usize>,
    highest_tier_skill: Option<usize>,
    num_tier_1_skills: Option<usize>,
    time_lived_secs: Option<u64>,
    relation: String,
    division_label: Option<String>,
    pub personal_rating: Option<f64>,
    pub personal_rating_category: Option<String>,
    achievement_count: usize,
    ribbon_count: usize,
}

impl From<Vehicle> for FlattenedVehicle {
    fn from(value: Vehicle) -> Self {
        let Vehicle {
            player,
            index,
            name,
            nation,
            class,
            tier,
            is_test_ship,
            is_enemy,
            raw_config: _,
            translated_build,
            captain_id,
            server_results,
            observed_results,
            skill_meta_info,
            time_lived_secs,
            relation,
            division_label,
            achievements,
            ribbons,
            personal_rating,
            personal_rating_category,
        } = value;

        let (modules, abilities, captain_skills) = if let Some(translated_config) = translated_build {
            let modules =
                translated_config.modernization_slots.iter().flatten().filter_map(|m| m.name.clone()).collect();
            let abilities = translated_config.abilities.iter().filter_map(|ability| ability.name.clone()).collect();
            let captain_skills = translated_config.captain_skills.map(|rows| {
                rows.iter()
                    .flat_map(|row| row.skills.iter())
                    .filter(|skill| skill.learned)
                    .filter_map(|skill| skill.name.clone())
                    .collect()
            });
            (Some(modules), Some(abilities), captain_skills)
        } else {
            (None, None, None)
        };
        let planes_killed = server_results.as_ref().and_then(|results| results.planes_killed_details);
        let plane_kill_sources = server_results.as_ref().and_then(|results| results.plane_kill_sources);
        let anti_air = server_results.as_ref().and_then(|results| results.anti_air_damage_details);
        Self {
            player_name: player.name,
            player_clan: player.clan,
            player_id: player.db_id,
            player_realm: player.realm,
            index,
            ship_name: name,
            ship_nation: nation,
            ship_class: class,
            ship_tier: tier,
            is_test_ship,
            is_enemy,
            modules,
            abilities,
            captain_id,
            captain_skills,
            xp: server_results.as_ref().map(|results| results.xp),
            raw_xp: server_results.as_ref().map(|results| results.raw_xp),
            damage: server_results.as_ref().map(|results| results.damage),
            ap: server_results.as_ref().and_then(|results| results.damage_details.ap),
            sap: server_results.as_ref().and_then(|results| results.damage_details.sap),
            he: server_results.as_ref().and_then(|results| results.damage_details.he),
            he_secondaries: server_results.as_ref().and_then(|results| results.damage_details.he_secondaries),
            sap_secondaries: server_results.as_ref().and_then(|results| results.damage_details.sap_secondaries),
            torps: server_results.as_ref().and_then(|results| results.damage_details.torps),
            deep_water_torps: server_results.as_ref().and_then(|results| results.damage_details.deep_water_torps),
            fire: server_results.as_ref().and_then(|results| results.damage_details.fire),
            flooding: server_results.as_ref().and_then(|results| results.damage_details.flooding),
            spotting_damage: server_results.as_ref().map(|results| results.spotting_damage),
            potential_damage: server_results.as_ref().map(|results| results.potential_damage),
            potential_damage_artillery: server_results
                .as_ref()
                .map(|results| results.potential_damage_details.artillery),
            potential_damage_torpedoes: server_results
                .as_ref()
                .map(|results| results.potential_damage_details.torpedoes),
            potential_damage_planes: server_results.as_ref().map(|results| results.potential_damage_details.planes),
            received_damage: server_results.as_ref().map(|results| results.received_damage),
            received_damage_ap: server_results.as_ref().and_then(|results| results.received_damage_details.ap),
            received_damage_sap: server_results.as_ref().and_then(|results| results.received_damage_details.sap),
            received_damage_he: server_results.as_ref().and_then(|results| results.received_damage_details.he),
            received_damage_he_secondaries: server_results
                .as_ref()
                .and_then(|results| results.received_damage_details.he_secondaries),
            received_damage_sap_secondaries: server_results
                .as_ref()
                .and_then(|results| results.received_damage_details.sap_secondaries),
            received_damage_torps: server_results.as_ref().and_then(|results| results.received_damage_details.torps),
            received_damage_deep_water_torps: server_results
                .as_ref()
                .and_then(|results| results.received_damage_details.deep_water_torps),
            received_damage_fire: server_results.as_ref().and_then(|results| results.received_damage_details.fire),
            received_damage_flooding: server_results
                .as_ref()
                .and_then(|results| results.received_damage_details.flooding),
            planes_killed: server_results.as_ref().and_then(|results| results.planes_killed),
            planes_killed_rocket_planes: planes_killed.map(|planes| planes.rocket_planes),
            planes_killed_bombers: planes_killed.map(|planes| planes.bombers),
            planes_killed_torpedo_bombers: planes_killed.map(|planes| planes.torpedo_bombers),
            planes_killed_skip_bombers: planes_killed.map(|planes| planes.skip_bombers),
            planes_killed_consumable_fighters: planes_killed.map(|planes| planes.consumable_fighters),
            planes_killed_scouts: planes_killed.map(|planes| planes.scouts),
            planes_killed_by_anti_air: plane_kill_sources.map(|sources| sources.anti_air),
            planes_killed_by_aircraft: plane_kill_sources.map(|sources| sources.aircraft),
            anti_air_damage: server_results.as_ref().and_then(|results| results.anti_air_damage),
            anti_air_damage_rocket_planes: anti_air.map(|damage| damage.rocket_planes),
            anti_air_damage_rocket_planes_flak: anti_air.map(|damage| damage.rocket_planes_flak),
            anti_air_damage_bombers: anti_air.map(|damage| damage.bombers),
            anti_air_damage_bombers_flak: anti_air.map(|damage| damage.bombers_flak),
            anti_air_damage_torpedo_bombers: anti_air.map(|damage| damage.torpedo_bombers),
            anti_air_damage_torpedo_bombers_flak: anti_air.map(|damage| damage.torpedo_bombers_flak),
            anti_air_damage_skip_bombers: anti_air.map(|damage| damage.skip_bombers),
            anti_air_damage_skip_bombers_flak: anti_air.map(|damage| damage.skip_bombers_flak),
            anti_air_damage_consumable_planes: anti_air.map(|damage| damage.consumable_planes),
            anti_air_damage_consumable_planes_flak: anti_air.map(|damage| damage.consumable_planes_flak),
            anti_air_damage_other: anti_air.map(|damage| damage.other),
            fires_dealt: server_results.as_ref().map(|results| results.fires_dealt),
            floods_dealt: server_results.as_ref().map(|results| results.floods_dealt),
            citadels_dealt: server_results.as_ref().map(|results| results.citadels_dealt),
            crits_dealt: server_results.as_ref().map(|results| results.crits_dealt),
            distance_traveled: server_results.as_ref().map(|results| results.distance_traveled),
            kills: server_results.as_ref().map(|results| results.kills),
            observed_damage: observed_results.as_ref().map(|results| results.damage),
            observed_kills: observed_results.as_ref().map(|results| results.kills),
            skill_points_allocated: skill_meta_info.as_ref().map(|info| info.skill_points),
            num_skills: skill_meta_info.as_ref().map(|info| info.num_skills),
            highest_tier_skill: skill_meta_info.as_ref().map(|info| info.highest_tier),
            num_tier_1_skills: skill_meta_info.as_ref().map(|info| info.num_tier_1_skills),
            time_lived_secs,
            hits_ap: server_results.as_ref().and_then(|results| results.hits_details.ap),
            hits_sap: server_results.as_ref().and_then(|results| results.hits_details.sap),
            hits_he: server_results.as_ref().and_then(|results| results.hits_details.he),
            hits_he_secondaries: server_results.as_ref().and_then(|results| results.hits_details.he_secondaries),
            hits_sap_secondaries: server_results.as_ref().and_then(|results| results.hits_details.sap_secondaries),
            hits_ap_secondaries_manual: server_results
                .as_ref()
                .and_then(|results| results.hits_details.ap_secondaries_manual),
            hits_he_secondaries_manual: server_results
                .as_ref()
                .and_then(|results| results.hits_details.he_secondaries_manual),
            hits_sap_secondaries_manual: server_results
                .as_ref()
                .and_then(|results| results.hits_details.sap_secondaries_manual),
            hits_torps: server_results.as_ref().and_then(|results| results.hits_details.torps),
            relation,
            division_label,
            personal_rating,
            personal_rating_category,
            achievement_count: achievements.len(),
            ribbon_count: ribbons.len(),
        }
    }
}

#[derive(Clone, Serialize)]
pub struct Vehicle {
    pub player: ExportPlayer,
    /// Ship index that can be mapped to a GameParam
    pub index: String,
    /// Ship name in the app's language. `None` when the build's translations
    /// do not name the ship.
    pub name: Option<String>,
    /// Ship nation as GameParams names it (e.g. "USA", "Pan_Asia")
    pub nation: String,
    /// Ship class
    pub class: Species,
    /// Ship tier. `None` for an entity carrying no vehicle ref, which a
    /// spectator row does.
    pub tier: Option<u32>,
    /// Whether this is a test ship
    pub is_test_ship: bool,
    /// Whether this is an enemy
    pub is_enemy: bool,
    pub raw_config: Option<ShipConfig>,
    pub translated_build: Option<TranslatedBuild>,
    /// Captain ID that can be mapped to a GameParam. `None` when the player
    /// had no ship entity or its captain is not in GameParams.
    pub captain_id: Option<String>,
    /// Player's results as provided by the WG server at match end. May not be present
    /// if the player left the match early and quit the game before the match finished.
    ///
    /// Additionally, test ship data is omitted unless it's played by whoever is
    /// the main player in the replay.
    pub server_results: Option<ServerResults>,
    /// Observed results from the replay file. This is the minimum stats possible for the player,
    /// but some results such as actual damage may be higher than what was provided.
    pub observed_results: Option<ObservedResults>,
    pub skill_meta_info: Option<SkillInfo>,
    pub time_lived_secs: Option<u64>,
    /// Relation to the replay perspective player
    pub relation: String,
    /// Division label (e.g. "(A)", "(B)"), None if solo
    pub division_label: Option<String>,
    /// Achievements earned in this battle
    pub achievements: Vec<ExportAchievement>,
    /// Ribbons earned in this battle
    pub ribbons: Vec<ExportRibbon>,
    /// Personal Rating for this game
    pub personal_rating: Option<f64>,
    /// Personal Rating category name (e.g. "Unicum", "Great", etc.)
    pub personal_rating_category: Option<String>,
}

impl Vehicle {
    fn new(np: &NormalizedPlayer, player_data: &Player) -> Self {
        let vehicle_entity = player_data.vehicle_entity();
        let player = ExportPlayer::from(np);
        let server = np.server_results.as_ref();

        Self {
            player,
            index: player_data.vehicle().index().to_string(),
            name: np.ship_name.clone(),
            nation: player_data.vehicle().nation().to_string(),
            class: np.ship_class,
            tier: np.ship_tier,
            is_test_ship: np.is_test_ship,
            is_enemy: np.relation.is_enemy(),
            raw_config: vehicle_entity.map(|v| v.props().ship_config().clone()),
            translated_build: np.build.clone(),
            captain_id: vehicle_entity.and_then(|v| v.captain()).map(|captain| captain.index().to_string()),
            // The results object is exported only when it carried a damage
            // total; old-format results that omit the key are no more a
            // results row here than they are in the table.
            server_results: server.filter(|results| results.damage.is_some()).map(|results| ServerResults {
                xp: results.xp.unwrap_or_default(),
                raw_xp: results.raw_xp.unwrap_or_default(),
                damage: results.damage.unwrap_or_default(),
                damage_details: results.damage_details.clone(),
                hits_details: results.hits_details.clone(),
                spotting_damage: np.spotting_damage().unwrap_or_default(),
                potential_damage: np.potential_damage().unwrap_or_default(),
                potential_damage_details: results.potential_damage_details.clone(),
                received_damage: results.received_damage,
                received_damage_details: results.received_damage_details.clone(),
                fires_dealt: results.fires_dealt.unwrap_or_default(),
                floods_dealt: results.floods_dealt.unwrap_or_default(),
                citadels_dealt: results.citadels_dealt.unwrap_or_default(),
                crits_dealt: results.crits_dealt.unwrap_or_default(),
                distance_traveled: results.distance_traveled.unwrap_or_default(),
                kills: results.kills.unwrap_or_default(),
                planes_killed: results.planes_killed.map(|planes| planes.total()),
                planes_killed_details: results.planes_killed,
                plane_kill_sources: results.plane_kill_sources,
                anti_air_damage: results.anti_air_damage,
                // The split is summed over the interactions map, so it is
                // unknown without one.
                anti_air_damage_details: results
                    .anti_air_damage
                    .and(results.fires_dealt)
                    .map(|_| AntiAirDamage::from_by_type(&results.anti_air_damage_by_type)),
                // The interactions map is exported only when the results
                // carried one, which is the same gate the counts above use.
                damage_interactions: match results.fires_dealt {
                    Some(_) => results
                        .damage_interactions
                        .iter()
                        .map(|(id, interaction)| (*id, DamageInteraction::from(interaction)))
                        .collect(),
                    None => HashMap::new(),
                },
            }),
            observed_results: Some(ObservedResults {
                damage: np.observed_results.damage,
                kills: np.observed_results.kills,
            }),
            skill_meta_info: Some(np.skill_info.clone()),
            time_lived_secs: np.time_lived_secs,
            relation: relation_to_string(np.relation),
            division_label: np.division_label.clone(),
            achievements: np
                .achievements
                .iter()
                .map(|a| ExportAchievement { name: a.display_name.clone(), count: a.count })
                .collect(),
            ribbons: np
                .ribbons
                .iter()
                .map(|r| ExportRibbon { name: r.name.clone(), display_name: r.display_name.clone(), count: r.count })
                .collect(),
            personal_rating: np.personal_rating.as_ref().map(|pr| pr.pr),
            personal_rating_category: np.personal_rating.as_ref().map(|pr| pr.category.name().to_string()),
        }
    }
}

#[derive(Clone, Serialize)]
pub struct ObservedResults {
    damage: u64,
    kills: i64,
}

#[derive(Clone, Serialize)]
pub struct ServerResults {
    xp: i64,
    raw_xp: i64,
    damage: u64,
    damage_details: Damage,
    damage_interactions: HashMap<AccountId, DamageInteraction>,
    hits_details: Hits,
    spotting_damage: u64,
    potential_damage: u64,
    potential_damage_details: PotentialDamage,
    received_damage: u64,
    received_damage_details: Damage,
    fires_dealt: u64,
    floods_dealt: u64,
    citadels_dealt: u64,
    crits_dealt: u64,
    distance_traveled: f64,
    kills: i64,
    /// Aircraft shot down, by the ship's anti-air or the player's own aircraft.
    /// This and the fields below are `None` for a build whose results do not
    /// carry them.
    planes_killed: Option<u64>,
    planes_killed_details: Option<PlanesKilled>,
    plane_kill_sources: Option<PlaneKillSources>,
    /// Damage the ship's anti-air dealt to aircraft.
    anti_air_damage: Option<u64>,
    anti_air_damage_details: Option<AntiAirDamage>,
}

#[derive(Clone, Serialize)]
pub struct Message {
    sender_db_id: AccountId,
    channel: ChatChannel,
    message: String,
}

impl Message {
    /// One chat message, or `None` when its sender cannot be named.
    ///
    /// A message whose relation was resolved from the arena metadata rather
    /// than from a player object carries no account to attribute it to, and
    /// the document has no way to say "somebody"; such a message is left out
    /// rather than panicking the parse it was read by.
    fn from_game_message(value: &GameMessage) -> Option<Self> {
        let message =
            if let Ok(decoded) = decode_html(value.message.as_str()) { decoded } else { value.message.clone() };
        Some(Self {
            sender_db_id: value.player.as_ref()?.initial_state().db_id(),
            channel: value.channel.clone(),
            message,
        })
    }
}

/// What an exported battle's file is called, without its extension.
///
/// Ship, map, scenario, mode and the time it was played, joined so a directory
/// of exports sorts and reads without opening any of them. Dots, colons and
/// spaces become dashes, because a file name carrying them is awkward on one
/// platform or another.
///
/// Names the file a battle is exported to.
pub fn exported_file_stem(
    meta: &wows_replays::ReplayMeta,
    metadata: &wowsunpack::game_params::provider::GameMetadataProvider,
) -> String {
    use wowsunpack::data::ResourceLoader;

    // Relation zero is the recording player, which is whose ship the export is
    // named after. A recording with none is a spectator's.
    let ship = meta
        .vehicles
        .iter()
        .find(|vehicle| vehicle.relation == 0)
        .and_then(|vehicle| metadata.param_localization_id(vehicle.shipId.raw().into()))
        .and_then(|id| metadata.localized_name_from_id(&wowsunpack::data::TranslationKey::new(id)))
        .unwrap_or_else(|| wt_translations::t!("ui-replay-spectator").into_owned());

    let parts = [
        ship,
        wowsunpack::game_params::translations::translate_map_name(&meta.mapName, metadata),
        wowsunpack::game_params::translations::translate_scenario(&meta.scenario, metadata),
        wowsunpack::game_params::translations::translate_game_mode(meta.gameType.as_deref().unwrap_or(""), metadata),
        meta.dateTime.clone(),
    ];
    parts.join("_").replace(['.', ':', ' '], "-")
}

#[cfg(test)]
mod tests {
    use wows_replay_insights::battle_report::ANTI_AIR_DAMAGE_DESCRIPTIONS;
    use wows_replay_insights::battle_report::CreditEarnings;
    use wows_replay_insights::battle_report::ExperienceEarnings;
    use wows_replay_insights::battle_report::OperatingCosts;
    use wows_replay_insights::battle_report::PremiumAccount;
    use wowsunpack::game_params::types::Credits;
    use wowsunpack::game_params::types::Doubloons;
    use wowsunpack::game_params::types::Experience;

    use super::*;

    /// A vehicle carrying only what `stripped` looks at; every other field is
    /// at its empty value, which the strip never reads.
    fn vehicle(is_enemy: bool, is_test_ship: bool, is_replay_perspective: bool) -> Vehicle {
        Vehicle {
            player: ExportPlayer {
                db_id: AccountId(1),
                realm: None,
                name: String::new(),
                clan: String::new(),
                clan_color_rgb: None,
                division_id: None,
                team_id: 0,
                is_replay_perspective,
            },
            index: String::new(),
            name: None,
            nation: String::new(),
            class: Species::Destroyer,
            tier: Some(10),
            is_test_ship,
            is_enemy,
            raw_config: None,
            translated_build: Some(TranslatedBuild {
                modernization_slots: Vec::new(),
                signals: Vec::new(),
                loadout: Vec::new(),
                abilities: Vec::new(),
                captain_skills: None,
            }),
            captain_id: None,
            server_results: None,
            observed_results: Some(ObservedResults { damage: 1, kills: 1 }),
            skill_meta_info: Some(SkillInfo { skill_points: 0, num_skills: 0, highest_tier: 0, num_tier_1_skills: 0 }),
            time_lived_secs: None,
            relation: String::new(),
            division_label: None,
            achievements: Vec::new(),
            ribbons: Vec::new(),
            personal_rating: None,
            personal_rating_category: None,
        }
    }

    fn document(vehicles: Vec<Vehicle>) -> Match {
        Match {
            vehicles,
            metadata: Metadata {
                map: String::new(),
                game_mode: String::new(),
                game_type: String::new(),
                match_group: String::new(),
                version: Version::default(),
                max_duration: 0,
                played_duration: None,
                extra_duration: None,
                timestamp: Timestamp::UNIX_EPOCH,
                battle_result: None,
            },
            game_chat: Vec::new(),
            economics: None,
        }
    }

    #[test]
    fn roster_join_preserves_ship_identity_after_reordering() {
        struct RawPlayer {
            entity_id: EntityId,
            ship: &'static str,
        }

        let players = [
            RawPlayer { entity_id: EntityId::from(10u32), ship: "Nueva Esparta" },
            RawPlayer { entity_id: EntityId::from(20u32), ship: "Hindenburg" },
        ];
        let players_by_entity_id = roster_by_entity_id(&players, |player| player.entity_id);
        let display_order = [EntityId::from(20u32), EntityId::from(10u32)];
        let exported_ships: Vec<_> =
            display_order.iter().map(|entity_id| players_by_entity_id[entity_id].ship).collect();

        assert_eq!(exported_ships, ["Hindenburg", "Nueva Esparta"]);
    }

    #[test]
    fn populate_personal_ratings_fills_missing_ratings_without_overwriting_existing() {
        let mut rated = vehicle(false, false, true);
        rated.personal_rating = Some(1200.0);
        rated.personal_rating_category = Some("Good".to_owned());
        let mut unrated = vehicle(true, false, false);
        unrated.player.db_id = AccountId(2);
        let mut match_data = document(vec![rated, unrated]);

        let late_first = PersonalRatingResult::new(2500.0);
        let late_second = PersonalRatingResult::new(1800.0);
        let late = HashMap::from([(AccountId(2), &late_second), (AccountId(1), &late_first)]);
        match_data.populate_personal_ratings(&late);

        assert_eq!(match_data.vehicles[0].personal_rating, Some(1200.0));
        assert_eq!(match_data.vehicles[0].personal_rating_category.as_deref(), Some("Good"));
        assert_eq!(match_data.vehicles[1].personal_rating, Some(1800.0));
        assert_eq!(match_data.vehicles[1].personal_rating_category.as_deref(), Some(late_second.category.name()));
    }

    #[test]
    fn an_ordinary_export_carries_no_enemy_build() {
        let stripped = document(vec![vehicle(true, false, false), vehicle(false, false, false)]).stripped();

        let enemy = stripped.vehicles.iter().find(|vehicle| vehicle.is_enemy).expect("the enemy is still listed");
        assert!(enemy.translated_build.is_none(), "an enemy build is stripped");
        assert!(enemy.skill_meta_info.is_none());

        let ally = stripped.vehicles.iter().find(|vehicle| !vehicle.is_enemy).expect("the ally is still listed");
        assert!(ally.translated_build.is_some(), "an ally keeps theirs");
    }

    /// The game hides test-ship results for everyone but the player flying
    /// one, and so does an ordinary export.
    #[test]
    fn a_test_ship_keeps_its_results_only_for_the_recording_player() {
        let stripped = document(vec![vehicle(false, true, false), vehicle(false, true, true)]).stripped();

        let other = &stripped.vehicles[0];
        assert!(other.observed_results.is_none(), "another player's test ship is stripped");

        let mine = &stripped.vehicles[1];
        assert!(mine.observed_results.is_some(), "my own test ship is not");
    }

    /// Each key the results split anti-air damage by reaches a field of its own.
    #[test]
    fn an_export_splits_anti_air_damage_by_every_key() {
        // Distinct powers of two, so a key read twice or left out changes the sum.
        let by_type: BTreeMap<String, u64> =
            ANTI_AIR_DAMAGE_DESCRIPTIONS.iter().enumerate().map(|(at, (key, _))| (key.to_string(), 1 << at)).collect();

        let json = serde_json::to_value(AntiAirDamage::from_by_type(&by_type)).expect("the split serializes");

        let mut parts: Vec<u64> =
            json.as_object().expect("an object").values().map(|part| part.as_u64().expect("a count")).collect();
        parts.sort_unstable();
        let mut listed: Vec<u64> = by_type.values().copied().collect();
        listed.sort_unstable();
        assert_eq!(parts, listed);
        assert_eq!(json["bombers_flak"], by_type["damage_bombers_bubble"]);
        assert_eq!(json["torpedo_bombers"], by_type["damage_tbombers_const"]);
    }

    #[test]
    fn stripping_drops_no_vehicle() {
        let full = document(vec![vehicle(true, false, false), vehicle(false, true, true)]);
        assert_eq!(full.clone().stripped().vehicles.len(), full.vehicles.len());
    }

    fn economics() -> Economics {
        Economics {
            premium: PremiumAccount::Warships,
            credits: Some(CreditEarnings {
                base: Credits::new(80_000),
                battle: Credits::new(120_000),
                bonuses: Credits::new(30_000),
                compensation: Credits::new(2_400),
                penalty: Credits::new(0),
                gross: Credits::new(152_400),
                costs: OperatingCosts {
                    service: Credits::new(150_000),
                    resupply: Credits::new(15_000),
                    camouflage: Credits::new(6_000),
                    signals: Credits::new(0),
                    economic_bonuses: Credits::new(0),
                    doubloons: Doubloons::new(0),
                },
            }),
            experience: Some(ExperienceEarnings {
                base: Experience::new(1_100),
                ship: Experience::new(2_420),
                free: Some(Experience::new(121)),
                commander: Some(Experience::new(2_420)),
            }),
        }
    }

    /// A stripped export still carries the recording player's economics, in
    /// the shape ShipBuilds.com reads.
    #[test]
    fn an_export_carries_the_recording_players_economics() {
        let exported = Match { economics: Some(economics()), ..document(Vec::new()) }.stripped();

        // Compared as values: map order differs between builds that enable serde_json's
        // `preserve_order` and builds that do not.
        let json = serde_json::to_value(&exported).expect("the export serializes");
        assert_eq!(json["economics"], serde_json::to_value(economics()).expect("the economics serialize"));
        assert_eq!(json["economics"]["credits"]["net"], -18600, "the derived net is written");
    }

    #[test]
    fn an_export_without_economics_omits_the_field() {
        let json = serde_json::to_value(document(Vec::new())).expect("the export serializes");

        assert!(json.get("economics").is_none());
    }
}

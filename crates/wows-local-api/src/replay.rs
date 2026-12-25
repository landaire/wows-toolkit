//! Indexed replays: `GET /api/v1/replays`, `GET /api/v1/replays/{arena_id}` and its `/results`.

use jiff::Timestamp;
use serde::Deserialize;
use serde::Serialize;
use serde_json::Value;
use wows_core::game_types::AccountId;
use wows_core::game_types::ArenaId;
use wows_core::game_types::EntityId;
use wows_core::game_types::GameParamId;
use wows_core::game_types::TeamId;

use crate::current_match::Build;
use crate::current_match::Relation;
use crate::current_match::SelfPlayer;
use crate::ship::ShipImages;
use crate::ship::ShipIndex;

/// The listing's query string.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReplayQuery {
    /// A query in the Search tab's syntax, such as `map:Ocean and outcome:win`. Every indexed
    /// replay when absent.
    #[serde(default, rename = "q")]
    pub query: Option<String>,
    #[serde(default)]
    pub sort: Option<ReplaySort>,
    #[serde(default)]
    pub order: Option<SortOrder>,
    #[serde(default)]
    pub offset: Option<u32>,
    #[serde(default)]
    pub limit: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReplaySort {
    Date,
    Map,
    Mode,
    Outcome,
    Damage,
    Kills,
    Pr,
    /// Match contribution.
    Mc,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SortOrder {
    Ascending,
    Descending,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ReplayPage {
    pub replays: Vec<ReplaySummary>,
    /// The `offset` of the next page. `None` on the last page.
    pub next_offset: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Win,
    Loss,
    Draw,
    Unknown,
}

/// One indexed match, as the player who recorded it saw it.
///
/// `map` and `game_mode` are the text the index stored, in the language the program was in when
/// the replay was indexed. The `_key` fields beside them are read from the replay file and are
/// `None` when it can no longer be read.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ReplaySummary {
    pub arena_id: ArenaId,
    pub played_at: Timestamp,
    pub build: Option<Build>,

    pub map: String,
    pub map_id: Option<String>,
    pub map_key: Option<String>,
    pub game_mode: String,
    pub game_mode_id: Option<i32>,
    pub scenario_id: Option<String>,
    pub game_mode_key: Option<String>,
    pub battle_type: String,
    pub match_group: String,

    pub outcome: Outcome,
    pub player_account_id: Option<AccountId>,
    /// The player who recorded the replay. Entity and team ids are `None`: the index keeps
    /// neither.
    pub self_player: SelfPlayer,
    pub ship: Option<ReplayShip>,
    pub survived: Option<bool>,
    pub damage: Option<u64>,
    pub kills: Option<i64>,
    pub personal_rating: Option<f64>,
    pub match_contribution: Option<f64>,
    /// `None` when the replay's results did not carry the recording player's credits or
    /// experience.
    pub economics: Option<ReplayEconomics>,
    /// Whether the server's battle results are in the replay.
    pub results_available: bool,
    pub replay_path: String,
}

/// The recording player's credits and experience for the battle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReplayEconomics {
    /// Base credits, before premium and bonuses. The credit fields are `None` when the battle
    /// paid no credits.
    pub base_credits: Option<u64>,
    /// Credits earned, before the battle cost.
    pub gross_credits: Option<u64>,
    /// Service, resupply, camouflage, signals and economic bonuses bought with credits.
    pub battle_cost: Option<u64>,
    /// Credits earned less the battle cost. Negative when the battle cost more than it earned.
    pub net_credits: Option<i64>,
    /// The experience fields are `None` when the results did not carry them.
    pub ship_xp: Option<u64>,
    /// `None` also when the battle paid no free experience.
    pub free_xp: Option<u64>,
}

/// A ship as the replay index recorded it. `name` is in the language of indexing.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReplayShip {
    pub id: GameParamId,
    pub index: Option<ShipIndex>,
    /// `None` until `index` is known.
    pub images: Option<ShipImages>,
    pub name: Option<String>,
    pub name_key: Option<String>,
}

/// One replay: its listing entry, what its file's header says, and every player.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ReplayDetail {
    #[serde(flatten)]
    pub summary: ReplaySummary,
    /// `None` when the replay file can no longer be read.
    pub header: Option<ReplayHeader>,
    pub players: Vec<ReplayPlayer>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReplayHeader {
    pub player_name: String,
    /// `major,minor,patch,build`, as the client writes it.
    pub client_version: String,
    /// The local time the game recorded, `dd.mm.yyyy hh:mm:ss`.
    pub date_time: String,
    /// The battle's time limit in seconds.
    pub duration_limit: u32,
    pub players_per_team: u32,
}

/// One player of an indexed match. Results are `None` when the replay holds none.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ReplayPlayer {
    pub account_id: AccountId,
    pub name: String,
    pub clan: Option<String>,
    pub realm: Option<String>,
    pub relation: Relation,
    /// Whether this is the player who recorded the replay, the one `relation` calls `self`.
    pub is_self: bool,
    pub division_id: Option<i64>,
    pub ship: ReplayPlayerShip,
    pub survived: Option<bool>,
    pub damage: Option<u64>,
    pub kills: Option<i64>,
    pub spotting_damage: Option<u64>,
    pub potential_damage: Option<u64>,
    pub damage_received: Option<u64>,
    /// Aircraft shot down, by the ship's anti-air or the player's own aircraft.
    pub planes_killed: Option<u64>,
    /// Damage the ship's anti-air dealt to aircraft.
    pub anti_air_damage: Option<u64>,
    pub personal_rating: Option<f64>,
    pub match_contribution: Option<f64>,
    pub disconnected: Option<bool>,
}

/// A roster ship as the index recorded it. `name` is in the language of indexing.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReplayPlayerShip {
    pub id: GameParamId,
    pub index: ShipIndex,
    pub images: ShipImages,
    pub name: String,
    pub name_key: String,
    pub class: String,
    pub nation: String,
    pub tier: u32,
    pub is_test_ship: bool,
}

/// A replay's results, in the document the program's JSON export writes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ReplayResults {
    pub arena_id: ArenaId,
    /// The build whose game data read the replay.
    pub build: Option<Build>,
    /// Whether the server's results are still to come, as for a battle that has only just ended.
    pub results_pending: bool,
    pub replay_path: String,
    /// The export document: `metadata`, `vehicles`, `game_chat` and, when the results carry
    /// them, the recording player's `economics`.
    pub export: Value,
    /// Translation keys and identifiers for the translated text in `export`, which keeps the
    /// export file's shape.
    pub keys: ResultKeys,
}

/// What `export`'s translated text was translated from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResultKeys {
    /// From the replay file's header. `None` when it can no longer be read.
    pub map_id: Option<String>,
    pub map_key: Option<String>,
    pub scenario_id: Option<String>,
    pub game_mode_key: Option<String>,
    /// One per entry of `export.vehicles`, in the same order.
    pub vehicles: Vec<VehicleKeys>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VehicleKeys {
    pub account_id: AccountId,
    pub entity_id: EntityId,
    pub team_id: TeamId,
    pub is_self: bool,
    pub ship_id: GameParamId,
    pub ship_index: ShipIndex,
    pub ship_images: ShipImages,
    pub ship_name_key: String,
    /// The ship class as GameParams names it, such as `Battleship`.
    pub class: String,
    pub class_key: String,
    /// In the order of the vehicle's `achievements`.
    pub achievements: Vec<AwardKey>,
    /// In the order of the vehicle's `ribbons`.
    pub ribbons: Vec<AwardKey>,
}

/// An achievement or ribbon: its identifier and the key of its name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AwardKey {
    /// The GameParams name of an achievement, or the ribbon's name, such as `RIBBON_MAIN_CALIBER`.
    pub id: String,
    pub name_key: String,
    pub description_key: String,
}

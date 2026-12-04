//! The match in progress, or the last one observed, as `GET /api/v1/current-match` and the
//! WebSocket feed report it.

use jiff::Timestamp;
use serde::Deserialize;
use serde::Serialize;
use wows_core::game_types::AccountId;
use wows_core::game_types::ArenaId;
use wows_core::game_types::EntityId;
use wows_core::game_types::GameParamId;
use wows_core::game_types::TeamId;

use crate::ship::ShipImages;
use crate::ship::ShipIndex;

/// Identifies one observed match: the second its battle started, as Unix time. Arena ids are
/// learned only once the game has written the roster, so they cannot identify a match from its
/// first message.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct MatchId(i64);

impl MatchId {
    pub const fn new(started_second: i64) -> Self {
        Self(started_second)
    }

    pub const fn raw(self) -> i64 {
        self.0
    }
}

/// A game client build number, such as `13699633`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Build(u32);

impl Build {
    pub const fn new(number: u32) -> Self {
        Self(number)
    }

    pub const fn number(self) -> u32 {
        self.0
    }
}

/// The match. Translated text is in `language`, each beside the game translation key it came from.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CurrentMatch {
    pub match_id: MatchId,
    /// The player running the game, also listed in `friendly` with `is_self` set. `None` only
    /// for a roster that names no such player.
    pub self_player: Option<SelfPlayer>,
    pub started_at: Timestamp,
    /// Whether the game is in this battle now. A finished match stays reported until the next
    /// one starts.
    pub in_progress: bool,
    /// `None` until the game has written the roster to the replay file.
    pub arena_id: Option<ArenaId>,
    /// `None` when the client version names no build.
    pub build: Option<Build>,
    /// The language of the translated text. `None` while no game data is loaded.
    pub language: Option<String>,

    /// The map's resource name, such as `spaces/16_OC_bees_to_honey`.
    pub map_id: String,
    pub map: Option<String>,
    pub map_key: String,
    /// The scenario's resource name, such as `Domination`.
    pub scenario_id: String,
    pub scenario: Option<String>,
    pub scenario_key: String,
    /// The battle type as the game names it, such as `RandomBattle`.
    pub battle_type: Option<String>,
    pub match_group: Option<String>,
    /// Whether personal rating applies to this battle type. Ratings are absent where it does not.
    pub rated: bool,

    /// Whether ships are resolved against game data. Ship fields other than the id are absent
    /// until they are.
    pub game_data_loaded: bool,
    pub stats: StatsStatus,
    pub friendly: Team,
    pub enemy: Team,
}

/// Where the statistics lookup for the match has got to.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum StatsStatus {
    /// The roster has not been read yet.
    Idle,
    /// Waiting for the game to write the roster to the replay file.
    Scanning,
    /// The roster is read; the program looks statistics up only while its Current Match view is
    /// shown.
    Held,
    Fetching,
    Ready,
    Failed {
        reason: String,
    },
}

/// One side of the match, ordered as the Current Match view orders it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Team {
    /// Over the players with an overall win rate. `None` when none has one.
    pub average_win_rate: Option<f64>,
    /// Over the players with a rating, in a rated battle.
    pub average_personal_rating: Option<f64>,
    pub players: Vec<Player>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Relation {
    /// The player running the game, or the one who recorded the replay.
    #[serde(rename = "self")]
    SelfPlayer,
    Ally,
    Enemy,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Player {
    pub name: String,
    pub relation: Relation,
    /// Whether this is the player running the game, the one `relation` calls `self`.
    pub is_self: bool,
    pub ship: ShipRef,

    /// Fields read from the replay's roster: `None` until the game has written it, and for bots.
    pub account_id: Option<AccountId>,
    pub entity_id: Option<EntityId>,
    pub team_id: Option<TeamId>,
    /// Players sharing one are in a division together.
    pub division_id: Option<i64>,
    pub realm: Option<String>,
    pub clan: Option<Clan>,
    pub is_bot: Option<bool>,

    /// The account the replay index has seen under this name before. `None` for a player never
    /// met.
    pub met_before: Option<AccountId>,
    /// Twitch chat logins whose names resemble the player's and who chatted around the battle.
    pub twitch_candidates: Vec<TwitchCandidate>,
    /// The earlier battles in which the player was matched to a Twitch chat login, not counting
    /// this one. `None` for a player never matched, for bots, for yourself, and until the player's
    /// account is known.
    pub twitch_history: Option<TwitchHistory>,
    /// `None` until the lookup is ready, and for a player the service has nothing on.
    pub stats: Option<PlayerStats>,
}

/// Who "self" is in a match: the player running the game, or the one who recorded a replay.
/// Fields are `None` until known.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelfPlayer {
    pub name: Option<String>,
    pub account_id: Option<AccountId>,
    pub entity_id: Option<EntityId>,
    pub team_id: Option<TeamId>,
    pub ship: Option<SelfShip>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelfShip {
    pub id: GameParamId,
    /// The GameParams index, such as `PJSB018`. `None` until it is known.
    pub index: Option<ShipIndex>,
    /// `None` until `index` is known.
    pub images: Option<ShipImages>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Clan {
    /// `None` in replays that do not carry it.
    pub id: Option<i64>,
    pub tag: String,
    /// `0xRRGGBB`. `None` when the server sent none.
    pub color: Option<u32>,
}

/// A ship as one roster entry names it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShipRef {
    pub id: GameParamId,
    /// The GameParams index, such as `PJSB018`. `None` until game data is loaded.
    pub index: Option<ShipIndex>,
    /// `None` until `index` is known.
    pub images: Option<ShipImages>,
    pub name: Option<String>,
    pub name_key: Option<String>,
    pub tier: Option<u32>,
    /// The ship class as GameParams names it, such as `Battleship`.
    pub class: Option<String>,
    pub class_name: Option<String>,
    pub class_name_key: Option<String>,
    /// The nation as GameParams names it, such as `Japan`.
    pub nation: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TwitchCandidate {
    pub login: String,
    /// Minutes relative to the battle's start at which the login chatted.
    pub minutes: Vec<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TwitchHistory {
    /// Sorted and distinct. Never empty.
    pub logins: Vec<String>,
    /// How many battles a login matched in.
    pub battles: usize,
    /// When the latest of those battles started.
    pub last_seen: Timestamp,
}

/// One player's career figures from the statistics service.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlayerStats {
    /// `ok`, `hidden` or `unavailable`, as the service reports it.
    pub status: String,
    pub battles: Option<i64>,
    pub win_rate: Option<f64>,
    pub average_damage: Option<i64>,
    /// `None` in a battle type rating does not apply to.
    pub personal_rating: Option<f64>,
    pub ship_battles: Option<i64>,
    pub ship_win_rate: Option<f64>,
    pub ship_average_damage: Option<i64>,
    pub ship_personal_rating: Option<f64>,
}

use std::time::Duration;

use crate::packet2::EntityMethodPacket;
use crate::packet2::Packet;
use crate::packet2::PacketType;
use crate::types::AccountId;
use crate::types::AngularVelocity;
use crate::types::AvatarId;
use crate::types::Direction;
use crate::types::EntityId;
use crate::types::GameParamId;
use crate::types::GunBits;
use crate::types::NormalizedPos;
use crate::types::PlaneId;
use crate::types::PlayerId;
use crate::types::ShotId;
use crate::types::Vec3;
use crate::types::Velocity;
use crate::types::WorldPos;
use crate::types::WorldPos2D;
use kinded::Kinded;
use pickled::Value;
use serde::Deserialize;
use serde::Serialize;
use std::collections::BTreeSet;
use std::collections::HashMap;
use std::convert::TryInto;
use std::iter::FromIterator;
use tracing::error;
use wowsunpack::data::Version;
use wowsunpack::game_constants::DEFAULT_BATTLE_CONSTANTS;
use wowsunpack::game_constants::DEFAULT_COMMON_CONSTANTS;
use wowsunpack::game_constants::DEFAULT_SHIPS_CONSTANTS;
use wowsunpack::game_params::convert::pickle_to_json;
use wowsunpack::game_params::types::BigWorldDistance;
use wowsunpack::game_params::types::Radians;
use wowsunpack::game_params::types::Seconds;
use wowsunpack::game_params::types::WorldDistance;
use wowsunpack::game_types::DamageStatCategory;
use wowsunpack::game_types::DamageStatWeapon;
use wowsunpack::game_types::WeaponType;
use wowsunpack::rpc::typedefs::ArgValue;
use wowsunpack::unpack_rpc_args;

use super::super::analyzer::Analyzer;

pub struct DecoderBuilder<'a> {
    silent: bool,
    no_meta: bool,
    path: Option<String>,
    game_constants: Option<&'a crate::game_constants::GameConstants>,
}

impl<'a> DecoderBuilder<'a> {
    pub fn new(silent: bool, no_meta: bool, output: Option<&str>) -> Self {
        Self { silent, no_meta, path: output.map(|s| s.to_string()), game_constants: None }
    }

    /// Override the game constants used for decoding (consumable IDs, battle stages, etc.).
    pub fn game_constants(mut self, gc: &'a crate::game_constants::GameConstants) -> Self {
        self.game_constants = Some(gc);
        self
    }

    pub fn build(self, meta: &crate::ReplayMeta) -> Box<dyn Analyzer + 'a> {
        let version = Version::from_client_exe(&meta.clientVersionFromExe);
        let gc: &'a crate::game_constants::GameConstants =
            self.game_constants.unwrap_or(&*crate::game_constants::DEFAULT_GAME_CONSTANTS);
        let mut decoder = Decoder {
            silent: self.silent,
            output: self
                .path
                .as_ref()
                .map(|path| Box::new(std::fs::File::create(path).unwrap()) as Box<dyn std::io::Write>),
            packet_decoder: PacketDecoder::builder()
                .version(version)
                .battle_constants(gc.battle())
                .common_constants(gc.common())
                .ships_constants(gc.ships())
                .player_member_map(gc.player_num_member_map())
                .bot_member_map(gc.bot_num_member_map())
                .build(),
        };
        if !self.no_meta {
            decoder.write(&serde_json::to_string(&meta).unwrap());
        }
        Box::new(decoder)
    }
}
// Types that are also re-exported from the parent module (decoder/mod.rs).
// Imported here (non-pub) for internal use within this file.
use wowsunpack::game_types::CameraMode;
use wowsunpack::game_types::CollisionType;
use wowsunpack::game_types::Consumable;
use wowsunpack::game_types::ConsumableUsageParams;
use wowsunpack::game_types::DeathCause;
use wowsunpack::game_types::FinishType;
use wowsunpack::game_types::Ribbon;
use wowsunpack::game_types::ShellHitType;
use wowsunpack::game_types::VoiceLine;
use wowsunpack::recognized::Recognized;

/// Properties only present for human players (not bots)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HumanPlayerProperties {
    /// Their avatar entity ID in the game
    pub(crate) avatar_id: AvatarId,
    /// Division ID
    pub(crate) prebattle_id: i64,
    /// Has the client loaded into the game
    pub(crate) is_client_loaded: bool,
    /// Is the client connected into the game
    pub(crate) is_connected: bool,
}

/// Contains the information describing a player
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlayerStateData {
    /// The username of this player
    pub(crate) username: String,
    /// The player's clan
    pub(crate) clan: String,
    /// The player's clan DB id. `None` for a player outside any clan.
    pub(crate) clan_id: Option<i64>,
    /// The color of the player's clan tag as an RGB integer
    pub(crate) clan_color: i64,
    /// The player's DB ID (unique player ID)
    pub(crate) db_id: AccountId,
    /// The realm this player belongs to
    pub(crate) realm: Option<String>,
    /// The game's per-battle player id (`id` in the client's player data)
    pub(crate) player_id: Option<PlayerId>,
    /// This player's entity created by a CreateEntity packet
    pub(crate) entity_id: EntityId,
    /// The ship's GameParam id; its roster field changed in 15.9.
    #[serde(skip_deserializing)]
    ship_params_id: Option<GameParamId>,
    /// Which team they're on.
    pub(crate) team_id: i64,
    /// Their starting health
    pub(crate) max_health: Option<i64>,
    /// ????
    pub(crate) is_abuser: bool,
    /// Has hidden stats
    pub(crate) is_hidden: bool,
    /// Is this player a bot (AI-controlled)
    pub(crate) is_bot: bool,
    /// Properties only present for human players
    pub(crate) human_properties: Option<HumanPlayerProperties>,

    /// This is a raw dump (with the values converted to strings) of every key for the player.
    // TODO: Replace String with the actual pickle value (which is cleanly serializable)
    #[serde(skip_deserializing)]
    pub(crate) raw: HashMap<i64, String>,
    #[serde(skip_deserializing)]
    pub(crate) raw_with_names: HashMap<&'static str, serde_json::Value>,
}

impl PlayerStateData {
    // Key string constants for player data fields
    pub(crate) const KEY_ACCOUNT_DBID: &'static str = "accountDBID";
    pub(crate) const KEY_ANTI_ABUSE_ENABLED: &'static str = "antiAbuseEnabled";
    pub(crate) const KEY_AVATAR_ID: &'static str = "avatarId";
    pub(crate) const KEY_CAMOUFLAGE_INFO: &'static str = "camouflageInfo";
    pub(crate) const KEY_CLAN_COLOR: &'static str = "clanColor";
    pub(crate) const KEY_CLAN_ID: &'static str = "clanID";
    pub(crate) const KEY_CLAN_TAG: &'static str = "clanTag";
    pub(crate) const KEY_CREW_CONFIG_DUMP: &'static str = "crewConfigDump";
    pub(crate) const KEY_CREW_PARAMS: &'static str = "crewParams";
    pub(crate) const KEY_DOG_TAG: &'static str = "dogTag";
    pub(crate) const KEY_FRAGS_COUNT: &'static str = "fragsCount";
    pub(crate) const KEY_FRIENDLY_FIRE_ENABLED: &'static str = "friendlyFireEnabled";
    pub const KEY_ID: &'static str = "id";
    pub(crate) const KEY_INVITATIONS_ENABLED: &'static str = "invitationsEnabled";
    pub(crate) const KEY_IS_ABUSER: &'static str = "isAbuser";
    pub(crate) const KEY_IS_ALIVE: &'static str = "isAlive";
    pub(crate) const KEY_IS_BOT: &'static str = "isBot";
    pub(crate) const KEY_IS_CLIENT_LOADED: &'static str = "isClientLoaded";
    pub(crate) const KEY_IS_CONNECTED: &'static str = "isConnected";
    pub(crate) const KEY_IS_HIDDEN: &'static str = "isHidden";
    pub(crate) const KEY_IS_LEAVER: &'static str = "isLeaver";
    pub(crate) const KEY_IS_PRE_BATTLE_OWNER: &'static str = "isPreBattleOwner";
    pub(crate) const KEY_IS_T_SHOOTER: &'static str = "isTShooter";
    pub(crate) const KEY_KEY_TARGET_MARKERS: &'static str = "keyTargetMarkers";
    pub(crate) const KEY_KILLED_BUILDINGS_COUNT: &'static str = "killedBuildingsCount";
    pub(crate) const KEY_MAX_HEALTH: &'static str = "maxHealth";
    pub(crate) const KEY_NAME: &'static str = "name";
    pub(crate) const KEY_PLAYER_MODE: &'static str = "playerMode";
    pub(crate) const KEY_PRE_BATTLE_ID_ON_START: &'static str = "preBattleIdOnStart";
    pub(crate) const KEY_PRE_BATTLE_SIGN: &'static str = "preBattleSign";
    pub(crate) const KEY_PREBATTLE_ID: &'static str = "prebattleId";
    pub(crate) const KEY_REALM: &'static str = "realm";
    pub(crate) const KEY_SHIP_COMPONENTS: &'static str = "shipComponents";
    pub(crate) const KEY_SHIP_CONFIG_DUMP: &'static str = "shipConfigDump";
    pub(crate) const KEY_SHIP_FRAGS: &'static str = "shipFrags";
    pub(crate) const KEY_SHIP_ID: &'static str = "shipId";
    pub(crate) const KEY_SHIP_PARAMS_ID: &'static str = "shipParamsId";
    pub(crate) const KEY_SKIN_ID: &'static str = "skinId";
    pub(crate) const KEY_TEAM_ID: &'static str = "teamId";
    pub(crate) const KEY_TTK_STATUS: &'static str = "ttkStatus";

    fn convert_raw_dict(values: &HashMap<i64, Value>, version: &Version, is_bot: bool) -> HashMap<&'static str, Value> {
        Self::convert_raw_dict_with_member_map(values, version, is_bot, None)
    }

    fn convert_raw_dict_with_member_map(
        values: &HashMap<i64, Value>,
        version: &Version,
        is_bot: bool,
        member_map: Option<&HashMap<String, i64>>,
    ) -> HashMap<&'static str, Value> {
        let mut keys = if is_bot { Self::bot_key_map(version) } else { Self::player_key_map(version) };
        if let Some(member_map) = member_map {
            for name in keys.keys().copied().collect::<Vec<_>>() {
                if let Some(index) = member_map.get(name) {
                    keys.insert(name, *index);
                }
            }
        }

        let mut raw_with_names = HashMap::new();
        for (k, v) in values.iter() {
            if let Some(name) = keys.iter().find_map(|(name, idx)| if *idx == *k { Some(*name) } else { None }) {
                raw_with_names.insert(name, v.clone());
            }
        }

        raw_with_names
    }

    /// Roster fields are indexed by the sorted position of their names: the
    /// client serializes the dict via `enumerate(sorted(...))`.
    fn sorted_key_map(mut fields: Vec<&'static str>) -> HashMap<&'static str, i64> {
        fields.sort_unstable();
        fields.into_iter().zip(0..).collect()
    }

    fn player_key_map(version: &Version) -> HashMap<&'static str, i64> {
        // 15.9 adds shipFrags to vehicle data, shifting later roster fields.
        if version.is_at_least(&Version::from_client_exe("15,9,0,0")) {
            let mut fields = vec![
                Self::KEY_ACCOUNT_DBID,
                Self::KEY_ANTI_ABUSE_ENABLED,
                Self::KEY_AVATAR_ID,
                Self::KEY_CAMOUFLAGE_INFO,
                Self::KEY_CLAN_COLOR,
                Self::KEY_CLAN_ID,
                Self::KEY_CLAN_TAG,
                Self::KEY_CREW_PARAMS,
                Self::KEY_DOG_TAG,
                Self::KEY_FRAGS_COUNT,
                Self::KEY_FRIENDLY_FIRE_ENABLED,
                Self::KEY_ID,
                Self::KEY_INVITATIONS_ENABLED,
                Self::KEY_IS_ABUSER,
                Self::KEY_IS_ALIVE,
                Self::KEY_IS_BOT,
                Self::KEY_IS_CLIENT_LOADED,
                Self::KEY_IS_CONNECTED,
                Self::KEY_IS_HIDDEN,
                Self::KEY_IS_LEAVER,
                Self::KEY_IS_PRE_BATTLE_OWNER,
                Self::KEY_IS_T_SHOOTER,
                Self::KEY_KEY_TARGET_MARKERS,
                Self::KEY_KILLED_BUILDINGS_COUNT,
                Self::KEY_MAX_HEALTH,
                Self::KEY_NAME,
                Self::KEY_PLAYER_MODE,
                Self::KEY_PRE_BATTLE_ID_ON_START,
                Self::KEY_PRE_BATTLE_SIGN,
                Self::KEY_PREBATTLE_ID,
                Self::KEY_REALM,
                Self::KEY_SHIP_COMPONENTS,
                Self::KEY_SHIP_CONFIG_DUMP,
                Self::KEY_SHIP_FRAGS,
                Self::KEY_SHIP_ID,
                Self::KEY_SHIP_PARAMS_ID,
                Self::KEY_SKIN_ID,
                Self::KEY_TEAM_ID,
                Self::KEY_TTK_STATUS,
            ];
            // 15.10 adds crewConfigDump, shifting every field after clanTag.
            if version.is_at_least(&Version::from_client_exe("15,10,0,0")) {
                fields.push(Self::KEY_CREW_CONFIG_DUMP);
            }
            Self::sorted_key_map(fields)
        } else if version.is_at_least(&Version::from_client_exe("0,11,11,0")) {
            // This 38-field layout is stable from 0.11.11 through 15.8.
            let mut h = HashMap::new();
            h.insert(Self::KEY_ACCOUNT_DBID, 0);
            h.insert(Self::KEY_ANTI_ABUSE_ENABLED, 1);
            h.insert(Self::KEY_AVATAR_ID, 2);
            h.insert(Self::KEY_CAMOUFLAGE_INFO, 3);
            h.insert(Self::KEY_CLAN_COLOR, 4);
            h.insert(Self::KEY_CLAN_ID, 5);
            h.insert(Self::KEY_CLAN_TAG, 6);
            h.insert(Self::KEY_CREW_PARAMS, 7);
            h.insert(Self::KEY_DOG_TAG, 8);
            h.insert(Self::KEY_FRAGS_COUNT, 9);
            h.insert(Self::KEY_FRIENDLY_FIRE_ENABLED, 10);
            h.insert(Self::KEY_ID, 11);
            h.insert(Self::KEY_INVITATIONS_ENABLED, 12);
            h.insert(Self::KEY_IS_ABUSER, 13);
            h.insert(Self::KEY_IS_ALIVE, 14);
            h.insert(Self::KEY_IS_BOT, 15);
            h.insert(Self::KEY_IS_CLIENT_LOADED, 16);
            h.insert(Self::KEY_IS_CONNECTED, 17);
            h.insert(Self::KEY_IS_HIDDEN, 18);
            h.insert(Self::KEY_IS_LEAVER, 19);
            h.insert(Self::KEY_IS_PRE_BATTLE_OWNER, 20);
            h.insert(Self::KEY_IS_T_SHOOTER, 21);
            h.insert(Self::KEY_KEY_TARGET_MARKERS, 22);
            h.insert(Self::KEY_KILLED_BUILDINGS_COUNT, 23);
            h.insert(Self::KEY_MAX_HEALTH, 24);
            h.insert(Self::KEY_NAME, 25);
            h.insert(Self::KEY_PLAYER_MODE, 26);
            h.insert(Self::KEY_PRE_BATTLE_ID_ON_START, 27);
            h.insert(Self::KEY_PRE_BATTLE_SIGN, 28);
            h.insert(Self::KEY_PREBATTLE_ID, 29);
            h.insert(Self::KEY_REALM, 30);
            h.insert(Self::KEY_SHIP_COMPONENTS, 31);
            h.insert(Self::KEY_SHIP_CONFIG_DUMP, 32);
            h.insert(Self::KEY_SHIP_ID, 33);
            h.insert(Self::KEY_SHIP_PARAMS_ID, 34);
            h.insert(Self::KEY_SKIN_ID, 35);
            h.insert(Self::KEY_TEAM_ID, 36);
            h.insert(Self::KEY_TTK_STATUS, 37);
            h
        } else if version.is_at_least(&Version::from_client_exe("0,10,9,0")) {
            // 0.10.9-0.11.10 (37 fields): 0.10.7 layout plus antiAbuseEnabled(1) and
            // shipComponents(30); still predates keyTargetMarkers. Verified against
            // real replays across this range.
            let mut h = HashMap::new();
            h.insert(Self::KEY_ACCOUNT_DBID, 0);
            h.insert(Self::KEY_ANTI_ABUSE_ENABLED, 1);
            h.insert(Self::KEY_AVATAR_ID, 2);
            h.insert(Self::KEY_CAMOUFLAGE_INFO, 3);
            h.insert(Self::KEY_CLAN_COLOR, 4);
            h.insert(Self::KEY_CLAN_ID, 5);
            h.insert(Self::KEY_CLAN_TAG, 6);
            h.insert(Self::KEY_CREW_PARAMS, 7);
            h.insert(Self::KEY_DOG_TAG, 8);
            h.insert(Self::KEY_FRAGS_COUNT, 9);
            h.insert(Self::KEY_FRIENDLY_FIRE_ENABLED, 10);
            h.insert(Self::KEY_ID, 11);
            h.insert(Self::KEY_INVITATIONS_ENABLED, 12);
            h.insert(Self::KEY_IS_ABUSER, 13);
            h.insert(Self::KEY_IS_ALIVE, 14);
            h.insert(Self::KEY_IS_BOT, 15);
            h.insert(Self::KEY_IS_CLIENT_LOADED, 16);
            h.insert(Self::KEY_IS_CONNECTED, 17);
            h.insert(Self::KEY_IS_HIDDEN, 18);
            h.insert(Self::KEY_IS_LEAVER, 19);
            h.insert(Self::KEY_IS_PRE_BATTLE_OWNER, 20);
            h.insert(Self::KEY_IS_T_SHOOTER, 21);
            h.insert(Self::KEY_KILLED_BUILDINGS_COUNT, 22);
            h.insert(Self::KEY_MAX_HEALTH, 23);
            h.insert(Self::KEY_NAME, 24);
            h.insert(Self::KEY_PLAYER_MODE, 25);
            h.insert(Self::KEY_PRE_BATTLE_ID_ON_START, 26);
            h.insert(Self::KEY_PRE_BATTLE_SIGN, 27);
            h.insert(Self::KEY_PREBATTLE_ID, 28);
            h.insert(Self::KEY_REALM, 29);
            h.insert(Self::KEY_SHIP_COMPONENTS, 30);
            h.insert(Self::KEY_SHIP_CONFIG_DUMP, 31);
            h.insert(Self::KEY_SHIP_ID, 32);
            h.insert(Self::KEY_SHIP_PARAMS_ID, 33);
            h.insert(Self::KEY_SKIN_ID, 34);
            h.insert(Self::KEY_TEAM_ID, 35);
            h.insert(Self::KEY_TTK_STATUS, 36);
            h
        } else if version.is_at_least(&Version::from_client_exe("0,10,7,0")) {
            // 0.10.7-0.10.8 (35 fields): pre-0.10.7 layout plus isClientLoaded(15);
            // still predates antiAbuseEnabled, keyTargetMarkers and shipConfigDump.
            // Verified against a real 0.10.7 replay; the field count is what places
            // shipComponents at 29, since the modern 38-field set minus those three
            // absentees leaves exactly these 35.
            let mut h = HashMap::new();
            h.insert(Self::KEY_ACCOUNT_DBID, 0);
            h.insert(Self::KEY_AVATAR_ID, 1);
            h.insert(Self::KEY_CAMOUFLAGE_INFO, 2);
            h.insert(Self::KEY_CLAN_COLOR, 3);
            h.insert(Self::KEY_CLAN_ID, 4);
            h.insert(Self::KEY_CLAN_TAG, 5);
            h.insert(Self::KEY_CREW_PARAMS, 6);
            h.insert(Self::KEY_DOG_TAG, 7);
            h.insert(Self::KEY_FRAGS_COUNT, 8);
            h.insert(Self::KEY_FRIENDLY_FIRE_ENABLED, 9);
            h.insert(Self::KEY_ID, 10);
            h.insert(Self::KEY_INVITATIONS_ENABLED, 11);
            h.insert(Self::KEY_IS_ABUSER, 12);
            h.insert(Self::KEY_IS_ALIVE, 13);
            h.insert(Self::KEY_IS_BOT, 14);
            h.insert(Self::KEY_IS_CLIENT_LOADED, 15);
            h.insert(Self::KEY_IS_CONNECTED, 16);
            h.insert(Self::KEY_IS_HIDDEN, 17);
            h.insert(Self::KEY_IS_LEAVER, 18);
            h.insert(Self::KEY_IS_PRE_BATTLE_OWNER, 19);
            h.insert(Self::KEY_IS_T_SHOOTER, 20);
            h.insert(Self::KEY_KILLED_BUILDINGS_COUNT, 21);
            h.insert(Self::KEY_MAX_HEALTH, 22);
            h.insert(Self::KEY_NAME, 23);
            h.insert(Self::KEY_PLAYER_MODE, 24);
            h.insert(Self::KEY_PRE_BATTLE_ID_ON_START, 25);
            h.insert(Self::KEY_PRE_BATTLE_SIGN, 26);
            h.insert(Self::KEY_PREBATTLE_ID, 27);
            h.insert(Self::KEY_REALM, 28);
            h.insert(Self::KEY_SHIP_COMPONENTS, 29);
            h.insert(Self::KEY_SHIP_ID, 30);
            h.insert(Self::KEY_SHIP_PARAMS_ID, 31);
            h.insert(Self::KEY_SKIN_ID, 32);
            h.insert(Self::KEY_TEAM_ID, 33);
            h.insert(Self::KEY_TTK_STATUS, 34);
            h
        } else {
            // Pre-0.10.7 layout (34 fields, indices 0-33), recovered from a 0.9.10
            // replay's player FixedDict. BigWorld FixedDict keys are alphabetically
            // ordered, so the index is the field's alphabetical position over the
            // fields that existed then -- this era predates isClientLoaded,
            // antiAbuseEnabled, keyTargetMarkers and shipConfigDump. Mapping the full
            // set (not just the 8 fields older code needed) is what lets old replays
            // resolve connection state and ship modules instead of defaulting to
            // disconnected/empty. Without the dump, a build is only recoverable from
            // the shipComponents module variants plus a spotted ship's `shipConfig`.
            let mut h = HashMap::new();
            h.insert(Self::KEY_ACCOUNT_DBID, 0);
            h.insert(Self::KEY_AVATAR_ID, 1);
            h.insert(Self::KEY_CAMOUFLAGE_INFO, 2);
            h.insert(Self::KEY_CLAN_COLOR, 3);
            h.insert(Self::KEY_CLAN_ID, 4);
            h.insert(Self::KEY_CLAN_TAG, 5);
            h.insert(Self::KEY_CREW_PARAMS, 6);
            h.insert(Self::KEY_DOG_TAG, 7);
            h.insert(Self::KEY_FRAGS_COUNT, 8);
            h.insert(Self::KEY_FRIENDLY_FIRE_ENABLED, 9);
            h.insert(Self::KEY_ID, 10);
            h.insert(Self::KEY_INVITATIONS_ENABLED, 11);
            h.insert(Self::KEY_IS_ABUSER, 12);
            h.insert(Self::KEY_IS_ALIVE, 13);
            h.insert(Self::KEY_IS_BOT, 14);
            h.insert(Self::KEY_IS_CONNECTED, 15);
            h.insert(Self::KEY_IS_HIDDEN, 16);
            h.insert(Self::KEY_IS_LEAVER, 17);
            h.insert(Self::KEY_IS_PRE_BATTLE_OWNER, 18);
            h.insert(Self::KEY_IS_T_SHOOTER, 19);
            h.insert(Self::KEY_KILLED_BUILDINGS_COUNT, 20);
            h.insert(Self::KEY_MAX_HEALTH, 21);
            h.insert(Self::KEY_NAME, 22);
            h.insert(Self::KEY_PLAYER_MODE, 23);
            h.insert(Self::KEY_PRE_BATTLE_ID_ON_START, 24);
            h.insert(Self::KEY_PRE_BATTLE_SIGN, 25);
            h.insert(Self::KEY_PREBATTLE_ID, 26);
            h.insert(Self::KEY_REALM, 27);
            h.insert(Self::KEY_SHIP_COMPONENTS, 28);
            h.insert(Self::KEY_SHIP_ID, 29);
            h.insert(Self::KEY_SHIP_PARAMS_ID, 30);
            h.insert(Self::KEY_SKIN_ID, 31);
            h.insert(Self::KEY_TEAM_ID, 32);
            h.insert(Self::KEY_TTK_STATUS, 33);
            h
        }
    }

    /// Bot key mapping — bots have a different (smaller) set of fields with different indices.
    fn bot_key_map(version: &Version) -> HashMap<&'static str, i64> {
        if version.is_at_least(&Version::from_client_exe("0,12,8,0")) {
            let mut fields = vec![
                Self::KEY_ACCOUNT_DBID,
                Self::KEY_ANTI_ABUSE_ENABLED,
                Self::KEY_CAMOUFLAGE_INFO,
                Self::KEY_CLAN_COLOR,
                Self::KEY_CLAN_ID,
                Self::KEY_CLAN_TAG,
                Self::KEY_CREW_PARAMS,
                Self::KEY_DOG_TAG,
                Self::KEY_FRAGS_COUNT,
                Self::KEY_FRIENDLY_FIRE_ENABLED,
                Self::KEY_ID,
                Self::KEY_IS_ABUSER,
                Self::KEY_IS_ALIVE,
                Self::KEY_IS_BOT,
                Self::KEY_IS_HIDDEN,
                Self::KEY_IS_T_SHOOTER,
                Self::KEY_KEY_TARGET_MARKERS,
                Self::KEY_KILLED_BUILDINGS_COUNT,
                Self::KEY_MAX_HEALTH,
                Self::KEY_NAME,
                Self::KEY_REALM,
                Self::KEY_SHIP_COMPONENTS,
                Self::KEY_SHIP_CONFIG_DUMP,
                Self::KEY_SHIP_ID,
                Self::KEY_SHIP_PARAMS_ID,
                Self::KEY_SKIN_ID,
                Self::KEY_TEAM_ID,
                Self::KEY_TTK_STATUS,
            ];
            // 15.9 adds shipFrags and 15.10 adds crewConfigDump, as for players.
            if version.is_at_least(&Version::from_client_exe("15,9,0,0")) {
                fields.push(Self::KEY_SHIP_FRAGS);
            }
            if version.is_at_least(&Version::from_client_exe("15,10,0,0")) {
                fields.push(Self::KEY_CREW_CONFIG_DUMP);
            }
            Self::sorted_key_map(fields)
        } else {
            // For older versions, bots weren't separately tracked or had
            // the same layout as players. Fall back to player key map.
            Self::player_key_map(version)
        }
    }

    /// `None` when the record lacks a ship entity or team, which every roster
    /// layout carries; without them the player cannot be placed in the battle.
    pub(crate) fn from_pickle(
        value: &pickled::Value,
        version: &Version,
        is_bot: bool,
        player_member_map: Option<&HashMap<String, i64>>,
        bot_member_map: Option<&HashMap<String, i64>>,
    ) -> Option<Self> {
        let raw_values = convert_flat_dict_to_real_dict(value);

        let member_map = if is_bot { bot_member_map } else { player_member_map };
        let mapped_values = match member_map.filter(|map| !map.is_empty()) {
            Some(member_map) => Self::convert_raw_dict_with_member_map(&raw_values, version, is_bot, Some(member_map)),
            None => Self::convert_raw_dict(&raw_values, version, is_bot),
        };
        Self::from_values(raw_values, mapped_values, version)
    }

    fn from_values(
        raw_values: HashMap<i64, pickled::Value>,
        mut mapped_values: HashMap<&'static str, pickled::Value>,
        _version: &Version,
    ) -> Option<Self> {
        // Older arena-state layouts (pre-0.10.7) only provide a subset of these
        // fields, so every lookup must tolerate a missing key rather than unwrap.
        let get_str =
            |key| mapped_values.get(key).and_then(|v: &pickled::Value| v.string_ref()).map(|s| s.inner().clone());
        let get_i64 = |key| mapped_values.get(key).and_then(|v: &pickled::Value| v.i64_ref().copied());

        let username = get_str(Self::KEY_NAME).unwrap_or_default();
        let clan = get_str(Self::KEY_CLAN_TAG).unwrap_or_default();
        // The roster writes clanID 0 for a player outside any clan.
        let clan_id = get_i64(Self::KEY_CLAN_ID).filter(|id| *id != 0);

        let shipid = get_i64(Self::KEY_SHIP_ID)?;
        // The roster writes 0 when it names no ship.
        let ship_params_id =
            get_i64(Self::KEY_SHIP_PARAMS_ID).filter(|id| *id != 0).map(|id| GameParamId::from(id as u32));
        let player_id = get_i64(Self::KEY_ID).map(PlayerId::from);
        let team = get_i64(Self::KEY_TEAM_ID)?;
        let health = get_i64(Self::KEY_MAX_HEALTH);

        let realm = get_str(Self::KEY_REALM);

        let db_id = get_i64(Self::KEY_ACCOUNT_DBID).unwrap_or(0);

        let is_abuser = mapped_values
            .get(Self::KEY_IS_ABUSER)
            .and_then(|v| v.bool_ref().cloned().or_else(|| v.i64_ref().map(|i| *i != 0)))
            .unwrap_or(false);

        let is_hidden = mapped_values
            .get(Self::KEY_IS_HIDDEN)
            .and_then(|v| v.bool_ref().cloned().or_else(|| v.i64_ref().map(|i| *i != 0)))
            .unwrap_or(false);

        let is_bot = mapped_values.get(Self::KEY_IS_BOT).and_then(|v| v.bool_ref().cloned()).unwrap_or(false);

        let clan_color = get_i64(Self::KEY_CLAN_COLOR).unwrap_or(0);

        // Human-only properties (not present for bots)
        let human_properties =
            mapped_values.get(Self::KEY_AVATAR_ID).and_then(|v| v.i64_ref().copied()).map(|avatar_id| {
                let prebattle_id =
                    mapped_values.get(Self::KEY_PREBATTLE_ID).and_then(|v| v.i64_ref().copied()).unwrap_or(0);
                let is_connected =
                    mapped_values.get(Self::KEY_IS_CONNECTED).and_then(|v| v.bool_ref().copied()).unwrap_or(false);
                let is_client_loaded =
                    mapped_values.get(Self::KEY_IS_CLIENT_LOADED).and_then(|v| v.bool_ref().copied()).unwrap_or(false);
                HumanPlayerProperties {
                    avatar_id: AvatarId::from(avatar_id as u32),
                    prebattle_id,
                    is_connected,
                    is_client_loaded,
                }
            });

        let mut raw = HashMap::new();
        for (k, v) in raw_values.iter() {
            raw.insert(*k, format!("{:?}", v));
        }

        Some(PlayerStateData {
            username,
            clan,
            clan_id,
            clan_color,
            realm,
            db_id: AccountId::from(db_id),
            player_id,
            entity_id: EntityId::from(shipid),
            ship_params_id,
            team_id: team,
            max_health: health,
            is_abuser,
            is_hidden,
            is_bot,
            human_properties,
            raw,
            raw_with_names: mapped_values.drain().filter_map(|(k, v)| Some((k, player_value_json(k, v)?))).collect(),
        })
    }

    /// Updates the PlayerStateData from a dictionary of values.
    /// Only fields present in the dictionary will be updated.
    pub fn update_from_dict(&mut self, values: &HashMap<&'static str, pickled::Value>) {
        if let Some(v) = values.get(Self::KEY_AVATAR_ID)
            && let Some(id) = v.i64_ref()
            && let Some(ref mut hp) = self.human_properties
        {
            hp.avatar_id = AvatarId::from(*id);
        }
        if let Some(v) = values.get(Self::KEY_NAME)
            && let Some(s) = v.string_ref()
        {
            self.username = s.inner().clone();
        }
        if let Some(v) = values.get(Self::KEY_CLAN_TAG)
            && let Some(s) = v.string_ref()
        {
            self.clan = s.inner().clone();
        }
        if let Some(v) = values.get(Self::KEY_CLAN_ID)
            && let Some(id) = v.i64_ref()
        {
            // The roster writes clanID 0 for a player outside any clan.
            self.clan_id = Some(*id).filter(|id| *id != 0);
        }
        if let Some(v) = values.get(Self::KEY_CLAN_COLOR)
            && let Some(id) = v.i64_ref()
        {
            self.clan_color = *id;
        }
        if let Some(v) = values.get(Self::KEY_SHIP_PARAMS_ID)
            && let Some(id) = v.i64_ref()
            && *id != 0
        {
            self.ship_params_id = Some(GameParamId::from(*id as u32));
        }
        if let Some(v) = values.get(Self::KEY_SHIP_ID)
            && let Some(id) = v.i64_ref()
        {
            self.entity_id = EntityId::from(*id);
        }
        if let Some(v) = values.get(Self::KEY_ID)
            && let Some(id) = v.i64_ref()
        {
            self.player_id = Some(PlayerId::from(*id));
        }
        if let Some(v) = values.get(Self::KEY_TEAM_ID)
            && let Some(id) = v.i64_ref()
        {
            self.team_id = *id;
        }
        if let Some(v) = values.get(Self::KEY_MAX_HEALTH)
            && let Some(id) = v.i64_ref()
        {
            self.max_health = Some(*id);
        }
        if let Some(v) = values.get(Self::KEY_REALM)
            && let Some(s) = v.string_ref()
        {
            self.realm = Some(s.inner().clone());
        }
        if let Some(v) = values.get(Self::KEY_ACCOUNT_DBID)
            && let Some(id) = v.i64_ref()
        {
            self.db_id = AccountId::from(*id);
        }
        if let Some(v) = values.get(Self::KEY_PREBATTLE_ID)
            && let Some(id) = v.i64_ref()
            && let Some(ref mut hp) = self.human_properties
        {
            hp.prebattle_id = *id;
        }
        if let Some(v) = values.get(Self::KEY_IS_ABUSER)
            && let Some(b) = v.bool_ref()
        {
            self.is_abuser = *b;
        }
        if let Some(v) = values.get(Self::KEY_IS_HIDDEN)
            && let Some(b) = v.bool_ref()
        {
            self.is_hidden = *b;
        }
        if let Some(v) = values.get(Self::KEY_IS_CONNECTED)
            && let Some(b) = v.bool_ref()
            && let Some(ref mut hp) = self.human_properties
        {
            hp.is_connected = *b;
        }
        if let Some(v) = values.get(Self::KEY_IS_CLIENT_LOADED)
            && let Some(b) = v.bool_ref()
            && let Some(ref mut hp) = self.human_properties
        {
            hp.is_client_loaded = *b;
        }
        if let Some(v) = values.get(Self::KEY_IS_BOT)
            && let Some(b) = v.bool_ref()
        {
            self.is_bot = *b;
        }

        // Update raw_with_names with any new values
        for (k, v) in values.iter() {
            if let Some(json) = player_value_json(k, v.clone()) {
                self.raw_with_names.insert(k, json);
            }
        }
    }

    pub fn username(&self) -> &str {
        &self.username
    }

    pub fn clan(&self) -> &str {
        &self.clan
    }

    pub fn clan_id(&self) -> Option<i64> {
        self.clan_id
    }

    pub fn clan_color(&self) -> i64 {
        self.clan_color
    }

    pub fn db_id(&self) -> AccountId {
        self.db_id
    }

    pub fn realm(&self) -> Option<&str> {
        self.realm.as_deref()
    }

    pub fn avatar_id(&self) -> Option<AvatarId> {
        self.human_properties.as_ref().map(|hp| hp.avatar_id)
    }

    pub fn player_id(&self) -> Option<PlayerId> {
        self.player_id
    }

    pub fn entity_id(&self) -> EntityId {
        self.entity_id
    }

    pub fn team_id(&self) -> i64 {
        self.team_id
    }

    pub fn division_id(&self) -> i64 {
        self.human_properties.as_ref().map(|hp| hp.prebattle_id).unwrap_or(0)
    }

    /// Returns true if `other` is in the same division as `self` (and is not `self`).
    pub fn is_division_mate(&self, other: &PlayerStateData) -> bool {
        self.db_id() != other.db_id() && self.division_id() > 0 && other.division_id() == self.division_id()
    }

    pub fn max_health(&self) -> Option<i64> {
        self.max_health
    }

    pub fn is_abuser(&self) -> bool {
        self.is_abuser
    }

    pub fn is_alive(&self) -> bool {
        self.raw_with_names.get(Self::KEY_IS_ALIVE).and_then(|v| v.as_bool()).unwrap_or(true)
    }

    pub fn is_hidden(&self) -> bool {
        self.is_hidden
    }

    pub fn is_client_loaded(&self) -> bool {
        self.human_properties.as_ref().map(|hp| hp.is_client_loaded).unwrap_or_else(|| self.is_bot())
    }

    pub fn is_connected(&self) -> bool {
        self.human_properties.as_ref().map(|hp| hp.is_connected).unwrap_or_else(|| self.is_bot())
    }

    pub fn human_properties(&self) -> Option<&HumanPlayerProperties> {
        self.human_properties.as_ref()
    }

    pub fn is_bot(&self) -> bool {
        self.is_bot
    }

    /// The ship's GameParamId, if present in the decoded data.
    pub fn ship_params_id(&self) -> Option<GameParamId> {
        self.ship_params_id
    }

    /// The captain's GameParam id from the arena roster, when present.
    pub fn crew_params_id(&self) -> Option<GameParamId> {
        self.raw_with_names
            .get(Self::KEY_CREW_PARAMS)
            .and_then(|v| v.as_array())
            .and_then(|params| params.first())
            .and_then(|id| id.as_u64())
            // The roster writes 0 before a commander is assigned.
            .filter(|id| *id != 0)
            .map(|id| GameParamId::from(id as u32))
    }

    /// Encoded ship configuration blob (modules, upgrades, signals, etc.).
    /// Same format as the `shipConfig` arg on a Vehicle `EntityCreate` packet,
    /// so `wowsunpack::data::ship_config::parse_ship_config` accepts it directly.
    /// Lets callers reconstruct a ship's build for players never seen via
    /// `EntityCreate` (i.e. enemies that stay outside detection all match).
    ///
    /// `None` on clients up to 0.10.8, whose arena state carries no dump; there
    /// the only pre-detection loadout signal is [`Self::ship_components`].
    pub fn ship_config_dump(&self) -> Option<Vec<u8>> {
        self.raw_with_names
            .get(Self::KEY_SHIP_CONFIG_DUMP)
            .and_then(|v| v.as_array().map(|arr| arr.iter().filter_map(|n| n.as_u64().map(|u| u as u8)).collect()))
    }

    /// The module variant chosen for each component slot, keyed by slot name
    /// (`artillery` -> `A_Artillery`, `hull` -> `B_Hull`, ...). The server sends
    /// this for every participant in the arena state, so it resolves a ship's
    /// modules even for players the recorder never detects.
    pub fn ship_components(&self) -> Option<HashMap<&str, &str>> {
        let components = self.raw_with_names.get(Self::KEY_SHIP_COMPONENTS)?.as_object()?;
        Some(components.iter().filter_map(|(slot, variant)| variant.as_str().map(|v| (slot.as_str(), v))).collect())
    }

    pub fn raw(&self) -> &HashMap<i64, String> {
        &self.raw
    }

    pub fn raw_with_names(&self) -> &HashMap<&'static str, serde_json::Value> {
        &self.raw_with_names
    }
}

/// Decode an `onArenaStateReceived` / `onNewPlayerSpawnedInBattle` player
/// blob into player records. Kept out of `DecodedPacketPayload` so a caller
/// that only wants the roster does not go through arms that panic on the
/// other arguments of those methods.
pub(crate) fn player_states_from_blob(
    blob: &[u8],
    version: &Version,
    player_member_map: Option<&HashMap<String, i64>>,
    bot_member_map: Option<&HashMap<String, i64>>,
) -> Vec<PlayerStateData> {
    let Ok(value) = wowsunpack::pickle::value_from_slice(blob, pickled::de::DeOptions::new()) else {
        return Vec::new();
    };
    let value = try_convert_pickle_to_string(value);
    let pickled::value::Value::List(players) = &value else {
        return Vec::new();
    };
    players
        .inner()
        .iter()
        .filter_map(|player| PlayerStateData::from_pickle(player, version, false, player_member_map, bot_member_map))
        .collect()
}

/// Converts a list of key-value pairs to a real dictionary
fn convert_flat_dict_to_real_dict(value: &Value) -> HashMap<i64, Value> {
    let mut raw_values = HashMap::new();
    if let pickled::value::Value::List(elements) = value {
        for elem in elements.inner().iter() {
            if let pickled::value::Value::Tuple(kv) = elem {
                // Runs against packet data that may be truncated or version-drifted;
                // skip a malformed entry instead of panicking on it.
                let (Some(key), Some(val)) = (kv.inner().first().and_then(|k| k.i64_ref()), kv.inner().get(1)) else {
                    continue;
                };
                raw_values.insert(*key, val.clone());
            }
        }
    }

    raw_values
}

/// Indicates that the given attacker has dealt damage
#[derive(Debug, Clone, Serialize)]
pub struct DamageReceived {
    /// Ship ID of the aggressor
    pub aggressor: EntityId,
    /// Amount of damage dealt
    pub damage: f32,
}

/// Sent to update the minimap display
#[derive(Debug, Clone, Serialize)]
pub struct MinimapUpdate {
    /// The ship ID of the ship to update
    pub entity_id: EntityId,
    /// True when the raw packed position is (0, 0), indicating the ship is not
    /// visible on the minimap. Checked on raw 11-bit integer values before float
    /// conversion to avoid floating-point precision issues.
    pub is_sentinel: bool,
    /// Set to true if the ship should disappear from the minimap (false otherwise)
    pub disappearing: bool,
    /// The heading of the ship. Unit is degrees, 0 is up, positive is clockwise
    /// (so 90.0 is East)
    pub heading: f32,
    /// Normalized position on the minimap
    pub position: NormalizedPos,
    /// Unknown, but this appears to be something related to the big hunt
    pub unknown: bool,
}

impl MinimapUpdate {
    /// Returns true if this is a hydrophone-style minimap ping: a one-shot
    /// position flash from minimap-only detection (e.g. submarine hydrophone).
    ///
    /// These updates have `disappearing=true` with a valid (non-sentinel)
    /// position. They are always isolated — never preceded by active tracking
    /// and never followed by a sentinel. The position is valid at the instant
    /// of the ping but should not be treated as sustained detection.
    pub fn is_minimap_ping(&self) -> bool {
        self.disappearing && !self.is_sentinel
    }
}

/// One surface contact reported by a submarine's hydrophone. Carries a coarse
/// minimap position only, not a full detection: the contact never enters the
/// client as a Vehicle entity.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct HydrophoneZoneContact {
    /// Minimap zone the contact sits in. `SURFACE_BROADCAST_ZONE_INFO`, used by
    /// the team-shared channel, carries no zone.
    pub zone_id: Option<u8>,
    pub entity_id: EntityId,
    pub position: WorldPos2D,
}

/// One contact from `SUBMARINE_HYDROPHONE_TARGET_INFO`, which carries a full
/// pose and ship identity rather than just a zone.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SubmarineHydrophoneContact {
    pub entity_id: EntityId,
    pub params_id: GameParamId,
    pub position: WorldPos,
    pub yaw: f32,
    pub pitch: f32,
}

/// A single shell in an artillery salvo (from SHOT in alias.xml)
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ArtilleryShotData {
    pub origin: WorldPos,
    /// Gun barrel pitch angle at fire time (radians).
    pub pitch: f32,
    pub speed: f32,
    pub target: WorldPos,
    pub shot_id: ShotId,
    /// Which barrel within the turret fired this shell.
    pub gun_barrel_id: u16,
    /// Server-side time remaining for the shell to reach the target (seconds).
    pub server_time_left: f32,
    /// Height of the shooter above sea level at fire time.
    pub shooter_height: f32,
    /// Distance from the gun to the aimed target point.
    pub hit_distance: f32,
}

/// A salvo of artillery shells from one ship
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ArtillerySalvo {
    pub owner_id: EntityId,
    pub params_id: GameParamId,
    pub salvo_id: u32,
    pub shots: Vec<ArtilleryShotData>,
}

/// Homing torpedo maneuver state (from TORPEDO_MANEUVER_DUMP in alias.xml).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TorpedoManeuverDump {
    pub target_yaw: f32,
    pub change_time: f32,
    pub stop_time: f32,
    pub current_time: f32,
    pub yaw_speed: f32,
    pub arm_pos: WorldPos,
    pub final_pos: WorldPos,
}

/// Acoustic torpedo guidance state (from TORPEDO_ACOUSTIC_DUMP in alias.xml).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TorpedoAcousticDump {
    pub is_chasing_target: bool,
    pub prediction_lost: bool,
    pub modificators_level: u8,
    pub activation_time: f32,
    pub degradation_time: f32,
    pub speed_coef: f32,
    pub rotation_yaw: f32,
    pub vertical_speed: f32,
    pub target_yaw: f32,
    pub target_depth: f32,
}

/// A single torpedo launch (from TORPEDO in alias.xml)
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TorpedoData {
    pub owner_id: EntityId,
    pub params_id: GameParamId,
    pub salvo_id: u32,
    /// Torpedo skin (cosmetic variant).
    pub skin_id: GameParamId,
    pub shot_id: ShotId,
    pub origin: WorldPos,
    /// Direction vector whose magnitude is the torpedo speed in m/s.
    pub direction: Direction,
    /// Whether the torpedo warhead is armed (can detonate on contact).
    pub armed: bool,
    /// Homing torpedo maneuver state. None for straight-running torpedoes.
    pub maneuver_dump: Option<TorpedoManeuverDump>,
    /// Acoustic torpedo guidance state. None for non-acoustic torpedoes.
    pub acoustic_dump: Option<TorpedoAcousticDump>,
}

/// Physics body state for a ship hull fragment after cracking apart on death.
/// Serialized as a 72-byte (0x48) raw binary blob by the engine's `dumpState()`.
/// Used by `syncShipCracks` to synchronize sinking animation between server and client.
#[derive(Debug, Clone, Serialize)]
pub struct PhysicsBodyState {
    /// Elasticity/friction coefficient (body struct offset +0x88, next to mass at +0x84)
    pub elasticity: f32,
    /// World position (x, y, z)
    pub position: WorldPos,
    /// Orientation as a quaternion (x, y, z, w)
    pub orientation: [f32; 4],
    /// Linear velocity in m/s (x, y, z)
    pub linear_velocity: Velocity,
    /// Angular velocity in rad/s (x, y, z)
    pub angular_velocity: AngularVelocity,
    /// Unknown physics parameters (likely buoyancy/damping state)
    pub unknown1: [f32; 2],
    /// Unknown physics parameter (likely water damping coefficient)
    pub unknown2: f32,
}

impl PhysicsBodyState {
    /// Parse a 72-byte physics body state blob.
    /// Returns None if the blob is empty or not exactly 72 bytes.
    pub fn parse(data: &[u8]) -> Option<Self> {
        if data.len() != 72 {
            return None;
        }
        let f = |offset: usize| -> f32 { f32::from_le_bytes(data[offset..offset + 4].try_into().unwrap()) };
        Some(PhysicsBodyState {
            elasticity: f(0x00),
            position: WorldPos::new(f(0x04), f(0x08), f(0x0C)),
            orientation: [f(0x10), f(0x14), f(0x18), f(0x1C)],
            linear_velocity: Velocity(Vec3::new(f(0x20), f(0x24), f(0x28))),
            angular_velocity: AngularVelocity(Vec3::new(f(0x2C), f(0x30), f(0x34))),
            unknown1: [f(0x38), f(0x3C)],
            unknown2: f(0x40),
        })
    }
}

/// Packed hit type from SHOTKILL, encoding both collision type and shell hit type.
/// Packed as `collision_type << 5 | shell_hit_type` by `IntPackerUnpacker`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct HitType {
    pub collision: Recognized<CollisionType>,
    pub shell_hit: Recognized<ShellHitType>,
    /// The raw packed byte, preserved in case of unknown values.
    pub raw: u8,
}

impl HitType {
    pub fn from_raw(raw: u8, ships_constants: &wowsunpack::game_constants::ShipsConstants, version: &Version) -> Self {
        let collision_id = ((raw >> 5) & 0x07) as i32;
        let shell_hit_id = (raw & 0x1F) as i32;
        let collision = CollisionType::from_id(collision_id, ships_constants, *version)
            .unwrap_or_else(|| Recognized::Unknown(collision_id.to_string()));
        let shell_hit = ShellHitType::from_id(shell_hit_id, ships_constants, *version)
            .unwrap_or_else(|| Recognized::Unknown(shell_hit_id.to_string()));
        Self { collision, shell_hit, raw }
    }
}

/// Terminal ballistics state at the moment of shell impact (from TERMINAL_BALLISTICS_INFO).
/// Contains the shell's position, velocity vector, detonator state, and the angle
/// against the impacted armor material. Available in game version 14.8+.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TerminalBallisticsInfo {
    /// Shell position at impact in world coordinates.
    pub position: WorldPos,
    /// Shell velocity vector after server-side impact processing (post-impact, not incoming).
    /// Used by the game client to spawn a visual FakeShot showing the shell exiting/bouncing.
    /// For ricochets this is the bounce direction; for overpens the exit direction.
    pub velocity: Velocity,
    /// Whether the AP detonator has been activated (fuse armed).
    pub detonator_activated: bool,
    /// Angle between the shell trajectory and the armor plate normal (radians).
    pub material_angle: f32,
}

/// A single projectile hit (from receiveShotKills)
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ShotHit {
    pub owner_id: EntityId,
    pub hit_type: HitType,
    pub shot_id: ShotId,
    /// World-space position where the projectile impacted.
    pub position: WorldPos,
    /// Terminal ballistics info at impact (shell velocity, detonator state, armor angle).
    /// Only present in game versions that include TERMINAL_BALLISTICS_INFO in SHOTKILL.
    pub terminal_ballistics: Option<TerminalBallisticsInfo>,
}

/// How far a pinger wave travels per second for each unit of its `speed`,
/// in world units (`gPingerGlobalSpeed` in the client's `CommonPingerWave`).
pub const PINGER_GLOBAL_SPEED: f32 = 2.75;

/// A submarine sonar wave (from `receivePingerShots`).
///
/// The wave leaves `position` along `yaw`/`pitch` at
/// `speed * PINGER_GLOBAL_SPEED` world units per second and stops once it has
/// covered `distance` across the water plane, or at its matching
/// [`PingerShotKill`].
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PingerShot {
    /// The submarine that sent the wave.
    pub owner_id: EntityId,
    pub shot_id: ShotId,
    /// Where the wave starts, in world coordinates; below zero underwater.
    pub position: WorldPos,
    /// Heading of travel: 0 is +Z, increasing toward +X.
    pub yaw: Radians,
    pub pitch: Radians,
    pub speed: f32,
    /// Distance the wave covers across the water plane before it ends.
    pub distance: WorldDistance,
    pub width: WorldDistance,
    pub end_width: WorldDistance,
}

impl PingerShot {
    /// World units per second the wave front moves.
    pub fn real_speed(&self) -> f32 {
        self.speed * PINGER_GLOBAL_SPEED
    }
}

/// The client's `PingerHitType`: what a pinger wave ended on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
pub enum PingerHitType {
    /// Terrain, an obstacle, or a ship that cannot be marked.
    Miss,
    /// An enemy ship, which the wave marks.
    Enemy,
    /// An enemy ship the wave reached without marking it.
    EnemyImmune,
}

impl PingerHitType {
    pub fn from_raw(raw: u8) -> Recognized<Self, u8> {
        match raw {
            0 => Recognized::Known(Self::Miss),
            1 => Recognized::Known(Self::Enemy),
            2 => Recognized::Known(Self::EnemyImmune),
            other => Recognized::Unknown(other),
        }
    }
}

/// Where a pinger wave ended (from `receivePingerShotKills`). Names no
/// victim: only the wave and where it stopped.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PingerShotKill {
    pub owner_id: EntityId,
    pub shot_id: ShotId,
    pub position: WorldPos,
    pub hit_type: Recognized<PingerHitType, u8>,
}

/// A wave-weapon hit on the recording player's own ship, as the server tells
/// that ship (Vehicle `receiveWaveFromEnemy`).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct WaveHitFromEnemy {
    /// The ship hit, which is the recording player's.
    pub target: EntityId,
    pub shooter: EntityId,
    /// How long the mark lasts from now.
    pub lifetime: Seconds,
    /// Hits that built the mark, counting this one.
    pub count: u8,
    /// Heading the wave travelled when it hit: 0 is +Z, increasing toward +X.
    pub wave_yaw: Radians,
    /// `None` for `NONE`.
    pub weapon_type: Option<Recognized<WeaponType, u32>>,
    /// Whether the ship's Damage Control clears the mark. `None` on builds
    /// whose method carries no such argument.
    pub resettable: Option<bool>,
}

/// Enumerates the "cruise states". See <https://github.com/lkolbly/wows-replays/issues/14#issuecomment-976784004>
/// for more information.
#[derive(Debug, Clone, Copy, Serialize)]
pub enum CruiseState {
    /// Possible values for the throttle range from -1 for reverse to 4 for full power ahead.
    Throttle,
    /// Note that not all rudder changes are indicated via cruise states, only ones
    /// set via the Q & E keys. Temporarily setting the rudder will not trigger this
    /// packet.
    ///
    /// Possible associated values are:
    /// - -2: Full rudder to port,
    /// - -1: Half rudder to port,
    /// - 0: Neutral
    /// - 1: Half rudder to starboard,
    /// - 2: Full rudder to starboard.
    Rudder,
    /// Sets the dive depth. Known values are:
    /// - 0: 0m
    /// - 1: -6m (periscope depth)
    /// - 2: -18m
    /// - 3: -30m
    /// - 4: -42m
    /// - 5: -54m
    /// - 6: -66m
    /// - 7: -80m
    DiveDepth,
    /// Indicates an unknown cruise state. Send me your replay!
    Unknown(u32),
}

/// Whether `onChatMessage`'s sender argument is the account id (`PLAYER_ID`)
/// rather than the sender's avatar entity id (`ENTITY_ID`). The game's entity
/// definition for this RPC switched the argument from `ENTITY_ID` to `PLAYER_ID`
/// in 0.11.4, so callers must match the sender against the corresponding player
/// field (avatar id before, account id after). Voiceline senders are
/// `PLAYER_ID` in every version and don't need this.
pub fn chat_sender_is_account_id(version: Version) -> bool {
    version.is_at_least(&Version::from_client_exe("0,11,4,0"))
}

#[derive(Debug, Serialize)]
pub struct ChatMessageExtra {
    pre_battle_sign: i64,
    pre_battle_id: i64,
    player_clan_tag: String,
    typ: i64,
    player_avatar_id: EntityId,
    player_name: String,
}

/// A single entry from a `receiveDamageStat` update.
///
/// The game server sends cumulative damage statistics as a pickled dict keyed by
/// `(weapon_type: i64, category: i64)` with values `[count: i64, total: f64]`.
/// Each entry represents cumulative totals (not incremental deltas) — later updates
/// for the same key replace earlier values.
#[derive(Debug, Clone, Serialize)]
pub struct DamageStatEntry {
    /// Which weapon/damage source this stat tracks.
    pub weapon: Recognized<DamageStatWeapon>,
    /// Which category of damage (enemy, ally, spotting, potential).
    pub category: Recognized<DamageStatCategory>,
    /// Cumulative hit count for this weapon+category combination.
    pub count: i64,
    /// Cumulative damage total for this weapon+category combination.
    pub total: f64,
}

#[derive(Debug, Serialize, Kinded)]
#[kinded(derive(Serialize))]
pub enum DecodedPacketPayload<'replay, 'argtype, 'rawpacket> {
    /// Represents a chat message. Note that this only includes text chats, voicelines
    /// are represented by the VoiceLine variant.
    Chat {
        entity_id: EntityId,
        /// Avatar ID of the sender
        sender_id: AccountId,
        /// Represents the audience for the chat: Division, team, or all.
        audience: &'replay str,
        /// The actual chat message.
        message: &'replay str,
        /// Extra data that may be present if sender_id is 0
        extra_data: Option<ChatMessageExtra>,
    },
    /// Sent when a voice line is played (for example, "Wilco!")
    VoiceLine {
        /// Avatar ID of the player sending the voiceline
        sender_id: AccountId,
        /// True if the voiceline is visible in all chat, false if only in team chat
        is_global: bool,
        /// Which voiceline it is.
        message: VoiceLine,
    },
    /// Sent when the player earns a ribbon
    Ribbon(Ribbon),
    /// Indicates the position of the given object.
    Position(crate::packet2::PositionPacket),
    /// Indicates the position of the player's object or camera.
    PlayerOrientation(crate::packet2::PlayerOrientationPacket),
    /// Server-authoritative cumulative damage statistics from `receiveDamageStat`.
    ///
    /// Each entry represents cumulative totals for a (weapon, category) pair.
    /// Only `DamageStatCategory::Enemy` entries represent actual damage dealt.
    DamageStat(Vec<DamageStatEntry>),
    /// Sent when a ship is destroyed.
    ShipDestroyed {
        /// The ship ID (note: Not the avatar ID) of the killer. `None` when no
        /// ship is responsible, such as a sea mine.
        killer: Option<EntityId>,
        /// The ship ID (note: Not the avatar ID) of the victim
        victim: EntityId,
        /// Cause of death. `None` when the game names no cause.
        cause: Option<Recognized<DeathCause>>,
    },
    EntityMethod(&'rawpacket EntityMethodPacket<'argtype>),
    EntityProperty(&'rawpacket crate::packet2::EntityPropertyPacket<'argtype>),
    BasePlayerCreate(&'rawpacket crate::packet2::BasePlayerCreatePacket<'argtype>),
    CellPlayerCreate(&'rawpacket crate::packet2::CellPlayerCreatePacket<'argtype>),
    EntityEnter(&'rawpacket crate::packet2::EntityEnterPacket),
    EntityLeave(&'rawpacket crate::packet2::EntityLeavePacket),
    EntityCreate(&'rawpacket crate::packet2::EntityCreatePacket<'argtype>),
    /// Contains all of the info required to setup the arena state and show the initial loading screen.
    OnArenaStateReceived {
        /// Unknown
        arena_id: i64,
        /// Unknown
        team_build_type_id: i8,
        /// Unknown
        pre_battles_info: HashMap<i64, Vec<Option<HashMap<String, String>>>>,
        /// A list of the human players in this game
        player_states: Vec<PlayerStateData>,
        /// A list of the bot players in this game
        bot_states: Vec<PlayerStateData>,
    },
    /// Contains info when the arena state changes
    OnGameRoomStateChanged {
        /// Updated player states
        player_states: Vec<HashMap<&'static str, pickled::Value>>,
    },
    /// Sent when new players/bots spawn mid-battle (e.g. reinforcement waves in Operations).
    /// Same format as OnArenaStateReceived player/bot lists.
    NewPlayerSpawnedInBattle {
        /// Human players that spawned
        player_states: Vec<PlayerStateData>,
        /// Bot players that spawned
        bot_states: Vec<PlayerStateData>,
    },
    CheckPing(u64),
    /// Indicates that the given victim has received damage from one or more attackers.
    DamageReceived {
        /// Ship ID of the ship being damaged
        victim: EntityId,
        /// List of damages happening to this ship
        aggressors: Vec<DamageReceived>,
    },
    /// Contains data for a minimap update
    MinimapUpdate {
        /// A list of the updates to make to the minimap
        updates: Vec<MinimapUpdate>,
        /// Unknown
        arg1: &'rawpacket Vec<ArgValue<'argtype>>,
    },
    /// Indicates a property update. Note that many properties contain a hierarchy of properties,
    /// for example the "state" property on the battle manager contains nested dictionaries and
    /// arrays. The top-level entity and property are specified by the `entity_id` and `property`
    /// fields. The nesting structure and how to modify the leaves are indicated by the
    /// `update_cmd` field.
    ///
    /// Within the `update_cmd` field is two fields, `levels` and `action`. `levels` indicates how
    /// to traverse to the leaf property, for example by following a dictionary key or array index.
    /// `action` indicates what action to perform once there, such as setting a subproperty to
    /// a specific value.
    ///
    /// For example, to set the `state[controlPoints][0][hasInvaders]` property, you will see a
    /// packet payload that looks like:
    /// ```ignore
    /// {
    ///     "entity_id": 576258,
    ///     "property": "state",
    ///     "update_cmd": {
    ///         "levels": [
    ///             {"DictKey": "controlPoints"},
    ///             {"ArrayIndex": 0}
    ///         ],
    ///         "action": {
    ///             "SetKey":{"key":"hasInvaders","value":1}
    ///         }
    ///     }
    /// }
    /// ```
    /// This says to take the "state" property on entity 576258, navigate to `state["controlPoints"][0]`,
    /// and set the sub-key `hasInvaders` there to 1.
    ///
    /// The following properties and values are known:
    /// - `state["controlPoints"][N]["invaderTeam"]`: Indicates the team ID of the team currently
    ///   contesting the control point. -1 if nobody is invading point.
    /// - `state["controlPoints"][N]["hasInvaders"]`: 1 if the point is being contested, 0 otherwise.
    /// - `state["controlPoints"][N]["progress"]`: A tuple of two elements. The first is the fraction
    ///   captured, ranging from 0 to 1 as the point is captured, and the second is the amount of
    ///   time remaining until the point is captured.
    /// - `state["controlPoints"][N]["bothInside"]`: 1 if both teams are currently in point, 0 otherwise.
    /// - `state["missions"]["teamsScore"][N]["score"]`: The value of team N's score.
    PropertyUpdate(&'rawpacket crate::packet2::PropertyUpdatePacket<'argtype>),
    /// Indicates that the battle has ended
    BattleEnd {
        /// The team ID of the winning team (corresponds to the teamid in [OnArenaStateReceivedPlayer])
        winning_team: Option<i8>,
        /// How the battle ended (from `FINISH_TYPE` in battle.xml)
        finish_type: Option<Recognized<FinishType>>,
    },
    /// Sent when a consumable is activated, by a ship or by one of its squadrons
    Consumable {
        /// The ship ID of the ship using the consumable. For a squadron's
        /// consumable, the ship that owns the squadron.
        entity: EntityId,
        /// The consumable
        consumable: Recognized<Consumable>,
        /// How long the consumable will be active for. `None` when the packet
        /// carries no duration (`squadronConsumableUsed`).
        duration: Option<Seconds>,
        /// Usage parameters (15.2+): how the consumable was targeted.
        /// `None` for pre-15.2 replays.
        usage_params: Option<ConsumableUsageParams>,
    },
    /// The recording player's ship is (or is no longer) held by a submarine's
    /// hydrophone. Sent to the detected ship, not the submarine. The game client
    /// receives this but surfaces nothing for it in the UI.
    DetectedByHydrophone {
        detected: bool,
    },
    /// Surface contacts the recording player's own hydrophone is holding.
    /// `broadcast` distinguishes the team-shared variant
    /// (`updateSurfaceHydrophoneBroadcast`) from the private one.
    HydrophoneContacts {
        contacts: Vec<HydrophoneZoneContact>,
        broadcast: bool,
    },
    /// A contact the recording player's hydrophone stopped holding.
    HydrophoneContactLost {
        entity: EntityId,
    },
    /// Every hydrophone contact was dropped at once.
    HydrophoneCleared,
    /// Full-pose contacts reported to a submarine's hydrophone.
    SubmarineHydrophoneContacts {
        /// The submarine holding the contacts. This is a Vehicle method, so
        /// merged multi-perspective sessions can see more than one holder.
        holder: EntityId,
        contacts: Vec<SubmarineHydrophoneContact>,
        /// How long a contact stays held. `None` on builds whose
        /// `addSubmarineHydrophoneTargets` carries no lifetime argument; those
        /// contacts are dropped by an explicit clear instead of expiring.
        zone_life_time: Option<Duration>,
    },
    /// Indicates a change to the "cruise state," which is the fixed settings for various controls
    /// such as steering (using the Q & E keys), throttle, and dive planes.
    CruiseState {
        /// Which cruise state is being affected
        state: CruiseState,
        /// See [CruiseState] for what the values mean.
        value: i32,
    },
    Map(&'rawpacket crate::packet2::MapPacket<'replay>),
    /// A string representation of the game version this replay is from.
    Version(String),
    Camera(&'rawpacket crate::packet2::CameraPacket),
    /// Indicates a change in the current camera mode
    CameraMode(Recognized<CameraMode>),
    /// If true, indicates that the player has enabled the "free look" camera (by holding right click)
    CameraFreeLook(bool),
    /// Artillery shells fired
    ArtilleryShots {
        avatar_id: AvatarId,
        salvos: Vec<ArtillerySalvo>,
    },
    /// A ship fired a weapon group via shootOnClient / shootATBAGuns.
    ///
    /// `entity` is the firing vehicle (these are Vehicle entity methods, unlike
    /// the Avatar RPC fire events). `weapon_type` comes from the first arg of
    /// shootOnClient (`None` for `NONE`) and is always Secondaries for
    /// shootATBAGuns. `gun_bits` is the raw per-gun fire mask; expansion to gun
    /// indices and target lookup happen in ingest where atbaTargets is known.
    WeaponFired {
        entity: EntityId,
        weapon_type: Option<Recognized<WeaponType, u32>>,
        gun_bits: GunBits,
    },
    /// Torpedoes launched
    TorpedoesReceived {
        avatar_id: AvatarId,
        torpedoes: Vec<TorpedoData>,
    },
    /// Homing torpedo direction/position update
    TorpedoDirection {
        owner_id: EntityId,
        shot_id: ShotId,
        position: WorldPos,
        target_yaw: f32,
        speed_coef: f32,
    },
    /// Projectile hits (shells or torpedoes hitting targets)
    ShotKills {
        avatar_id: AvatarId,
        hits: Vec<ShotHit>,
    },
    /// Submarine sonar waves sent.
    PingerShots {
        avatar_id: AvatarId,
        shots: Vec<PingerShot>,
    },
    /// Submarine sonar waves that ended.
    PingerShotKills {
        avatar_id: AvatarId,
        kills: Vec<PingerShotKill>,
    },
    /// The recording player's ship was hit by an enemy wave weapon.
    WaveHitFromEnemy(WaveHitFromEnemy),
    /// The recording player's ship cleared every resettable wave mark on it
    /// (Damage Control), from Vehicle `resetResettableWaveEnemyHits`.
    ResettableWaveHitsReset {
        entity: EntityId,
    },
    /// Turret rotation sync for a ship
    GunSync {
        entity_id: EntityId,
        /// `None` for `NONE`.
        weapon_type: Option<Recognized<WeaponType, u32>>,
        /// Gun index within the weapon group.
        gun_id: u32,
        /// Turret yaw in radians relative to ship heading (0 = forward, PI = aft)
        yaw: f32,
        /// Barrel elevation in radians
        pitch: f32,
    },
    /// A new squadron appears on the minimap
    PlaneAdded {
        entity_id: EntityId,
        plane_id: PlaneId,
        /// Team index: 0 = recording player's team, 1 = enemy team
        team_id: u32,
        params_id: GameParamId,
        position: WorldPos2D,
    },
    /// A fighter patrol ward is placed (from receive_wardAdded).
    /// This is the game's mechanism for marking patrol circle areas.
    WardAdded {
        entity_id: EntityId,
        plane_id: PlaneId,
        /// Patrol center position (world coordinates)
        position: WorldPos,
        /// Patrol radius in BigWorld units
        radius: BigWorldDistance,
        /// Owner ship entity ID
        owner_id: EntityId,
    },
    /// A fighter patrol ward is removed (from receive_wardRemoved).
    WardRemoved {
        entity_id: EntityId,
        plane_id: PlaneId,
    },
    /// A squadron is removed from the minimap
    PlaneRemoved {
        entity_id: EntityId,
        plane_id: PlaneId,
    },
    /// Plane/squadron position update on the minimap
    PlanePosition {
        entity_id: EntityId,
        plane_id: PlaneId,
        position: WorldPos2D,
    },
    /// Ammo type selected for a weapon group
    SetAmmoForWeapon {
        entity_id: EntityId,
        /// `None` for `NONE`.
        weapon_type: Option<Recognized<WeaponType, u32>>,
        /// GameParamId of the projectile (look up ammoType in GameParams)
        ammo_param_id: GameParamId,
        /// True if the player just switched ammo and is reloading
        is_reload: bool,
    },
    /// EntityControl — transfers entity ownership to the client.
    EntityControl(&'rawpacket crate::packet2::EntityControlPacket),
    /// Non-volatile entity position update (no direction/dead-reckoning).
    NonVolatilePosition(&'rawpacket crate::packet2::NonVolatilePositionPacket),
    /// Player network stats: fps (u8), ping in ms (u16), isLaggingNow (bool).
    PlayerNetStats(&'rawpacket crate::packet2::PlayerNetStatsPacket),
    /// Server timestamp at session start.
    ServerTimestamp(f64),
    /// Links the Avatar to its owned ship entity.
    OwnShip(&'rawpacket crate::packet2::OwnShipPacket),
    /// `onSetWeaponLock` — weapon lock state change.
    SetWeaponLock(&'rawpacket crate::packet2::SetWeaponLockPacket),
    /// Server tick rate constant (observed as 1/7).
    ServerTick(f64),
    /// Submarine controller mode change (0/1 toggle, likely surface/dive).
    SubController(&'rawpacket crate::packet2::SubControllerPacket),
    /// Shot tracking change (entity_id + i64 value, fire control related).
    ShotTracking(&'rawpacket crate::packet2::ShotTrackingPacket),
    /// Gun marker / aiming state (target point, marker position/direction/diameter, etc.).
    GunMarker(&'rawpacket crate::packet2::GunMarkerPacket),
    /// Synchronizes physics state for the two hull fragments after a ship is destroyed
    /// and cracks apart. The engine uses `correctBodyFromServer()` to smoothly interpolate
    /// toward the server state rather than snapping. Purely visual — controls the sinking
    /// animation of the two ship halves.
    SyncShipCracks {
        entity_id: EntityId,
        /// Physics body state for crack part 1 (bow or stern half). None if blob is empty.
        state1: Option<PhysicsBodyState>,
        /// Physics body state for crack part 2 (the other half). None if blob is empty.
        state2: Option<PhysicsBodyState>,
    },
    /// Packet 0x10: Init flag at clock=0.
    InitFlag(u8),
    /// Packet 0x13: Empty init marker at clock=0.
    InitMarker,
    /// This is a packet of unknown type
    Unknown(&'replay [u8]),
    /// This is a packet of known type, but which we were unable to parse
    Invalid(&'rawpacket crate::packet2::InvalidPacket<'replay>),
    /// If parsing with audits enabled, this indicates a packet that may be of special interest
    /// for whoever is reading the audits.
    Audit(String),
    /// End of battle results (free xp, damage details, etc.)
    BattleResults(&'replay str),
    /*
    ArtilleryHit(ArtilleryHitPacket<'a>),
    */
}

/// A player state value as JSON. A value with no JSON form is logged and left
/// out, so one odd field does not drop the player.
fn player_value_json(key: &str, value: pickled::Value) -> Option<serde_json::Value> {
    match pickle_to_json(value) {
        Ok(json) => Some(json),
        Err(error) => {
            tracing::warn!(key, %error, "player state value has no JSON form");
            None
        }
    }
}

fn try_convert_hashable_pickle_to_string(value: pickled::value::HashableValue) -> pickled::value::HashableValue {
    match value {
        pickled::value::HashableValue::Bytes(b) => {
            if let Ok(s) = std::str::from_utf8(b.inner()) {
                pickled::value::HashableValue::String(s.to_owned().into())
            } else {
                pickled::value::HashableValue::Bytes(b)
            }
        }
        pickled::value::HashableValue::Tuple(t) => pickled::value::HashableValue::Tuple(
            t.inner().iter().cloned().map(try_convert_hashable_pickle_to_string).collect::<Vec<_>>().into(),
        ),
        pickled::value::HashableValue::FrozenSet(s) => pickled::value::HashableValue::FrozenSet(
            s.inner().iter().cloned().map(try_convert_hashable_pickle_to_string).collect::<BTreeSet<_>>().into(),
        ),
        value => value,
    }
}

/// Helper function to recursively convert byte values to strings where possible.
fn try_convert_pickle_to_string(value: pickled::value::Value) -> pickled::value::Value {
    match value {
        pickled::value::Value::Bytes(b) => {
            if let Ok(s) = std::str::from_utf8(b.inner()) {
                pickled::value::Value::String(s.to_owned().into())
            } else {
                pickled::value::Value::Bytes(b)
            }
        }
        pickled::value::Value::List(l) => pickled::value::Value::List(
            l.inner().iter().cloned().map(try_convert_pickle_to_string).collect::<Vec<_>>().into(),
        ),
        pickled::value::Value::Tuple(t) => pickled::value::Value::Tuple(
            t.inner().iter().cloned().map(try_convert_pickle_to_string).collect::<Vec<_>>().into(),
        ),
        pickled::value::Value::Set(s) => pickled::value::Value::Set(
            s.inner().iter().cloned().map(try_convert_hashable_pickle_to_string).collect::<BTreeSet<_>>().into(),
        ),
        pickled::value::Value::FrozenSet(s) => pickled::value::Value::FrozenSet(
            s.inner().iter().cloned().map(try_convert_hashable_pickle_to_string).collect::<BTreeSet<_>>().into(),
        ),
        pickled::value::Value::Dict(d) => pickled::value::Value::Dict(
            d.inner()
                .iter()
                .map(|(k, v)| {
                    (try_convert_hashable_pickle_to_string(k.clone()), try_convert_pickle_to_string(v.clone()))
                })
                .collect::<pickled::Dict>()
                .into(),
        ),
        value => value,
    }
}

fn parse_receive_common_cmd_blob(blob: &[u8]) -> (VoiceLine, bool) {
    // Since 12.7.0 the command rides as a channel-name string ("battle_team" /
    // "battle_common"): the audience is the channel and the line content is no
    // longer carried by this method. (The pre-12.7.0 binary line+audience record
    // is decoded on the version-gated arg path in the caller.)
    let is_global = std::str::from_utf8(blob).is_ok_and(|c| c.contains("common") || c.contains("all"));
    (VoiceLine::Unknown(0), is_global)
}

/// Reads a 15.2+ `CONSUMABLE_USAGE_PARAMS` blob, packed by the client's
/// `UsageConverter` as `struct.pack` with a format chosen by its first byte,
/// the `ConsumableUsageType`. Returns the raw consumable id (0 for `NONE`,
/// which carries none) and the usage parameters, or `None` for an unknown type
/// or a truncated blob.
fn parse_consumable_usage_blob(blob: &[u8]) -> Option<(i32, ConsumableUsageParams)> {
    match *blob {
        [0, ..] => Some((0, ConsumableUsageParams::None)),
        // DEFAULT: <BB>
        [1, consumable_id, ..] => Some((i32::from(consumable_id), ConsumableUsageParams::Default)),
        // POSITION: <BBff>
        [2, consumable_id, x0, x1, x2, x3, z0, z1, z2, z3, ..] => {
            let x = f32::from_le_bytes([x0, x1, x2, x3]);
            let z = f32::from_le_bytes([z0, z1, z2, z3]);
            Some((i32::from(consumable_id), ConsumableUsageParams::Position(WorldPos2D { x, z })))
        }
        // ENTITY: <BBbQ>
        [3, consumable_id, target_type, ref target @ ..] if target.len() >= 8 => {
            let target_id = u64::from_le_bytes(target[..8].try_into().ok()?);
            Some((
                i32::from(consumable_id),
                ConsumableUsageParams::Entity { target_type: target_type as i8, target_id },
            ))
        }
        _ => None,
    }
}

impl<'replay, 'argtype, 'rawpacket> DecodedPacketPayload<'replay, 'argtype, 'rawpacket>
where
    'rawpacket: 'replay,
    'rawpacket: 'argtype,
{
    fn from(decoder: &PacketDecoder<'_>, payload: &'rawpacket crate::packet2::PacketType<'replay, 'argtype>) -> Self {
        let version = &decoder.version;
        let audit = decoder.audit;
        let battle_constants = decoder.battle_constants;
        match payload {
            PacketType::EntityMethod(em) => DecodedPacketPayload::from_entity_method(decoder, em),
            PacketType::Camera(camera) => DecodedPacketPayload::Camera(camera),
            PacketType::CameraMode(mode) => {
                if let Some(cm) = CameraMode::from_id(*mode as i32, battle_constants, *version) {
                    DecodedPacketPayload::CameraMode(cm)
                } else if audit {
                    DecodedPacketPayload::Audit(format!("CameraMode({})", mode))
                } else {
                    DecodedPacketPayload::CameraMode(Recognized::Unknown(format!("{}", mode)))
                }
            }
            PacketType::CameraFreeLook(freelook) => match freelook {
                0 => DecodedPacketPayload::CameraFreeLook(false),
                1 => DecodedPacketPayload::CameraFreeLook(true),
                _ => {
                    if audit {
                        DecodedPacketPayload::Audit(format!("CameraFreeLook({})", freelook))
                    } else {
                        DecodedPacketPayload::CameraFreeLook(true)
                    }
                }
            },
            PacketType::CruiseState(cs) => match cs.key {
                0 => DecodedPacketPayload::CruiseState { state: CruiseState::Throttle, value: cs.value },
                1 => DecodedPacketPayload::CruiseState { state: CruiseState::Rudder, value: cs.value },
                2 => DecodedPacketPayload::CruiseState { state: CruiseState::DiveDepth, value: cs.value },
                _ => {
                    if audit {
                        DecodedPacketPayload::Audit(format!("CruiseState(unknown={}, {})", cs.key, cs.value))
                    } else {
                        DecodedPacketPayload::CruiseState { state: CruiseState::Unknown(cs.key), value: cs.value }
                    }
                }
            },
            PacketType::Map(map) => {
                if audit && map.unknown != 0 && map.unknown != 1 {
                    DecodedPacketPayload::Audit(format!("Map: Unknown bool is not a bool (is {})", map.unknown))
                } else if audit
                    && map.matrix
                        != [
                            0, 0, 128, 63, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 128, 63, 0, 0, 0, 0,
                            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 128, 63, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
                            0, 0, 0, 0, 0, 128, 63,
                        ]
                {
                    DecodedPacketPayload::Audit(format!("Map: Unit matrix is not a unit matrix (is {:?})", map.matrix))
                } else {
                    DecodedPacketPayload::Map(map)
                }
            }
            PacketType::EntityProperty(p) => DecodedPacketPayload::EntityProperty(p),
            PacketType::Position(pos) => DecodedPacketPayload::Position((*pos).clone()),
            PacketType::PlayerOrientation(pos) => DecodedPacketPayload::PlayerOrientation((*pos).clone()),
            PacketType::BasePlayerCreate(b) => DecodedPacketPayload::BasePlayerCreate(b),
            PacketType::CellPlayerCreate(c) => DecodedPacketPayload::CellPlayerCreate(c),
            PacketType::EntityEnter(e) => DecodedPacketPayload::EntityEnter(e),
            PacketType::EntityLeave(e) => DecodedPacketPayload::EntityLeave(e),
            PacketType::EntityCreate(e) => DecodedPacketPayload::EntityCreate(e),
            PacketType::PropertyUpdate(update) => DecodedPacketPayload::PropertyUpdate(update),
            PacketType::Version(version) => DecodedPacketPayload::Version(version.clone()),
            PacketType::Unknown(u) => DecodedPacketPayload::Unknown(u),
            PacketType::Invalid(u) => DecodedPacketPayload::Invalid(u),
            PacketType::BattleResults(results) => DecodedPacketPayload::BattleResults(results),
            PacketType::EntityControl(ec) => DecodedPacketPayload::EntityControl(ec),
            PacketType::NonVolatilePosition(sd) => DecodedPacketPayload::NonVolatilePosition(sd),
            PacketType::PlayerNetStats(ns) => DecodedPacketPayload::PlayerNetStats(ns),
            PacketType::ServerTimestamp(st) => DecodedPacketPayload::ServerTimestamp(st.timestamp),
            PacketType::OwnShip(os) => DecodedPacketPayload::OwnShip(os),
            PacketType::SetWeaponLock(wl) => DecodedPacketPayload::SetWeaponLock(wl),
            PacketType::ServerTick(tick) => DecodedPacketPayload::ServerTick(*tick),
            PacketType::SubController(sc) => DecodedPacketPayload::SubController(sc),
            PacketType::ShotTracking(st) => DecodedPacketPayload::ShotTracking(st),
            PacketType::GunMarker(gm) => DecodedPacketPayload::GunMarker(gm),
            PacketType::InitFlag(flag) => DecodedPacketPayload::InitFlag(*flag),
            PacketType::InitMarker => DecodedPacketPayload::InitMarker,
        }
    }

    fn extract_vec3(val: Option<&ArgValue>) -> Vec3 {
        match val {
            Some(ArgValue::Vector3((x, y, z))) => Vec3::new(*x, *y, *z),
            Some(ArgValue::Array(a)) if a.len() >= 3 => {
                let x: f32 = (&a[0]).try_into().unwrap_or(0.0);
                let y: f32 = (&a[1]).try_into().unwrap_or(0.0);
                let z: f32 = (&a[2]).try_into().unwrap_or(0.0);
                Vec3::new(x, y, z)
            }
            _ => Vec3::default(),
        }
    }

    /// Extract a world-space position from a packet argument.
    fn extract_world_pos(val: Option<&ArgValue>) -> WorldPos {
        WorldPos(Self::extract_vec3(val))
    }

    fn from_entity_method(decoder: &PacketDecoder<'_>, packet: &'rawpacket EntityMethodPacket<'argtype>) -> Self {
        let version = &decoder.version;
        let audit = decoder.audit;
        let battle_constants = decoder.battle_constants;
        let common_constants = decoder.common_constants;
        let ships_constants = decoder.ships_constants;
        let player_member_map = decoder.player_member_map;
        let bot_member_map = decoder.bot_member_map;
        let entity_id = &packet.entity_id;
        let method = &packet.method;
        let args = &packet.args;
        match *method {
            "onChatMessage" => {
                let target = match &args[1] {
                    ArgValue::String(s) => s,
                    _ => panic!("foo"),
                };
                let message = match &args[2] {
                    ArgValue::String(s) => s,
                    _ => panic!("foo"),
                };
                let sender_id = match &args[0] {
                    ArgValue::Int32(i) => i,
                    _ => panic!("foo"),
                };
                let mut extra_data = None;
                if *sender_id == 0 && args.len() >= 4 {
                    let extra = wowsunpack::pickle::value_from_slice(
                        args[3].string_ref().expect("failed"),
                        pickled::de::DeOptions::new(),
                    )
                    .expect("value is not pickled");
                    let mut extra_dict: HashMap<String, Value> = HashMap::from_iter(
                        extra.dict().expect("value is not a dictionary").inner().iter().map(|(key, value)| {
                            let key = match key {
                                pickled::HashableValue::Bytes(bytes) => {
                                    String::from_utf8(bytes.inner().clone()).expect("key is not a valid utf-8 sequence")
                                }
                                pickled::HashableValue::String(string) => string.inner().clone(),
                                other => {
                                    panic!("unexpected key type {:?}", other)
                                }
                            };

                            let value = match value {
                                Value::Bytes(bytes) => {
                                    if let Ok(result) = String::from_utf8(bytes.inner().clone()) {
                                        Value::String(result.into())
                                    } else {
                                        Value::Bytes(bytes.clone())
                                    }
                                }
                                other => other.clone(),
                            };

                            (key, value)
                        }),
                    );

                    let extra = ChatMessageExtra {
                        pre_battle_sign: extra_dict
                            .remove("preBattleSign")
                            .unwrap()
                            .i64()
                            .expect("preBattleSign is not an i64"),
                        pre_battle_id: extra_dict
                            .remove("prebattleId")
                            .unwrap()
                            .i64()
                            .expect("preBattleId is not an i64"),
                        player_clan_tag: extra_dict
                            .remove("playerClanTag")
                            .unwrap()
                            .string()
                            .expect("playerClanTag is not a string")
                            .inner()
                            .clone(),
                        typ: extra_dict.remove("type").unwrap().i64().expect("type is not an i64"),
                        player_avatar_id: EntityId::from(
                            extra_dict.remove("playerAvatarId").unwrap().i64().expect("playerAvatarId is not an i64"),
                        ),
                        player_name: extra_dict
                            .remove("playerName")
                            .unwrap()
                            .string()
                            .expect("playerName is not a string")
                            .inner()
                            .clone(),
                    };

                    assert!(extra_dict.is_empty());

                    extra_data = Some(extra);
                }
                DecodedPacketPayload::Chat {
                    entity_id: *entity_id,
                    // Account ids are unsigned 32-bit on the wire; sign-extending
                    // ids >= 2^31 would never match the positive id from arena
                    // state / replay metadata, leaving senders unresolved.
                    sender_id: AccountId::from(*sender_id as u32),
                    audience: std::str::from_utf8(target).unwrap_or(""),
                    message: std::str::from_utf8(message).unwrap_or(""),
                    extra_data,
                }
            }
            "receive_CommonCMD" => {
                // The method signature changed at 12.7.0: older clients send a
                // binary `(audience, sender, line, a, b)` arg tuple; 12.7.0+ send
                // `(sender, command)` where `command` is a channel-name blob.
                let (sender_id, message, is_global) = if version.is_at_least(&Version::from_client_exe("12,7,0,0")) {
                    // The sender is an unsigned account id, so it arrives as a Uint32
                    // (not Int32); `as_i32` accepts any integer variant. Tolerate
                    // arg-layout drift across versions rather than panicking, which
                    // would abort the whole replay parse.
                    let sender = args.first().and_then(|a| a.as_i32()).unwrap_or(0);
                    let (message_type, is_global) = match args.get(1).and_then(|a| a.blob_ref()) {
                        Some(blob) => parse_receive_common_cmd_blob(blob),
                        None => {
                            tracing::warn!("receive_CommonCMD: second argument is not a blob");
                            (VoiceLine::Unknown(0), false)
                        }
                    };

                    (sender, message_type, is_global)
                } else {
                    let (audience, sender_id, line, a, b) = unpack_rpc_args!(args, u8, i32, u8, u32, u64);
                    // Audience is team(0)/all(1); default unknown values to team
                    // rather than aborting the whole replay.
                    let is_global = audience == 1;
                    let message = match line {
                        1 => VoiceLine::AttentionToSquare(a, b as u32),
                        2 => VoiceLine::QuickTactic(a as u16, b),
                        3 => VoiceLine::RequestingSupport(None),
                        5 => VoiceLine::Wilco,
                        6 => VoiceLine::Negative,
                        7 => VoiceLine::WellDone, // TODO: Find the corresponding field
                        8 => VoiceLine::FairWinds,
                        9 => VoiceLine::Curses,
                        10 => VoiceLine::DefendTheBase,
                        11 => VoiceLine::ProvideAntiAircraft,
                        12 => VoiceLine::Retreat(if b != 0 { Some(b as i32) } else { None }),
                        13 => VoiceLine::IntelRequired,
                        14 => VoiceLine::SetSmokeScreen,
                        15 => VoiceLine::UsingRadar,
                        16 => VoiceLine::UsingHydroSearch,
                        17 => VoiceLine::FollowMe,
                        18 => VoiceLine::MapPointAttention(a as f32, b as f32),
                        19 => VoiceLine::UsingSubmarineLocator,
                        _ => {
                            eprintln!("Warning: Unknown voice line {} a={:x} b={:x}!", line, a, b);
                            VoiceLine::Unknown(line as i64)
                        }
                    };

                    (sender_id, message, is_global)
                };

                // let (audience, sender_id, line, a, b) = unpack_rpc_args!(args, u8, i32, u8, u32, u64);

                // Account ids are unsigned 32-bit on the wire (see onChatMessage).
                DecodedPacketPayload::VoiceLine { sender_id: AccountId::from(sender_id as u32), is_global, message }
            }
            "onGameRoomStateChanged" => {
                let player_states = wowsunpack::pickle::value_from_slice(
                    args[0].blob_ref().expect("player_states arg is not a blob"),
                    pickled::de::DeOptions::new(),
                )
                .expect("failed to deserialize player_states");

                let player_states = try_convert_pickle_to_string(player_states);

                let mut players_out = vec![];
                if let pickled::value::Value::List(players) = &player_states {
                    for player in players.inner().iter() {
                        let raw_values = convert_flat_dict_to_real_dict(player);

                        let mapped_values = PlayerStateData::convert_raw_dict_with_member_map(
                            &raw_values,
                            version,
                            false,
                            player_member_map,
                        );
                        players_out.push(mapped_values);
                    }
                }
                DecodedPacketPayload::OnGameRoomStateChanged { player_states: players_out }
            }
            "onNewPlayerSpawnedInBattle" => {
                // Args: playersData (BLOB), botsData (BLOB), observersData (BLOB)
                // Same pickle format as onArenaStateReceived player/bot lists.
                let mut players_out = vec![];
                if let Some(ArgValue::Blob(blob)) = args.first()
                    && let Ok(value) = wowsunpack::pickle::value_from_slice(blob, pickled::de::DeOptions::new())
                {
                    let value = try_convert_pickle_to_string(value);
                    if let pickled::value::Value::List(players) = &value {
                        for player in players.inner().iter() {
                            players_out.extend(PlayerStateData::from_pickle(
                                player,
                                version,
                                false,
                                player_member_map,
                                bot_member_map,
                            ));
                        }
                    }
                }

                let mut bots_out = vec![];
                if let Some(ArgValue::Blob(blob)) = args.get(1)
                    && let Ok(value) = wowsunpack::pickle::value_from_slice(blob, pickled::de::DeOptions::new())
                {
                    let value = try_convert_pickle_to_string(value);
                    if let pickled::value::Value::List(bots) = &value {
                        for bot in bots.inner().iter() {
                            bots_out.extend(PlayerStateData::from_pickle(
                                bot,
                                version,
                                true,
                                player_member_map,
                                bot_member_map,
                            ));
                        }
                    }
                }

                DecodedPacketPayload::NewPlayerSpawnedInBattle { player_states: players_out, bot_states: bots_out }
            }
            "onArenaStateReceived" => {
                let (arg0, arg1) = unpack_rpc_args!(args, i64, i8);

                let value = wowsunpack::pickle::value_from_slice(
                    match &args[2] {
                        ArgValue::Blob(x) => x,
                        _ => panic!("foo"),
                    },
                    pickled::de::DeOptions::new(),
                )
                .unwrap();

                let value = match value {
                    pickled::value::Value::Dict(d) => d,
                    _ => panic!(),
                };
                let mut arg2 = HashMap::new();
                for (k, v) in value.inner().iter() {
                    let k = match k {
                        pickled::value::HashableValue::I64(i) => *i,
                        _ => panic!(),
                    };
                    let v = match v {
                        pickled::value::Value::List(l) => l,
                        _ => panic!(),
                    };
                    let v: Vec<_> = v
                        .inner()
                        .iter()
                        .map(|elem| match elem {
                            pickled::value::Value::Dict(d) => Some(
                                d.inner()
                                    .iter()
                                    .map(|(k, v)| {
                                        let k = match k {
                                            pickled::value::HashableValue::Bytes(b) => {
                                                std::str::from_utf8(b.inner()).unwrap().to_string()
                                            }
                                            _ => panic!(),
                                        };
                                        let v = format!("{:?}", v);
                                        (k, v)
                                    })
                                    .collect(),
                            ),
                            pickled::value::Value::None => None,
                            _ => panic!(),
                        })
                        .collect();
                    arg2.insert(k, v);
                }

                let value = wowsunpack::pickle::value_from_slice(
                    match &args[3] {
                        ArgValue::Blob(x) => x,
                        _ => panic!("foo"),
                    },
                    pickled::de::DeOptions::new(),
                )
                .unwrap();
                let value = try_convert_pickle_to_string(value);

                let mut players_out = vec![];
                if let pickled::value::Value::List(players) = &value {
                    for player in players.inner().iter() {
                        players_out.extend(PlayerStateData::from_pickle(
                            player,
                            version,
                            false,
                            player_member_map,
                            bot_member_map,
                        ));
                    }
                }

                let mut bots_out = vec![];
                if let Some(ArgValue::Blob(blob)) = args.get(4)
                    && let Ok(value) = wowsunpack::pickle::value_from_slice(blob, pickled::de::DeOptions::new())
                {
                    let value = try_convert_pickle_to_string(value);
                    if let pickled::value::Value::List(bots) = &value {
                        for bot in bots.inner().iter() {
                            bots_out.extend(PlayerStateData::from_pickle(
                                bot,
                                version,
                                true,
                                player_member_map,
                                bot_member_map,
                            ));
                        }
                    }
                }

                DecodedPacketPayload::OnArenaStateReceived {
                    arena_id: arg0,
                    team_build_type_id: arg1,
                    pre_battles_info: arg2,
                    player_states: players_out,
                    bot_states: bots_out,
                }
            }
            "receiveDamageStat" => {
                let value = wowsunpack::pickle::value_from_slice(
                    match &args[0] {
                        ArgValue::Blob(x) => x,
                        _ => panic!("foo"),
                    },
                    pickled::de::DeOptions::new(),
                )
                .unwrap();

                let mut stats = vec![];
                match value {
                    pickled::value::Value::Dict(d) => {
                        for (k, v) in d.inner().iter() {
                            let (weapon_raw, category_raw) = match k {
                                pickled::value::HashableValue::Tuple(t) => {
                                    let t = t.inner();
                                    assert!(t.len() == 2);
                                    (
                                        match &t[0] {
                                            pickled::value::HashableValue::I64(i) => *i,
                                            _ => panic!("foo"),
                                        },
                                        match &t[1] {
                                            pickled::value::HashableValue::I64(i) => *i,
                                            _ => panic!("foo"),
                                        },
                                    )
                                }
                                _ => panic!("foo"),
                            };
                            let (count, total) = match v {
                                pickled::value::Value::List(t) => {
                                    let t = t.inner();
                                    assert!(t.len() == 2);
                                    (
                                        match &t[0] {
                                            pickled::value::Value::I64(i) => *i,
                                            _ => panic!("foo"),
                                        },
                                        match &t[1] {
                                            pickled::value::Value::F64(i) => *i,
                                            // Spotting damage can be sent as integer 0
                                            pickled::value::Value::I64(i) => *i as f64,
                                            _ => panic!("foo"),
                                        },
                                    )
                                }
                                _ => panic!("foo"),
                            };

                            let weapon = DamageStatWeapon::from_id(weapon_raw as i32, battle_constants, *version)
                                .unwrap_or_else(|| Recognized::Unknown(weapon_raw.to_string()));
                            let category = DamageStatCategory::from_id(category_raw as i32, battle_constants, *version)
                                .unwrap_or_else(|| Recognized::Unknown(category_raw.to_string()));
                            stats.push(DamageStatEntry { weapon, category, count, total });
                        }
                    }
                    _ => panic!("foo"),
                }
                DecodedPacketPayload::DamageStat(stats)
            }
            "receiveVehicleDeath" => {
                let (victim, killer, cause) = unpack_rpc_args!(args, i32, i32, u32);
                let cause = match battle_constants.death_reason(cause as i32) {
                    Some(name) => DeathCause::from_name(name, *version),
                    None if audit => {
                        return DecodedPacketPayload::Audit(format!(
                            "receiveVehicleDeath(victim={}, killer={}, unknown cause {})",
                            victim, killer, cause
                        ));
                    }
                    None => Some(Recognized::Unknown(format!("{}", cause))),
                };
                DecodedPacketPayload::ShipDestroyed {
                    victim: EntityId::from(victim),
                    // receiveVehicleDeath writes killer 0 when no ship is responsible.
                    killer: (killer != 0).then(|| EntityId::from(killer)),
                    cause,
                }
            }
            "onRibbon" => {
                let (ribbon_id,) = unpack_rpc_args!(args, i8);
                let ribbon = match ribbon_id {
                    1 => Ribbon::TorpedoHit,
                    3 => Ribbon::PlaneShotDown,
                    4 => Ribbon::Incapacitation,
                    5 => Ribbon::Destroyed,
                    6 => Ribbon::SetFire,
                    7 => Ribbon::Flooding,
                    8 => Ribbon::Citadel,
                    9 => Ribbon::Defended,
                    10 => Ribbon::Captured,
                    11 => Ribbon::AssistedInCapture,
                    13 => Ribbon::SecondaryHit,
                    14 => Ribbon::OverPenetration,
                    15 => Ribbon::Penetration,
                    16 => Ribbon::NonPenetration,
                    17 => Ribbon::Ricochet,
                    19 => Ribbon::Spotted,
                    21 => Ribbon::DiveBombPenetration,
                    25 => Ribbon::RocketPenetration,
                    26 => Ribbon::RocketNonPenetration,
                    27 => Ribbon::ShotDownByAircraft,
                    28 => Ribbon::TorpedoProtectionHit,
                    30 => Ribbon::RocketTorpedoProtectionHit,
                    31 => Ribbon::DepthChargeHit,
                    33 => Ribbon::BuffSeized,
                    39 => Ribbon::SonarOneHit,
                    40 => Ribbon::SonarTwoHits,
                    41 => Ribbon::SonarNeutralized,
                    other => {
                        if audit {
                            return DecodedPacketPayload::Audit(format!("onRibbon(unknown ribbon {other})"));
                        }
                        Ribbon::Unknown(other)
                    }
                };
                DecodedPacketPayload::Ribbon(ribbon)
            }
            "receiveDamagesOnShip" => {
                // ARRAY<DAMAGES>, DAMAGES = { vehicleID: ENTITY_ID, damage: FLOAT }.
                let Some(ArgValue::Array(elems)) = args.first() else {
                    return DecodedPacketPayload::EntityMethod(packet);
                };
                let mut v = vec![];
                for elem in elems {
                    let ArgValue::FixedDict(map) = elem else {
                        continue;
                    };
                    let (Some(aggressor_raw), Some(damage)) =
                        (map.get("vehicleID").and_then(|a| a.as_i32()), map.get("damage").and_then(|a| a.as_f32()))
                    else {
                        continue;
                    };
                    v.push(DamageReceived { aggressor: EntityId::from(aggressor_raw), damage });
                }
                DecodedPacketPayload::DamageReceived { victim: *entity_id, aggressors: v }
            }
            "onCheckGamePing" => {
                let (ping,) = unpack_rpc_args!(args, u64);
                DecodedPacketPayload::CheckPing(ping)
            }
            "updateMinimapVisionInfo" => {
                let v = match &args[0] {
                    ArgValue::Array(a) => a,
                    _ => panic!(),
                };
                let mut updates = vec![];
                for minimap_update in v.iter() {
                    let minimap_update = match minimap_update {
                        ArgValue::FixedDict(m) => m,
                        _ => panic!(),
                    };
                    let vehicle_id = minimap_update.get("vehicleID").unwrap();

                    let packed_data: u32 = minimap_update.get("packedData").unwrap().try_into().unwrap();
                    let update = RawMinimapUpdate::from_bytes(packed_data.to_le_bytes());
                    let heading = update.heading() as f32 / 256. * 360. - 180.;

                    // Check raw 11-bit values for the sentinel (0, 0) before float
                    // conversion to avoid any floating-point precision issues.
                    // Raw 0 maps to -2500 in world coords (the Python renderer
                    // checks `x != -2500 or y != -2500`).
                    let is_sentinel = update.x() == 0 && update.y() == 0;

                    let x = update.x() as f32 / 512. - 1.5;
                    let y = update.y() as f32 / 512. - 1.5;

                    updates.push(MinimapUpdate {
                        entity_id: match vehicle_id {
                            ArgValue::Uint32(u) => EntityId::from(*u),
                            _ => panic!(),
                        },
                        position: NormalizedPos::new(x, y),
                        heading,
                        is_sentinel,
                        disappearing: update.is_disappearing(),
                        unknown: update.unknown(),
                    })
                }

                let args1 = match &args[1] {
                    ArgValue::Array(a) => a,
                    _ => panic!(),
                };

                DecodedPacketPayload::MinimapUpdate { updates, arg1: args1 }
            }
            "onBattleEnd" => {
                let (winning_team, finish_type) = if args.len() >= 2 {
                    let (winning_team, raw_finish) = unpack_rpc_args!(args, i8, u8);
                    let ft = if let Some(ft) = FinishType::from_id(raw_finish as i32, battle_constants, *version) {
                        ft
                    } else {
                        Recognized::Unknown(format!("{}", raw_finish))
                    };
                    (Some(winning_team), Some(ft))
                } else {
                    (None, None)
                };
                DecodedPacketPayload::BattleEnd { winning_team, finish_type }
            }
            "consumableUsed" | "onConsumableUsed" => {
                // In 15.2+ the first arg changed from CONSUMABLE_ID (a plain integer) to
                // CONSUMABLE_USAGE_PARAMS (a packed struct serialized as a Blob).
                let is_new_format = version.is_at_least(&Version::base(15, 2, 0));
                let (raw_consumable, usage_params): (i32, Option<ConsumableUsageParams>) = if is_new_format {
                    let Some(ArgValue::Blob(blob)) = args.first() else {
                        error!("onConsumableUsed (15.2+): expected Blob arg, got: {:?}", args.first());
                        return DecodedPacketPayload::EntityMethod(packet);
                    };
                    let Some((raw_consumable, usage_params)) = parse_consumable_usage_blob(blob) else {
                        error!("onConsumableUsed (15.2+): unexpected blob: {:?}", blob);
                        return DecodedPacketPayload::EntityMethod(packet);
                    };
                    (raw_consumable, Some(usage_params))
                } else {
                    let id = match &args[0] {
                        ArgValue::Int8(v) => *v as i32,
                        ArgValue::Uint8(v) => *v as i32,
                        ArgValue::Int16(v) => *v as i32,
                        ArgValue::Uint16(v) => *v as i32,
                        ArgValue::Int32(v) => *v,
                        other => {
                            error!("onConsumableUsed (pre-15.2): unexpected arg type: {:?}", other);
                            return DecodedPacketPayload::EntityMethod(packet);
                        }
                    };
                    (id, None)
                };
                let duration: f32 = match &args[1] {
                    ArgValue::Float32(v) => *v,
                    ArgValue::Float64(v) => *v as f32,
                    other => {
                        error!("onConsumableUsed: unexpected duration arg type: {:?}", other);
                        return DecodedPacketPayload::EntityMethod(packet);
                    }
                };
                // Try runtime-loaded consumable types from game data first
                let consumable = if let Some(c) = Consumable::from_id(raw_consumable, common_constants, *version) {
                    c
                } else if audit {
                    return DecodedPacketPayload::Audit(format!(
                        "consumableUsed({},{},{})",
                        entity_id, raw_consumable, duration
                    ));
                } else {
                    Recognized::Unknown(format!("{}", raw_consumable))
                };

                DecodedPacketPayload::Consumable {
                    entity: *entity_id,
                    consumable,
                    duration: Some(Seconds::new(duration)),
                    usage_params,
                }
            }
            // A squadron's consumable, sent to the Avatar. The usage blob has the
            // `onConsumableUsed` (15.2+) layout; the caster is the squadron's owner.
            "squadronConsumableUsed" if version.is_at_least(&Version::base(15, 2, 0)) => {
                let plane_id = match args.first() {
                    Some(ArgValue::Int64(v)) => PlaneId::from(*v),
                    Some(ArgValue::Uint64(v)) => PlaneId::from(*v),
                    other => {
                        error!("squadronConsumableUsed: unexpected plane id arg: {:?}", other);
                        return DecodedPacketPayload::EntityMethod(packet);
                    }
                };
                let Some(ArgValue::Blob(blob)) = args.get(1) else {
                    error!("squadronConsumableUsed: expected Blob arg, got: {:?}", args.get(1));
                    return DecodedPacketPayload::EntityMethod(packet);
                };
                let Some((raw_consumable, usage_params)) = parse_consumable_usage_blob(blob) else {
                    error!("squadronConsumableUsed: unexpected blob: {:?}", blob);
                    return DecodedPacketPayload::EntityMethod(packet);
                };
                let consumable = if let Some(c) = Consumable::from_id(raw_consumable, common_constants, *version) {
                    c
                } else if audit {
                    return DecodedPacketPayload::Audit(format!("squadronConsumableUsed({plane_id},{raw_consumable})"));
                } else {
                    Recognized::Unknown(format!("{raw_consumable}"))
                };

                DecodedPacketPayload::Consumable {
                    entity: plane_id.owner_id(),
                    consumable,
                    duration: None,
                    usage_params: Some(usage_params),
                }
            }
            "updateDetectionBySurfaceHydrophone" => {
                let detected = match args.first() {
                    Some(ArgValue::Uint8(v)) => *v != 0,
                    Some(ArgValue::Int8(v)) => *v != 0,
                    _ => return DecodedPacketPayload::EntityMethod(packet),
                };
                DecodedPacketPayload::DetectedByHydrophone { detected }
            }
            "updateSurfaceHydrophone" | "updateSurfaceHydrophoneBroadcast" => {
                // The two channels carry different dicts: SURFACE_HYDROPHONE_ZONE_INFO
                // has a zoneID, SURFACE_BROADCAST_ZONE_INFO does not.
                let broadcast = *method == "updateSurfaceHydrophoneBroadcast";
                let Some(ArgValue::Array(entries)) = args.first() else {
                    return DecodedPacketPayload::EntityMethod(packet);
                };
                let mut contacts = Vec::new();
                for entry in entries.iter() {
                    let ArgValue::FixedDict(dict) = entry else { continue };
                    let (Some(entity), Some(ArgValue::Vector2((x, z)))) =
                        (dict.get("entityID").and_then(ArgValue::as_i32), dict.get("position2D"))
                    else {
                        continue;
                    };
                    contacts.push(HydrophoneZoneContact {
                        zone_id: dict.get("zoneID").and_then(ArgValue::as_u32).map(|z| z as u8),
                        entity_id: EntityId::from(entity),
                        position: WorldPos2D { x: *x, z: *z },
                    });
                }
                DecodedPacketPayload::HydrophoneContacts { contacts, broadcast }
            }
            "surfaceHydrophoneRemoveTarget" => {
                let Some(entity) = args.first().and_then(ArgValue::as_i32) else {
                    return DecodedPacketPayload::EntityMethod(packet);
                };
                DecodedPacketPayload::HydrophoneContactLost { entity: EntityId::from(entity) }
            }
            "clearSubmarineHydrophone" | "hideHydrophoneIndicator" => DecodedPacketPayload::HydrophoneCleared,
            "addSubmarineHydrophoneTargets" => {
                let Some(ArgValue::Array(entries)) = args.first() else {
                    return DecodedPacketPayload::EntityMethod(packet);
                };
                let mut contacts = Vec::new();
                for entry in entries.iter() {
                    let ArgValue::FixedDict(dict) = entry else { continue };
                    let (Some(entity), Some(params_id), Some(ArgValue::Vector3((x, y, z))), Some(yaw), Some(pitch)) = (
                        dict.get("entityID").and_then(ArgValue::as_i32),
                        dict.get("paramsID").and_then(ArgValue::as_u32),
                        dict.get("position"),
                        dict.get("yaw").and_then(ArgValue::as_f32),
                        dict.get("pitch").and_then(ArgValue::as_f32),
                    ) else {
                        continue;
                    };
                    contacts.push(SubmarineHydrophoneContact {
                        entity_id: EntityId::from(entity),
                        params_id: GameParamId::from(params_id),
                        position: WorldPos::new(*x, *y, *z),
                        yaw,
                        pitch,
                    });
                }
                let zone_life_time =
                    args.get(1).and_then(ArgValue::as_u32).map(|secs| Duration::from_secs(secs as u64));
                DecodedPacketPayload::SubmarineHydrophoneContacts { holder: *entity_id, contacts, zone_life_time }
            }
            "receiveArtilleryShots" => {
                let salvos_array = match &args[0] {
                    ArgValue::Array(a) => a,
                    _ => return DecodedPacketPayload::EntityMethod(packet),
                };
                let mut salvos = Vec::new();
                for salvo_val in salvos_array.iter() {
                    let salvo_dict = match salvo_val {
                        ArgValue::FixedDict(m) => m,
                        _ => continue,
                    };
                    let owner_id: i32 = salvo_dict.get("ownerID").and_then(ArgValue::as_i32).unwrap_or(0);
                    let params_id: u32 = salvo_dict.get("paramsID").and_then(ArgValue::as_u32).unwrap_or(0);
                    let salvo_id: u32 = salvo_dict.get("salvoID").and_then(ArgValue::as_u32).unwrap_or(0);
                    let shots_array = match salvo_dict.get("shots") {
                        Some(ArgValue::Array(a)) => a,
                        _ => continue,
                    };
                    let mut shots = Vec::new();
                    for shot_val in shots_array.iter() {
                        let shot_dict = match shot_val {
                            ArgValue::FixedDict(m) => m,
                            _ => continue,
                        };
                        let pos = Self::extract_world_pos(shot_dict.get("pos"));
                        let pitch: f32 = shot_dict.get("pitch").and_then(ArgValue::as_f32).unwrap_or(0.0);
                        let speed: f32 = shot_dict.get("speed").and_then(ArgValue::as_f32).unwrap_or(0.0);
                        let tar_pos = Self::extract_world_pos(shot_dict.get("tarPos"));
                        let shot_id: u32 = shot_dict.get("shotID").and_then(ArgValue::as_u32).unwrap_or(0);
                        let gun_barrel_id: u16 = match shot_dict.get("gunBarrelID") {
                            Some(ArgValue::Uint16(v)) => *v,
                            Some(ArgValue::Int16(v)) => *v as u16,
                            Some(ArgValue::Uint8(v)) => *v as u16,
                            _ => 0,
                        };
                        let server_time_left: f32 =
                            shot_dict.get("serverTimeLeft").and_then(ArgValue::as_f32).unwrap_or(0.0);
                        let shooter_height: f32 =
                            shot_dict.get("shooterHeight").and_then(ArgValue::as_f32).unwrap_or(0.0);
                        let hit_distance: f32 = shot_dict.get("hitDistance").and_then(ArgValue::as_f32).unwrap_or(0.0);
                        shots.push(ArtilleryShotData {
                            origin: pos,
                            pitch,
                            speed,
                            target: tar_pos,
                            shot_id: ShotId::from(shot_id),
                            gun_barrel_id,
                            server_time_left,
                            shooter_height,
                            hit_distance,
                        });
                    }
                    salvos.push(ArtillerySalvo {
                        owner_id: EntityId::from(owner_id),
                        params_id: GameParamId::from(params_id),
                        salvo_id,
                        shots,
                    });
                }
                DecodedPacketPayload::ArtilleryShots { avatar_id: AvatarId::from(*entity_id), salvos }
            }
            "shootOnClient" => {
                let Some(weapon_type_raw) = args.first().and_then(ArgValue::as_u32) else {
                    return DecodedPacketPayload::EntityMethod(packet);
                };
                let gun_bits = GunBits::from(args.get(1).and_then(ArgValue::as_u32).unwrap_or(0));
                DecodedPacketPayload::WeaponFired {
                    entity: *entity_id,
                    weapon_type: WeaponType::from_raw(weapon_type_raw),
                    gun_bits,
                }
            }
            "shootATBAGuns" => {
                let Some(gun_bits_raw) = args.first().and_then(ArgValue::as_u32) else {
                    return DecodedPacketPayload::EntityMethod(packet);
                };
                DecodedPacketPayload::WeaponFired {
                    entity: *entity_id,
                    weapon_type: Some(Recognized::Known(WeaponType::Secondaries)),
                    gun_bits: GunBits::from(gun_bits_raw),
                }
            }
            "receiveTorpedoes" => {
                let salvos_array = match &args[0] {
                    ArgValue::Array(a) => a,
                    _ => return DecodedPacketPayload::EntityMethod(packet),
                };
                let mut torpedoes = Vec::new();
                for salvo_val in salvos_array.iter() {
                    let salvo_dict = match salvo_val {
                        ArgValue::FixedDict(m) => m,
                        _ => continue,
                    };
                    let owner_id: i32 = salvo_dict.get("ownerID").and_then(ArgValue::as_i32).unwrap_or(0);
                    let params_id: u32 = salvo_dict.get("paramsID").and_then(ArgValue::as_u32).unwrap_or(0);
                    let salvo_id: u32 = salvo_dict.get("salvoID").and_then(ArgValue::as_u32).unwrap_or(0);
                    let skin_id: u32 = salvo_dict.get("skinID").and_then(ArgValue::as_u32).unwrap_or(0);
                    let torps_array = match salvo_dict.get("torpedoes") {
                        Some(ArgValue::Array(a)) => a,
                        _ => continue,
                    };
                    for torp_val in torps_array.iter() {
                        let torp_dict = match torp_val {
                            ArgValue::FixedDict(m) => m,
                            _ => continue,
                        };
                        let pos = Self::extract_world_pos(torp_dict.get("pos"));
                        let dir = Direction(Self::extract_vec3(torp_dict.get("dir")));
                        let shot_id: u32 = torp_dict.get("shotID").and_then(ArgValue::as_u32).unwrap_or(0);
                        let armed = match torp_dict.get("armed") {
                            Some(ArgValue::Uint8(v)) => *v != 0,
                            Some(ArgValue::Int8(v)) => *v != 0,
                            _ => false,
                        };
                        let maneuver_dump = torp_dict.get("maneuverDump").and_then(|v| {
                            let d = match v {
                                ArgValue::FixedDict(d) => d,
                                ArgValue::NullableFixedDict(Some(d)) => d,
                                _ => return None,
                            };
                            Some(TorpedoManeuverDump {
                                target_yaw: d.get("targetYaw").and_then(ArgValue::as_f32).unwrap_or(0.0),
                                change_time: d.get("changeTime").and_then(ArgValue::as_f32).unwrap_or(0.0),
                                stop_time: d.get("stopTime").and_then(ArgValue::as_f32).unwrap_or(0.0),
                                current_time: d.get("currentTime").and_then(ArgValue::as_f32).unwrap_or(0.0),
                                yaw_speed: d.get("yawSpeed").and_then(ArgValue::as_f32).unwrap_or(0.0),
                                arm_pos: Self::extract_world_pos(d.get("armPos")),
                                final_pos: Self::extract_world_pos(d.get("finalPos")),
                            })
                        });
                        let acoustic_dump = torp_dict.get("acousticDump").and_then(|v| {
                            let d = match v {
                                ArgValue::FixedDict(d) => d,
                                ArgValue::NullableFixedDict(Some(d)) => d,
                                _ => return None,
                            };
                            Some(TorpedoAcousticDump {
                                is_chasing_target: match d.get("isChasingTarget") {
                                    Some(ArgValue::Uint8(v)) => *v != 0,
                                    Some(ArgValue::Int8(v)) => *v != 0,
                                    _ => false,
                                },
                                prediction_lost: match d.get("predictionLost") {
                                    Some(ArgValue::Uint8(v)) => *v != 0,
                                    Some(ArgValue::Int8(v)) => *v != 0,
                                    _ => false,
                                },
                                modificators_level: match d.get("modificatorsLevel") {
                                    Some(ArgValue::Uint8(v)) => *v,
                                    Some(ArgValue::Int8(v)) => *v as u8,
                                    _ => 0,
                                },
                                activation_time: d.get("activationTime").and_then(ArgValue::as_f32).unwrap_or(0.0),
                                degradation_time: d.get("degradationTime").and_then(ArgValue::as_f32).unwrap_or(0.0),
                                speed_coef: d.get("speedCoef").and_then(ArgValue::as_f32).unwrap_or(0.0),
                                rotation_yaw: d.get("rotationYaw").and_then(ArgValue::as_f32).unwrap_or(0.0),
                                vertical_speed: d.get("verticalSpeed").and_then(ArgValue::as_f32).unwrap_or(0.0),
                                target_yaw: d.get("targetYaw").and_then(ArgValue::as_f32).unwrap_or(0.0),
                                target_depth: d.get("targetDepth").and_then(ArgValue::as_f32).unwrap_or(0.0),
                            })
                        });
                        torpedoes.push(TorpedoData {
                            owner_id: EntityId::from(owner_id),
                            params_id: GameParamId::from(params_id),
                            salvo_id,
                            skin_id: GameParamId::from(skin_id),
                            shot_id: ShotId::from(shot_id),
                            origin: pos,
                            direction: dir,
                            armed,
                            maneuver_dump,
                            acoustic_dump,
                        });
                    }
                }
                DecodedPacketPayload::TorpedoesReceived { avatar_id: AvatarId::from(*entity_id), torpedoes }
            }
            "receiveShotKills" => {
                // SHOTKILLS_PACK: Array of { ownerID: PLAYER_ID, hitType: UINT8, kills: Array<SHOTKILL> }
                // SHOTKILL: { pos: VECTOR3, shotID: SHOT_ID, terminalBallisticsInfo: TERMINAL_BALLISTICS_INFO (AllowNone) }
                let packs = match &args[0] {
                    ArgValue::Array(a) => a,
                    _ => return DecodedPacketPayload::EntityMethod(packet),
                };
                let mut hits = Vec::new();
                for pack in packs {
                    let pack_dict = match pack {
                        ArgValue::FixedDict(d) => d,
                        _ => continue,
                    };
                    let owner_id: i32 = pack_dict.get("ownerID").and_then(ArgValue::as_i32).unwrap_or(0);
                    let hit_type: u8 = match pack_dict.get("hitType") {
                        Some(ArgValue::Uint8(v)) => *v,
                        Some(ArgValue::Int8(v)) => *v as u8,
                        _ => 0,
                    };
                    let kills_array = match pack_dict.get("kills") {
                        Some(ArgValue::Array(a)) => a,
                        _ => continue,
                    };
                    for kill in kills_array {
                        let kill_dict = match kill {
                            ArgValue::FixedDict(d) => d,
                            _ => continue,
                        };
                        let shot_id: u32 = kill_dict.get("shotID").and_then(ArgValue::as_u32).unwrap_or(0);
                        let pos = Self::extract_world_pos(kill_dict.get("pos"));
                        let terminal_ballistics = kill_dict.get("terminalBallisticsInfo").and_then(|v| {
                            let d = match v {
                                ArgValue::FixedDict(d) => d,
                                ArgValue::NullableFixedDict(Some(d)) => d,
                                _ => return None,
                            };
                            let position = Self::extract_world_pos(d.get("position"));
                            let velocity = Velocity(Self::extract_vec3(d.get("velocity")));
                            let detonator_activated = match d.get("detonatorActivated") {
                                Some(ArgValue::Uint8(v)) => *v != 0,
                                Some(ArgValue::Int8(v)) => *v != 0,
                                _ => false,
                            };
                            let material_angle = d.get("materialAngle").and_then(ArgValue::as_f32).unwrap_or(0.0);
                            Some(TerminalBallisticsInfo { position, velocity, detonator_activated, material_angle })
                        });
                        hits.push(ShotHit {
                            owner_id: EntityId::from(owner_id),
                            hit_type: HitType::from_raw(hit_type, ships_constants, version),
                            shot_id: ShotId::from(shot_id),
                            position: pos,
                            terminal_ballistics,
                        });
                    }
                }
                DecodedPacketPayload::ShotKills { avatar_id: AvatarId::from(*entity_id), hits }
            }
            "receivePingerShots" => {
                let Some(ArgValue::Array(entries)) = args.first() else {
                    return DecodedPacketPayload::EntityMethod(packet);
                };
                let mut shots = Vec::with_capacity(entries.len());
                for entry in entries {
                    let ArgValue::FixedDict(dict) = entry else {
                        continue;
                    };
                    let (
                        Some(owner_id),
                        Some(shot_id),
                        Some(ArgValue::Vector3((x, y, z))),
                        Some(yaw),
                        Some(pitch),
                        Some(speed),
                        Some(distance),
                        Some(width),
                        Some(end_width),
                    ) = (
                        dict.get("ownerID").and_then(ArgValue::as_i32),
                        dict.get("shotID").and_then(ArgValue::as_u32),
                        dict.get("pos"),
                        dict.get("yaw").and_then(ArgValue::as_f32),
                        dict.get("pitch").and_then(ArgValue::as_f32),
                        dict.get("speed").and_then(ArgValue::as_f32),
                        dict.get("distance").and_then(ArgValue::as_f32),
                        dict.get("width").and_then(ArgValue::as_f32),
                        dict.get("endWidth").and_then(ArgValue::as_f32),
                    )
                    else {
                        continue;
                    };
                    shots.push(PingerShot {
                        owner_id: EntityId::from(owner_id),
                        shot_id: ShotId::from(shot_id),
                        position: WorldPos::new(*x, *y, *z),
                        yaw: Radians::from(yaw),
                        pitch: Radians::from(pitch),
                        speed,
                        distance: WorldDistance::new(distance),
                        width: WorldDistance::new(width),
                        end_width: WorldDistance::new(end_width),
                    });
                }
                DecodedPacketPayload::PingerShots { avatar_id: AvatarId::from(*entity_id), shots }
            }
            "receivePingerShotKills" => {
                let Some(ArgValue::Array(entries)) = args.first() else {
                    return DecodedPacketPayload::EntityMethod(packet);
                };
                let mut kills = Vec::with_capacity(entries.len());
                for entry in entries {
                    let ArgValue::FixedDict(dict) = entry else {
                        continue;
                    };
                    let (Some(owner_id), Some(shot_id), Some(ArgValue::Vector3((x, y, z))), Some(hit_type)) = (
                        dict.get("ownerID").and_then(ArgValue::as_i32),
                        dict.get("shotID").and_then(ArgValue::as_u32),
                        dict.get("pos"),
                        dict.get("hitType").and_then(ArgValue::as_u32),
                    ) else {
                        continue;
                    };
                    let hit_type = match u8::try_from(hit_type) {
                        Ok(raw) => PingerHitType::from_raw(raw),
                        Err(_) => continue,
                    };
                    kills.push(PingerShotKill {
                        owner_id: EntityId::from(owner_id),
                        shot_id: ShotId::from(shot_id),
                        position: WorldPos::new(*x, *y, *z),
                        hit_type,
                    });
                }
                DecodedPacketPayload::PingerShotKills { avatar_id: AvatarId::from(*entity_id), kills }
            }
            "receiveWaveFromEnemy" => {
                // args: [shooterID PLAYER_ID, localPoint VECTOR3, side INT8, lifetime FLOAT,
                //        currentWidth FLOAT, count UINT8, waveYaw FLOAT, ownerWeaponType WEAPON_TYPE,
                //        isResettable BOOL]
                let (Some(shooter), Some(lifetime), Some(count), Some(wave_yaw), Some(weapon_type)) = (
                    args.first().and_then(ArgValue::as_i32),
                    args.get(3).and_then(ArgValue::as_f32),
                    args.get(5).and_then(ArgValue::as_u32).and_then(|count| u8::try_from(count).ok()),
                    args.get(6).and_then(ArgValue::as_f32),
                    args.get(7).and_then(ArgValue::as_u32),
                ) else {
                    return DecodedPacketPayload::EntityMethod(packet);
                };
                DecodedPacketPayload::WaveHitFromEnemy(WaveHitFromEnemy {
                    target: *entity_id,
                    shooter: EntityId::from(shooter),
                    lifetime: Seconds::new(lifetime),
                    count,
                    wave_yaw: Radians::from(wave_yaw),
                    weapon_type: WeaponType::from_raw(weapon_type),
                    resettable: args.get(8).and_then(ArgValue::as_u32).map(|flag| flag != 0),
                })
            }
            "resetResettableWaveEnemyHits" => DecodedPacketPayload::ResettableWaveHitsReset { entity: *entity_id },
            "receiveTorpedoDirection" => {
                // args: [ownerId PLAYER_ID, torpedoId SHOT_ID(UINT16), serverPos VECTOR3,
                //        targetYaw FLOAT, targetDepth FLOAT, speedCoef FLOAT, curYawSpeed FLOAT,
                //        curPitchSpeed FLOAT, canReachDepth BOOL]. Use width-tolerant integer
                // reads: torpedoId is a UINT16 on the wire and must not bail the decode.
                let Some(owner_id) = args.first().and_then(|a| a.as_i32()).map(EntityId::from) else {
                    return DecodedPacketPayload::EntityMethod(packet);
                };
                let Some(shot_id) = args.get(1).and_then(|a| a.as_u32()).map(ShotId::from) else {
                    return DecodedPacketPayload::EntityMethod(packet);
                };
                let position = Self::extract_world_pos(args.get(2));
                let target_yaw = match args.get(3) {
                    Some(ArgValue::Float32(v)) => *v,
                    _ => return DecodedPacketPayload::EntityMethod(packet),
                };
                let speed_coef = match args.get(5) {
                    Some(ArgValue::Float32(v)) => *v,
                    _ => 1.0,
                };
                DecodedPacketPayload::TorpedoDirection { owner_id, shot_id, position, target_yaw, speed_coef }
            }
            "receive_addMinimapSquadron" => {
                // args: [plane_id, team_id, params_id, position, unknown]
                let plane_id: PlaneId = match &args[0] {
                    ArgValue::Uint64(v) => PlaneId::from(*v),
                    ArgValue::Int64(v) => PlaneId::from(*v),
                    ArgValue::Uint32(v) => PlaneId::from(*v as u64),
                    ArgValue::Int32(v) => PlaneId::from(*v as i64),
                    _ => return DecodedPacketPayload::EntityMethod(packet),
                };
                let team_id: u32 = match &args[1] {
                    ArgValue::Uint32(v) => *v,
                    ArgValue::Int32(v) => *v as u32,
                    ArgValue::Uint64(v) => *v as u32,
                    ArgValue::Int64(v) => *v as u32,
                    ArgValue::Uint8(v) => *v as u32,
                    ArgValue::Int8(v) => *v as u32,
                    _ => return DecodedPacketPayload::EntityMethod(packet),
                };
                let params_id: u64 = match &args[2] {
                    ArgValue::Uint64(v) => *v,
                    ArgValue::Int64(v) => *v as u64,
                    ArgValue::Uint32(v) => *v as u64,
                    ArgValue::Int32(v) => *v as u64,
                    _ => return DecodedPacketPayload::EntityMethod(packet),
                };
                let position = match &args[3] {
                    ArgValue::Array(a) if a.len() >= 2 => {
                        let x: f32 = (&a[0]).try_into().unwrap_or(0.0);
                        let y: f32 = (&a[1]).try_into().unwrap_or(0.0);
                        (x, y)
                    }
                    ArgValue::Vector2((x, y)) => (*x, *y),
                    _ => return DecodedPacketPayload::EntityMethod(packet),
                };
                DecodedPacketPayload::PlaneAdded {
                    entity_id: *entity_id,
                    plane_id,
                    team_id,
                    params_id: GameParamId::from(params_id),
                    position: WorldPos2D { x: position.0, z: position.1 },
                }
            }
            "receive_removeMinimapSquadron" => {
                let plane_id: PlaneId = match &args[0] {
                    ArgValue::Uint64(v) => PlaneId::from(*v),
                    ArgValue::Int64(v) => PlaneId::from(*v),
                    ArgValue::Uint32(v) => PlaneId::from(*v as u64),
                    ArgValue::Int32(v) => PlaneId::from(*v as i64),
                    _ => return DecodedPacketPayload::EntityMethod(packet),
                };
                DecodedPacketPayload::PlaneRemoved { entity_id: *entity_id, plane_id }
            }
            "receive_updateMinimapSquadron" => {
                let plane_id: PlaneId = match &args[0] {
                    ArgValue::Uint64(v) => PlaneId::from(*v),
                    ArgValue::Int64(v) => PlaneId::from(*v),
                    ArgValue::Uint32(v) => PlaneId::from(*v as u64),
                    ArgValue::Int32(v) => PlaneId::from(*v as i64),
                    _ => return DecodedPacketPayload::EntityMethod(packet),
                };
                let position = match &args[1] {
                    ArgValue::Array(a) if a.len() >= 2 => {
                        let x: f32 = (&a[0]).try_into().unwrap_or(0.0);
                        let y: f32 = (&a[1]).try_into().unwrap_or(0.0);
                        (x, y)
                    }
                    ArgValue::Vector2((x, y)) => (*x, *y),
                    _ => return DecodedPacketPayload::EntityMethod(packet),
                };
                DecodedPacketPayload::PlanePosition {
                    entity_id: *entity_id,
                    plane_id,
                    position: WorldPos2D { x: position.0, z: position.1 },
                }
            }
            "receive_wardAdded" => {
                // args: [squadronId, position, time, radius, teamId, ownerId, wardType]
                let plane_id: PlaneId = match &args[0] {
                    ArgValue::Uint64(v) => PlaneId::from(*v),
                    ArgValue::Int64(v) => PlaneId::from(*v),
                    ArgValue::Uint32(v) => PlaneId::from(*v as u64),
                    ArgValue::Int32(v) => PlaneId::from(*v as i64),
                    _ => return DecodedPacketPayload::EntityMethod(packet),
                };
                let position = match &args[1] {
                    ArgValue::Vector3((x, y, z)) => WorldPos::new(*x, *y, *z),
                    ArgValue::Array(a) if a.len() >= 3 => {
                        let x: f32 = (&a[0]).try_into().unwrap_or(0.0);
                        let y: f32 = (&a[1]).try_into().unwrap_or(0.0);
                        let z: f32 = (&a[2]).try_into().unwrap_or(0.0);
                        WorldPos::new(x, y, z)
                    }
                    _ => return DecodedPacketPayload::EntityMethod(packet),
                };
                let radius: f32 = match &args[3] {
                    ArgValue::Float32(v) => *v,
                    _ => return DecodedPacketPayload::EntityMethod(packet),
                };
                let owner_id: EntityId = match &args[5] {
                    ArgValue::Uint32(v) => EntityId::from(*v),
                    ArgValue::Int32(v) => EntityId::from(*v),
                    ArgValue::Uint64(v) => EntityId::from(*v as u32),
                    ArgValue::Int64(v) => EntityId::from(*v),
                    _ => return DecodedPacketPayload::EntityMethod(packet),
                };
                DecodedPacketPayload::WardAdded {
                    entity_id: *entity_id,
                    plane_id,
                    position,
                    radius: BigWorldDistance::from(radius),
                    owner_id,
                }
            }
            "receive_wardRemoved" => {
                // args: [squadronId]
                let plane_id: PlaneId = match &args[0] {
                    ArgValue::Uint64(v) => PlaneId::from(*v),
                    ArgValue::Int64(v) => PlaneId::from(*v),
                    ArgValue::Uint32(v) => PlaneId::from(*v as u64),
                    ArgValue::Int32(v) => PlaneId::from(*v as i64),
                    _ => return DecodedPacketPayload::EntityMethod(packet),
                };
                DecodedPacketPayload::WardRemoved { entity_id: *entity_id, plane_id }
            }
            "syncGun" => {
                // args: [weaponType: u8, gunId: u8, yaw: f32, pitch: f32, alive, reloadPerc, loadedAmmo]
                let weapon_type = match &args[0] {
                    ArgValue::Uint8(v) => *v as u32,
                    ArgValue::Int8(v) => *v as u32,
                    _ => return DecodedPacketPayload::EntityMethod(packet),
                };
                let gun_id = match &args[1] {
                    ArgValue::Uint8(v) => *v as u32,
                    ArgValue::Int8(v) => *v as u32,
                    _ => return DecodedPacketPayload::EntityMethod(packet),
                };
                let yaw = match &args[2] {
                    ArgValue::Float32(v) => *v,
                    _ => return DecodedPacketPayload::EntityMethod(packet),
                };
                let pitch = match &args[3] {
                    ArgValue::Float32(v) => *v,
                    _ => return DecodedPacketPayload::EntityMethod(packet),
                };
                DecodedPacketPayload::GunSync {
                    entity_id: *entity_id,
                    weapon_type: WeaponType::from_raw(weapon_type),
                    gun_id,
                    yaw,
                    pitch,
                }
            }
            "setAmmoForWeapon" => {
                // args: [weaponType: u8, ammoParamsId: u32, isReload: bool (optional in older replays)]
                let weapon_type = match &args[0] {
                    ArgValue::Uint8(v) => *v as u32,
                    ArgValue::Int8(v) => *v as u32,
                    ArgValue::Uint32(v) => *v,
                    ArgValue::Int32(v) => *v as u32,
                    _ => return DecodedPacketPayload::EntityMethod(packet),
                };
                let ammo_param_id = match &args[1] {
                    ArgValue::Uint32(v) => GameParamId::from(*v),
                    ArgValue::Int32(v) => GameParamId::from(*v as u32),
                    ArgValue::Uint64(v) => GameParamId::from(*v),
                    ArgValue::Int64(v) => GameParamId::from(*v),
                    _ => return DecodedPacketPayload::EntityMethod(packet),
                };
                let is_reload = if args.len() > 2 {
                    match &args[2] {
                        ArgValue::Uint8(v) => *v != 0,
                        ArgValue::Int8(v) => *v != 0,
                        _ => false,
                    }
                } else {
                    false
                };
                DecodedPacketPayload::SetAmmoForWeapon {
                    entity_id: *entity_id,
                    weapon_type: WeaponType::from_raw(weapon_type),
                    ammo_param_id,
                    is_reload,
                }
            }
            "syncShipCracks" => {
                // args: [state1: BLOB, state2: BLOB] — 72-byte physics body states for each hull half
                let raw1 = match &args[0] {
                    ArgValue::String(s) => *s,
                    ArgValue::Blob(b) => *b,
                    _ => return DecodedPacketPayload::EntityMethod(packet),
                };
                let raw2 = match &args[1] {
                    ArgValue::String(s) => *s,
                    ArgValue::Blob(b) => *b,
                    _ => return DecodedPacketPayload::EntityMethod(packet),
                };
                DecodedPacketPayload::SyncShipCracks {
                    entity_id: *entity_id,
                    state1: PhysicsBodyState::parse(raw1),
                    state2: PhysicsBodyState::parse(raw2),
                }
            }
            _ => DecodedPacketPayload::EntityMethod(packet),
        }
    }
}

#[derive(Debug, Serialize)]
pub struct DecodedPacket<'replay, 'argtype, 'rawpacket> {
    pub packet_type: crate::packet2::PacketTypeId,
    pub clock: crate::types::GameClock,
    pub payload: DecodedPacketPayload<'replay, 'argtype, 'rawpacket>,
    /// Bytes remaining after parsing. Non-empty means the parser didn't consume
    /// the full packet payload.
    #[serde(skip_serializing_if = "<[u8]>::is_empty")]
    pub leftover: &'replay [u8],
}

/// Reusable packet decoder that holds version and game constants.
///
/// Create once per replay, then call `decode()` for each packet.
#[derive(bon::Builder)]
pub struct PacketDecoder<'a> {
    version: Version,
    #[builder(default)]
    audit: bool,
    #[builder(default = &DEFAULT_BATTLE_CONSTANTS)]
    battle_constants: &'a wowsunpack::game_constants::BattleConstants,
    #[builder(default = &DEFAULT_COMMON_CONSTANTS)]
    common_constants: &'a wowsunpack::game_constants::CommonConstants,
    #[builder(default = &DEFAULT_SHIPS_CONSTANTS)]
    ships_constants: &'a wowsunpack::game_constants::ShipsConstants,
    player_member_map: Option<&'a HashMap<String, i64>>,
    bot_member_map: Option<&'a HashMap<String, i64>>,
}

impl<'a> PacketDecoder<'a> {
    pub fn decode<'replay, 'argtype, 'rawpacket>(
        &self,
        packet: &'rawpacket Packet<'_, '_>,
    ) -> DecodedPacket<'replay, 'argtype, 'rawpacket>
    where
        'rawpacket: 'replay,
        'rawpacket: 'argtype,
    {
        DecodedPacket {
            clock: packet.clock,
            packet_type: packet.packet_type,
            payload: DecodedPacketPayload::from(self, &packet.payload),
            leftover: packet.leftover,
        }
    }
}

struct Decoder<'a> {
    silent: bool,
    output: Option<Box<dyn std::io::Write>>,
    packet_decoder: PacketDecoder<'a>,
}

impl Decoder<'_> {
    fn write(&mut self, line: &str) {
        if !self.silent {
            match self.output.as_mut() {
                Some(f) => {
                    writeln!(f, "{}", line).unwrap();
                }
                None => {
                    println!("{}", line);
                }
            }
        }
    }
}

mod raw_minimap_update {
    #![allow(dead_code)]
    use modular_bitfield::prelude::*;

    #[bitfield]
    #[derive(Debug)]
    pub(crate) struct RawMinimapUpdate {
        pub x: B11,
        pub y: B11,
        pub heading: B8,
        pub unknown: bool,
        pub is_disappearing: bool,
    }
}
use raw_minimap_update::RawMinimapUpdate;

impl Analyzer for Decoder<'_> {
    fn finish(&mut self) {}

    fn process(&mut self, packet: &Packet<'_, '_>) {
        let decoded = self.packet_decoder.decode(packet);
        //println!("{:#?}", decoded);
        //println!("{}", serde_json::to_string_pretty(&decoded).unwrap());
        let encoded = serde_json::to_string(&decoded).unwrap();
        self.write(&encoded);
    }
}

#[cfg(test)]
mod player_key_map_tests {
    use super::*;

    fn v(major: u32, minor: u32, patch: u32) -> Version {
        Version::base(major, minor, patch)
    }

    /// Pre-0.10.7 clients (e.g. the 0.9.10 Smaland replay) carry a 34-field player
    /// FixedDict. Verified field-by-field against a real 0.9.10 replay: mapping the
    /// full set -- not just the eight the old code needed -- is what lets these
    /// replays resolve connection state and ship modules instead of reading every
    /// player as disconnected with no build.
    #[test]
    fn pre_10_7_maps_connection_and_build_fields() {
        let m = PlayerStateData::player_key_map(&v(0, 9, 10));
        assert_eq!(m.get(PlayerStateData::KEY_IS_CONNECTED), Some(&15));
        assert_eq!(m.get(PlayerStateData::KEY_SHIP_COMPONENTS), Some(&28));
        assert_eq!(m.get(PlayerStateData::KEY_IS_ALIVE), Some(&13));
        assert_eq!(m.get(PlayerStateData::KEY_IS_BOT), Some(&14));
        // Anchors that were already correct in the prior (partial) map.
        assert_eq!(m.get(PlayerStateData::KEY_MAX_HEALTH), Some(&21));
        assert_eq!(m.get(PlayerStateData::KEY_NAME), Some(&22));
        assert_eq!(m.get(PlayerStateData::KEY_SHIP_ID), Some(&29));
        assert_eq!(m.get(PlayerStateData::KEY_TEAM_ID), Some(&32));
        // Fields that did not exist this early must be absent, not mis-indexed.
        assert_eq!(m.get(PlayerStateData::KEY_IS_CLIENT_LOADED), None);
        assert_eq!(m.get(PlayerStateData::KEY_SHIP_CONFIG_DUMP), None);
    }

    /// 0.10.7-0.10.8 added isClientLoaded; still no antiAbuseEnabled/shipConfigDump.
    /// Verified against a real 0.10.7 replay.
    #[test]
    fn v10_7_layout() {
        let m = PlayerStateData::player_key_map(&v(0, 10, 7));
        assert_eq!(m.get(PlayerStateData::KEY_IS_CLIENT_LOADED), Some(&15));
        assert_eq!(m.get(PlayerStateData::KEY_IS_CONNECTED), Some(&16));
        assert_eq!(m.get(PlayerStateData::KEY_SHIP_COMPONENTS), Some(&29));
        assert_eq!(m.get(PlayerStateData::KEY_MAX_HEALTH), Some(&22));
        assert_eq!(m.get(PlayerStateData::KEY_TEAM_ID), Some(&33));
        assert_eq!(m.get(PlayerStateData::KEY_ANTI_ABUSE_ENABLED), None);
        assert_eq!(m.get(PlayerStateData::KEY_SHIP_CONFIG_DUMP), None);
    }

    /// 0.10.9-0.11.10 added antiAbuseEnabled(1) and shipConfigDump(31), the first
    /// layout to hand every participant's full loadout out at battle load.
    /// Verified against real replays across the range.
    #[test]
    fn v10_9_layout() {
        let m = PlayerStateData::player_key_map(&v(0, 10, 9));
        assert_eq!(m.get(PlayerStateData::KEY_ANTI_ABUSE_ENABLED), Some(&1));
        assert_eq!(m.get(PlayerStateData::KEY_IS_CONNECTED), Some(&17));
        assert_eq!(m.get(PlayerStateData::KEY_SHIP_COMPONENTS), Some(&30));
        assert_eq!(m.get(PlayerStateData::KEY_SHIP_CONFIG_DUMP), Some(&31));
        assert_eq!(m.get(PlayerStateData::KEY_MAX_HEALTH), Some(&23));
        assert_eq!(m.get(PlayerStateData::KEY_TEAM_ID), Some(&35));
    }

    /// Every layout that carries shipComponents keeps it directly before shipId,
    /// and one slot before shipConfigDump once that exists: BigWorld sorts the
    /// FixedDict keys alphabetically, so the two "shipCo..." fields are adjacent.
    #[test]
    fn ship_component_indices_stay_adjacent_to_ship_id() {
        for ver in [v(0, 9, 10), v(0, 10, 7), v(0, 10, 9), v(0, 11, 11), v(0, 12, 8)] {
            let m = PlayerStateData::player_key_map(&ver);
            let components = m.get(PlayerStateData::KEY_SHIP_COMPONENTS).copied().expect("shipComponents mapped");
            let ship_id = m.get(PlayerStateData::KEY_SHIP_ID).copied().expect("shipId mapped");
            match m.get(PlayerStateData::KEY_SHIP_CONFIG_DUMP).copied() {
                Some(dump) => {
                    assert_eq!(dump, components + 1, "{ver:?}: shipConfigDump must follow shipComponents");
                    assert_eq!(ship_id, dump + 1, "{ver:?}: shipId must follow shipConfigDump");
                }
                None => assert_eq!(ship_id, components + 1, "{ver:?}: shipId must follow shipComponents"),
            }
        }
    }

    /// 0.11.11 onward shares the 38-field layout (every field this code reads matches
    /// 0.12.8): isConnected and shipConfigDump stay put while name/ship ids shift.
    #[test]
    fn v11_11_matches_modern_for_read_fields() {
        let a = PlayerStateData::player_key_map(&v(0, 11, 11));
        let b = PlayerStateData::player_key_map(&v(0, 12, 8));
        for key in [
            PlayerStateData::KEY_IS_CONNECTED,
            PlayerStateData::KEY_SHIP_CONFIG_DUMP,
            PlayerStateData::KEY_MAX_HEALTH,
            PlayerStateData::KEY_NAME,
            PlayerStateData::KEY_SHIP_ID,
            PlayerStateData::KEY_TEAM_ID,
        ] {
            assert_eq!(a.get(key), b.get(key), "field {key} diverges at 0.11.11");
        }
    }

    #[test]
    fn v15_9_moves_team_id_after_new_player_field() {
        let old = PlayerStateData::player_key_map(&v(15, 8, 0));
        let new = PlayerStateData::player_key_map(&v(15, 9, 0));

        assert_eq!(old.get(PlayerStateData::KEY_TEAM_ID), Some(&36));
        assert_eq!(new.get(PlayerStateData::KEY_TEAM_ID), Some(&37));
        assert_eq!(new.get(PlayerStateData::KEY_TTK_STATUS), Some(&38));

        let raw_values = HashMap::from([
            (33, Value::I64(32)),
            (34, Value::I64(438_335)),
            (35, Value::I64(4_076_779_344)),
            (36, Value::I64(4_156_157_872)),
            (37, Value::I64(1)),
        ]);
        let mapped_values = PlayerStateData::convert_raw_dict(&raw_values, &v(15, 9, 0), false);
        let player =
            PlayerStateData::from_values(raw_values, mapped_values, &v(15, 9, 0)).expect("ship and team present");

        assert_eq!(player.entity_id(), EntityId::from(438_335u32));
        assert_eq!(player.ship_params_id(), Some(GameParamId::from(4_076_779_344u32)));
        assert_eq!(player.team_id(), 1);
    }

    #[test]
    fn v15_9_moves_bot_team_id_after_new_player_field() {
        let old = PlayerStateData::bot_key_map(&v(15, 8, 0));
        assert_eq!(old.get(PlayerStateData::KEY_TEAM_ID), Some(&26));
        assert_eq!(old.get(PlayerStateData::KEY_TTK_STATUS), Some(&27));

        let version = v(15, 9, 0);
        let new = PlayerStateData::bot_key_map(&version);
        assert_eq!(new.get(PlayerStateData::KEY_TEAM_ID), Some(&27));
        assert_eq!(new.get(PlayerStateData::KEY_TTK_STATUS), Some(&28));

        let raw_values = HashMap::from([
            (0, Value::I64(-268_633_900)),
            (10, Value::I64(268_633_900)),
            (13, Value::Bool(true)),
            (19, Value::String(":Bot:".to_string().into())),
            (23, Value::I64(292_842)),
            (24, Value::I64(292_842)),
            (25, Value::I64(4_074_682_352)),
            (26, Value::I64(4_074_682_352)),
            (27, Value::I64(1)),
            (28, Value::I64(1)),
        ]);
        let mapped_values = PlayerStateData::convert_raw_dict(&raw_values, &version, true);
        let player = PlayerStateData::from_values(raw_values, mapped_values, &version).expect("ship and team present");

        assert_eq!(player.team_id(), 1);
    }

    #[test]
    fn v15_8_keeps_legacy_player_ship_fields() {
        let raw_values = HashMap::from([
            (33, Value::I64(968_041)),
            (34, Value::I64(3_655_251_408)),
            (35, Value::I64(3_655_251_408)),
            (36, Value::I64(0)),
        ]);
        let mapped_values = PlayerStateData::convert_raw_dict(&raw_values, &v(15, 8, 0), false);
        let player =
            PlayerStateData::from_values(raw_values, mapped_values, &v(15, 8, 0)).expect("ship and team present");

        assert_eq!(player.entity_id(), EntityId::from(968_041u32));
        assert_eq!(player.ship_params_id(), Some(GameParamId::from(3_655_251_408u32)));
        assert_eq!(player.team_id(), 0);
    }

    #[test]
    fn a_record_without_a_team_is_not_read_as_team_zero() {
        let raw_values = HashMap::from([(34, Value::I64(438_335)), (35, Value::I64(4_076_779_344))]);
        let mapped_values = PlayerStateData::convert_raw_dict(&raw_values, &v(15, 9, 0), false);

        assert!(PlayerStateData::from_values(raw_values, mapped_values, &v(15, 9, 0)).is_none());
    }

    #[test]
    fn v15_9_reads_captain_id_from_crew_params() {
        let values = HashMap::from([
            (
                7,
                Value::List(pickled::value::Shared::new(vec![
                    Value::I64(3_556_943_696),
                    Value::List(pickled::value::Shared::new(vec![Value::I64(0), Value::I64(0)])),
                ])),
            ),
            (34, Value::I64(438_335)),
            (37, Value::I64(0)),
        ]);
        let mapped = PlayerStateData::convert_raw_dict(&values, &v(15, 9, 0), false);
        let player = PlayerStateData::from_values(values, mapped, &v(15, 9, 0)).expect("ship and team present");

        assert_eq!(player.crew_params_id(), Some(GameParamId::from(3_556_943_696u32)));
    }

    /// The client's published `PLAYER_NUM_MEMBER_MAP` / `BOT_NUM_MEMBER_MAP`,
    /// ordered by index.
    const V15_9_PLAYER_FIELDS: &[&str] = &[
        "accountDBID",
        "antiAbuseEnabled",
        "avatarId",
        "camouflageInfo",
        "clanColor",
        "clanID",
        "clanTag",
        "crewParams",
        "dogTag",
        "fragsCount",
        "friendlyFireEnabled",
        "id",
        "invitationsEnabled",
        "isAbuser",
        "isAlive",
        "isBot",
        "isClientLoaded",
        "isConnected",
        "isHidden",
        "isLeaver",
        "isPreBattleOwner",
        "isTShooter",
        "keyTargetMarkers",
        "killedBuildingsCount",
        "maxHealth",
        "name",
        "playerMode",
        "preBattleIdOnStart",
        "preBattleSign",
        "prebattleId",
        "realm",
        "shipComponents",
        "shipConfigDump",
        "shipFrags",
        "shipId",
        "shipParamsId",
        "skinId",
        "teamId",
        "ttkStatus",
    ];
    const V15_10_PLAYER_FIELDS: &[&str] = &[
        "accountDBID",
        "antiAbuseEnabled",
        "avatarId",
        "camouflageInfo",
        "clanColor",
        "clanID",
        "clanTag",
        "crewConfigDump",
        "crewParams",
        "dogTag",
        "fragsCount",
        "friendlyFireEnabled",
        "id",
        "invitationsEnabled",
        "isAbuser",
        "isAlive",
        "isBot",
        "isClientLoaded",
        "isConnected",
        "isHidden",
        "isLeaver",
        "isPreBattleOwner",
        "isTShooter",
        "keyTargetMarkers",
        "killedBuildingsCount",
        "maxHealth",
        "name",
        "playerMode",
        "preBattleIdOnStart",
        "preBattleSign",
        "prebattleId",
        "realm",
        "shipComponents",
        "shipConfigDump",
        "shipFrags",
        "shipId",
        "shipParamsId",
        "skinId",
        "teamId",
        "ttkStatus",
    ];
    const V15_10_BOT_FIELDS: &[&str] = &[
        "accountDBID",
        "antiAbuseEnabled",
        "camouflageInfo",
        "clanColor",
        "clanID",
        "clanTag",
        "crewConfigDump",
        "crewParams",
        "dogTag",
        "fragsCount",
        "friendlyFireEnabled",
        "id",
        "isAbuser",
        "isAlive",
        "isBot",
        "isHidden",
        "isTShooter",
        "keyTargetMarkers",
        "killedBuildingsCount",
        "maxHealth",
        "name",
        "realm",
        "shipComponents",
        "shipConfigDump",
        "shipFrags",
        "shipId",
        "shipParamsId",
        "skinId",
        "teamId",
        "ttkStatus",
    ];

    fn indexed(fields: &[&'static str]) -> HashMap<&'static str, i64> {
        fields.iter().copied().zip(0..).collect()
    }

    #[test]
    fn fallback_layouts_match_the_clients_member_maps() {
        assert_eq!(PlayerStateData::player_key_map(&v(15, 9, 0)), indexed(V15_9_PLAYER_FIELDS));
        assert_eq!(PlayerStateData::player_key_map(&v(15, 10, 0)), indexed(V15_10_PLAYER_FIELDS));
        assert_eq!(PlayerStateData::bot_key_map(&v(15, 10, 0)), indexed(V15_10_BOT_FIELDS));
    }

    /// Read with the 15.9 layout, a 15.10 human's isAlive lands on isBot and
    /// prebattleId on realm, so every player decodes as a bot without a realm.
    #[test]
    fn v15_10_human_is_not_read_as_a_bot() {
        let version = v(15, 10, 0);
        let raw_values = HashMap::from([
            (0, Value::I64(1_003_924_023)),
            (15, Value::Bool(true)),
            (16, Value::Bool(false)),
            (30, Value::I64(0)),
            (31, Value::String("NA".to_string().into())),
            (35, Value::I64(438_335)),
            (36, Value::I64(4_076_779_344)),
            (37, Value::I64(4_156_157_872)),
            (38, Value::I64(1)),
        ]);
        let mapped_values = PlayerStateData::convert_raw_dict(&raw_values, &version, false);
        let player = PlayerStateData::from_values(raw_values, mapped_values, &version).expect("ship and team present");

        assert!(!player.is_bot());
        assert_eq!(player.realm(), Some("NA"));
        assert_eq!(player.entity_id(), EntityId::from(438_335u32));
        assert_eq!(player.ship_params_id(), Some(GameParamId::from(4_076_779_344u32)));
        assert_eq!(player.team_id(), 1);
    }
}

#[cfg(test)]
mod convert_flat_dict_to_real_dict_tests {
    use super::*;
    use pickled::value::Shared;
    use pickled::value::SharedFrozen;

    fn list(items: Vec<Value>) -> Value {
        Value::List(Shared::new(items))
    }

    fn tuple(items: Vec<Value>) -> Value {
        Value::Tuple(SharedFrozen::new(items))
    }

    /// Runs against packet data the game may still be writing: a truncated or
    /// version-drifted entry must be skipped rather than panic the whole scan.
    #[test]
    fn malformed_tuples_are_skipped_alongside_a_well_formed_entry() {
        let value = list(vec![
            tuple(vec![Value::Bool(true), Value::I64(1)]),
            tuple(vec![Value::I64(2)]),
            tuple(vec![]),
            tuple(vec![Value::I64(3), Value::I64(42)]),
        ]);

        let result = convert_flat_dict_to_real_dict(&value);

        assert_eq!(result.len(), 1);
        assert_eq!(result.get(&3), Some(&Value::I64(42)));
    }
}

#[cfg(test)]
mod pinger_decode_tests {
    use super::*;

    fn assert_decoded(snapshot: &str, method: &'static str, entries: Vec<ArgValue<'static>>) {
        assert_decoded_args(snapshot, method, vec![ArgValue::Array(entries)]);
    }

    fn assert_decoded_args(snapshot: &str, method: &'static str, args: Vec<ArgValue<'static>>) {
        let decoder = PacketDecoder::builder().version(Version::base(15, 11, 0)).build();
        let packet = EntityMethodPacket { entity_id: EntityId::from(512264u32), method, args };
        let payload = DecodedPacketPayload::from_entity_method(&decoder, &packet);

        insta::assert_yaml_snapshot!(snapshot, payload);
    }

    /// Values from a 15.11 replay: an enemy submarine's first pinger hit
    /// (weapon type 6) on the recording player's ship, resettable, 25 s.
    #[test]
    fn wave_hit_on_own_ship_and_its_reset_decode() {
        assert_decoded_args(
            "wave_hit_from_enemy",
            "receiveWaveFromEnemy",
            vec![
                ArgValue::Int32(522991),
                ArgValue::Vector3((0.0, 0.005952835, 0.09715271)),
                ArgValue::Int8(-1),
                ArgValue::Float32(25.0),
                ArgValue::Float32(40.0),
                ArgValue::Uint8(1),
                ArgValue::Float32(-1.5623399),
                ArgValue::Uint8(6),
                ArgValue::Uint8(1),
            ],
        );
        assert_decoded_args("resettable_wave_hits_reset", "resetResettableWaveEnemyHits", Vec::new());
    }

    /// Values from a 15.11 replay: U-4501 pings at t=210.8 and the wave ends
    /// on an enemy hull at t=212.3. An entry missing a field the wave needs is
    /// dropped rather than read as zero.
    #[test]
    fn pinger_shots_and_kills_decode_by_field_name() {
        let shot = ArgValue::FixedDict(HashMap::from([
            ("distance", ArgValue::Float32(100.78362)),
            ("endWidth", ArgValue::Float32(0.40601373)),
            ("maxHeight", ArgValue::Float32(0.5)),
            ("ownerID", ArgValue::Int32(512289)),
            ("pitch", ArgValue::Float32(0.030937113)),
            ("pos", ArgValue::Vector3((689.11084, -2.618949, -26.51292))),
            ("shotID", ArgValue::Uint16(11)),
            ("speed", ArgValue::Float32(22.0)),
            ("width", ArgValue::Float32(0.8483443)),
            ("yaw", ArgValue::Float32(0.1453797)),
        ]));
        let shot_without_speed = ArgValue::FixedDict(HashMap::from([
            ("distance", ArgValue::Float32(10.0)),
            ("endWidth", ArgValue::Float32(1.0)),
            ("ownerID", ArgValue::Int32(512289)),
            ("pitch", ArgValue::Float32(0.0)),
            ("pos", ArgValue::Vector3((0.0, 0.0, 0.0))),
            ("shotID", ArgValue::Uint16(12)),
            ("width", ArgValue::Float32(1.0)),
            ("yaw", ArgValue::Float32(0.0)),
        ]));
        let kill = |hit_type: u8, shot_id: u16| {
            ArgValue::FixedDict(HashMap::from([
                ("hitNormal", ArgValue::Vector3((-0.9773068, -0.193_092, -0.087_103_59))),
                ("hitType", ArgValue::Uint8(hit_type)),
                ("ownerID", ArgValue::Int32(512289)),
                ("pos", ArgValue::Vector3((700.98944, -0.03181716, 56.238))),
                ("shotID", ArgValue::Uint16(shot_id)),
            ]))
        };

        assert_decoded("pinger_shots", "receivePingerShots", vec![shot, shot_without_speed]);
        assert_decoded(
            "pinger_shot_kills",
            "receivePingerShotKills",
            vec![kill(1, 11), kill(0, 12), kill(2, 13), kill(9, 14)],
        );
    }
}

#[cfg(test)]
mod consumable_decode_tests {
    use super::*;

    fn assert_decoded(snapshot: &str, method: &'static str, entity_id: u32, args: Vec<ArgValue<'_>>) {
        let decoder = PacketDecoder::builder().version(Version::base(15, 11, 0)).build();
        let packet = EntityMethodPacket { entity_id: EntityId::from(entity_id), method, args };
        let payload = DecodedPacketPayload::from_entity_method(&decoder, &packet);

        insta::assert_yaml_snapshot!(snapshot, payload);
    }

    /// From a 15.11 replay: New Jersey 512253 drops a gun boost (61) on Des
    /// Moines 512243. A ship's consumable carries a duration, 0 for supports.
    #[test]
    fn ship_support_consumable_decodes_its_target() {
        let mut blob = vec![3u8, 61, 0];
        blob.extend_from_slice(&512243u64.to_le_bytes());

        assert_decoded("ship_support", "onConsumableUsed", 512253, vec![ArgValue::Blob(&blob), ArgValue::Float32(0.0)]);
    }

    /// The plane id from a 15.10 replay, sent to the Avatar 838976: the caster
    /// is the plane's owner, vehicle 838953, and the packet has no duration.
    /// The second blob is a targeted squadron support (64, tacticalBuffHeal).
    #[test]
    fn squadron_consumable_resolves_the_plane_owner() {
        let mut targeted = vec![3u8, 64, 0];
        targeted.extend_from_slice(&838941u64.to_le_bytes());

        assert_decoded(
            "squadron_default",
            "squadronConsumableUsed",
            838976,
            vec![ArgValue::Int64(12885740841), ArgValue::Blob(&[1, 43])],
        );
        assert_decoded(
            "squadron_targeted",
            "squadronConsumableUsed",
            838976,
            vec![ArgValue::Int64(12885740841), ArgValue::Blob(&targeted)],
        );
    }

    /// A blob cut short of its type's layout is refused rather than read with
    /// missing bytes.
    #[test]
    fn truncated_usage_blob_is_refused() {
        assert_eq!(parse_consumable_usage_blob(&[3, 61, 0, 1, 2, 3]), None);
        assert_eq!(parse_consumable_usage_blob(&[2, 10, 0, 0]), None);
        assert_eq!(parse_consumable_usage_blob(&[1]), None);
        assert_eq!(parse_consumable_usage_blob(&[9, 1]), None);
    }
}

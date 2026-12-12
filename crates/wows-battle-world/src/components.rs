//! ECS components representing per-entity battle state.

use bevy_ecs::prelude::*;
use wows_replays::Rc;
use wows_replays::analyzer::battle_controller::Player;
use wows_replays::analyzer::battle_controller::VehicleProps;
use wows_replays::analyzer::battle_controller::state::ActiveConsumable;
use wows_replays::analyzer::battle_controller::state::ActivePlane;
use wows_replays::analyzer::battle_controller::state::ActiveWard;
use wows_replays::analyzer::battle_controller::state::BuffZoneState;
use wows_replays::analyzer::battle_controller::state::BuildingEntity;
use wows_replays::analyzer::battle_controller::state::CapturePointState;
use wows_replays::analyzer::battle_controller::state::ConsumableInventory;
use wows_replays::analyzer::battle_controller::state::LocalWeatherZone;
use wows_replays::analyzer::battle_controller::state::SmokeScreenEntity;
use wows_replays::analyzer::decoder::ArtillerySalvo;
use wows_replays::analyzer::decoder::TorpedoData;
use wows_replays::types::AvatarId;
use wows_replays::types::EntityId;
use wows_replays::types::GameClock;
use wows_replays::types::GameParamId;
use wows_replays::types::NormalizedPos;
use wows_replays::types::TeamId;
use wows_replays::types::WorldPos;
use wowsunpack::game_params::types::BigWorldDistance;
use wowsunpack::game_params::types::Param;
use wowsunpack::game_params::types::Seconds;
use wowsunpack::game_types::Direction;
use wowsunpack::game_types::PlaneId;
use wowsunpack::game_types::WeaponType;
use wowsunpack::game_types::WorldPos2D;
use wowsunpack::recognized::Recognized;

use crate::aim::RelativeAim;
use crate::aim::WeaponLockFlags;
use crate::ids::Perspective;
use crate::units::Degrees;
use crate::units::Radians;
use wowsunpack::game_types::VisibilityFlags;

// -- Kind markers (zero-sized, tag the archetype) --

/// Marks a vehicle (ship) entity.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct Vehicle;

/// Marks a building/structure entity.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct Building;

/// Marks a smoke screen entity.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct SmokeScreen;

/// Marks an active plane squadron entity.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct Plane;

/// Marks a fighter patrol ward entity.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct Ward;

/// Marks a capture point (interactive zone) entity.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct CapturePoint;

/// Marks a buff zone (arms race powerup drop) entity.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct BuffZone;

/// Marks a local weather zone entity.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct WeatherZone;

/// Marks a projectile (artillery salvo or torpedo) entity.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct Projectile;

/// Coarse entity kind, derived from the marker component present on the entity.
///
/// Used for read-side comparison and reporting; not stored as a component itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EntityKind {
    Vehicle,
    Building,
    SmokeScreen,
}

// -- Identity --

/// Game-assigned entity id, present on every spawned ECS entity.
#[derive(Component, Debug, Clone, Copy)]
pub struct GameId(pub EntityId);

// -- Positional state --

/// Last known world-space position and orientation.
#[derive(Component, Debug, Clone)]
pub struct Transform3d {
    pub pos: WorldPos,
    pub yaw: Radians,
    pub pitch: Radians,
    pub roll: Radians,
    pub last_updated: GameClock,
}

/// Velocity between the last two world position fixes of an entity, per
/// second of game clock and in position units, so it combines directly with
/// a torpedo's `direction`. Removed when the fixes are too far apart in time
/// to describe current motion.
#[derive(Component, Debug, Clone, Copy)]
pub struct ObservedVelocity(pub Direction);

/// Last known minimap position and visibility state.
#[derive(Component, Debug, Clone)]
pub struct MinimapPlacement {
    pub pos: NormalizedPos,
    /// Heading in degrees.
    pub heading: Degrees,
    pub visible: bool,
    /// Why the entity is detected. `None` on builds predating the
    /// `visibilityFlags` property, which is not the same as undetected.
    pub visibility_flags: Option<VisibilityFlags>,
    /// True when the entity is invisible (e.g. submarine submerged).
    pub is_invisible: bool,
    pub last_updated: GameClock,
}

// -- Vehicle state --

/// Full server-authoritative vehicle property state.
#[derive(Component, Debug, Clone)]
pub struct VehicleState(pub VehicleProps);

/// A buff entry's `startTime`: server time, not the replay clock. Only
/// compared, to tell one application of a buff from another; the server
/// writes 0 for a buff without a time limit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BuffStartTime(pub f32);

/// A buff on a ship, one entry of the vehicle's `state.buffs.buffItems`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShipBuff {
    pub params_id: GameParamId,
    /// `None` when the entry carries no `startTime`.
    pub start_time: Option<BuffStartTime>,
    /// Clock of the packet that put the buff in the list.
    pub applied_at: GameClock,
    /// `None` for a buff without a time limit.
    pub duration: Option<Seconds>,
}

impl ShipBuff {
    /// When the buff runs out, if it has a time limit.
    pub fn ends_at(&self) -> Option<GameClock> {
        self.duration.map(|duration| self.applied_at + duration.value())
    }
}

/// A buff a vehicle has had, and when it left the vehicle's list.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BuffRecord {
    pub buff: ShipBuff,
    /// `None` while the buff is still in the list.
    pub removed_at: Option<GameClock>,
}

/// Buffs a vehicle has had since it was first seen.
#[derive(Component, Debug, Clone, Default)]
pub struct ShipBuffs {
    /// The recording whose copy of the list this mirrors. Each recording that
    /// sees the vehicle receives the same positional updates, and applying
    /// them twice would corrupt the list, so only one is followed; `None`
    /// until one sends the list.
    pub(crate) owner: Option<Perspective>,
    /// The server's list, which positional list updates index into, as indices
    /// into `history`. An entry that could not be read keeps its place as
    /// `None` so later updates still line up.
    pub(crate) live: Vec<Option<usize>>,
    /// Every buff seen, in the order it appeared.
    pub(crate) history: Vec<BuffRecord>,
}

impl ShipBuffs {
    /// The buffs in the server's list, in list order.
    pub fn buffs(&self) -> impl Iterator<Item = &ShipBuff> {
        self.live.iter().flatten().map(|index| &self.history[*index].buff)
    }

    /// Every buff the vehicle has had, in the order each appeared.
    pub fn history(&self) -> &[BuffRecord] {
        &self.history
    }
}

/// Turret orientation, aim points, weapon locks and ammo selection.
#[derive(Component, Debug, Clone, Default)]
pub struct Aim {
    /// Per-turret yaws (group 0 only, relative to ship heading).
    pub turret_yaws: Vec<Radians>,
    /// Main battery aim point, from `targetLocalPos`.
    pub artillery: Option<RelativeAim>,
    /// Torpedo aim point, from `torpedoLocalPos`.
    pub torpedo: Option<RelativeAim>,
    /// Which weapons are locked on, from `weaponLockFlags`.
    pub lock_flags: WeaponLockFlags,
    /// The entity each weapon is locked on to. Only the recording player's
    /// locks are sent (`onSetWeaponLock`), so this is empty for everyone else.
    pub lock_targets: Vec<(WeaponType, EntityId)>,
    /// The recording player's world-space gun aim point, from the GunMarker
    /// packet. Clients since about 13.x leave it zeroed, which reads as `None`.
    pub gun_marker: Option<WorldPos>,
    /// Selected ammo per weapon type (artillery, torpedo, air support per SELECTABLE_AMMO_WEAPONS).
    pub selected_ammo: std::collections::HashMap<Recognized<WeaponType, u32>, GameParamId>,
}

impl Aim {
    /// The shared aim point for `weapon`; only the main battery and torpedoes share one.
    pub fn aim_for(&self, weapon: WeaponType) -> Option<RelativeAim> {
        match weapon {
            WeaponType::Artillery => self.artillery,
            WeaponType::Torpedoes => self.torpedo,
            WeaponType::Secondaries | WeaponType::Planes | WeaponType::Pinger => None,
        }
    }

    /// The entity `weapon` is known to be locked on to (recording player only).
    pub fn lock_target(&self, weapon: WeaponType) -> Option<EntityId> {
        self.lock_targets.iter().find(|(locked, _)| *locked == weapon).map(|(_, target)| *target)
    }

    /// Whether `weapon` is locked, by its lock flag or a known lock target.
    pub fn is_locked(&self, weapon: WeaponType) -> bool {
        self.lock_flags.is_locked(weapon) || self.lock_target(weapon).is_some()
    }
}

/// Consumable activation log and slot inventory for one vehicle.
#[derive(Component, Debug, Clone)]
pub struct Consumables {
    pub active: Vec<ActiveConsumable>,
    pub slots: Vec<ConsumableInventory>,
}

/// Link to the shared `Player` record for this vehicle.
///
/// Send+Sync (required by bevy Component) holds only if the `arc` feature makes `wows_replays::Rc = Arc`.
#[derive(Component, Debug, Clone)]
pub struct PlayerLink(pub Rc<Player>);

/// Division (pre-battle group) membership for a vehicle, derived from the roster.
///
/// `letter` mirrors the in-game label: within each team the distinct non-zero
/// prebattle ids are sorted ascending and labelled A, B, C... This reconstructs the
/// game's per-team division `sign` (the displayed letter is `'A' + sign`). The
/// replay's per-player `preBattleSign` is left at 0 by the server, so the label is
/// rebuilt from prebattle-id order. Only attached to vehicles whose player is in a
/// division (prebattle id > 0).
#[derive(Component, Debug, Clone, Copy)]
pub struct Division {
    /// Server-assigned division id (the `prebattleId` shared by division members).
    pub prebattle_id: i64,
    /// In-game division label (A, B, C...).
    pub letter: char,
}

/// Captain (crew) resolved at EntityCreate time; never updated on later property changes.
///
/// Mirrors the BattleController: captain is frozen from the create-time crew params id.
/// None when no crew params id has arrived (common for the self player before crewModifiersCompactParams arrives).
#[derive(Component, Debug, Clone)]
pub struct Captain(pub Option<Rc<Param>>);

// -- Non-vehicle entity state --

/// State for a building entity (drops the redundant id field; `GameId` carries it).
#[derive(Component, Debug, Clone)]
pub struct BuildingState {
    pub position: WorldPos,
    pub is_alive: bool,
    pub is_hidden: bool,
    pub is_suppressed: bool,
    pub team_id: TeamId,
    pub params_id: Option<GameParamId>,
}

impl From<&BuildingEntity> for BuildingState {
    fn from(b: &BuildingEntity) -> Self {
        Self {
            position: b.position,
            is_alive: b.is_alive,
            is_hidden: b.is_hidden,
            is_suppressed: b.is_suppressed,
            team_id: TeamId::from(b.team_id),
            params_id: b.params_id,
        }
    }
}

/// State for a smoke screen entity (drops the redundant id field).
#[derive(Component, Debug, Clone)]
pub struct SmokeScreenState {
    /// `None` when the smoke's create packet names no radius.
    pub radius: Option<BigWorldDistance>,
    pub position: WorldPos,
    pub points: Vec<WorldPos>,
}

impl From<&SmokeScreenEntity> for SmokeScreenState {
    fn from(s: &SmokeScreenEntity) -> Self {
        Self { radius: Some(s.radius), position: s.position, points: s.points.clone() }
    }
}

/// State for an active plane squadron (drops the redundant `plane_id`; `GameId` carries entity id).
#[derive(Component, Debug, Clone)]
pub struct PlaneState {
    pub plane_id: PlaneId,
    pub owner_id: EntityId,
    pub team_id: TeamId,
    pub params_id: GameParamId,
    pub position: WorldPos2D,
    pub last_updated: GameClock,
}

impl From<&ActivePlane> for PlaneState {
    fn from(p: &ActivePlane) -> Self {
        Self {
            plane_id: p.plane_id,
            owner_id: p.owner_id,
            team_id: TeamId::from(p.team_id),
            params_id: p.params_id,
            position: p.position,
            last_updated: p.last_updated,
        }
    }
}

/// State for a fighter patrol ward.
#[derive(Component, Debug, Clone)]
pub struct WardState {
    pub plane_id: PlaneId,
    pub position: WorldPos,
    pub radius: BigWorldDistance,
    pub owner_id: EntityId,
}

impl From<&ActiveWard> for WardState {
    fn from(w: &ActiveWard) -> Self {
        Self { plane_id: w.plane_id, position: w.position, radius: w.radius, owner_id: w.owner_id }
    }
}

// -- Zone state wrappers --

/// Current state of a capture point, carried in full.
#[derive(Component, Debug, Clone)]
pub struct CapturePointData(pub CapturePointState);

/// Current state of a buff zone (arms race powerup drop).
#[derive(Component, Debug, Clone)]
pub struct BuffZoneData(pub BuffZoneState);

/// State of a local weather zone.
#[derive(Component, Debug, Clone)]
pub struct WeatherZoneData(pub LocalWeatherZone);

// -- Projectile state --

/// Projectile state: either an artillery salvo or a torpedo.
///
/// A single `Projectile`-tagged entity holds one of these variants.
#[derive(Component, Debug, Clone)]
pub enum ProjectileState {
    Artillery { salvo: ArtillerySalvo, fired_at: GameClock, avatar_id: AvatarId },
    Torpedo { torpedo: TorpedoData, launched_at: GameClock, updated_at: GameClock, avatar_id: AvatarId },
}

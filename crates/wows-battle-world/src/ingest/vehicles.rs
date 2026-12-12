//! Vehicle property and weapon aim ingestion handlers.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use wows_replays::game_constants::GameConstants;
use wows_replays::nested_property_path::PropertyNestLevel;
use wows_replays::nested_property_path::UpdateAction;
use wows_replays::packet2::GunMarkerPacket;
use wows_replays::packet2::PropertyUpdatePacket;
use wows_replays::packet2::SetWeaponLockPacket;
use wows_replays::types::EntityId;
use wows_replays::types::GameClock;
use wows_replays::types::GameParamId;
use wows_replays::types::WeaponLockType;
use wows_replays::types::WorldPos;
use wowsunpack::data::Version;
use wowsunpack::game_params::types::Seconds;
use wowsunpack::game_types::WeaponType;
use wowsunpack::recognized::Recognized;
use wowsunpack::rpc::typedefs::ArgValue;

use crate::aim::RelativeAim;
use crate::aim::WeaponLockFlags;
use crate::components::Aim;
use crate::components::Vehicle;
use crate::components::VehicleState;
use crate::ids::Perspective;
use crate::resources::BURNING_FLAGS_PROPERTY;
use crate::resources::BurnFlagsObserved;
use crate::resources::BurnStateChange;
use crate::resources::BurnStateLog;
use crate::resources::EntityIndex;
use crate::resources::OwnShips;
use crate::units::Radians;

/// Update `VehicleState` for a known vehicle entity from an EntityProperty packet.
///
/// Also decodes the shared aim properties (`targetLocalPos`, `torpedoLocalPos`,
/// `weaponLockFlags`) into the vehicle's `Aim`.
pub fn handle_vehicle_property(
    entity_id: EntityId,
    property: &str,
    value: &ArgValue<'_>,
    world: &mut World,
    version: Version,
    constants: &GameConstants,
    clock: GameClock,
) {
    let Some(ecs_entity) = world.resource::<EntityIndex>().get(entity_id) else {
        return;
    };

    // Guard: only vehicles carry VehicleState.
    let is_vehicle = world.get_entity(ecs_entity).map(|er| er.contains::<Vehicle>()).unwrap_or(false);
    if !is_vehicle {
        return;
    }

    if property == BURNING_FLAGS_PROPERTY {
        world.resource_mut::<BurnFlagsObserved>().0 = true;
    }

    // The entity borrow (er/vs) must be dropped before BurnStateLog can be
    // borrowed, so the pending change is staged here and pushed afterward.
    let mut burn_change: Option<BurnStateChange> = None;
    if let Ok(mut er) = world.get_entity_mut(ecs_entity)
        && let Some(mut vs) = er.get_mut::<VehicleState>()
    {
        // Compare masked values so a flood or acid bit change does not log as a
        // fire transition; bits 4-9 share this property.
        let previous = vs.0.burning_flags().fire_sections();
        vs.0.update_by_name(property, value, version, constants);
        let current = vs.0.burning_flags().fire_sections();
        if previous != current {
            burn_change = Some(BurnStateChange { victim: entity_id, clock, previous, current });
        }
    }
    if let Some(change) = burn_change {
        world.resource_mut::<BurnStateLog>().0.push(change);
    }

    apply_shared_aim(world, ecs_entity, [(property, value)], AimBundle::Partial);
}

/// Whether a property bundle replaces a vehicle's shared aim or updates part of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AimBundle {
    /// Everything the vehicle shares (an entity create): an aim property the
    /// bundle leaves out has no aim, so nothing from before the create survives.
    Whole,
    /// Only the properties it names change (a single property update, or a
    /// player create bundle folded into an existing vehicle).
    Partial,
}

/// Decode the shared aim properties (`targetLocalPos`, `torpedoLocalPos`,
/// `weaponLockFlags`) among `props` into `ecs_entity`'s `Aim`. Every path that
/// folds vehicle properties into `VehicleState` calls this with the same props.
pub(crate) fn apply_shared_aim<'a, 'v: 'a>(
    world: &mut World,
    ecs_entity: Entity,
    props: impl IntoIterator<Item = (&'a str, &'a ArgValue<'v>)>,
    bundle: AimBundle,
) {
    let mut updates = props.into_iter().filter_map(|(property, value)| aim_update(property, value)).peekable();
    let Ok(mut er) = world.get_entity_mut(ecs_entity) else { return };
    if bundle == AimBundle::Partial && updates.peek().is_none() {
        return;
    }
    if bundle == AimBundle::Whole && updates.peek().is_none() && !er.contains::<Aim>() {
        return;
    }
    let mut aim = er.entry::<Aim>().or_default().into_mut();
    if bundle == AimBundle::Whole {
        aim.artillery = None;
        aim.torpedo = None;
        aim.lock_flags = WeaponLockFlags::default();
    }
    for update in updates {
        match update {
            AimUpdate::Artillery(point) => aim.artillery = point,
            AimUpdate::Torpedo(point) => aim.torpedo = point,
            AimUpdate::LockFlags(flags) => aim.lock_flags = flags,
        }
    }
}

fn aim_update(property: &str, value: &ArgValue<'_>) -> Option<AimUpdate> {
    match property {
        "targetLocalPos" => value.as_i64().map(|packed| AimUpdate::Artillery(unpack_aim(packed))),
        "torpedoLocalPos" => value.as_i64().map(|packed| AimUpdate::Torpedo(unpack_aim(packed))),
        "weaponLockFlags" => value.as_i64().map(|flags| AimUpdate::LockFlags(WeaponLockFlags(flags as u16))),
        _ => None,
    }
}

/// One of the aim properties a vehicle shares with every client.
enum AimUpdate {
    Artillery(Option<RelativeAim>),
    Torpedo(Option<RelativeAim>),
    LockFlags(WeaponLockFlags),
}

/// A packed aim property; a value that does not fit 16 bits is no aim point.
fn unpack_aim(packed: i64) -> Option<RelativeAim> {
    u16::try_from(packed).ok().and_then(RelativeAim::unpack)
}

/// Record the recording player's ship for `perspective` (the OwnShip packet).
pub fn handle_own_ship(entity_id: EntityId, perspective: Perspective, world: &mut World) {
    world.resource_mut::<OwnShips>().set(perspective, entity_id);
}

/// Record or clear the recording player's lock target for one weapon.
pub fn handle_set_weapon_lock(lock: &SetWeaponLockPacket, perspective: Perspective, world: &mut World) {
    let Some(Recognized::Known(weapon)) = lock.weapon_type else {
        return;
    };
    let Some(ecs_entity) = own_ship_entity(perspective, world) else {
        return;
    };
    let target = (lock.lock_type == Recognized::Known(WeaponLockType::Target)).then_some(lock.target_id);
    if let Ok(mut er) = world.get_entity_mut(ecs_entity) {
        let mut aim = er.entry::<Aim>().or_default().into_mut();
        aim.lock_targets.retain(|(locked, _)| *locked != weapon);
        if let Some(target) = target {
            aim.lock_targets.push((weapon, target));
        }
    }
}

/// Record the recording player's gun aim point. A zeroed point is the default
/// modern clients write every tick, not an aim at the map origin.
pub fn handle_gun_marker(marker: &GunMarkerPacket, perspective: Perspective, world: &mut World) {
    let Some(ecs_entity) = own_ship_entity(perspective, world) else {
        return;
    };
    let point = &marker.target_point;
    let aimed = (point.x != 0.0 || point.y != 0.0 || point.z != 0.0).then(|| WorldPos::new(point.x, point.y, point.z));
    if let Ok(mut er) = world.get_entity_mut(ecs_entity) {
        if aimed.is_none() && !er.contains::<Aim>() {
            return;
        }
        er.entry::<Aim>().or_default().into_mut().gun_marker = aimed;
    }
}

fn own_ship_entity(perspective: Perspective, world: &World) -> Option<Entity> {
    let own_ship = world.resource::<OwnShips>().get(perspective)?;
    world.resource::<EntityIndex>().get(own_ship)
}

/// Apply the battery charge carried by a nested `state.battery.energy` update.
pub fn handle_vehicle_nested_property(update: &PropertyUpdatePacket<'_>, world: &mut World) {
    let [PropertyNestLevel::DictKey("battery")] = update.update_cmd.levels.as_slice() else {
        return;
    };
    let UpdateAction::SetKey { key: "energy", value } = &update.update_cmd.action else {
        return;
    };
    if update.property != "state" {
        return;
    }
    let Some(energy) = value.as_f32().filter(|energy| energy.is_finite() && *energy >= 0.0) else {
        return;
    };
    let Some(ecs_entity) = world.resource::<EntityIndex>().get(update.entity_id) else {
        return;
    };
    if let Ok(mut entity) = world.get_entity_mut(ecs_entity)
        && let Some(mut state) = entity.get_mut::<VehicleState>()
    {
        state.0.set_battery_energy(Seconds::new(energy));
    }
}

/// Handle a GunSync packet: update main battery turret yaws on the vehicle's `Aim`.
pub fn handle_gun_sync(
    entity_id: EntityId,
    weapon_type: Option<Recognized<WeaponType, u32>>,
    gun_id: u32,
    yaw: f32,
    world: &mut World,
) {
    if weapon_type != Some(Recognized::Known(WeaponType::Artillery)) {
        return;
    }
    let Some(ecs_entity) = world.resource::<EntityIndex>().get(entity_id) else {
        return;
    };
    if let Ok(mut er) = world.get_entity_mut(ecs_entity) {
        let idx = gun_id as usize;
        let mut aim = er.entry::<Aim>().or_default().into_mut();
        if aim.turret_yaws.len() <= idx {
            aim.turret_yaws.resize(idx + 1, Radians::from(0.0));
        }
        aim.turret_yaws[idx] = Radians::from(yaw);
    }
}

/// Handle a SetAmmoForWeapon packet: record selected ammo keyed by weapon type.
///
/// The game sends this only for SELECTABLE_AMMO_WEAPONS (artillery, torpedo, air support).
pub fn handle_set_ammo_for_weapon(
    entity_id: EntityId,
    weapon_type: Option<Recognized<WeaponType, u32>>,
    ammo_param_id: GameParamId,
    world: &mut World,
) {
    // Ammo for `NONE` selects nothing.
    let Some(key) = weapon_type else {
        return;
    };
    let Some(ecs_entity) = world.resource::<EntityIndex>().get(entity_id) else {
        return;
    };
    if let Ok(mut er) = world.get_entity_mut(ecs_entity) {
        er.entry::<Aim>().or_default().into_mut().selected_ammo.insert(key, ammo_param_id);
    }
}

/// Apply a `VehicleProps` update from a `BasePlayerCreate` or `CellPlayerCreate` bundle.
///
/// Mirrors `BattleController::apply_player_create_props`: folds OWN_CLIENT properties
/// (notably `shipConfig` in some replay versions) into the existing `VehicleState`.
///
/// The bundle can move `burning_flags` without any `EntityProperty` arriving,
/// so the fold is diffed the same way `handle_vehicle_property` diffs a single
/// update, keeping `BurnStateLog` complete for the self ship.
pub fn apply_player_create_props(
    entity_id: EntityId,
    props: &std::collections::HashMap<&str, ArgValue<'_>>,
    world: &mut World,
    version: Version,
    constants: &GameConstants,
    clock: GameClock,
) {
    let Some(ecs_entity) = world.resource::<EntityIndex>().get(entity_id) else {
        return;
    };
    let is_vehicle = world.get_entity(ecs_entity).map(|er| er.contains::<Vehicle>()).unwrap_or(false);
    if !is_vehicle {
        return;
    }
    if props.contains_key(BURNING_FLAGS_PROPERTY) {
        world.resource_mut::<BurnFlagsObserved>().0 = true;
    }

    // The entity borrow must be dropped before BurnStateLog can be borrowed, so
    // the pending change is staged here and pushed afterward.
    let mut burn_change: Option<BurnStateChange> = None;
    if let Ok(mut er) = world.get_entity_mut(ecs_entity)
        && let Some(mut vs) = er.get_mut::<VehicleState>()
    {
        let previous = vs.0.burning_flags().fire_sections();
        vs.0.update_from_args(props, version, constants);
        let current = vs.0.burning_flags().fire_sections();
        if previous != current {
            burn_change = Some(BurnStateChange { victim: entity_id, clock, previous, current });
        }
    }
    if let Some(change) = burn_change {
        world.resource_mut::<BurnStateLog>().0.push(change);
    }
    apply_shared_aim(world, ecs_entity, props.iter().map(|(name, value)| (*name, value)), AimBundle::Partial);
}

#[cfg(test)]
mod burn_state_tests {
    use bevy_ecs::world::World;
    use wows_replays::analyzer::battle_controller::VehicleProps;
    use wows_replays::game_constants::GameConstants;
    use wows_replays::types::EntityId;
    use wows_replays::types::GameClock;
    use wowsunpack::data::Version;
    use wowsunpack::rpc::typedefs::ArgValue;

    use super::*;
    use crate::components::GameId;
    use crate::resources::BurnFlagsObserved;
    use crate::resources::BurnStateLog;
    use crate::resources::EntityIndex;

    /// Spawn a vehicle entity carrying `Vehicle` + `VehicleState`, indexed in
    /// `EntityIndex`, matching the shape `handle_vehicle_property` expects.
    fn test_world_with_vehicle(id: EntityId) -> World {
        let mut world = World::new();
        world.insert_resource(EntityIndex::default());
        world.insert_resource(BurnStateLog::default());
        world.insert_resource(BurnFlagsObserved::default());
        let entity = world.spawn((GameId(id), Vehicle, VehicleState(VehicleProps::default()))).id();
        world.resource_mut::<EntityIndex>().insert(id, entity);
        world
    }

    fn set_burning_flags(world: &mut World, id: EntityId, flags: u16, clock: GameClock) {
        let version = Version::default();
        let constants = GameConstants::defaults();
        handle_vehicle_property(id, "burningFlags", &ArgValue::Uint16(flags), world, version, &constants, clock);
    }

    #[test]
    fn nested_battery_energy_updates_vehicle_state() {
        use wows_replays::nested_property_path::PropertyNesting;

        let id = EntityId::from(9u32);
        let mut world = test_world_with_vehicle(id);
        let update = PropertyUpdatePacket {
            entity_id: id,
            property: "state",
            update_cmd: PropertyNesting {
                levels: vec![PropertyNestLevel::DictKey("battery")],
                action: UpdateAction::SetKey { key: "energy", value: ArgValue::Float32(83.5) },
            },
        };

        handle_vehicle_nested_property(&update, &mut world);

        let ecs_entity = world.resource::<EntityIndex>().get(id).unwrap();
        let state = world.entity(ecs_entity).get::<VehicleState>().unwrap();
        assert_eq!(state.0.state().battery().map(|battery| battery.energy().value()), Some(83.5));
    }

    /// Only burn bits (0-3) produce entries. A flood starting must not read as
    /// a fire: bits 4-7 are floods and share the same property.
    #[test]
    fn only_burn_bits_produce_transitions() {
        let mut world = test_world_with_vehicle(EntityId::from(7u32));

        set_burning_flags(&mut world, EntityId::from(7u32), 0b0000_0001, GameClock(10.0));
        set_burning_flags(&mut world, EntityId::from(7u32), 0b0001_0001, GameClock(11.0));
        set_burning_flags(&mut world, EntityId::from(7u32), 0b0001_0101, GameClock(12.0));

        let log = &world.resource::<BurnStateLog>().0;
        assert_eq!(log.len(), 2, "the flood-only change must not log: {log:?}");
        assert_eq!(log[0].current, 0b0001);
        // Pins the recorded clock to the value passed to handle_vehicle_property,
        // not the Clock resource (which this test never touches).
        assert_eq!(log[0].clock, GameClock(10.0));
        assert_eq!(log[1].previous, 0b0001);
        assert_eq!(log[1].current, 0b0101);
        assert_eq!(log[1].clock, GameClock(12.0));
    }

    /// A property update whose mask never leaves zero logs no transition, but
    /// it does prove the build replicates the field. Without that distinction
    /// a build that stopped sending `burningFlags` would report "nothing ever
    /// burned" with the same evidence as a quiet match.
    #[test]
    fn a_zero_burning_flags_update_is_still_an_observation() {
        let id = EntityId::from(9u32);
        let mut world = test_world_with_vehicle(id);
        assert!(!world.resource::<BurnFlagsObserved>().0);

        handle_vehicle_property(
            id,
            "health",
            &ArgValue::Float32(1.0),
            &mut world,
            Version::default(),
            &GameConstants::defaults(),
            GameClock(10.0),
        );
        assert!(!world.resource::<BurnFlagsObserved>().0, "an unrelated property proves nothing");

        set_burning_flags(&mut world, id, 0, GameClock(11.0));

        assert!(world.resource::<BurnStateLog>().0.is_empty());
        assert!(world.resource::<BurnFlagsObserved>().0);
    }

    #[test]
    fn newly_lit_reports_only_the_rising_bits() {
        let change =
            BurnStateChange { victim: EntityId::from(1u32), clock: GameClock(1.0), previous: 0b0001, current: 0b0101 };
        let lit: Vec<u8> = change.newly_lit().map(|n| n.get()).collect();
        assert_eq!(lit, vec![2]);
    }

    /// Several bits can rise in one change (e.g. a burst hit igniting more than
    /// one section). Asserts both the full set and the yielded order, which a
    /// consumer may rely on.
    #[test]
    fn newly_lit_reports_every_rising_bit_in_order() {
        let change =
            BurnStateChange { victim: EntityId::from(1u32), clock: GameClock(1.0), previous: 0b0000, current: 0b1011 };
        let lit: Vec<u8> = change.newly_lit().map(|n| n.get()).collect();
        assert_eq!(lit, vec![0, 1, 3]);
    }

    /// `BasePlayerCreate`/`CellPlayerCreate` move `burning_flags` on the self
    /// ship without going through the `EntityProperty` path, so the fold must
    /// diff them too. Otherwise the self ship's own burn history starts blank
    /// while its presence window reports it observed.
    #[test]
    fn player_create_props_log_a_burn_transition() {
        let id = EntityId::from(8u32);
        let mut world = test_world_with_vehicle(id);

        let mut props: std::collections::HashMap<&str, ArgValue<'_>> = std::collections::HashMap::new();
        props.insert("burningFlags", ArgValue::Uint16(0b0011));
        apply_player_create_props(
            id,
            &props,
            &mut world,
            Version::default(),
            &GameConstants::defaults(),
            GameClock(30.0),
        );

        let log = &world.resource::<BurnStateLog>().0;
        assert_eq!(log.len(), 1, "{log:?}");
        assert_eq!(log[0].victim, id);
        assert_eq!(log[0].clock, GameClock(30.0));
        assert_eq!(log[0].previous, 0);
        assert_eq!(log[0].current, 0b0011);
    }

    /// The fold must not manufacture a transition when the bundle carries no
    /// burn change: a create bundle repeating the current mask is not an event.
    #[test]
    fn player_create_props_without_a_burn_change_log_nothing() {
        let id = EntityId::from(8u32);
        let mut world = test_world_with_vehicle(id);
        set_burning_flags(&mut world, id, 0b0001, GameClock(10.0));

        let mut props: std::collections::HashMap<&str, ArgValue<'_>> = std::collections::HashMap::new();
        props.insert("burningFlags", ArgValue::Uint16(0b0001));
        apply_player_create_props(
            id,
            &props,
            &mut world,
            Version::default(),
            &GameConstants::defaults(),
            GameClock(30.0),
        );

        let log = &world.resource::<BurnStateLog>().0;
        assert_eq!(log.len(), 1, "{log:?}");
        assert_eq!(log[0].clock, GameClock(10.0));
    }

    /// A fire going out is a transition too: the DCP model reads extinguish
    /// events, so a falling edge must not be dropped.
    #[test]
    fn extinguish_is_logged() {
        let mut world = test_world_with_vehicle(EntityId::from(7u32));
        set_burning_flags(&mut world, EntityId::from(7u32), 0b0011, GameClock(10.0));
        set_burning_flags(&mut world, EntityId::from(7u32), 0b0000, GameClock(15.0));

        let log = &world.resource::<BurnStateLog>().0;
        assert_eq!(log.len(), 2);
        assert_eq!(log[1].previous, 0b0011);
        assert_eq!(log[1].current, 0b0000);
    }

    fn set_property(world: &mut World, id: EntityId, property: &str, value: u16) {
        let version = Version::default();
        let constants = GameConstants::defaults();
        handle_vehicle_property(id, property, &ArgValue::Uint16(value), world, version, &constants, GameClock(0.0));
    }

    fn aim_of(world: &World, id: EntityId) -> Aim {
        let ecs_entity = world.resource::<EntityIndex>().get(id).unwrap();
        world.entity(ecs_entity).get::<Aim>().cloned().unwrap()
    }

    /// Property values from the fixture replay: New Jersey's main battery aim
    /// before its first salvo, the recorder's torpedo aim, and a ship's
    /// artillery lock flag.
    #[test]
    fn shared_aim_properties_decode_into_aim() {
        let id = EntityId::from(512253u32);
        let mut world = test_world_with_vehicle(id);
        set_property(&mut world, id, "targetLocalPos", 26622);
        set_property(&mut world, id, "torpedoLocalPos", 29222);
        set_property(&mut world, id, "weaponLockFlags", 1);

        let aim = aim_of(&world, id);
        assert!(aim.is_locked(WeaponType::Artillery));
        assert!(!aim.is_locked(WeaponType::Torpedoes));
        insta::assert_debug_snapshot!((aim.artillery, aim.torpedo, aim.lock_flags));

        set_property(&mut world, id, "targetLocalPos", u16::MAX);
        assert_eq!(aim_of(&world, id).artillery, None);
    }

    #[test]
    fn the_recorders_lock_target_follows_set_weapon_lock() {
        let id = EntityId::from(512265u32);
        let mut world = test_world_with_vehicle(id);
        world.insert_resource(OwnShips::default());
        handle_own_ship(id, Perspective::PRIMARY, &mut world);
        let lock = |lock_type: WeaponLockType, target: u32| SetWeaponLockPacket {
            weapon_type: Some(Recognized::Known(WeaponType::Torpedoes)),
            lock_type: Recognized::Known(lock_type),
            target_id: EntityId::from(target),
        };

        handle_set_weapon_lock(&lock(WeaponLockType::Target, 512271), Perspective::PRIMARY, &mut world);
        handle_set_weapon_lock(&lock(WeaponLockType::Target, 512247), Perspective::PRIMARY, &mut world);
        let aim = aim_of(&world, id);
        assert_eq!(aim.lock_target(WeaponType::Torpedoes), Some(EntityId::from(512247u32)));
        assert_eq!(aim.lock_target(WeaponType::Artillery), None);
        assert!(aim.is_locked(WeaponType::Torpedoes));

        handle_set_weapon_lock(&lock(WeaponLockType::None, 0), Perspective::PRIMARY, &mut world);
        assert_eq!(aim_of(&world, id).lock_target(WeaponType::Torpedoes), None);
    }

    #[test]
    fn a_zeroed_gun_marker_is_no_aim_point() {
        use wows_replays::packet2::Vec3;

        let id = EntityId::from(512265u32);
        let mut world = test_world_with_vehicle(id);
        world.insert_resource(OwnShips::default());
        handle_own_ship(id, Perspective::PRIMARY, &mut world);
        let marker = |x: f32, z: f32| GunMarkerPacket {
            target_point: Vec3 { x, y: 0.0, z },
            diameter: 0.0,
            marker_position: Vec3 { x: 0.0, y: 0.0, z: 0.0 },
            marker_direction: Vec3 { x: 0.0, y: 0.0, z: 0.0 },
            arcade_marker_size: -1.0,
            spg_marker_params: (-1.0, -1.0),
        };

        handle_gun_marker(&marker(120.0, -40.0), Perspective::PRIMARY, &mut world);
        assert_eq!(aim_of(&world, id).gun_marker, Some(WorldPos::new(120.0, 0.0, -40.0)));
        handle_gun_marker(&marker(0.0, 0.0), Perspective::PRIMARY, &mut world);
        assert_eq!(aim_of(&world, id).gun_marker, None);
    }
}

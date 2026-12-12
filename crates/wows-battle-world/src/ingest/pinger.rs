//! Submarine sonar (pinger) ingestion: waves in flight and the ships they mark.

use bevy_ecs::query::With;
use bevy_ecs::world::World;
use wows_replays::analyzer::decoder::PingerHitType;
use wows_replays::analyzer::decoder::PingerShot;
use wows_replays::analyzer::decoder::PingerShotKill;
use wows_replays::analyzer::decoder::Recognized;
use wows_replays::analyzer::decoder::WaveHitFromEnemy;
use wows_replays::analyzer::decoder::WeaponType;
use wows_replays::types::EntityId;
use wows_replays::types::GameClock;
use wows_replays::types::WorldPos;
use wowsunpack::data::ResourceLoader;
use wowsunpack::game_params::types::PingerParams;
use wowsunpack::game_params::types::Vehicle as VehicleParams;
use wowsunpack::game_params::types::WorldDistance;

use crate::components::GameId;
use crate::components::MinimapPlacement;
use crate::components::Transform3d;
use crate::components::Vehicle;
use crate::components::VehicleState;
use crate::resources::DeadShips;
use crate::resources::EntityIndex;
use crate::resources::PingMark;
use crate::resources::PingMarkKey;
use crate::resources::PingerWave;
use crate::resources::PingerWaveEnd;
use crate::resources::Pingers;
use crate::resources::PlayerIndex;
use crate::units::Radians;
use crate::units::Seconds;

/// How far from a wave's end point the marked ship's last known position may
/// lie, in world units (15 m each). The end point sits on the hull the wave
/// struck, up to half a ship's length (about 10 units for the longest hulls)
/// from the position the ship reports, and that position can trail the ship
/// by a few seconds of sailing.
const MARKED_SHIP_REACH: WorldDistance = WorldDistance::new(15.0);

/// Hits on one ship from one submarine closer together than this are one hit
/// heard twice. A pinger reloads for well over ten seconds between waves.
const SAME_HIT_WINDOW: Seconds = Seconds::new(1.0);

/// Record waves the client was sent. A merged session hears one wave from
/// every perspective that saw it, so a wave already in flight is kept once.
pub fn handle_pinger_shots(shots: Vec<PingerShot>, clock: GameClock, world: &mut World) {
    let mut pingers = world.resource_mut::<Pingers>();
    pingers.expire(clock);
    for shot in shots {
        let known =
            pingers.waves.iter().any(|wave| wave.shot.owner_id == shot.owner_id && wave.shot.shot_id == shot.shot_id);
        if known {
            continue;
        }
        pingers.waves.push(PingerWave { shot, fired_at: clock, end: None });
    }
}

/// Stop each wave where the server says it ended, and mark the ship a wave
/// struck when it struck an enemy.
pub fn handle_pinger_shot_kills<G: ResourceLoader>(
    kills: Vec<PingerShotKill>,
    clock: GameClock,
    world: &mut World,
    resources: &G,
) {
    world.resource_mut::<Pingers>().expire(clock);
    for kill in kills {
        let mut pingers = world.resource_mut::<Pingers>();
        let wave = pingers
            .waves
            .iter_mut()
            .rev()
            .find(|wave| wave.shot.owner_id == kill.owner_id && wave.shot.shot_id == kill.shot_id);
        let origin = wave.as_ref().map(|wave| wave.shot.position);
        if let Some(wave) = wave
            && wave.end.is_none()
        {
            wave.end = Some(PingerWaveEnd { clock, position: kill.position, hit_type: kill.hit_type });
        }

        if kill.hit_type != Recognized::Known(PingerHitType::Enemy) {
            continue;
        }
        mark_ship(kill.owner_id, kill.position, origin, clock, world, resources);
    }
}

/// Mark the enemy of `owner` nearest to where its wave ended. Without the
/// owner's sector lifetimes there is no honest expiry, and without a place
/// the ping came from no side to draw it on, so then no mark is made.
///
/// The ping came from where the wave was sent, or, for a wave this client
/// was not sent, from where its submarine was last seen.
fn mark_ship<G: ResourceLoader>(
    owner: EntityId,
    position: WorldPos,
    origin: Option<WorldPos>,
    clock: GameClock,
    world: &mut World,
    resources: &G,
) {
    let Some(target) = nearest_enemy(world, owner, position) else {
        return;
    };
    let Some(params) = owner_pinger(world, owner, resources) else {
        return;
    };
    let Some(source) = origin.or_else(|| last_position(world, owner)) else {
        return;
    };
    let (Some(target_position), Some(target_heading)) = (last_position(world, target), heading(world, target)) else {
        return;
    };
    let source_bearing = relative_bearing(target_position, target_heading, source);

    let key = PingMarkKey { owner, target };
    let mut pingers = world.resource_mut::<Pingers>();
    let live = pingers.marks.get(&key).filter(|mark| mark.expires_at > clock);
    // A merged session hears one hit from every perspective that saw it.
    // A pinger reloads for many seconds, so a mark this fresh is that hit.
    if live.is_some_and(|mark| clock - mark.marked_at < SAME_HIT_WINDOW.value()) {
        return;
    }
    let previous_hits = live.map_or(0, |mark| mark.hits);
    // Past the last sector a further hit renews the last one.
    let sector_count = params.sectors().len();
    let sector_index = usize::from(previous_hits).min(sector_count.saturating_sub(1));
    let Some(sector) = params.sectors().get(sector_index) else {
        return;
    };

    let lifetime: Seconds = sector.lifetime();
    pingers.marks.insert(
        key,
        PingMark {
            hits: (sector_index + 1) as u8,
            marked_at: clock,
            lifetime,
            expires_at: clock + lifetime.value(),
            resettable: params.resettable(),
            source_bearing,
        },
    );
}

/// Record the mark an enemy pinger left on the recording player's ship, as
/// the server told that ship. Unlike a mark inferred from where a wave
/// ended, this one names its ship, hit count and remaining lifetime, so it
/// replaces whatever was inferred for the same submarine and ship.
pub fn handle_wave_hit_from_enemy<G: ResourceLoader>(
    hit: WaveHitFromEnemy,
    clock: GameClock,
    world: &mut World,
    resources: &G,
) {
    // Other wave weapons report through the same method and are not pings.
    if hit.weapon_type != Some(Recognized::Known(WeaponType::Pinger)) {
        return;
    }

    let resettable = match hit.resettable {
        Some(resettable) => resettable,
        None => owner_pinger(world, hit.shooter, resources).is_some_and(|params| params.resettable()),
    };
    let Some(target_heading) = heading(world, hit.target) else {
        return;
    };
    // The wave came from the opposite of where it was heading.
    let source = Radians::from(hit.wave_yaw.value() + std::f32::consts::PI);
    let source_bearing = wrap_angle(source - target_heading);
    let mut pingers = world.resource_mut::<Pingers>();
    pingers.expire(clock);
    pingers.marks.insert(
        PingMarkKey { owner: hit.shooter, target: hit.target },
        PingMark {
            hits: hit.count,
            marked_at: clock,
            lifetime: hit.lifetime,
            expires_at: clock + hit.lifetime.value(),
            resettable,
            source_bearing,
        },
    );
}

/// Damage Control on `target` clears the marks on it that it can clear.
pub fn clear_resettable_marks(target: EntityId, world: &mut World) {
    world.resource_mut::<Pingers>().marks.retain(|key, mark| key.target != target || !mark.resettable);
}

/// The bearing of `source` seen from a ship at `position` heading `heading`,
/// clockwise from its bow, in (-pi, pi]. Headings and bearings are compass
/// style: 0 is +Z, increasing toward +X.
pub fn relative_bearing(position: WorldPos, heading: Radians, source: WorldPos) -> Radians {
    let absolute = Radians::from((source.x - position.x).atan2(source.z - position.z));

    wrap_angle(absolute - heading)
}

fn wrap_angle(angle: Radians) -> Radians {
    use std::f32::consts::PI;
    use std::f32::consts::TAU;

    Radians::from(PI - (PI - angle.value()).rem_euclid(TAU))
}

fn last_position(world: &World, id: EntityId) -> Option<WorldPos> {
    let entity = world.resource::<EntityIndex>().get(id)?;

    world.get_entity(entity).ok()?.get::<Transform3d>().map(|transform| transform.pos)
}

/// A vehicle's compass heading: its minimap heading, which is what its icon
/// is drawn at, else its world yaw.
fn heading(world: &World, id: EntityId) -> Option<Radians> {
    let entity = world.resource::<EntityIndex>().get(id)?;
    let entity = world.get_entity(entity).ok()?;

    entity
        .get::<MinimapPlacement>()
        .map(|placement| placement.heading.to_radians())
        .or_else(|| entity.get::<Transform3d>().map(|transform| transform.yaw))
}

/// The living vehicle, not on `owner`'s team, whose last known position is
/// nearest `position` on the water plane and within [`MARKED_SHIP_REACH`].
fn nearest_enemy(world: &mut World, owner: EntityId, position: WorldPos) -> Option<EntityId> {
    let candidates: Vec<(EntityId, WorldPos)> = world
        .query_filtered::<(&GameId, &Transform3d), With<Vehicle>>()
        .iter(world)
        .map(|(id, transform)| (id.0, transform.pos))
        .collect();
    let players = &world.resource::<PlayerIndex>().0;
    let owner_team = players.get(&owner)?.initial_state().team_id();
    let dead = &world.resource::<DeadShips>().0;

    candidates
        .into_iter()
        .filter(|(id, _)| !dead.contains_key(id))
        .filter(|(id, _)| players.get(id).is_some_and(|player| player.initial_state().team_id() != owner_team))
        .map(|(id, pos)| (id, flat_distance(pos, position)))
        .filter(|(_, distance)| *distance <= MARKED_SHIP_REACH.value())
        .min_by(|(_, a), (_, b)| a.total_cmp(b))
        .map(|(id, _)| id)
}

fn flat_distance(a: WorldPos, b: WorldPos) -> f32 {
    ((a.x - b.x).powi(2) + (a.z - b.z).powi(2)).sqrt()
}

/// The pinger `owner` has fitted: the one its sonar module mounts, or, when
/// its loadout is unknown, the one every module of its ship agrees on.
fn owner_pinger<G: ResourceLoader>(world: &World, owner: EntityId, resources: &G) -> Option<PingerParams> {
    let props = world
        .resource::<EntityIndex>()
        .get(owner)
        .and_then(|entity| world.get_entity(entity).ok())
        .and_then(|entity| entity.get::<VehicleState>())
        .map(|state| &state.0);
    let config = props.map(|props| props.ship_config());
    let ship_id = config
        .and_then(|config| config.ship_params_id())
        .or_else(|| world.resource::<PlayerIndex>().0.get(&owner).map(|player| player.vehicle().id()))?;
    let ship = resources.game_param_by_id(ship_id)?;
    let vehicle = ship.vehicle()?;

    let fitted = config.into_iter().flat_map(|config| config.units().iter().flatten()).find_map(|unit| {
        let unit = resources.game_param_by_id(*unit)?;
        vehicle.pinger(unit.name()).cloned()
    });

    fitted.or_else(|| sole_pinger(vehicle))
}

/// The ship's pinger when every module that mounts one mounts the same.
fn sole_pinger(vehicle: &VehicleParams) -> Option<PingerParams> {
    let mut pingers = vehicle.pingers().values();
    let first = pingers.next()?;
    pingers.all(|other| other == first).then(|| first.clone())
}

#[cfg(test)]
mod tests {
    use wows_replays::analyzer::decoder::PINGER_GLOBAL_SPEED;
    use wows_replays::types::ShotId;
    use wowsunpack::game_params::types::Radians;

    use super::*;

    /// Shot 11 from the 15.11 north_winter replay: sent at t=210.82, ended
    /// on an enemy hull at t=212.29.
    fn wave(end: Option<WorldPos>) -> PingerWave {
        PingerWave {
            shot: PingerShot {
                owner_id: EntityId::from(512289u32),
                shot_id: ShotId::from(11u32),
                position: WorldPos::new(689.11084, -2.618949, -26.51292),
                yaw: Radians::new(0.1453797),
                pitch: Radians::new(0.030937113),
                speed: 22.0,
                distance: WorldDistance::new(100.78362),
                width: WorldDistance::new(0.8483443),
                end_width: WorldDistance::new(0.40601373),
            },
            fired_at: GameClock(210.82),
            end: end.map(|position| PingerWaveEnd {
                clock: GameClock(212.29),
                position,
                hit_type: Recognized::Known(PingerHitType::Enemy),
            }),
        }
    }

    fn travelled(wave: &PingerWave, clock: f32) -> Option<f32> {
        let front = wave.front_at(GameClock(clock))?;
        Some(flat_distance(front, wave.shot.position))
    }

    #[test]
    fn front_waits_out_the_start_delay_then_runs_at_real_speed() {
        let wave = wave(None);
        let speed = 22.0 * PINGER_GLOBAL_SPEED;

        assert_eq!(travelled(&wave, 210.9), None);
        let one_second = travelled(&wave, 210.82 + 0.15 + 1.0).expect("moving");
        assert!((one_second - speed).abs() < 1e-2, "{one_second}");

        let front = wave.front_at(GameClock(210.82 + 0.15 + 1.0)).expect("moving");
        let heading = (front.x - 689.11084).atan2(front.z - -26.51292);
        assert!((heading - 0.1453797).abs() < 1e-4);
    }

    #[test]
    fn front_stops_at_its_full_distance_without_an_end() {
        let wave = wave(None);
        let stop = 210.82 + 0.15 + 100.78362 / (22.0 * PINGER_GLOBAL_SPEED);

        assert!(travelled(&wave, stop - 0.01).is_some_and(|d| d < 100.78362));
        assert_eq!(travelled(&wave, stop + 0.01), None);
        assert!((wave.ends_at().seconds() - stop).abs() < 1e-3);
    }

    #[test]
    fn front_stops_where_the_wave_ended() {
        let wave = wave(Some(WorldPos::new(700.98944, -0.03181716, 56.238)));
        let stop_distance = wave.stop_distance().value();
        let stop = 210.82 + 0.15 + stop_distance / (22.0 * PINGER_GLOBAL_SPEED);

        // The end lies about 83.6 units along the heading, short of the full 100.8.
        assert!((stop_distance - 83.6).abs() < 0.1, "{stop_distance}");
        assert!(travelled(&wave, stop - 0.01).is_some());
        assert_eq!(travelled(&wave, stop + 0.01), None);
    }

    fn wave_hit(count: u8, lifetime: f32, weapon: WeaponType) -> WaveHitFromEnemy {
        WaveHitFromEnemy {
            target: EntityId::from(1u32),
            shooter: EntityId::from(2u32),
            lifetime: Seconds::new(lifetime),
            count,
            // Travelling west, so sent from the east.
            wave_yaw: Radians::new(-std::f32::consts::FRAC_PI_2),
            weapon_type: Some(Recognized::Known(weapon)),
            resettable: Some(true),
        }
    }

    fn mark(world: &World, owner: u32) -> Option<PingMark> {
        let key = PingMarkKey { owner: EntityId::from(owner), target: EntityId::from(1u32) };
        world.resource::<Pingers>().marks.get(&key).copied()
    }

    /// A source due east of a ship heading north is on its right; the same
    /// source seen from the ship heading east is dead ahead.
    #[test]
    fn source_bearing_is_measured_clockwise_from_the_bow() {
        let ship = WorldPos::new(100.0, 0.0, 100.0);
        let east = WorldPos::new(150.0, 0.0, 100.0);

        let north = relative_bearing(ship, Radians::new(0.0), east);
        assert!((north.value() - std::f32::consts::FRAC_PI_2).abs() < 1e-5, "{north:?}");
        let heading_east = relative_bearing(ship, Radians::new(std::f32::consts::FRAC_PI_2), east);
        assert!(heading_east.value().abs() < 1e-5, "{heading_east:?}");
        let heading_south = relative_bearing(ship, Radians::new(std::f32::consts::PI), east);
        assert!((heading_south.value() + std::f32::consts::FRAC_PI_2).abs() < 1e-5, "{heading_south:?}");
    }

    /// The server's own word on a hit to the recording player's ship replaces
    /// the mark inferred from the wave, and Damage Control clears only the
    /// marks it can.
    #[test]
    fn own_ship_marks_follow_the_server_and_damage_control() {
        let resources =
            wowsunpack::game_params::provider::GameMetadataProvider::from_params_no_specs(Vec::new()).expect("empty");
        let mut world = World::new();
        world.insert_resource(Pingers::default());
        world.insert_resource(EntityIndex::default());
        let ship = world
            .spawn((
                GameId(EntityId::from(1u32)),
                Transform3d {
                    pos: WorldPos::new(0.0, 0.0, 0.0),
                    yaw: Radians::new(0.0),
                    pitch: Radians::new(0.0),
                    roll: Radians::new(0.0),
                    last_updated: GameClock(1.0),
                },
            ))
            .id();
        world.resource_mut::<EntityIndex>().insert(EntityId::from(1u32), ship);
        let inferred = PingMark {
            hits: 1,
            marked_at: GameClock(10.0),
            lifetime: Seconds::new(25.0),
            expires_at: GameClock(35.0),
            resettable: false,
            source_bearing: Radians::new(0.0),
        };
        for owner in [2u32, 3] {
            world
                .resource_mut::<Pingers>()
                .marks
                .insert(PingMarkKey { owner: EntityId::from(owner), target: EntityId::from(1u32) }, inferred);
        }

        handle_wave_hit_from_enemy(wave_hit(2, 65.0, WeaponType::Torpedoes), GameClock(12.0), &mut world, &resources);
        assert_eq!(mark(&world, 2), Some(inferred), "only pinger hits are marks");

        handle_wave_hit_from_enemy(wave_hit(2, 65.0, WeaponType::Pinger), GameClock(12.0), &mut world, &resources);
        let replaced = mark(&world, 2).expect("marked");
        assert_eq!(replaced.hits, 2);
        assert_eq!(replaced.expires_at, GameClock(77.0));
        assert!(replaced.resettable);
        assert!(
            (replaced.source_bearing.value() - std::f32::consts::FRAC_PI_2).abs() < 1e-5,
            "a wave heading west came from the right of a ship heading north"
        );

        clear_resettable_marks(EntityId::from(1u32), &mut world);
        assert_eq!(mark(&world, 2), None);
        assert_eq!(mark(&world, 3), Some(inferred), "a mark Damage Control cannot clear stays");
    }
}

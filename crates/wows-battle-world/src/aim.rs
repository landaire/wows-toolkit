//! Aim points shared through vehicle properties, and which ship one points at.

use wows_replays::types::EntityId;
use wows_replays::types::WorldPos;
use wowsunpack::game_params::types::WorldDistance;
use wowsunpack::game_types::WeaponType;

use crate::units::Radians;

/// The packed value the server sends when a weapon has no aim point.
const NO_AIM_POINT: u16 = u16::MAX;

/// `MAX_SHOOT_LEN` in the game scripts: the far end of the packed distance range.
const MAX_SHOOT_LEN: f32 = 1500.0;

/// The near end of the packed distance range (`packPattern` in `Components`).
const MIN_SHOOT_LEN: f32 = 1.0;

/// Each packed field is one byte spread over its whole range, ends included.
const BYTE_STEPS: f32 = 255.0;

/// An aim point relative to the aiming ship, as `targetLocalPos` and
/// `torpedoLocalPos` carry it (`packSharedTarPos` in the game scripts): the low
/// byte is the bearing over `[-pi, pi]`, the high byte the distance over
/// `[1, 1500]`, both quantised to 255 steps.
///
/// The bearing follows `atan2(dx, dz)` of world x/z; the distance is in the
/// same units as entity positions.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RelativeAim {
    pub yaw: Radians,
    pub distance: WorldDistance,
}

impl RelativeAim {
    /// One quantisation step of the packed bearing.
    pub const YAW_STEP: f32 = std::f32::consts::TAU / BYTE_STEPS;
    /// One quantisation step of the packed distance, in world units.
    pub const DISTANCE_STEP: f32 = (MAX_SHOOT_LEN - MIN_SHOOT_LEN) / BYTE_STEPS;

    /// `None` for the "no aim point" value.
    pub fn unpack(packed: u16) -> Option<Self> {
        if packed == NO_AIM_POINT {
            return None;
        }
        let [yaw_byte, distance_byte] = packed.to_le_bytes();
        let yaw = f32::from(yaw_byte) * Self::YAW_STEP - std::f32::consts::PI;
        let distance = MIN_SHOOT_LEN + f32::from(distance_byte) * Self::DISTANCE_STEP;
        Some(Self { yaw: Radians::from(yaw), distance: WorldDistance::new(distance) })
    }

    /// The aimed-at point for a ship at `origin`, on the water plane.
    pub fn point_from(self, origin: WorldPos) -> WorldPos {
        let distance = self.distance.value();
        WorldPos::new(origin.x + self.yaw.sin() * distance, 0.0, origin.z + self.yaw.cos() * distance)
    }
}

/// `weaponLockFlags`: bit `1 << weapon` is set while that weapon is locked on.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WeaponLockFlags(pub u16);

impl WeaponLockFlags {
    pub fn is_locked(self, weapon: WeaponType) -> bool {
        self.0 & (1 << weapon_bit(weapon)) != 0
    }
}

/// The client's integer for `weapon` (`scripts/WeaponType`), the inverse of
/// `WeaponType::from_raw`.
fn weapon_bit(weapon: WeaponType) -> u16 {
    match weapon {
        WeaponType::Artillery => 0,
        WeaponType::Secondaries => 1,
        WeaponType::Torpedoes => 2,
        WeaponType::Planes => 3,
        WeaponType::Pinger => 6,
    }
}

/// Half the length of a large battleship (about 135 m), in world units: an aim
/// point anywhere on the hull still names that ship.
const HALF_SHIP_LENGTH: f32 = 9.0;

/// A ship an aim point might name: a living, visible ship at its current position.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AimCandidate {
    pub entity_id: EntityId,
    pub pos: WorldPos,
    /// On the other team from the aiming ship. Nobody aims at their own side,
    /// so a friendly ship under the aim point is ignored.
    pub opposing: bool,
}

/// The ship an aim point most likely names, out of `candidates`.
///
/// Other players' lock targets are not sent, so this reads the target off the
/// shared aim point. A candidate counts when it lies within the aim point's
/// packing error of it plus half a hull: one bearing step across the line of
/// fire at the aimed distance (about 1.4 degrees), one distance step along it
/// (about 6 units, 90 m), and [`HALF_SHIP_LENGTH`] in both. The nearest such
/// candidate wins; `None` when none is close enough.
pub fn infer_aim_target(
    origin: WorldPos,
    aim: RelativeAim,
    candidates: impl IntoIterator<Item = AimCandidate>,
) -> Option<EntityId> {
    let point = aim.point_from(origin);
    let across = aim.distance.value() * RelativeAim::YAW_STEP + HALF_SHIP_LENGTH;
    let along = RelativeAim::DISTANCE_STEP + HALF_SHIP_LENGTH;
    let (bearing_x, bearing_z) = (aim.yaw.sin(), aim.yaw.cos());
    candidates
        .into_iter()
        .filter(|candidate| candidate.opposing)
        .filter_map(|AimCandidate { entity_id, pos, .. }| {
            let (dx, dz) = (pos.x - point.x, pos.z - point.z);
            let along_error = dx * bearing_x + dz * bearing_z;
            let across_error = dx * bearing_z - dz * bearing_x;
            let inside = (along_error / along).powi(2) + (across_error / across).powi(2) <= 1.0;
            inside.then_some((entity_id, dx * dx + dz * dz))
        })
        .min_by(|left, right| left.1.total_cmp(&right.1))
        .map(|(entity_id, _)| entity_id)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// New Jersey (512253) on the fixture replay, just before its first salvo
    /// at 100.66 s: shells from (36.4, 316.1) toward (56.5, -287.6).
    const NEW_JERSEY_FIRST_SALVO: u16 = 26622;

    #[test]
    fn unpacks_the_first_new_jersey_salvo() {
        let aim = RelativeAim::unpack(NEW_JERSEY_FIRST_SALVO).expect("aim point");
        assert!((aim.yaw.value() - 3.1170).abs() < 1e-3, "yaw {}", aim.yaw.value());
        assert!((aim.distance.value() - 606.48).abs() < 0.01, "distance {}", aim.distance.value());

        let point = aim.point_from(WorldPos::new(36.37, 0.66, 316.13));
        let shell_target = WorldPos::new(56.46, 0.0, -287.59);
        let miss = ((point.x - shell_target.x).powi(2) + (point.z - shell_target.z).powi(2)).sqrt();
        assert!(miss < RelativeAim::DISTANCE_STEP + aim.distance.value() * RelativeAim::YAW_STEP, "miss {miss}");
    }

    #[test]
    fn the_no_aim_value_has_no_point() {
        assert_eq!(RelativeAim::unpack(u16::MAX), None);
    }

    #[test]
    fn byte_extremes_reach_both_ends_of_each_range() {
        let near = RelativeAim::unpack(0).expect("aim point");
        assert!((near.yaw.value() + std::f32::consts::PI).abs() < 1e-6);
        assert!((near.distance.value() - MIN_SHOOT_LEN).abs() < 1e-6);
        let far = RelativeAim::unpack(0xFFFE).expect("aim point");
        assert!((far.distance.value() - MAX_SHOOT_LEN).abs() < 1e-3);
        assert!((far.yaw.value() - (std::f32::consts::PI - RelativeAim::YAW_STEP)).abs() < 1e-5);
    }

    #[test]
    fn lock_flags_test_the_weapon_bit() {
        let artillery = WeaponLockFlags(1);
        assert!(artillery.is_locked(WeaponType::Artillery));
        assert!(!artillery.is_locked(WeaponType::Torpedoes));
        assert!(WeaponLockFlags(4).is_locked(WeaponType::Torpedoes));
    }

    /// Aim due north (+z) 500 units from the origin.
    fn north_aim() -> RelativeAim {
        RelativeAim { yaw: Radians::from(0.0), distance: WorldDistance::new(500.0) }
    }

    fn ship(id: u32, x: f32, z: f32) -> AimCandidate {
        AimCandidate { entity_id: EntityId::from(id), pos: WorldPos::new(x, 0.0, z), opposing: true }
    }

    #[test]
    fn ignores_friendly_ships_under_the_aim_point() {
        let origin = WorldPos::new(0.0, 0.0, 0.0);
        let friendly = AimCandidate { opposing: false, ..ship(1, 0.0, 500.0) };
        let enemy = ship(2, 10.0, 505.0);
        assert_eq!(infer_aim_target(origin, north_aim(), [friendly, enemy]), Some(EntityId::from(2u32)));
        assert_eq!(infer_aim_target(origin, north_aim(), [friendly]), None);
    }

    #[test]
    fn picks_the_nearest_candidate_within_tolerance() {
        let origin = WorldPos::new(0.0, 0.0, 0.0);
        let candidates = [ship(1, 14.0, 500.0), ship(2, 3.0, 505.0), ship(3, 0.0, 300.0)];
        assert_eq!(infer_aim_target(origin, north_aim(), candidates), Some(EntityId::from(2u32)));
    }

    #[test]
    fn names_no_ship_when_none_is_close() {
        let origin = WorldPos::new(0.0, 0.0, 0.0);
        // 30 units abeam and 40 short are both past the packing error plus half a hull.
        let candidates = [ship(1, 30.0, 500.0), ship(2, 0.0, 460.0)];
        assert_eq!(infer_aim_target(origin, north_aim(), candidates), None);
    }

    #[test]
    fn tolerance_widens_across_the_line_of_fire_with_distance() {
        let origin = WorldPos::new(0.0, 0.0, 0.0);
        // 18 units abeam: inside at 500 (one bearing step is 12.3 there), outside at 50.
        let near_aim = RelativeAim { yaw: Radians::from(0.0), distance: WorldDistance::new(50.0) };
        assert_eq!(infer_aim_target(origin, north_aim(), [ship(1, 18.0, 500.0)]), Some(EntityId::from(1u32)));
        assert_eq!(infer_aim_target(origin, near_aim, [ship(1, 18.0, 50.0)]), None);
    }
}

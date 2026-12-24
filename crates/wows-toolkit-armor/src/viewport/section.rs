//! The plane a ship is cut open at, so its inner plates can be seen from the side.

use crate::viewport::types::Vec3;

/// How much of a ship's starboard half is cut away.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SectionCut {
    /// Above 0, and 100 for a cut down to the centerline.
    percent: f32,
}

impl SectionCut {
    /// `None` when nothing is cut away. A cut stops at the centerline.
    pub fn from_percent(percent: f32) -> Option<Self> {
        (percent > 0.0).then(|| Self { percent: percent.min(100.0) })
    }

    pub fn percent(self) -> f32 {
        self.percent
    }

    /// The plane of the cut through a model whose centerline and starboard edge lie at these model
    /// X positions.
    pub fn plane(self, centerline: f32, starboard_edge: f32) -> SectionPlane {
        SectionPlane::starboard_of(starboard_edge + (centerline - starboard_edge) * self.percent / 100.0)
    }
}

/// A plane along the ship, in model space, with everything to starboard of it cut away.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SectionPlane {
    /// The model X, which grows to starboard, the plane stands at.
    x: f32,
}

/// The stretch of a ray on the side of a section that is kept, in distances along the ray.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KeptSpan {
    pub start: f32,
    /// Infinite for a ray that never leaves that side.
    pub end: f32,
}

impl SectionPlane {
    /// Cuts away everything to starboard of the model X `x`.
    pub fn starboard_of(x: f32) -> Self {
        Self { x }
    }

    pub fn keeps(self, point: &Vec3) -> bool {
        point.x <= self.x
    }

    /// Where the ray from `origin` along the unit `direction` runs through what is kept. `None`
    /// when it never does.
    pub fn kept_along(self, origin: &Vec3, direction: &Vec3) -> Option<KeptSpan> {
        let starts_kept = self.keeps(origin);
        let crossing = (self.x - origin.x) / direction.x;
        // A ray along the plane, or one heading away from it, stays on the side it starts on.
        let crosses = crossing.is_finite() && crossing > 0.0;

        match (starts_kept, crosses) {
            (true, true) => Some(KeptSpan { start: 0.0, end: crossing }),
            (true, false) => Some(KeptSpan { start: 0.0, end: f32::INFINITY }),
            (false, true) => Some(KeptSpan { start: crossing, end: f32::INFINITY }),
            (false, false) => None,
        }
    }

    /// The plane as the shader reads it: what lies further along xyz than w is cut away. No
    /// section is a plane no point is past.
    pub(crate) fn uniform(section: Option<Self>) -> [f32; 4] {
        match section {
            Some(section) => [1.0, 0.0, 0.0, section.x],
            None => [0.0, 0.0, 0.0, 1.0],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cut_runs_from_the_starboard_edge_to_the_centerline() {
        let plane = |percent: f32| SectionCut::from_percent(percent).map(|cut| cut.plane(1.0, 5.0));

        assert_eq!(plane(0.0), None);
        assert_eq!(plane(50.0), Some(SectionPlane::starboard_of(3.0)));
        assert_eq!(plane(100.0), Some(SectionPlane::starboard_of(1.0)));
        assert_eq!(plane(150.0), plane(100.0), "a cut stops at the centerline");
    }

    #[test]
    fn a_ray_is_kept_on_the_port_side_of_the_plane() {
        let plane = SectionPlane::starboard_of(2.0);
        let along = |x: f32, direction: Vec3| {
            plane.kept_along(&Vec3::new(x, 0.0, 0.0), &direction).map(|span| (span.start, span.end))
        };
        let (starboard, port, forward) = (Vec3::x(), -Vec3::x(), Vec3::z());

        assert_eq!(along(5.0, port), Some((3.0, f32::INFINITY)));
        assert_eq!(along(5.0, starboard), None);
        assert_eq!(along(5.0, forward), None);
        assert_eq!(along(0.0, starboard), Some((0.0, 2.0)));
        assert_eq!(along(0.0, port), Some((0.0, f32::INFINITY)));
        assert_eq!(along(0.0, forward), Some((0.0, f32::INFINITY)));
        assert_eq!(along(2.0, forward), Some((0.0, f32::INFINITY)), "a ray in the plane is kept");
    }
}

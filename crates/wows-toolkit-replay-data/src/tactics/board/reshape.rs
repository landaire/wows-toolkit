//! A change to drawn shapes while it is under way: a drag, a turn or an ink being chosen.
//!
//! The board draws the shapes as the change would leave them and tells the session once, when the
//! change is done: told at pointer rate, every peer would redraw its board for each step.

use wt_collab_client::drawing::Held;
use wt_collab_client::drawing::bearing;
use wt_collab_client::drawing::move_annotation;
use wt_collab_client::drawing::rotate_annotation;
use wt_collab_client::types::Annotation;

use crate::tactics::board::edit::recolor;

/// Shapes are named by the ids the session keys them by, so a peer adding or erasing one
/// meanwhile does not hand the change to another shape.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Reshape {
    Moving {
        ids: Vec<u64>,
        /// Where the drag began, in map units. Measured from here rather than from the last
        /// position, so a shape does not creep as the pointer stutters.
        from: [f32; 2],
        delta: [f32; 2],
    },
    Turning {
        id: u64,
        /// What the shape turns about, as it stood when its handle was taken hold of.
        middle: [f32; 2],
        /// `None` until the pointer moves.
        angle: Option<f32>,
    },
    Recoloring {
        id: u64,
        ink: [u8; 4],
    },
}

impl Reshape {
    pub(super) fn moving(ids: Vec<u64>, from: [f32; 2]) -> Self {
        Self::Moving { ids, from, delta: [0.0, 0.0] }
    }

    /// Takes the pointer at `at`, in map units. `true` when that changes what is drawn.
    pub(super) fn follow(&mut self, at: [f32; 2]) -> bool {
        match self {
            Self::Moving { from, delta, .. } => {
                let now = [at[0] - from[0], at[1] - from[1]];
                let changed = *delta != now;
                *delta = now;
                changed
            }
            Self::Turning { middle, angle, .. } => {
                let now = Some(bearing(*middle, at));
                let changed = *angle != now;
                *angle = now;
                changed
            }
            Self::Recoloring { .. } => false,
        }
    }

    /// `held` as this change leaves it. `None` for a shape it leaves alone.
    pub(super) fn applied(&self, held: &Held) -> Option<Annotation> {
        let concerned = match self {
            Self::Moving { ids, .. } => ids.contains(&held.id),
            Self::Turning { id, .. } | Self::Recoloring { id, .. } => *id == held.id,
        };
        if !concerned {
            return None;
        }

        let mut annotation = held.annotation.clone();
        match self {
            Self::Moving { delta, .. } => move_annotation(&mut annotation, *delta),
            Self::Turning { angle, .. } => rotate_annotation(&mut annotation, (*angle)?),
            Self::Recoloring { ink, .. } => recolor(&mut annotation, *ink),
        }

        (annotation != held.annotation).then_some(annotation)
    }
}

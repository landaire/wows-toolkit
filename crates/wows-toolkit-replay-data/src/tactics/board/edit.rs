//! Changing the one shape the reader has picked out alone: its ink, size and fill, a placed
//! ship's side, or a text's words. Each change goes through the board's link, so a session sees
//! it.

use wows_minimap_renderer::MINIMAP_SIZE;
use wt_collab_client::drawing::clamp_text_size;
use wt_collab_client::drawing::fit_text;
use wt_collab_client::types::Annotation;

use crate::tactics::WORLD_UNITS_PER_KM;
use crate::tactics::board::Board;
use crate::tactics::board::reshape::Reshape;

/// What a circle's radius may be set to on a map whose measurements are known, in kilometres.
pub const MIN_SHAPE_KM: f32 = 0.1;
pub const MAX_SHAPE_KM: f32 = 20.0;

/// What a shape's size may be set to otherwise, in minimap units.
pub const MIN_SHAPE_UNITS: f32 = 5.0;
pub const MAX_SHAPE_UNITS: f32 = 500.0;

/// How big an outlined shape is: a circle's or triangle's radius, or a rectangle's mean half side.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ShapeSize {
    /// A circle's radius on a map whose measurements are known.
    Km(f32),
    /// In minimap units: any other outlined shape, or a circle on a map with no measurements.
    MapUnits(f32),
}

/// The shape picked out alone, as its edit controls show it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PickedShape {
    /// A placed ship, by the side it is on.
    Ship { friendly: bool },
    /// A circle, rectangle or triangle.
    Outline { color: [u8; 4], size: ShapeSize, filled: bool },
    /// A freehand stroke, line, arrow or measurement.
    Stroke { color: [u8; 4] },
    /// Words, by their height in minimap units. The words themselves are
    /// [`Board::picked_words`].
    Text { color: [u8; 4], size: f32 },
}

impl Board {
    /// The shape picked out alone. `None` with nothing or several picked.
    pub fn picked_shape(&self) -> Option<PickedShape> {
        let index = self.picked.single()?;
        let picked = match self.displayed_shape(index)? {
            Annotation::Ship { friendly, .. } => PickedShape::Ship { friendly },
            Annotation::Circle { radius, color, filled, .. } => {
                let size = match self.units_per_km() {
                    Some(per_km) => ShapeSize::Km(radius / per_km),
                    None => ShapeSize::MapUnits(radius),
                };
                PickedShape::Outline { color, size, filled }
            }
            Annotation::Rectangle { half_size, color, filled, .. } => {
                PickedShape::Outline { color, size: ShapeSize::MapUnits((half_size[0] + half_size[1]) / 2.0), filled }
            }
            Annotation::Triangle { radius, color, filled, .. } => {
                PickedShape::Outline { color, size: ShapeSize::MapUnits(radius), filled }
            }
            Annotation::FreehandStroke { color, .. }
            | Annotation::Line { color, .. }
            | Annotation::Arrow { color, .. }
            | Annotation::Measurement { color, .. } => PickedShape::Stroke { color },
            Annotation::Text { color, size, .. } => PickedShape::Text { color, size },
        };

        Some(picked)
    }

    /// The words of the picked text. `None` unless one text is picked out alone.
    pub fn picked_words(&self) -> Option<String> {
        let index = self.picked.single()?;
        match self.collab.annotation_at(index)? {
            Annotation::Text { text, .. } => Some(text),
            _ => None,
        }
    }

    /// Draws the picked shape in `ink`. A ship has no ink of its own.
    pub fn set_picked_color(&mut self, ink: [u8; 4]) {
        self.change_picked(|annotation| recolor(annotation, ink));
    }

    /// Shows the picked shape in `ink` on this board alone, until [`Self::keep_picked_color`]:
    /// a color picker reports every ink passed on the way to the one chosen.
    pub fn try_picked_color(&mut self, ink: [u8; 4]) {
        if self.policy().annotations_locked() {
            return;
        }
        let Some(index) = self.picked.single() else { return };
        let held = self.collab.annotations_held();
        let Some(id) = held.get(index).map(|held| held.id) else { return };

        if !matches!(self.reshaping, Some(Reshape::Recoloring { id: recolored, .. }) if recolored == id) {
            self.finish_reshape();
        }
        self.reshaping = Some(Reshape::Recoloring { id, ink });
        self.redraw();
    }

    /// Keeps the ink last tried on the picked shape, as one step to take back and one update to
    /// the session.
    pub fn keep_picked_color(&mut self) {
        if matches!(self.reshaping, Some(Reshape::Recoloring { .. })) {
            self.finish_reshape();
        }
    }

    /// Resizes the picked outlined shape, within the range its size is shown in.
    pub fn set_picked_size(&mut self, size: ShapeSize) {
        let units = match size {
            ShapeSize::Km(km) => {
                let Some(per_km) = self.units_per_km() else { return };
                km.clamp(MIN_SHAPE_KM, MAX_SHAPE_KM) * per_km
            }
            ShapeSize::MapUnits(units) => units.clamp(MIN_SHAPE_UNITS, MAX_SHAPE_UNITS),
        };
        self.change_picked(|annotation| match annotation {
            Annotation::Circle { radius, .. } | Annotation::Triangle { radius, .. } => *radius = units,
            // Both sides by the same ratio, so the rectangle keeps its shape.
            Annotation::Rectangle { half_size, .. } => {
                let mean = (half_size[0] + half_size[1]) / 2.0;
                if mean > 0.0 {
                    let ratio = units / mean;
                    half_size[0] *= ratio;
                    half_size[1] *= ratio;
                }
            }
            _ => {}
        });
    }

    /// Fills or hollows the picked outlined shape.
    pub fn set_picked_filled(&mut self, on: bool) {
        self.change_picked(|annotation| match annotation {
            Annotation::Circle { filled, .. }
            | Annotation::Rectangle { filled, .. }
            | Annotation::Triangle { filled, .. } => *filled = on,
            _ => {}
        });
    }

    /// Puts the picked ship on the reader's side or the enemy's.
    pub fn set_picked_friendly(&mut self, on: bool) {
        self.change_picked(|annotation| {
            if let Annotation::Ship { friendly, .. } = annotation {
                *friendly = on;
            }
        });
    }

    /// Sets the picked text's height, held to the range a session accepts. The next text is
    /// written at the same height, so a run of labels matches the one just adjusted.
    pub fn set_picked_text_size(&mut self, size: f32) {
        if self.policy().annotations_locked() || !matches!(self.picked_shape(), Some(PickedShape::Text { .. })) {
            return;
        }
        let held = clamp_text_size(size);
        self.change_picked(|annotation| {
            if let Annotation::Text { size, .. } = annotation {
                *size = held;
            }
        });
        if self.drawing.text_size() != held {
            self.drawing.set_text_size(held);
            self.changed();
        }
    }

    /// Rewrites the picked text. Blank words are refused and the old ones kept: a text with no
    /// words would be nothing on the map to pick out again.
    pub fn set_picked_words(&mut self, words: &str) {
        let Some(fitted) = fit_text(words) else { return };
        self.change_picked(|annotation| {
            if let Annotation::Text { text, .. } = annotation {
                *text = fitted;
            }
        });
    }

    /// Changes the shape picked out alone, as one step to take back, telling the session when it
    /// changed.
    fn change_picked(&mut self, change: impl FnOnce(&mut Annotation)) {
        if self.policy().annotations_locked() {
            return;
        }
        self.finish_reshape();
        let Some(index) = self.picked.single() else { return };
        let Some(was) = self.collab.annotation_at(index) else { return };

        let mut changed = was.clone();
        change(&mut changed);
        if changed == was {
            return;
        }

        self.remember();
        self.collab.update_annotation(index, changed);
        self.redraw();
    }

    /// How many minimap units a kilometre is on the board's map. `None` where the map's
    /// measurements are not known.
    fn units_per_km(&self) -> Option<f32> {
        let space_size = self.map_info()?.space_size as f32;

        (space_size > 0.0).then(|| WORLD_UNITS_PER_KM * MINIMAP_SIZE as f32 / space_size)
    }
}

/// Draws `annotation` in `ink`. A ship is tinted by its side and has no ink.
pub(super) fn recolor(annotation: &mut Annotation, ink: [u8; 4]) {
    match annotation {
        Annotation::Ship { .. } => {}
        Annotation::FreehandStroke { color, .. }
        | Annotation::Line { color, .. }
        | Annotation::Circle { color, .. }
        | Annotation::Rectangle { color, .. }
        | Annotation::Triangle { color, .. }
        | Annotation::Arrow { color, .. }
        | Annotation::Measurement { color, .. }
        | Annotation::Text { color, .. } => *color = ink,
    }
}

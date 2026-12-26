//! Drawing over a battle: the tools, picking drawn shapes out to move and
//! turn, and undoing what this end changed.
//!
//! What is drawn lives in the session's [`CollabLink`], which holds it even
//! when nobody else is connected; this is the pointer handling and the
//! bookkeeping around it.

use std::ops::RangeInclusive;

use wows_minimap_renderer::draw_command::DrawCommand;
use wows_toolkit_icons::Glyph;
use wows_toolkit_services::collab::CollabLink;
use wowsunpack::game_params::types::GameParamProvider;
use wowsunpack::game_params::types::Species;
use wt_collab_client::drawing::Drawing;
use wt_collab_client::drawing::Drawn;
use wt_collab_client::drawing::Held;
use wt_collab_client::drawing::Selection;
use wt_collab_client::drawing::Stroke;
use wt_collab_client::drawing::TEXT_SIZE_STEP;
use wt_collab_client::drawing::Tool;
use wt_collab_client::drawing::annotation_bounds;
use wt_collab_client::drawing::bearing;
use wt_collab_client::drawing::can_rotate;
use wt_collab_client::drawing::clamp_text_size;
use wt_collab_client::drawing::fit_text;
use wt_collab_client::drawing::move_annotation;
use wt_collab_client::drawing::nearest_within;
use wt_collab_client::drawing::rotate_annotation;
use wt_collab_client::geometry::annotation_commands;
use wt_collab_client::geometry::km_to_minimap_distance;
use wt_collab_client::geometry::measurement_commands;
use wt_collab_client::geometry::minimap_distance_to_km;
use wt_collab_client::geometry::placed_ship_range_commands;
use wt_collab_client::protocol::MAX_TEXT_SIZE;
use wt_collab_client::protocol::MIN_TEXT_SIZE;
use wt_collab_client::types::Annotation;
use wt_collab_client::types::AnnotationShipConfig;
use wt_collab_client::types::HullRanges;
use wt_collab_client::types::PlacedShipRanges;

use crate::drawing_style::DEFAULT_INK;
use crate::drawing_style::DEFAULT_NIB;
use crate::drawing_style::MAX_NIB;
use crate::drawing_style::MIN_NIB;
use crate::load::GameDataCache;
use crate::replay_render::ping_press::PingPress;
use crate::replay_render::track::Track;
use crate::replay_render::view::ElementPoint;
use crate::replay_render::view::MapView;
use crate::replay_render::view::WindowPoint;

/// How many changes back an undo can reach.
pub const HISTORY_DEPTH: usize = 32;

/// How big a rotation handle is drawn, and how far above the shape it sits.
/// In element pixels at any zoom.
pub const HANDLE_RADIUS: f32 = 5.0;
pub const HANDLE_DISTANCE: f32 = 25.0;

/// How near a press must land to a picked shape to drag it, in minimap units.
const PICK_REACH: f32 = 15.0;

/// The ships that can be placed on the map, as the toolbar offers
/// them: short name, then the species a placed ship carries.
pub const SPECIES: &[(&str, &str)] =
    &[("DD", "Destroyer"), ("CA", "Cruiser"), ("BB", "Battleship"), ("CV", "AirCarrier"), ("SS", "Submarine")];

/// One line in the cheat sheet's actions: the chord, and the translation key
/// of what it does.
pub const ANNOTATION_ACTIONS: &[(&str, &str)] = &[
    ("Click", "ui-tactics-action_ping"),
    ("Ctrl+Z", "ui-renderer-annotations-action_undo"),
    ("Ctrl+Click", "ui-renderer-annotations-action_multi_select"),
    ("[ / ]", "ui-renderer-annotations-action_stroke_width"),
    ("Del", "ui-renderer-annotations-action_delete"),
    ("Esc", "ui-renderer-annotations-action_cancel"),
];

/// One button on the toolbar: what it shows, what it is called, the chord that
/// takes it up, and what it puts in hand.
pub struct ToolButton {
    pub id: &'static str,
    pub glyph: Glyph,
    pub label_key: &'static str,
    /// `None` for the one tool that has no chord of its own: the selector, which
    /// escape goes back to.
    pub chord: Option<&'static str>,
    pub tool: fn() -> Tool,
}

/// The tools the toolbar offers, in order.
///
/// Selecting is `Tool::None`: nothing is being drawn, so the pointer goes to
/// the map as it otherwise would.
pub const TOOLS: &[ToolButton] = &[
    ToolButton {
        id: "replay-renderer-tool-select",
        glyph: Glyph::MousePointer,
        label_key: "ui-renderer-annotations-tool_select",
        chord: None,
        tool: || Tool::None,
    },
    ToolButton {
        id: "replay-renderer-tool-arrow",
        glyph: Glyph::MoveUpRight,
        label_key: "ui-renderer-annotations-tool_arrow",
        chord: Some("Ctrl+1"),
        tool: || Tool::Arrow,
    },
    ToolButton {
        id: "replay-renderer-tool-freehand",
        glyph: Glyph::Paintbrush,
        label_key: "ui-renderer-annotations-tool_freehand",
        chord: Some("Ctrl+2"),
        tool: || Tool::Freehand,
    },
    ToolButton {
        id: "replay-renderer-tool-line",
        glyph: Glyph::Slash,
        label_key: "ui-renderer-annotations-tool_line",
        chord: Some("Ctrl+4"),
        tool: || Tool::Line,
    },
    ToolButton {
        id: "replay-renderer-tool-circle",
        glyph: Glyph::Circle,
        label_key: "ui-renderer-annotations-tool_circle",
        chord: Some("Ctrl+5"),
        tool: || Tool::Circle { filled: false },
    },
    ToolButton {
        id: "replay-renderer-tool-rectangle",
        glyph: Glyph::Square,
        label_key: "ui-renderer-annotations-tool_rectangle",
        chord: Some("Ctrl+6"),
        tool: || Tool::Rectangle { filled: false },
    },
    ToolButton {
        id: "replay-renderer-tool-triangle",
        glyph: Glyph::Triangle,
        label_key: "ui-renderer-annotations-tool_triangle",
        chord: Some("Ctrl+7"),
        tool: || Tool::Triangle { filled: false },
    },
    ToolButton {
        id: "replay-renderer-tool-measure",
        glyph: Glyph::Ruler,
        label_key: "ui-renderer-annotations-tool_measurement",
        chord: Some("Ctrl+M"),
        tool: || Tool::Measurement,
    },
    ToolButton {
        id: "replay-renderer-tool-text",
        glyph: Glyph::Type,
        label_key: "ui-renderer-annotations-tool_text",
        chord: Some("Ctrl+T"),
        tool: || Tool::Text,
    },
    ToolButton {
        id: "replay-renderer-tool-eraser",
        glyph: Glyph::Eraser,
        label_key: "ui-renderer-annotations-tool_eraser",
        chord: Some("Ctrl+3"),
        tool: || Tool::Eraser,
    },
];

/// The handle a single picked shape is turned by.
///
/// Above the shape by a fixed number of element pixels rather than a map
/// distance, so the handle stays the same size and the same reach away at
/// every zoom. The app draws it over the
/// frame rather than into it, so it stays out of an exported video.
#[derive(Clone, Debug, PartialEq)]
pub struct RotationHandle {
    pub index: usize,
    pub annotation: Annotation,
    /// The middle of the handle.
    pub handle: ElementPoint,
    /// Where the stem from the handle meets the shape.
    pub anchor: ElementPoint,
}

/// The single picked shape, as its edit popup shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct PickedShape {
    pub index: usize,
    pub annotation: Annotation,
    /// What the popup sits beside, in element pixels.
    pub beside: ElementPoint,
}

/// A change the edit popup makes to the picked shape.
#[derive(Clone, Debug, PartialEq)]
pub enum ShapeEdit {
    /// How big a circle, rectangle, triangle or text is, in minimap units, as [`shape_size`] reads
    /// it.
    Size(f32),
    Color([u8; 4]),
    Filled(bool),
    /// Which side a placed ship is on.
    Friendly(bool),
    /// What a text says. Words that are only space are refused.
    Words(String),
}

/// What the edit popup reads a shape's size in: a circle in kilometres where the map's size is
/// known, a text in the height of its letters, and anything else in minimap units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SizeUnit {
    /// `space_size` is the map's own, in world units.
    Km {
        space_size: f32,
    },
    Minimap,
    /// Letter height in minimap units, within the range the session accepts.
    TextHeight,
}

impl SizeUnit {
    /// The unit `annotation`'s size is shown in, on a map `space_size` wide when that is known.
    pub fn for_shape(annotation: &Annotation, space_size: Option<f32>) -> Self {
        match (annotation, space_size) {
            (Annotation::Circle { .. }, Some(space_size)) => Self::Km { space_size },
            (Annotation::Text { .. }, _) => Self::TextHeight,
            _ => Self::Minimap,
        }
    }

    /// What a size may be set to, in this unit.
    pub fn range(self) -> RangeInclusive<f32> {
        match self {
            Self::Km { .. } => 0.1..=20.0,
            Self::Minimap => 5.0..=500.0,
            Self::TextHeight => MIN_TEXT_SIZE..=MAX_TEXT_SIZE,
        }
    }

    /// How far one step of the size moves it.
    pub fn step(self) -> f32 {
        match self {
            Self::Km { .. } => 0.1,
            Self::Minimap => 1.0,
            Self::TextHeight => TEXT_SIZE_STEP,
        }
    }

    /// How many places after the point a size is shown to, which is what one step moves.
    pub fn decimals(self) -> u8 {
        match self {
            Self::Km { .. } => 1,
            Self::Minimap | Self::TextHeight => 0,
        }
    }

    /// A size in minimap units, in this unit.
    pub fn shown(self, size: f32) -> f32 {
        match self {
            Self::Km { space_size } => minimap_distance_to_km(size, space_size),
            Self::Minimap | Self::TextHeight => size,
        }
    }

    /// A size in this unit, in minimap units.
    pub fn size(self, shown: f32) -> f32 {
        match self {
            Self::Km { space_size } => km_to_minimap_distance(shown, space_size),
            Self::Minimap | Self::TextHeight => shown,
        }
    }
}

/// What a press on the map went to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointerDown {
    /// The press was not over the map.
    OffMap,
    /// The tool in hand began a shape.
    Stroked,
    /// A rotation handle was taken hold of.
    Turning,
    /// A move of the picked shapes began.
    Moving,
    /// The text being typed was placed, and the press does nothing more.
    Wrote,
    /// Nothing here wants it, so it may pan the map.
    Unclaimed,
}

/// What a pointer move did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointerMove {
    /// A held handle turned its shape.
    Turned,
    /// Picked shapes moved locally with the drag.
    Moved,
    /// The tool in hand carried its shape on.
    Stroked,
    /// A tool is in hand but has nothing to draw; the map does not pan.
    Held,
    /// Nothing here wants it, so it may pan the map.
    Unclaimed,
}

/// What letting go of the pointer finished.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointerUp {
    Stroked,
    Turned,
    Moved,
    Nothing,
}

/// What a click on the map did.
///
/// A click that cleared the selection reports `Ignored` or `ResetView`, so a
/// caller reads [`Annotator::picked`] again after any click.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Click {
    /// The tool in hand placed or rubbed out a shape.
    Stroked,
    /// A drawn shape was picked out.
    Picked,
    /// A double-click with nothing to pick, which puts the whole map back.
    ResetView,
    /// A single click on bare map that let go of nothing, which pings the place.
    Empty,
    Ignored,
}

/// What the pointer over the map says a press would do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointerLook {
    /// Nothing drawn wants the press, so the map has it.
    Map,
    /// The tool in hand draws, places or rubs out.
    Aiming,
    /// What is picked out can be taken hold of.
    Grab,
    /// What is picked out is being moved or turned.
    Grabbing,
}

/// The tool in hand, what is picked out, and what this end can undo.
pub struct Annotator {
    drawing: Drawing,
    /// Where the pointer last was on the map, which is what a part-drawn
    /// shape is previewed against.
    pointer_at: Option<[f32; 2]>,
    /// What the reader has picked out to move, with no tool in hand.
    picked: Selection,
    moving: Option<Move>,
    turning: Option<Turn>,
    /// Text whose words are being typed, from a click with the text tool until it is placed or
    /// abandoned.
    writing: Option<PendingText>,
    /// Whether the last press placed the text being typed, so the click that ends it is not
    /// taken as a click of the text tool as well.
    press_placed_text: bool,
    ping_press: PingPress,
    /// What the session held before each change this end made, newest last.
    /// Bounded: a session left open all evening must not grow a history of
    /// every stroke in it.
    history: Vec<Vec<Held>>,
}

/// Text being typed: where it goes, in map space, and the words so far.
#[derive(Clone, Debug, PartialEq)]
pub struct PendingText {
    pub at: [f32; 2],
    pub words: String,
}

/// Where a move of the picked shapes began and where the pointer has reached,
/// in map space, and what the shapes looked like before the drag. Kept so a
/// move previews locally and sends one update at the end rather than per pixel.
struct Move {
    from: [f32; 2],
    current: [f32; 2],
    /// The shapes being moved, by the ids they keep when a peer changes the list mid-drag.
    before: Vec<Held>,
}

/// The shape being turned by its handle, and what it was before.
struct Turn {
    index: usize,
    before: Annotation,
}

impl Annotator {
    pub fn new() -> Self {
        Self {
            drawing: Drawing::new(DEFAULT_INK, DEFAULT_NIB),
            pointer_at: None,
            picked: Selection::default(),
            moving: None,
            turning: None,
            writing: None,
            press_placed_text: false,
            ping_press: PingPress::default(),
            history: Vec::new(),
        }
    }

    /// The tool in hand, its ink and its nib.
    pub fn drawing(&self) -> &Drawing {
        &self.drawing
    }

    pub fn picked(&self) -> &Selection {
        &self.picked
    }

    /// Where the pointer last was on the map.
    pub fn pointer_at(&self) -> Option<[f32; 2]> {
        self.pointer_at
    }

    /// How many changes an undo can take back.
    pub fn undo_depth(&self) -> usize {
        self.history.len()
    }

    pub fn can_undo(&self) -> bool {
        !self.history.is_empty()
    }

    /// Whether a drawing tool is in hand, which is what decides who gets the
    /// pointer.
    pub fn has_tool(&self) -> bool {
        *self.drawing.tool() != Tool::None
    }

    /// What a press on the map would go to, for the pointer to show. While the drawing is locked
    /// every press goes to the map.
    pub fn pointer_look(&self, link: &CollabLink) -> PointerLook {
        if link.annotations_locked() {
            return PointerLook::Map;
        }
        if self.has_tool() {
            return PointerLook::Aiming;
        }
        if self.moving.is_some() || self.turning.is_some() {
            return PointerLook::Grabbing;
        }
        if self.picked.is_empty() {
            return PointerLook::Map;
        }

        PointerLook::Grab
    }

    /// Takes up `tool`, dropping whatever was half-drawn and any text being typed.
    pub fn take_up(&mut self, tool: Tool) {
        self.writing = None;
        self.drawing.set_tool(tool);
    }

    /// Takes up `tool` as its toolbar button does: the button of the shape already in hand fills
    /// it, or empties it again.
    pub fn choose(&mut self, tool: Tool) {
        let chosen = match (self.drawing.tool(), tool) {
            (Tool::Circle { filled }, Tool::Circle { .. }) => Tool::Circle { filled: !filled },
            (Tool::Rectangle { filled }, Tool::Rectangle { .. }) => Tool::Rectangle { filled: !filled },
            (Tool::Triangle { filled }, Tool::Triangle { .. }) => Tool::Triangle { filled: !filled },
            (_, tool) => tool,
        };
        self.take_up(chosen);
    }

    /// Abandons the text being typed; otherwise puts down the tool in hand, or with none in hand
    /// what is picked out, as Escape does. Returns whether there was any of these.
    pub fn escape(&mut self) -> bool {
        if self.abandon_text() {
            return true;
        }
        if self.has_tool() {
            self.take_up(Tool::None);
            return true;
        }
        if self.picked.is_empty() {
            return false;
        }
        self.picked.clear();

        true
    }

    pub fn set_ink(&mut self, ink: [u8; 4]) {
        self.drawing.set_color(ink);
    }

    /// Turns the ship in hand by a wheel turn of `delta_y` pixels
    /// rather than zooming while one is being placed. Returns whether a ship was in hand.
    pub fn turn_ship_in_hand(&mut self, delta_y: f32) -> bool {
        // Radians of yaw per pixel of wheel travel.
        const RADIANS_PER_PIXEL: f32 = 0.005;

        let Tool::Ship { species, friendly, yaw } = self.drawing.tool() else { return false };
        let turned =
            Tool::Ship { species: species.clone(), friendly: *friendly, yaw: yaw + delta_y * RADIANS_PER_PIXEL };
        self.drawing.set_tool(turned);

        true
    }

    /// Widens or narrows the nib by `step`, within `MIN_NIB..=MAX_NIB`.
    /// Returns whether it changed.
    pub fn step_nib(&mut self, step: f32) -> bool {
        let width = (self.drawing.width() + step).clamp(MIN_NIB, MAX_NIB);
        if (width - self.drawing.width()).abs() < f32::EPSILON {
            return false;
        }
        self.drawing.set_width(width);

        true
    }

    /// Whether the text tool is in hand, which is when the size steps move the text size rather
    /// than the nib.
    pub fn writes_text(&self) -> bool {
        *self.drawing.tool() == Tool::Text
    }

    /// Makes the next text taller or shorter by `step`, within the range the session accepts.
    /// Returns whether it changed.
    pub fn step_text_size(&mut self, step: f32) -> bool {
        let was = self.drawing.text_size();
        self.drawing.set_text_size(was + step);

        (self.drawing.text_size() - was).abs() >= f32::EPSILON
    }

    /// One step of the size of what the tool in hand draws, `larger` or smaller: the text size
    /// with the text tool in hand, the nib otherwise. Returns whether it changed.
    pub fn step_size_in_hand(&mut self, larger: bool) -> bool {
        let sign = if larger { 1.0 } else { -1.0 };
        if self.writes_text() { self.step_text_size(sign * TEXT_SIZE_STEP) } else { self.step_nib(sign) }
    }

    /// The text being typed, while there is one.
    pub fn pending_text(&self) -> Option<&PendingText> {
        self.writing.as_ref()
    }

    /// Where the text being typed goes, in element pixels, while that point is on screen.
    pub fn pending_text_point(&self, view: &MapView, map_origin: (f32, f32)) -> Option<ElementPoint> {
        let pending = self.writing.as_ref()?;
        view.element_point((pending.at[0], pending.at[1]), map_origin)
    }

    /// Sets the words of the text being typed. Returns whether there is one.
    pub fn set_pending_words(&mut self, words: String) -> bool {
        let Some(pending) = &mut self.writing else { return false };
        pending.words = words;

        true
    }

    /// Places the text being typed, in the ink and text size in hand, as one change. Returns
    /// whether anything was placed: blank words, or a locked drawing, place nothing. Either way
    /// the text is no longer being typed.
    pub fn place_text(&mut self, link: &CollabLink) -> bool {
        let Some(pending) = self.writing.take() else { return false };
        if link.annotations_locked() {
            return false;
        }
        let Some(text) = self.drawing.text(pending.at, &pending.words) else { return false };
        self.remember(link);
        link.add_annotation(text);

        true
    }

    /// Abandons the text being typed. Returns whether there was one.
    pub fn abandon_text(&mut self) -> bool {
        self.writing.take().is_some()
    }

    /// Remembers what is drawn, before changing it. Alone or in a session: the store a link
    /// holds without one is put back the same way.
    pub fn remember(&mut self, link: &CollabLink) {
        self.history.push(link.annotations_held());
        if self.history.len() > HISTORY_DEPTH {
            self.history.remove(0);
        }
    }

    /// Puts the session back the way it was before the last change this end
    /// made. Returns whether there was one.
    ///
    /// This and every other change from here is refused while the session's
    /// host has locked what is drawn.
    pub fn undo(&mut self, link: &CollabLink) -> bool {
        if link.annotations_locked() {
            return false;
        }
        let Some(was) = self.history.pop() else { return false };
        link.restore(&was);
        // What was picked out may no longer be there.
        self.picked.clear();

        true
    }

    /// Erases whatever is picked out. Returns whether anything was.
    pub fn erase_picked(&mut self, link: &CollabLink) -> bool {
        if link.annotations_locked() || self.picked.is_empty() {
            return false;
        }
        self.remember(link);

        // Highest index first: erasing shifts what is after it.
        let mut picked: Vec<usize> = self.picked.picked().to_vec();
        picked.sort_unstable_by(|a, b| b.cmp(a));
        for index in picked {
            link.erase_annotation(index);
        }
        self.picked.clear();

        true
    }

    /// Erases everything drawn as one change, so one undo puts it all
    /// back. Returns whether there was anything.
    pub fn clear_all(&mut self, link: &CollabLink) -> bool {
        if link.annotations_locked() || link.annotation_count() == 0 {
            return false;
        }
        self.remember(link);
        link.replace_annotations(Vec::new());
        self.picked.clear();

        true
    }

    /// Hands a pointer event to the tool and does what it drew.
    ///
    /// The frame carries the part-drawn shape, so the app redraws after
    /// every stroke.
    pub fn stroke(&mut self, link: &CollabLink, stroke: Stroke) {
        if link.annotations_locked() {
            return;
        }
        let existing = link.annotations();
        match self.drawing.handle(stroke, &existing) {
            Some(Drawn::Added(annotation)) => {
                self.remember(link);
                link.add_annotation(annotation);
            }
            Some(Drawn::Erased(index)) => {
                self.remember(link);
                link.erase_annotation(index);
            }
            Some(Drawn::Write { at }) => self.writing = Some(PendingText { at, words: String::new() }),
            // The stroke carried a shape on without finishing one.
            None => {}
        }
    }

    /// Picks out the drawn shape nearest `at`, a map point, or adds it to
    /// what is picked when `add` is set.
    pub fn pick_at(&mut self, link: &CollabLink, at: [f32; 2], add: bool) {
        let annotations = link.annotations();
        self.picked.click(&annotations, at, add);
        self.picked.retain_within(&annotations);
    }

    /// Whether the picked shape is a ship, and what it is called if one has
    /// been chosen for it.
    pub fn picked_ship(&self, link: &CollabLink) -> Option<Option<String>> {
        let index = self.picked.single()?;
        let Annotation::Ship { config, .. } = link.annotation_at(index)? else {
            return None;
        };

        Some(config.as_ref().map(|config| config.ship_name.clone()).filter(|name| !name.is_empty()))
    }

    /// Gives the picked ship an identity, which is what its ranges are read
    /// from. Returns whether it was given one.
    ///
    /// `param_index` is the ship's game param index; a ship the loaded build
    /// cannot resolve is not named rather than named with an id of nothing.
    pub fn name_picked_ship(
        &mut self,
        link: &CollabLink,
        game_data: &GameDataCache,
        species: Species,
        param_index: &str,
        display_name: String,
    ) -> bool {
        if link.annotations_locked() {
            return false;
        }
        let Some(index) = self.picked.single() else { return false };
        let Some(Annotation::Ship { pos, yaw, friendly, .. }) = link.annotation_at(index) else {
            return false;
        };
        let Some(loaded) = game_data.newest_loaded() else { return false };
        let Some(param) = loaded.provider().game_param_by_index(param_index) else { return false };

        self.remember(link);
        link.update_annotation(
            index,
            Annotation::Ship {
                pos,
                yaw,
                species: format!("{species:?}"),
                friendly,
                // Stock hull and no modifiers until the reader says otherwise.
                config: Some(AnnotationShipConfig::new(param.id(), display_name)),
            },
        );

        true
    }

    /// Current local drag offset of the picked shapes while a move is in progress.
    fn move_delta(&self) -> Option<[f32; 2]> {
        let moving = self.moving.as_ref()?;
        let delta = [moving.current[0] - moving.from[0], moving.current[1] - moving.from[1]];
        (delta[0] != 0.0 || delta[1] != 0.0).then_some(delta)
    }

    /// Annotations as shown locally, including any in-progress move preview.
    fn displayed_annotations(&self, link: &CollabLink) -> Vec<Annotation> {
        let Some((moving, delta)) = self.moving.as_ref().zip(self.move_delta()) else {
            return link.annotations();
        };
        link.annotations_held()
            .into_iter()
            .map(|mut held| {
                if moving.before.iter().any(|moved| moved.id == held.id) {
                    move_annotation(&mut held.annotation, delta);
                }
                held.annotation
            })
            .collect()
    }

    /// Single annotation at `index` as shown locally, including any in-progress move preview.
    fn displayed_annotation(&self, link: &CollabLink, index: usize) -> Option<Annotation> {
        if self.move_delta().is_none() {
            return link.annotation_at(index);
        }
        self.displayed_annotations(link).into_iter().nth(index)
    }

    /// The single picked shape and where its edit popup sits, while it is on screen: beside its
    /// right-hand side, or over its middle when that side is off the map.
    pub fn picked_shape(&self, link: &CollabLink, view: &MapView, map_origin: (f32, f32)) -> Option<PickedShape> {
        if link.annotations_locked() {
            return None;
        }
        let index = self.picked.single()?;
        let annotation = self.displayed_annotation(link, index)?;
        let [left, top, right, bottom] = annotation_bounds(&annotation);
        let middle = (top + bottom) / 2.0;
        let beside = view
            .element_point((right, middle), map_origin)
            .or_else(|| view.element_point(((left + right) / 2.0, middle), map_origin))?;

        Some(PickedShape { index, annotation, beside })
    }

    /// Changes the single picked shape as the edit popup asks. Returns whether it changed: an
    /// edit the shape does not take, or one that leaves it as it was, is not kept for undo.
    ///
    /// A text's new size becomes the size of the next text too.
    pub fn edit_picked(&mut self, link: &CollabLink, edit: ShapeEdit) -> bool {
        if link.annotations_locked() {
            return false;
        }
        let Some(index) = self.picked.single() else { return false };
        let Some(was) = link.annotation_at(index) else { return false };
        let resized = matches!(edit, ShapeEdit::Size(_));
        let mut edited = was.clone();
        apply_edit(&mut edited, edit);
        if edited == was {
            return false;
        }
        if resized && let Annotation::Text { size, .. } = &edited {
            self.drawing.set_text_size(*size);
        }

        self.remember(link);
        link.update_annotation(index, edited);

        true
    }

    /// The handle the single picked shape is turned by, when it has a bearing
    /// at all and is on screen.
    ///
    /// Turning several at once about their own middles is not what one handle
    /// means, and a circle looks the same at every angle.
    pub fn rotation_handle(&self, link: &CollabLink, view: &MapView, map_origin: (f32, f32)) -> Option<RotationHandle> {
        if link.annotations_locked() {
            return None;
        }
        let index = self.picked.single()?;
        let annotation = self.displayed_annotation(link, index)?;
        if !can_rotate(&annotation) {
            return None;
        }
        let [left, top, right, _] = annotation_bounds(&annotation);
        let anchor = view.element_point(((left + right) / 2.0, top), map_origin)?;
        let handle = ElementPoint { x: anchor.x, y: anchor.y - HANDLE_DISTANCE };

        Some(RotationHandle { index, annotation, handle, anchor })
    }

    /// The shape whose rotation handle is under `position`, if the pointer is
    /// on one.
    fn handle_under(
        &self,
        link: &CollabLink,
        view: &MapView,
        map_origin: (f32, f32),
        position: WindowPoint,
    ) -> Option<Turn> {
        // A little past the drawn handle, so it does not take a steady hand.
        const REACH_MARGIN: f32 = 8.0;

        let handle = self.rotation_handle(link, view, map_origin)?;
        let at = view.to_element(position)?;
        let away = (at.x - handle.handle.x).hypot(at.y - handle.handle.y);

        (away < HANDLE_RADIUS + REACH_MARGIN).then_some(Turn { index: handle.index, before: handle.annotation })
    }

    /// The press now held is for something other than the map, so its click does not ping.
    pub fn forget_ping(&mut self) {
        self.ping_press.forget();
    }

    /// A press on the map at `position`.
    ///
    /// A press while text is being typed places it and does nothing else. A tool in hand takes the
    /// press: a reader dragging to draw is not asking to pan the map under their line. Nor is one
    /// taking hold of a rotation handle, or dragging what they have already picked out. While the
    /// drawing is locked every press goes to the map.
    pub fn pointer_down(
        &mut self,
        link: &CollabLink,
        view: &MapView,
        map_origin: (f32, f32),
        position: WindowPoint,
    ) -> PointerDown {
        self.ping_press.press([position.x, position.y]);
        self.press_placed_text = self.writing.is_some();
        if self.press_placed_text {
            self.place_text(link);
            return PointerDown::Wrote;
        }
        let Some(at) = view.map_point(position, map_origin) else { return PointerDown::OffMap };
        if link.annotations_locked() {
            return PointerDown::Unclaimed;
        }
        if self.has_tool() {
            self.stroke(link, Stroke::Began { at: [at.0, at.1] });
            return PointerDown::Stroked;
        }

        if let Some(turn) = self.handle_under(link, view, map_origin, position) {
            // Snapshotted as the handle is taken hold of: a turn reaches the
            // session as the pointer moves, so by the time it is let go the
            // old bearing has already gone.
            self.remember(link);
            self.turning = Some(turn);
            return PointerDown::Turning;
        }

        if !self.picked.is_empty()
            && nearest_within(&link.annotations(), [at.0, at.1], PICK_REACH)
                .is_some_and(|index| self.picked.picked().contains(&index))
        {
            let held = link.annotations_held();
            let before = self.picked.picked().iter().filter_map(|&index| held.get(index).cloned()).collect();
            self.moving = Some(Move { from: [at.0, at.1], current: [at.0, at.1], before });
            return PointerDown::Moving;
        }

        PointerDown::Unclaimed
    }

    /// The pointer moved to `position`. `held` is whether the button that
    /// pressed is still down, and `straight` whether the reader asks for a
    /// straight line.
    pub fn pointer_move(
        &mut self,
        link: &CollabLink,
        view: &MapView,
        map_origin: (f32, f32),
        position: WindowPoint,
        held: bool,
        straight: bool,
    ) -> PointerMove {
        self.pointer_at = view.map_point(position, map_origin).map(|(x, y)| [x, y]);
        self.ping_press.moved([position.x, position.y]);
        if link.annotations_locked() {
            return PointerMove::Unclaimed;
        }

        if let Some(turn) = &self.turning
            && held
            && let Some(at) = self.pointer_at
        {
            let [left, top, right, bottom] = annotation_bounds(&turn.before);
            let middle = [(left + right) / 2.0, (top + bottom) / 2.0];
            let mut turned = turn.before.clone();
            rotate_annotation(&mut turned, bearing(middle, at));
            link.update_annotation(turn.index, turned);
            return PointerMove::Turned;
        }

        if let Some(moving) = &mut self.moving
            && held
            && let Some(at) = self.pointer_at
        {
            moving.current = at;
            return PointerMove::Moved;
        }

        if !self.has_tool() {
            return PointerMove::Unclaimed;
        }
        if self.drawing.is_drawing()
            && held
            && let Some(at) = self.pointer_at
        {
            self.stroke(link, Stroke::Moved { at, straight });
            return PointerMove::Stroked;
        }

        PointerMove::Held
    }

    /// The pointer was let go at `position`.
    ///
    /// A move reaches the session as one update at the end rather than one per
    /// pixel of the drag, and a zero-distance click sends nothing.
    pub fn pointer_up(
        &mut self,
        link: &CollabLink,
        view: &MapView,
        map_origin: (f32, f32),
        position: WindowPoint,
    ) -> PointerUp {
        // A lock that lands mid-drag drops what the drag was doing.
        if link.annotations_locked() {
            self.turning = None;
            self.moving = None;
            self.drawing.cancel();
            return PointerUp::Nothing;
        }
        if self.has_tool()
            && self.drawing.is_drawing()
            && let Some(at) = view.map_point(position, map_origin)
        {
            self.stroke(link, Stroke::Ended { at: [at.0, at.1] });
            return PointerUp::Stroked;
        }

        if let Some(turn) = self.turning.take() {
            if let Some(annotation) = link.annotation_at(turn.index) {
                link.update_annotation(turn.index, annotation);
            }
            return PointerUp::Turned;
        }

        if let Some(moving) = self.moving.take()
            && let Some((x, y)) = view.map_point(position, map_origin)
        {
            let delta = [x - moving.from[0], y - moving.from[1]];
            if delta[0] == 0.0 && delta[1] == 0.0 {
                return PointerUp::Nothing;
            }
            self.remember(link);
            for mut moved in moving.before {
                move_annotation(&mut moved.annotation, delta);
                // One a peer erased during the drag stays erased.
                link.update_annotation_by_id(moved.id, moved.annotation);
            }
            return PointerUp::Moved;
        }

        PointerUp::Nothing
    }

    /// A click on the map at `position`. `add` is whether the reader is adding
    /// to what is picked, and `click_count` how many clicks this one ends.
    ///
    /// A tool that places rather than drags wants the click, and a
    /// double-click must not put the whole map back under a half-drawn
    /// shape. With no tool, a click picks a drawn shape out to move, but only
    /// when there is something to pick: otherwise every click on the map would
    /// swallow the double-click that puts the whole map back.
    pub fn click(
        &mut self,
        link: &CollabLink,
        view: &MapView,
        map_origin: (f32, f32),
        position: WindowPoint,
        add: bool,
        click_count: usize,
    ) -> Click {
        let pings = self.ping_press.let_go([position.x, position.y]);
        if std::mem::take(&mut self.press_placed_text) {
            return Click::Ignored;
        }
        let at = view.map_point(position, map_origin);
        let on_bare_map = if pings && at.is_some() { Click::Empty } else { Click::Ignored };
        if link.annotations_locked() {
            return if click_count < 2 { on_bare_map } else { Click::ResetView };
        }
        if self.has_tool() {
            let Some(at) = at else { return Click::Ignored };
            self.stroke(link, Stroke::Clicked { at: [at.0, at.1] });
            return Click::Stroked;
        }

        let had_picked = !self.picked.is_empty();
        if let Some((x, y)) = at
            && link.annotation_count() > 0
        {
            self.pick_at(link, [x, y], add);
            if !self.picked.is_empty() {
                return Click::Picked;
            }
        }

        if click_count < 2 {
            return if had_picked { Click::Ignored } else { on_bare_map };
        }

        Click::ResetView
    }

    /// What is drawn over the battle: every shape in the session with a
    /// measurement's distance marks, the range circles of every placed ship
    /// from the ranges `placed` holds for it, and the shape under the pointer
    /// drawn the way the finished one will be, so what a reader sees while
    /// dragging is what they get.
    ///
    /// `space_size` is how wide the map is in world units. While it is not
    /// known a measurement is marked in minimap units.
    pub fn overlay_commands(
        &self,
        link: &CollabLink,
        space_size: Option<f32>,
        placed: Option<&PlacedShipRanges>,
    ) -> Vec<DrawCommand> {
        let drawn = |annotation: &Annotation| {
            let mut commands = annotation_commands(annotation);
            commands.extend(measurement_commands(annotation, space_size));
            commands
        };

        let annotations = self.displayed_annotations(link);
        let mut drawn_on: Vec<DrawCommand> = annotations.iter().flat_map(drawn).collect();
        if let Some(placed) = placed {
            drawn_on.extend(placed_ship_range_commands(&annotations, placed));
        }
        if let Some(at) = self.pointer_at
            && let Some(part_drawn) = self.drawing.in_progress(at)
        {
            drawn_on.extend(drawn(&part_drawn));
        }

        drawn_on
    }

    /// A halo for every picked shape, drawn under [`Self::overlay_commands`] on screen. Left out
    /// of an exported video, which shows what was drawn rather than what was picked.
    pub fn picked_halos(&self, link: &CollabLink) -> Vec<DrawCommand> {
        let annotations = self.displayed_annotations(link);

        self.picked
            .picked()
            .iter()
            .filter_map(|at| annotations.get(*at))
            .filter_map(halo)
            .flat_map(|halo| annotation_commands(&halo))
            .collect()
    }
}

impl Default for Annotator {
    fn default() -> Self {
        Self::new()
    }
}

/// The ranges every placed ship's circles are drawn from, one entry per ship
/// and hull.
///
/// Read here rather than in the shared collab layer because a range is read
/// out of the ship's own game data, which only this end has; a peer watching
/// is sent what is read here. A ship with none chosen for it has no ranges to
/// read, and one this build does not know is left out.
pub fn resolve_placed_ships(annotations: &[Annotation], track: &Track, game_data: &GameDataCache) -> PlacedShipRanges {
    let mut placed = PlacedShipRanges { space_size: track.space_size, hulls: Vec::new() };
    let mut configs = annotations
        .iter()
        .filter_map(|annotation| match annotation {
            Annotation::Ship { config: Some(config), .. } => Some(config),
            _ => None,
        })
        .peekable();
    // Most battles have no ship placed on them, and then there is no game data to open.
    if configs.peek().is_none() {
        return placed;
    }

    let Some(loaded) = game_data.newest_loaded() else { return placed };
    let provider = loaded.provider();

    for config in configs {
        if placed.ranges_for(config).is_some() {
            continue;
        }
        let Some(param) = provider.game_param_by_id(config.param_id) else { continue };
        let Some(vehicle) = param.vehicle() else { continue };
        let ranges = vehicle.resolve_ranges(Some(provider.as_ref()), config.hull_name.as_deref(), track.version);
        placed.hulls.push(HullRanges { param_id: config.param_id, hull_name: config.hull_name.clone(), ranges });
    }

    placed
}

/// The tool a key takes up with ctrl held. `m` is the measurement and `t` the text.
pub fn tool_for_key(key: &str) -> Option<Tool> {
    Some(match key {
        "1" => Tool::Arrow,
        "2" => Tool::Freehand,
        "3" => Tool::Eraser,
        "4" => Tool::Line,
        "5" => Tool::Circle { filled: false },
        "6" => Tool::Rectangle { filled: false },
        "7" => Tool::Triangle { filled: false },
        "m" => Tool::Measurement,
        "t" => Tool::Text,
        _ => return None,
    })
}

/// Whether two tools are the same one, ignoring whether a shape is filled.
///
/// A reader pressing the circle button while the circle tool is in hand is
/// not choosing a different tool, so the button reads as already chosen.
pub fn same_tool(chosen: &Tool, other: &Tool) -> bool {
    std::mem::discriminant(chosen) == std::mem::discriminant(other)
}

/// Whether `tool` draws a shape that can be filled, which a second press of its button toggles.
pub fn is_fillable(tool: &Tool) -> bool {
    matches!(tool, Tool::Circle { .. } | Tool::Rectangle { .. } | Tool::Triangle { .. })
}

/// The tool that places a ship of `species` for one side.
pub fn ship_tool(species: &str, friendly: bool) -> Tool {
    Tool::Ship { species: species.to_owned(), friendly, yaw: 0.0 }
}

/// Whether `chosen` places ships of `species` for that side, which is when
/// its button reads as chosen.
pub fn places_ship(chosen: &Tool, species: &str, friendly: bool) -> bool {
    matches!(chosen, Tool::Ship { species: in_hand, friendly: side, .. } if in_hand == species && *side == friendly)
}

/// How big a shape the edit popup resizes is, in minimap units: a circle's or triangle's radius,
/// the mean of a rectangle's half sides, a text's letter height. `None` for a shape with no size
/// to set.
pub fn shape_size(annotation: &Annotation) -> Option<f32> {
    match annotation {
        Annotation::Circle { radius, .. } | Annotation::Triangle { radius, .. } => Some(*radius),
        Annotation::Rectangle { half_size, .. } => Some((half_size[0] + half_size[1]) / 2.0),
        Annotation::Text { size, .. } => Some(*size),
        _ => None,
    }
}

/// What a text says. `None` for any other shape.
pub fn shape_words(annotation: &Annotation) -> Option<&str> {
    match annotation {
        Annotation::Text { text, .. } => Some(text),
        _ => None,
    }
}

/// The ink a shape is drawn in. `None` for a placed ship, which its side tints instead.
pub fn shape_color(annotation: &Annotation) -> Option<[u8; 4]> {
    match annotation {
        Annotation::Ship { .. } => None,
        Annotation::FreehandStroke { color, .. }
        | Annotation::Line { color, .. }
        | Annotation::Circle { color, .. }
        | Annotation::Rectangle { color, .. }
        | Annotation::Triangle { color, .. }
        | Annotation::Arrow { color, .. }
        | Annotation::Measurement { color, .. }
        | Annotation::Text { color, .. } => Some(*color),
    }
}

/// Whether a shape is filled. `None` for one that cannot be.
pub fn shape_filled(annotation: &Annotation) -> Option<bool> {
    match annotation {
        Annotation::Circle { filled, .. }
        | Annotation::Rectangle { filled, .. }
        | Annotation::Triangle { filled, .. } => Some(*filled),
        _ => None,
    }
}

/// The same shape, drawn wider and dimmer: what sits under a picked one to say it is picked.
/// `None` for a ship marker, which is drawn from its species rather than stroked, so it has no
/// width to widen; it reads as picked by the handles on it.
pub fn halo(annotation: &Annotation) -> Option<Annotation> {
    const HALO_WIDTH: f32 = 4.0;
    const HALO_INK: [u8; 4] = [0xff, 0xd7, 0x3a, 0x80];

    let mut halo = annotation.clone();
    let widened = |width: &mut f32| *width = (*width + HALO_WIDTH).max(HALO_WIDTH);
    let tinted = |color: &mut [u8; 4]| *color = HALO_INK;
    match &mut halo {
        Annotation::Ship { .. } => return None,
        Annotation::FreehandStroke { color, width, .. }
        | Annotation::Line { color, width, .. }
        | Annotation::Arrow { color, width, .. }
        | Annotation::Measurement { color, width, .. } => {
            tinted(color);
            widened(width);
        }
        Annotation::Circle { color, width, filled, .. }
        | Annotation::Rectangle { color, width, filled, .. }
        | Annotation::Triangle { color, width, filled, .. } => {
            tinted(color);
            widened(width);
            // Hollow, so the shape it is under is still read through it.
            *filled = false;
        }
        // Text has no stroke to widen, so a hollow box around it says it is picked.
        Annotation::Text { pos, text, size, .. } => {
            const HALO_PAD: f32 = 3.0;
            let [left, top, right, bottom] = wt_collab_client::geometry::text_box(*pos, text, *size);
            return Some(Annotation::Rectangle {
                center: *pos,
                half_size: [(right - left) / 2.0 + HALO_PAD, (bottom - top) / 2.0 + HALO_PAD],
                rotation: 0.0,
                color: HALO_INK,
                width: HALO_WIDTH,
                filled: false,
            });
        }
    }

    Some(halo)
}

/// Applies `edit` to `annotation`, leaving it as it was when the shape does not take that edit.
fn apply_edit(annotation: &mut Annotation, edit: ShapeEdit) {
    match (annotation, edit) {
        (Annotation::Circle { radius, .. } | Annotation::Triangle { radius, .. }, ShapeEdit::Size(size)) => {
            *radius = size;
        }
        (Annotation::Rectangle { half_size, .. }, ShapeEdit::Size(size)) => {
            // Both sides scale by the same ratio, so the rectangle keeps its proportions.
            let mean = (half_size[0] + half_size[1]) / 2.0;
            if mean > 0.0 {
                let ratio = size / mean;
                half_size[0] *= ratio;
                half_size[1] *= ratio;
            }
        }
        (Annotation::Text { size, .. }, ShapeEdit::Size(height)) => *size = clamp_text_size(height),
        (Annotation::Text { text, .. }, ShapeEdit::Words(words)) => {
            if let Some(words) = fit_text(&words) {
                *text = words;
            }
        }
        (
            Annotation::FreehandStroke { color, .. }
            | Annotation::Line { color, .. }
            | Annotation::Circle { color, .. }
            | Annotation::Rectangle { color, .. }
            | Annotation::Triangle { color, .. }
            | Annotation::Arrow { color, .. }
            | Annotation::Measurement { color, .. }
            | Annotation::Text { color, .. },
            ShapeEdit::Color(ink),
        ) => *color = ink,
        (
            Annotation::Circle { filled, .. }
            | Annotation::Rectangle { filled, .. }
            | Annotation::Triangle { filled, .. },
            ShapeEdit::Filled(fill),
        ) => *filled = fill,
        (Annotation::Ship { friendly, .. }, ShapeEdit::Friendly(side)) => *friendly = side,
        // The popup offers no such edit for this shape.
        _ => {}
    }
}

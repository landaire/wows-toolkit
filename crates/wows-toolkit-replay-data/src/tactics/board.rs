//! The board as the app drives it: what is on it, what the pointer and keyboard do to it, and
//! how it follows a collab session.
//!
//! The board does no work of its own off the thread it lives on. What it needs done elsewhere it
//! leaves as a request: a redraw ([`Board::take_redraw`]), the art a session is told about
//! ([`Board::take_announcement`]), and messages for the reader ([`Board::take_notices`]). The
//! app drains them after each change and hands the results back.

mod edit;
mod reshape;

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use wows_minimap_renderer::MINIMAP_SIZE;
use wows_minimap_renderer::MapInfo;
use wows_minimap_renderer::viewport::MapViewport;
use wows_replay_insights::cap_layout::CapLayoutDb;
use wows_replay_insights::cap_layout::CapLayoutKey;
use wows_replays::types::TeamId;
use wows_toolkit_services::collab::BoardId;
use wows_toolkit_services::collab::BoardMap;
use wows_toolkit_services::collab::CapPointId;
use wows_toolkit_services::collab::CollabLink;
use wows_toolkit_services::collab::MapPing;
use wows_toolkit_services::collab::SessionBoard;
use wows_toolkit_services::collab::UserId;
use wows_toolkit_services::supervision::PanicReport;
use wows_toolkit_viewmodel::tactics::naming;
use wows_toolkit_viewmodel::tactics::preset;
use wows_toolkit_viewmodel::text_filter::FilterQuery;
use wowsunpack::data::Version;
use wowsunpack::game_params::types::GameParamProvider as _;
use wowsunpack::game_params::types::Species;
use wowsunpack::game_types::GameParamId;
use wowsunpack::game_types::WorldPos2D;
use wt_collab_client::UserCursor;
use wt_collab_client::drawing::Drawing;
use wt_collab_client::drawing::Drawn;
use wt_collab_client::drawing::Held;
use wt_collab_client::drawing::Selection;
use wt_collab_client::drawing::Stroke;
use wt_collab_client::drawing::TEXT_SIZE_STEP;
use wt_collab_client::drawing::Tool;
use wt_collab_client::protocol::CursorAt;
use wt_collab_client::protocol::MAX_TACTICS_BOARDS;
use wt_collab_client::types::Annotation;
use wt_collab_client::types::AnnotationRangeFilter;
use wt_collab_client::types::AnnotationShipConfig;

use crate::drawing_style::DEFAULT_INK;
use crate::drawing_style::DEFAULT_NIB;
use crate::drawing_style::MAX_NIB;
use crate::drawing_style::MIN_NIB;
use crate::load::GameDataCache;
use crate::replay_render::annotate::halo;
use crate::replay_render::annotate::same_tool;
use crate::replay_render::collab::CursorReport;
use crate::replay_render::collab::PING_SECONDS;
use crate::replay_render::collab::PingRing;
use crate::replay_render::collab::ping_ring;
use crate::replay_render::ping_press::PingPress;
use crate::replay_render::view::ZOOM_PER_PIXEL;
use crate::ship_list::ShipChoice;
use crate::ship_list::ShipList;
use crate::tactics::BoardCapPoint;
use crate::tactics::CapDrag;
use crate::tactics::CapLetter;
use crate::tactics::ElementPos;
use crate::tactics::ElementSize;
use crate::tactics::HANDLE_DISTANCE;
use crate::tactics::HANDLE_RADIUS;
use crate::tactics::Letterbox;
use crate::tactics::MAX_CAP_RADIUS;
use crate::tactics::MIN_CAP_RADIUS;
use crate::tactics::MapChoice;
use crate::tactics::ModeChoice;
use crate::tactics::NEW_CAP_RADIUS;
use crate::tactics::RANGE_CIRCLES;
use crate::tactics::RangeCircle;
use crate::tactics::SHAPE_REACH_PX;
use crate::tactics::ShipModifier;
use crate::tactics::WORLD_UNITS_PER_KM;
use crate::tactics::band_in_world;
use crate::tactics::board::reshape::Reshape;
use crate::tactics::caps_of;
use crate::tactics::maps;
use crate::tactics::modes;
use crate::tactics::render::ArtRequest;
use crate::tactics::render::BoardArt;
use crate::tactics::render::FrameRequest;
use crate::tactics::scan::ScanJob;
use crate::tactics::unique_map_for_space;

pub use self::edit::MAX_SHAPE_KM;
pub use self::edit::MAX_SHAPE_UNITS;
pub use self::edit::MIN_SHAPE_KM;
pub use self::edit::MIN_SHAPE_UNITS;
pub use self::edit::PickedShape;
pub use self::edit::ShapeSize;

/// How many changes can be taken back.
///
/// A board is edited in small steps and the whole of what is on it is kept per step, so the stack
/// is held to a depth rather than growing with the session.
const HISTORY_DEPTH: usize = 50;

/// How far the wheel turns a ship being placed, in radians per pixel of travel, which is the
/// replay renderer's rate.
const TURN_PER_PIXEL: f32 = 0.005;

/// What is on the board, as an undo step holds it.
#[derive(Clone, Debug, PartialEq)]
struct BoardState {
    caps: Vec<BoardCapPoint>,
    /// With the ids the shapes are known by, so putting a step back is the same change to a
    /// session as it is to a board nobody else can see.
    annotations: Vec<Held>,
}

/// A ship waiting to be placed on the board.
#[derive(Clone, Debug, PartialEq)]
pub struct PlacedShip {
    /// The param the ranges are read from.
    param_id: GameParamId,
    pub name: String,
    species: Species,
    /// Whether it is on the reader's side, which is what colours the marker.
    pub friendly: bool,
}

/// A placed ship the reader has picked out alone, as its controls show it.
#[derive(Clone, Debug, PartialEq)]
pub struct PickedShip {
    pub config: AnnotationShipConfig,
    /// The hull upgrades the ship's params offer, by name.
    pub hulls: Vec<String>,
}

/// Map art a peer sent with a board, for the app to decode off the UI thread.
pub struct PeerArt {
    pub space: String,
    pub png: Vec<u8>,
}

/// A message for the reader, which the app words and shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BoardNotice {
    PresetNeedsName,
    PresetNeedsMap,
    PresetSaved {
        name: String,
    },
    PresetSaveFailed {
        error: String,
    },
    PresetLoadFailed {
        error: String,
    },
    PresetDeleteFailed {
        error: String,
    },
    /// A scan was asked for with no game directory set.
    NoReplaysDir,
    /// A scan was asked for before a build was loaded.
    ScanNeedsGameData,
    ScanDone {
        added: usize,
        total: usize,
    },
    /// The walk stopped on an internal error; the board keeps the layouts it had.
    ScanFailed {
        report: PanicReport,
    },
    /// A peer's board was asked onto another map, which would make it a board of its own, while
    /// the session already holds `limit` boards.
    SessionBoardsFull {
        limit: usize,
    },
    /// The session already holds `limit` boards, so this one stays on this end until one closes.
    BoardNotShared {
        limit: usize,
    },
    /// The peer who owned the shared board shown here closed it.
    PeerBoardClosed,
}

/// What to do about the map's frame after a change.
pub enum Redraw {
    /// No map is chosen: show nothing.
    Clear,
    /// Draw this.
    Draw(Box<FrameRequest>),
}

/// The turning handle over a picked shape, in the element's own pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RotationHandle {
    /// The middle of the handle.
    pub handle: ElementPos,
    /// Where the stem from it meets the shape.
    pub anchor: ElementPos,
}

/// A key the board reads, as the app names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoardKey<'a> {
    /// A key that types `text`, already lower-cased.
    Text(&'a str),
    Escape,
    Delete,
    Backspace,
}

/// Which modifiers were held with a key or a press.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Modifiers {
    /// Ctrl, or Cmd on macOS.
    pub secondary: bool,
    pub shift: bool,
}

/// A peer's pointer over the board, where it falls in the element.
#[derive(Clone, Debug, PartialEq)]
pub struct PeerCursor {
    pub user_id: UserId,
    pub name: String,
    pub color: [u8; 3],
    pub at: ElementPos,
}

/// A ping on the map as it stands when read, where it falls in the element.
#[derive(Clone, Debug, PartialEq)]
pub struct BoardPing {
    /// `None` for one dropped with no session, where nobody has an id.
    pub by: Option<UserId>,
    pub color: [u8; 3],
    pub at: ElementPos,
    pub ring: PingRing,
}

/// A ping still held, and whether it was dropped on this board.
///
/// The session says who dropped a ping but not in which window, so a peer's is placed by where
/// that peer's pointer was when the ping was first seen.
#[derive(Clone, Debug)]
struct SeenPing {
    ping: MapPing,
    here: bool,
}

impl SeenPing {
    fn is(&self, ping: &MapPing) -> bool {
        self.ping.by == ping.by && self.ping.time == ping.time && self.ping.pos == ping.pos
    }
}

/// A peer's pointer as the session last held it, in map units.
#[derive(Clone, Debug, PartialEq)]
struct SeenCursor {
    user_id: UserId,
    name: String,
    color: [u8; 3],
    pos: [f32; 2],
}

impl SeenCursor {
    /// Whether `cursor` is this pointer where it was last seen.
    fn is(&self, cursor: &UserCursor) -> bool {
        self.user_id.raw() == cursor.user_id
            && cursor.pos == Some(self.pos)
            && self.color == cursor.color
            && self.name == cursor.name
    }
}

/// Words being typed onto the map, before they are placed.
#[derive(Clone, Debug, PartialEq)]
struct PendingText {
    /// Where the words go, in map units: the middle of the text.
    at: [f32; 2],
    words: String,
}

/// The board itself.
pub struct Board {
    game_data: Option<GameDataCache>,
    layouts: CapLayoutDb,
    maps: Vec<MapChoice>,
    map: Option<MapChoice>,
    modes: Vec<ModeChoice>,
    mode: Option<CapLayoutKey>,
    caps: Vec<BoardCapPoint>,
    /// Which capture point the reader is working on, by its place in `caps`.
    selected: Option<usize>,
    /// Where the pointer is on the map, which is what the part-drawn shape is built against.
    /// `None` while it is off the map.
    pointer_at: Option<[f32; 2]>,
    /// The drag in progress, and what it is doing.
    dragging: Option<(usize, CapDrag)>,
    /// Whether the next click on the map places a capture point.
    adding: bool,
    /// The tool in hand and the shape it is part way through, which is the same state machine the
    /// replay viewport draws with.
    drawing: Drawing,
    /// This board's end of a collab session, which also holds what has been drawn on it when there
    /// is no session to hold it.
    collab: CollabLink,
    /// What this board is called in a session. A board is one window of several a session can be
    /// on, and every message about it carries this.
    board_id: BoardId,
    /// The art a peer sent for this board, for a map this build has none of.
    peer_art: Option<Arc<image::RgbImage>>,
    /// The art a peer sent, until the app takes it to decode off the UI thread.
    pending_peer_art: Option<PeerArt>,
    /// The map whose peer art is being decoded. Cleared when the board leaves that map, so art
    /// that lands after is dropped.
    awaiting_peer_art: Option<String>,
    /// What that map measures, sent with the art. Without it a world position cannot be placed on
    /// the board at all, and this build has nothing to read it from for a map it does not ship.
    peer_map_info: Option<MapInfo>,
    /// Who opened the board in the session. `None` for one nobody has shared.
    owner: Option<UserId>,
    /// Which version of the session's capture points and shapes this board has taken, so a change
    /// made by a peer is noticed without comparing lists every tick.
    adopted_caps: Option<u64>,
    adopted_shapes: Option<u64>,
    /// The steering and lock state last seen, so a change to either is acted on once.
    permissions: Option<Permissions>,
    /// Whether this board has told the session which map it is on. Announced once per map rather
    /// than per tick.
    announced: bool,
    /// Whether the reader has been told that the session is too full to take this board, which is
    /// said once.
    told_not_shared: bool,
    /// Whether a peer closed the board shown here, which leaves the window blank for another.
    vacated: bool,
    /// The session's end of this board, held back until the session has been told the board
    /// exists.
    ///
    /// Anything sent for a board the session does not hold is dropped by the peer task, so the
    /// board draws on its own end until the announcement has gone over and only then starts
    /// speaking to the session.
    joining: Option<CollabLink>,
    /// The art an announcement needs, until the app takes it.
    pending_art: Option<ArtRequest>,
    /// The map an announcement is waiting for its art for.
    announcing: Option<MapChoice>,
    /// The element the map is shown in, and the frame shown in it, which is what a pointer
    /// position is read against. `None` until both are known.
    element: Option<ElementSize>,
    frame: Option<(f32, f32)>,
    /// Every board already saved, read when the board opens and after each save.
    presets: Vec<String>,
    /// Where the replays are, so a walk of them knows what to read.
    replays_dir: Option<PathBuf>,
    /// The game version the ranges are read at. `None` before the install has been read, which
    /// draws no ranges.
    version: Option<Version>,
    /// The ship the next placement is of. `None` until one is picked.
    placing: Option<PlacedShip>,
    /// Every ship the build knows, built the first time one is looked up.
    ships: Option<Arc<ShipList>>,
    /// Which circles a placed ship shows. Every ship already on the board is given the same set.
    range_filter: AnnotationRangeFilter,
    /// Whether the last attempt to draw the map found no art for it.
    no_art: bool,
    /// Which part of the map is on screen.
    view: MapViewport,
    /// The pan in progress, and where the pointer was when it last moved.
    panning: Option<ElementPos>,
    /// The press on bare map that put nothing down.
    ping_press: PingPress,
    /// What the board held before each change, so a change can be taken back. The map and the
    /// mode are not in it: those are what the board is set on rather than what is on it.
    history: Vec<BoardState>,
    /// What was taken back, so it can be put back again.
    undone: Vec<BoardState>,
    /// The drawn shapes the reader has picked out, which a drag then moves.
    picked: Selection,
    /// The change to drawn shapes under way, drawn here and not yet told to the session.
    reshaping: Option<Reshape>,
    /// The text the reader is typing, from the click that opened its field until it is placed or
    /// abandoned.
    writing: Option<PendingText>,
    /// Whether the press under way placed a pending text. Its release is then not a click of the
    /// text tool, which would open another field at once.
    pressed_past_text: bool,
    redraw: bool,
    notices: Vec<BoardNotice>,
    /// Counts changes, so a view can tell the board moved without comparing it.
    revision: u64,
    /// Where this reader's pointer was last said to be on the map.
    cursor: CursorReport,
    /// The peers' pointers over the map, as last read from the session.
    peer_cursors: Vec<SeenCursor>,
    /// The pings whose ripple is still running, those dropped in other windows included.
    pings: Vec<SeenPing>,
}

/// Whether this board may steer the session, and whether its annotations are locked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Permissions {
    may_steer: bool,
    locked: bool,
}

impl Board {
    pub fn new(game_data: Option<GameDataCache>, layouts: CapLayoutDb) -> Self {
        let maps = maps(&layouts, game_data.as_ref());
        let board_id = BoardId::fresh();
        Self {
            game_data,
            layouts,
            maps,
            map: None,
            modes: Vec::new(),
            mode: None,
            caps: Vec::new(),
            selected: None,
            pointer_at: None,
            dragging: None,
            adding: false,
            drawing: Drawing::new(DEFAULT_INK, DEFAULT_NIB),
            collab: CollabLink::default().on_board(board_id),
            board_id,
            peer_art: None,
            pending_peer_art: None,
            awaiting_peer_art: None,
            peer_map_info: None,
            owner: None,
            adopted_caps: None,
            adopted_shapes: None,
            permissions: None,
            announced: false,
            told_not_shared: false,
            vacated: false,
            joining: None,
            pending_art: None,
            announcing: None,
            element: None,
            frame: None,
            presets: preset::list_preset_names(),
            replays_dir: None,
            version: None,
            placing: None,
            ships: None,
            range_filter: AnnotationRangeFilter::default(),
            no_art: false,
            view: MapViewport::default(),
            panning: None,
            ping_press: PingPress::default(),
            history: Vec::new(),
            undone: Vec::new(),
            picked: Selection::default(),
            reshaping: None,
            writing: None,
            pressed_past_text: false,
            redraw: false,
            notices: Vec::new(),
            revision: 0,
            cursor: CursorReport::new(),
            peer_cursors: Vec::new(),
            pings: Vec::new(),
        }
    }

    /// Points the board at the replays a scan would read, and at the version its ranges are read
    /// at.
    pub fn set_install(&mut self, dir: Option<PathBuf>, version: Option<Version>) {
        self.replays_dir = dir;
        self.version = version;
        self.redraw();
    }

    /// Replaces the build the board is drawn from, as when the game data finishes loading after
    /// the board opened. The map list is rebuilt from it.
    pub fn set_game_data(&mut self, game_data: Option<GameDataCache>) {
        self.game_data = game_data;
        self.maps = maps(&self.layouts, self.game_data.as_ref());
        if let Some(map) = self.map.clone()
            && !self.maps.iter().any(|candidate| candidate.key() == map.key())
        {
            self.maps.push(map);
        }
        self.ships = None;
        // An announcement waits for the build to load.
        self.announce();
        self.redraw();
    }

    /// Takes layouts read after the board opened: the startup read of the store, or what a walk of
    /// the replays found.
    pub fn set_layouts(&mut self, layouts: CapLayoutDb) {
        self.layouts = layouts;
        self.maps = maps(&self.layouts, self.game_data.as_ref());
        if let Some(map) = self.map.as_mut() {
            // A map with its first layout recorded has an id, which is what its modes are looked
            // up by.
            if map.map_id.is_none() {
                map.map_id = unique_map_for_space(&self.maps, &map.space).and_then(|found| found.map_id);
            }
            if !self.maps.iter().any(|candidate| candidate.key() == map.key()) {
                self.maps.push(map.clone());
            }
            self.modes = modes(&self.layouts, map.map_id, self.game_data.as_ref());
        }
        self.changed();
    }

    /// Counts a change a view should follow.
    fn changed(&mut self) {
        self.revision = self.revision.wrapping_add(1);
    }

    /// Asks for the map to be drawn again.
    fn redraw(&mut self) {
        self.redraw = true;
        self.changed();
    }

    /// Asks for the map to be drawn again, as when a change landed while the last drawing ran.
    pub fn request_redraw(&mut self) {
        self.redraw();
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// What the map should show, when a change asked for it to be drawn again.
    ///
    /// `None` when nothing asked, and when there is no build to draw with: the toolbar still says
    /// what the board holds, but the map cannot be drawn.
    pub fn take_redraw(&mut self) -> Option<Redraw> {
        if !std::mem::take(&mut self.redraw) {
            return None;
        }
        let Some(map) = self.map.clone() else { return Some(Redraw::Clear) };
        let game_data = self.game_data.clone()?;
        let shapes = self.displayed_shapes();
        // A shape the reader has picked out is drawn again underneath in a wider stroke, which is
        // what says it is the one a drag will move.
        let mut annotations: Vec<Annotation> =
            self.picked.picked().iter().filter_map(|at| shapes.get(*at)).filter_map(halo).collect();
        annotations.extend(shapes);
        // The shape under the pointer is drawn the way the finished one will be.
        if self.has_tool()
            && let Some(part_drawn) = self.pointer_at.and_then(|at| self.drawing.in_progress(at))
        {
            annotations.push(part_drawn);
        }
        Some(Redraw::Draw(Box::new(FrameRequest {
            space: map.space,
            art: self.peer_art.clone(),
            info: self.peer_map_info.clone(),
            board_id: self.board_id.raw(),
            game_data,
            version: self.version,
            view: self.view,
            caps: self.caps.clone(),
            annotations,
        })))
    }

    /// The range circles a frame of the board draws on a map `space_size` world units across, by
    /// the path [`FrameRequest::rasterise`] takes.
    #[cfg(any(test, feature = "test-support"))]
    pub fn range_circles(&self, space_size: f32) -> Vec<wows_minimap_renderer::draw_command::DrawCommand> {
        let Some(game_data) = &self.game_data else { return Vec::new() };

        crate::tactics::render::ship_ranges(&self.shapes(), game_data, self.version, space_size)
    }

    /// Takes the size of the frame a rasterisation produced, or `None` for a map with no art.
    pub fn drawn(&mut self, frame: Option<(f32, f32)>) {
        let no_art = frame.is_none();
        if self.no_art != no_art {
            self.no_art = no_art;
            self.changed();
        }
        if frame.is_some() && self.frame != frame {
            self.frame = frame;
            self.changed();
        }
        if self.map.is_none() {
            self.frame = None;
        }
    }

    /// Takes the size of the element the map is shown in.
    pub fn set_element(&mut self, element: ElementSize) {
        if self.element != Some(element) {
            self.element = Some(element);
            self.changed();
        }
    }

    /// The messages raised since the last call.
    pub fn take_notices(&mut self) -> Vec<BoardNotice> {
        std::mem::take(&mut self.notices)
    }

    pub fn maps(&self) -> &[MapChoice] {
        &self.maps
    }

    pub fn map(&self) -> Option<&MapChoice> {
        self.map.as_ref()
    }

    pub fn modes(&self) -> &[ModeChoice] {
        &self.modes
    }

    pub fn mode(&self) -> Option<&CapLayoutKey> {
        self.mode.as_ref()
    }

    pub fn caps(&self) -> &[BoardCapPoint] {
        &self.caps
    }

    pub fn presets(&self) -> &[String] {
        &self.presets
    }

    pub fn placing(&self) -> Option<&PlacedShip> {
        self.placing.as_ref()
    }

    pub fn range_filter(&self) -> &AnnotationRangeFilter {
        &self.range_filter
    }

    pub fn tool(&self) -> &Tool {
        self.drawing.tool()
    }

    pub fn ink(&self) -> [u8; 4] {
        self.drawing.color()
    }

    pub fn nib(&self) -> f32 {
        self.drawing.width()
    }

    /// How tall the next text is, in minimap units.
    pub fn text_size(&self) -> f32 {
        self.drawing.text_size()
    }

    /// Where the field for the text being typed goes, in the element's pixels: the point the
    /// reader clicked. `None` with no text being typed, or with its point scrolled off.
    pub fn writing_at(&self) -> Option<ElementPos> {
        let at = self.writing.as_ref()?.at;
        self.element_point((at[0], at[1]))
    }

    /// The words typed so far. `None` with no text being typed.
    pub fn typed_words(&self) -> Option<&str> {
        self.writing.as_ref().map(|pending| pending.words.as_str())
    }

    /// Takes the words typed so far.
    ///
    /// Not counted as a change: the field shows what is typed itself, and rebuilding the views at
    /// every key would take the field out from under the reader.
    pub fn set_typed_words(&mut self, words: String) {
        if let Some(pending) = self.writing.as_mut() {
            pending.words = words;
        }
    }

    /// Places the words typed, in the ink and at the height in hand, as one step to take back.
    /// Blank words place nothing.
    pub fn place_text(&mut self) {
        let Some(pending) = self.writing.take() else { return };
        self.changed();
        if self.policy().annotations_locked() {
            return;
        }
        let Some(text) = self.drawing.text(pending.at, &pending.words) else { return };
        self.remember();
        self.add_shape(text);
        self.redraw();
    }

    /// Drops the text being typed without placing it.
    pub fn abandon_text(&mut self) {
        if self.writing.take().is_some() {
            self.changed();
        }
    }

    pub fn no_art(&self) -> bool {
        self.no_art
    }

    pub fn has_frame(&self) -> bool {
        self.frame.is_some()
    }

    pub fn may_steer(&self) -> bool {
        self.policy().may_steer()
    }

    pub fn annotations_locked(&self) -> bool {
        self.policy().annotations_locked()
    }

    pub fn annotation_count(&self) -> usize {
        self.collab.annotation_count()
    }

    pub fn board_id(&self) -> BoardId {
        self.board_id
    }

    /// Whether a drawing tool is in hand, which is what takes the pointer away from the capture
    /// points.
    pub fn has_tool(&self) -> bool {
        !self.policy().annotations_locked() && *self.drawing.tool() != Tool::None
    }

    /// Capture points remain editable by peers until the host locks annotations.
    pub fn can_edit_caps(&self) -> bool {
        self.policy().may_steer() || !self.policy().annotations_locked()
    }

    /// The link whose locks and roles this board obeys: the session's, from the moment one runs. A
    /// board waiting to be shared holds its drawings apart, but what is drawn on it meanwhile goes
    /// to the session with it.
    fn policy(&self) -> &CollabLink {
        self.joining.as_ref().unwrap_or(&self.collab)
    }

    /// Whether a map position can be turned into a world one, which placing a capture point needs.
    pub fn has_map_info(&self) -> bool {
        self.map_info().is_some()
    }

    /// The capture point the reader is working on.
    pub fn selected_cap(&self) -> Option<&BoardCapPoint> {
        self.selected.and_then(|at| self.caps.get(at))
    }

    /// Whether the next click places a capture point.
    pub fn adding(&self) -> bool {
        self.adding
    }

    /// Whether there is a change to take back, and one to put back.
    pub fn can_undo(&self) -> bool {
        !self.history.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.undone.is_empty()
    }

    /// Whether the board is blank because the peer whose board it showed closed it, so another can
    /// be shown in its place.
    pub fn is_vacated(&self) -> bool {
        self.vacated && self.map.is_none()
    }

    /// Whether this board is one a peer opened rather than this reader.
    pub fn is_a_peers(&self) -> bool {
        self.owner.is_some_and(|owner| self.collab.my_user_id() != Some(owner))
    }

    /// The shapes drawn on the board.
    ///
    /// Held by the link rather than by the board: with a session it is the session's list, and
    /// without one the link's own, so the same code draws and edits either.
    pub fn shapes(&self) -> Vec<Annotation> {
        self.collab.annotations()
    }

    /// The shapes as this board draws them, with the change under way applied.
    fn displayed_shapes(&self) -> Vec<Annotation> {
        let Some(reshape) = &self.reshaping else { return self.shapes() };
        self.collab
            .annotations_held()
            .into_iter()
            .map(|held| reshape.applied(&held).unwrap_or(held.annotation))
            .collect()
    }

    /// The shape at `index` as this board draws it.
    fn displayed_shape(&self, index: usize) -> Option<Annotation> {
        if self.reshaping.is_none() {
            return self.collab.annotation_at(index);
        }
        self.displayed_shapes().into_iter().nth(index)
    }

    /// Ends the change to the drawn shapes under way: one step to take back, and one update to the
    /// session for each shape changed. Dropped when the host has locked what is drawn.
    fn finish_reshape(&mut self) {
        let Some(reshape) = self.reshaping.take() else { return };
        self.redraw();
        if self.policy().annotations_locked() {
            return;
        }
        let changed: Vec<(u64, Annotation)> =
            self.collab.annotations_held().iter().filter_map(|held| Some((held.id, reshape.applied(held)?))).collect();
        if changed.is_empty() {
            return;
        }

        self.remember();
        for (id, annotation) in changed {
            self.collab.update_annotation_by_id(id, annotation);
        }
    }

    /// The range filters of the ships placed on the board.
    pub fn ship_filters(&self) -> Vec<AnnotationRangeFilter> {
        self.shapes()
            .into_iter()
            .filter_map(|annotation| match annotation {
                Annotation::Ship { config: Some(config), .. } => Some(config.range_filter),
                _ => None,
            })
            .collect()
    }

    /// The placed ship picked out alone, with its config. `None` when nothing, more than one shape
    /// or a shape other than a named ship is picked.
    pub fn picked_ship(&self) -> Option<PickedShip> {
        let index = self.picked.single()?;
        let Annotation::Ship { config: Some(config), .. } = self.collab.annotation_at(index)? else { return None };
        // A ship this build cannot resolve offers no hull choice.
        let mut hulls: Vec<String> = self
            .game_data
            .as_ref()
            .and_then(GameDataCache::newest_loaded)
            .and_then(|loaded| {
                let param = loaded.provider().game_param_by_id(config.param_id)?;
                let hulls = param.vehicle()?.hull_upgrades()?.keys().cloned().collect();
                Some(hulls)
            })
            .unwrap_or_default();
        hulls.sort();

        Some(PickedShip { config, hulls })
    }

    /// Saves the board under `name`.
    ///
    /// A board with no map is not a board: it names nothing to open again.
    pub fn save_preset(&mut self, name: &str) {
        if !self.policy().may_steer() {
            return;
        }
        let name = name.trim().to_owned();
        if name.is_empty() {
            self.notices.push(BoardNotice::PresetNeedsName);
            return;
        }
        let Some(map) = self.map.clone() else {
            self.notices.push(BoardNotice::PresetNeedsMap);
            return;
        };

        let saved = preset::TacticsPreset {
            name: name.clone(),
            map_name: map.space,
            // The file states a map with no recorded layout as the id zero.
            map_id: map.map_id.unwrap_or(0),
            cap_points: self.caps.iter().map(BoardCapPoint::to_preset).collect(),
            annotations: self.shapes().iter().map(preset::PresetAnnotation::from_annotation).collect(),
        };
        match preset::save_preset(&saved) {
            Ok(()) => {
                self.presets = preset::list_preset_names();
                self.notices.push(BoardNotice::PresetSaved { name });
                self.changed();
            }
            Err(why) => self.notices.push(BoardNotice::PresetSaveFailed { error: why.to_string() }),
        }
    }

    /// Opens a saved board.
    pub fn load_preset(&mut self, name: &str) {
        if !self.policy().may_steer() || self.policy().annotations_locked() {
            return;
        }
        self.abandon_text();
        let read = match preset::load_preset(name) {
            Ok(read) => read,
            Err(why) => {
                self.notices.push(BoardNotice::PresetLoadFailed { error: why.to_string() });
                return;
            }
        };

        // Matched by space name rather than by map id: a board saved from a map nothing has a
        // layout for carries the id zero, which names no map.
        let metadata =
            self.game_data.as_ref().and_then(|data| data.newest_loaded()).map(|loaded| loaded.provider().clone());
        let map_id = (read.map_id != 0).then_some(read.map_id);
        let matching_map = self
            .maps
            .iter()
            .find(|map| map.space == read.map_name && map.map_id == map_id)
            .cloned()
            .or_else(|| if map_id.is_none() { unique_map_for_space(&self.maps, &read.map_name) } else { None });
        let map = matching_map.unwrap_or_else(|| MapChoice {
            map_id,
            label: naming::map_label(&read.map_name, metadata.as_deref()),
            space: read.map_name.clone(),
        });
        if !self.maps.iter().any(|candidate| candidate.key() == map.key()) {
            self.maps.push(map.clone());
        }
        self.modes = modes(&self.layouts, map.map_id, self.game_data.as_ref());
        // The saved capture points stand, whatever mode the map has: they are what the reader put
        // there.
        self.mode = None;
        self.map = Some(map);
        let caps = read.cap_points.iter().map(BoardCapPoint::from_preset).collect();
        self.set_caps(caps);
        self.replace_shapes(read.annotations.iter().map(preset::PresetAnnotation::to_annotation).collect());
        self.selected = None;
        self.adding = false;
        self.forget_peer_art();
        self.peer_map_info = None;
        self.forget_history();
        self.announce_again();
        self.redraw();
    }

    /// Restores the selected mode's capture points and removes annotations.
    pub fn reset_board(&mut self) {
        if !self.policy().may_steer() || self.policy().annotations_locked() {
            return;
        }

        let caps = self.mode.as_ref().map(|key| caps_of(&self.layouts, key)).unwrap_or_default();
        let caps_match = self.caps.len() == caps.len()
            && self.caps.iter().zip(&caps).all(|(current, default)| {
                current.index == default.index
                    && current.world_x == default.world_x
                    && current.world_z == default.world_z
                    && current.radius == default.radius
                    && current.team == default.team
                    && current.frozen == default.frozen
            });
        if caps_match && self.collab.annotation_count() == 0 {
            return;
        }

        self.remember();
        self.set_caps(caps);
        self.replace_shapes(Vec::new());
        self.selected = None;
        self.adding = false;
        self.redraw();
    }

    /// Drops a saved board.
    pub fn delete_preset(&mut self, name: &str) {
        if !self.policy().may_steer() {
            return;
        }
        if let Err(why) = preset::delete_preset(name) {
            self.notices.push(BoardNotice::PresetDeleteFailed { error: why.to_string() });
            return;
        }
        self.presets = preset::list_preset_names();
        self.changed();
    }

    /// A walk of the replays, which stops once `cancelled` is set. `None`, with the reason raised
    /// as a notice, when one cannot run.
    pub fn scan_job(&mut self, cancelled: Arc<AtomicBool>) -> Option<ScanJob> {
        let Some(dir) = self.replays_dir.clone() else {
            self.notices.push(BoardNotice::NoReplaysDir);
            return None;
        };
        let Some(game_data) = self.game_data.clone() else {
            self.notices.push(BoardNotice::ScanNeedsGameData);
            return None;
        };
        if game_data.newest_loaded().is_none() {
            self.notices.push(BoardNotice::ScanNeedsGameData);
            return None;
        }
        Some(ScanJob { dir, game_data, known: self.layouts.clone(), cancelled })
    }

    /// Where an element position falls in the drawn frame.
    fn drawn_point(&self, at: ElementPos) -> Option<(f32, f32)> {
        self.letterbox()?.to_frame(at)
    }

    /// How the drawn map sits in the element it is shown in.
    fn letterbox(&self) -> Option<Letterbox> {
        Letterbox::fitting(self.element?, self.frame?)
    }

    /// Where an element position falls on the map, in the map's own pixels. `None` before the map
    /// has been drawn, and for a position in the margin beside it.
    fn map_point(&self, at: ElementPos) -> Option<(f32, f32)> {
        let (x, y) = self.drawn_point(at)?;
        // The frame shows the part of the map the view names, so a drawn point is turned back
        // into a map one before anything reads it.
        Some(self.view.to_map(x, y))
    }

    /// Where a map point lands in the element. `None` for a point the view has scrolled off.
    fn element_point(&self, at: (f32, f32)) -> Option<ElementPos> {
        self.letterbox()?.to_element((self.view.x(at.0), self.view.y(at.1)))
    }

    /// Where a shape's turning handle sits, and where the line to it starts.
    ///
    /// Above the shape by a fixed number of pixels rather than a map distance, so the handle keeps
    /// its size and its reach at every zoom.
    fn handle_of(&self, annotation: &Annotation) -> Option<RotationHandle> {
        let [left, top, right, _] = wt_collab_client::drawing::annotation_bounds(annotation);
        let anchor = self.element_point(((left + right) / 2.0, top))?;
        Some(RotationHandle { handle: ElementPos { x: anchor.x, y: anchor.y - HANDLE_DISTANCE }, anchor })
    }

    /// The handle a picked shape is turned by.
    ///
    /// A handle belongs to a single picked shape that has a bearing at all: turning several at
    /// once about their own middles is not what one handle means, and a circle looks the same at
    /// every angle.
    pub fn rotation_handle(&self) -> Option<RotationHandle> {
        let index = self.picked.single()?;
        let annotation = self.displayed_shape(index)?;
        if !wt_collab_client::drawing::can_rotate(&annotation) {
            return None;
        }
        self.handle_of(&annotation)
    }

    /// The shape whose turning handle is under `at`, if the pointer is on one.
    fn handle_under(&self, at: ElementPos) -> Option<(usize, Annotation)> {
        let index = self.picked.single()?;
        let annotation = self.collab.annotation_at(index)?;
        if !wt_collab_client::drawing::can_rotate(&annotation) {
            return None;
        }
        let handle = self.handle_of(&annotation)?.handle;
        let reach = HANDLE_RADIUS + 8.0;
        let away = (at.x - handle.x).hypot(at.y - handle.y);
        (away < reach).then_some((index, annotation))
    }

    /// The part of the map shown.
    pub fn view(&self) -> MapViewport {
        self.view
    }

    /// The wheel turns a ship being placed, and otherwise zooms the map about the pointer.
    /// `delta_y` is wheel travel in pixels, positive zooming in.
    pub fn wheel(&mut self, delta_y: f32, at: ElementPos) {
        if self.has_tool()
            && let Tool::Ship { species, friendly, yaw } = self.drawing.tool()
        {
            let yaw = yaw + delta_y * TURN_PER_PIXEL;
            let turned = Tool::Ship { species: species.clone(), friendly: *friendly, yaw };
            self.drawing.set_tool(turned);
            self.redraw();
            return;
        }
        self.zoom_about(delta_y, at);
    }

    /// Zooms the map about the pointer, so what is under it stays there, at the replay renderer's
    /// rate.
    fn zoom_about(&mut self, delta_y: f32, at: ElementPos) {
        let Some(drawn) = self.drawn_point(at) else { return };
        let zoom = self.view.zoom() * (1.0 + delta_y * ZOOM_PER_PIXEL);
        let view = self.view.zoomed_about(zoom, drawn);
        if view == self.view {
            return;
        }
        self.view = view;
        self.redraw();
    }

    /// Puts the whole map back on screen.
    pub fn reset_view(&mut self) {
        if self.view == MapViewport::default() {
            return;
        }
        self.view = MapViewport::default();
        self.redraw();
    }

    /// The map's own coordinate metadata, which is what turns a map pixel into a world position
    /// and back.
    fn map_info(&self) -> Option<MapInfo> {
        // What a peer sent first: a board shared from a build this one does not have takes its
        // measurements off the wire, because this build has none for that map to read.
        if let Some(sent) = self.peer_map_info.clone() {
            return Some(sent);
        }
        let map = self.map.as_ref()?;
        let loaded = self.game_data.as_ref()?.newest_loaded()?;
        wows_minimap_renderer::assets::load_map_info(&map.space, loaded.vfs())
    }

    /// Where an element position falls in the world.
    ///
    /// Through the map's own inverse of what [`BoardCapPoint::command`] draws with, so a press
    /// lands on the zone it looks like it lands on.
    fn world_point(&self, at: ElementPos) -> Option<WorldPos2D> {
        let (x, y) = self.map_point(at)?;
        let map = self.map_info()?;
        let world = map.minimap_to_world_f32(x, y, MINIMAP_SIZE);
        Some(WorldPos2D { x: world.x, z: world.z })
    }

    /// Which capture point a press lands on, and what it would do to it.
    ///
    /// A press within a few pixels of a zone's drawn edge, inside or out, widens it; anywhere else
    /// inside moves it. The topmost one wins, which is the last drawn.
    fn cap_under(&self, at: ElementPos) -> Option<(usize, CapDrag)> {
        let world = self.world_point(at)?;
        let map = self.map_info()?;
        let band = band_in_world(&map);
        self.caps
            .iter()
            .enumerate()
            .rev()
            .find_map(|(index, cap)| cap_drag_at(cap, world, band).map(|what| (index, what)))
    }

    /// Turns placing capture points on or off.
    pub fn set_adding(&mut self, adding: bool) {
        if !self.can_edit_caps() {
            return;
        }
        self.adding = adding;
        self.changed();
    }

    /// The drawn shape under the pointer, if it is near enough one.
    fn shape_under(&self, at: ElementPos) -> Option<usize> {
        let at = self.map_point(at)?;
        wt_collab_client::drawing::nearest_within(&self.shapes(), [at.0, at.1], SHAPE_REACH_PX)
    }

    /// Erases the shapes the reader has picked out.
    pub fn erase_picked(&mut self) {
        if self.policy().annotations_locked() || self.picked.picked().is_empty() {
            return;
        }
        self.reshaping = None;
        self.remember();
        let mut going: Vec<usize> = self.picked.picked().to_vec();
        // Highest first, so an index is not shifted out from under the next.
        going.sort_unstable_by(|a, b| b.cmp(a));
        for at in going {
            self.collab.erase_annotation(at);
        }
        self.picked.clear();
        self.redraw();
    }

    /// Remembers what is on the board, before changing it.
    ///
    /// A change made after something was taken back is the new end of the line, so what was undone
    /// is dropped rather than redone into a board that has moved on.
    fn remember(&mut self) {
        self.history.push(self.board_state());
        if self.history.len() > HISTORY_DEPTH {
            self.history.remove(0);
        }
        self.undone.clear();
    }

    /// Drops every step to take back or put back, for a change that replaces the board's map or
    /// mode: a step holds capture points and shapes without the map they were on.
    fn forget_history(&mut self) {
        self.history.clear();
        self.undone.clear();
    }

    /// Takes the last change back.
    pub fn undo(&mut self) {
        if self.policy().annotations_locked() {
            return;
        }
        self.finish_reshape();
        let Some(was) = self.history.pop() else { return };
        self.undone.push(self.board_state());
        self.adopt(was);
    }

    /// Puts back what was taken.
    pub fn redo(&mut self) {
        if self.policy().annotations_locked() {
            return;
        }
        self.finish_reshape();
        let Some(again) = self.undone.pop() else { return };
        self.history.push(self.board_state());
        self.adopt(again);
    }

    /// Puts the board back to a step.
    fn adopt(&mut self, state: BoardState) {
        self.set_caps(state.caps);
        self.collab.restore(&state.annotations);
        // The selection named a place in a list that has just been replaced.
        self.selected = None;
        self.dragging = None;
        self.picked.clear();
        self.redraw();
    }

    /// Hands this board its end of a session, or takes it away again.
    ///
    /// What was drawn stays on the board either way: a session starting under an open board hears
    /// about it, and one ending leaves it where the reader can still see it.
    pub fn set_collab(&mut self, link: CollabLink) {
        self.announced = false;
        self.told_not_shared = false;
        self.adopted_caps = None;
        self.adopted_shapes = None;
        if !link.is_active() {
            let carried = self.collab.annotations_held();
            self.joining = None;
            // A peer's board stays on screen as this reader's own, under an id of its own, so
            // closing it later does not close the peer's.
            if self.owner.take().is_some() {
                self.board_id = BoardId::fresh();
            }
            self.collab = CollabLink::default().on_board(self.board_id);
            self.collab.adopt(carried);
            self.cursor = CursorReport::new();
            self.peer_cursors.clear();
            self.redraw();
            return;
        }
        // A peer's board is already in the session under its owner, so a new link joins it again
        // rather than announcing it as this reader's.
        if self.owner.is_some_and(|owner| link.my_user_id() != Some(owner)) {
            self.joining = None;
            self.collab = link.on_board(self.board_id);
            self.announced = true;
            self.follow_session();
            self.changed();
            return;
        }
        // Held back until the announcement has gone over, because the session drops anything sent
        // for a board it does not hold yet.
        self.joining = Some(link.on_board(self.board_id));
        self.announce();
        self.changed();
    }

    /// Whether a session is running for this board.
    pub fn in_session(&self) -> bool {
        self.collab.is_active() || self.joining.is_some()
    }

    /// Whether [`Self::tick`] has anything to follow: a session, or a ping's ripple.
    pub fn needs_tick(&self) -> bool {
        self.in_session() || !self.pings.is_empty()
    }

    /// Shows `board`, one the session `link` speaks to already holds, in place of a blank board.
    ///
    /// The art comes with it: the peer who opened the board may be on a build this one does not
    /// have, and a board nobody can draw is not shared.
    pub fn follow_board(&mut self, link: &CollabLink, board: SessionBoard) {
        self.abandon_text();
        self.board_id = board.board_id;
        self.owner = Some(board.owner_user_id);
        self.joining = None;
        self.collab = link.on_board(board.board_id);
        self.adopted_caps = None;
        self.adopted_shapes = None;
        let map = MapChoice {
            map_id: (board.map.map_id > 0).then_some(board.map.map_id),
            space: board.map.space,
            label: board.map.label,
        };
        if !self.maps.iter().any(|candidate| candidate.key() == map.key()) {
            self.maps.push(map.clone());
        }
        self.modes = modes(&self.layouts, map.map_id, self.game_data.as_ref());
        let space = map.space.clone();
        self.map = Some(map);
        self.mode = None;
        // Already in the session by definition, so nothing is announced back.
        self.announced = true;
        self.peer_map_info = board.map.info.clone();
        self.forget_peer_art();
        if let Some(png) = board.map.art_png {
            self.awaiting_peer_art = Some(space.clone());
            self.pending_peer_art = Some(PeerArt { space, png });
        }
        self.follow_session();
        self.redraw();
    }

    /// Tells the session which map this board is on, then hands it everything already on the
    /// board.
    ///
    /// In that order, and through the one channel, because the session drops anything sent for a
    /// board it does not hold. Nothing happens without a map chosen.
    fn announce(&mut self) {
        // Announcing stamps the board with this reader as its owner.
        if self.announced || self.joining.is_none() || self.map.is_none() || self.is_a_peers() {
            return;
        }
        let (Some(map), Some(game_data)) = (self.map.clone(), self.game_data.clone()) else { return };
        // Held until the build has loaded: art read before then is absent, and a peer without the
        // map could not draw the board.
        if game_data.newest_loaded().is_none() {
            return;
        }
        if !self.joining.as_ref().is_some_and(has_room) {
            if !self.told_not_shared {
                self.told_not_shared = true;
                self.notices.push(BoardNotice::BoardNotShared { limit: MAX_TACTICS_BOARDS });
            }
            return;
        }
        self.told_not_shared = false;
        self.announced = true;
        let request = ArtRequest { space: map.space.clone(), game_data };
        self.pending_art = Some(request);
        self.announcing = Some(map);
    }

    /// The art a peer sent, to be decoded off the UI thread and handed to [`Self::adopt_peer_art`].
    pub fn take_peer_art(&mut self) -> Option<PeerArt> {
        self.pending_peer_art.take()
    }

    /// Draws with the art decoded for `space`, unless the board has left that map since. `None`
    /// is art that could not be used, which leaves the board drawn from this build's own art, the
    /// state a board with no art sent is in.
    pub fn adopt_peer_art(&mut self, space: &str, art: Option<image::RgbImage>) {
        if self.awaiting_peer_art.as_deref() != Some(space) {
            return;
        }
        self.awaiting_peer_art = None;
        let Some(art) = art else { return };
        self.peer_art = Some(Arc::new(art));
        self.redraw();
    }

    fn forget_peer_art(&mut self) {
        self.peer_art = None;
        self.pending_peer_art = None;
        self.awaiting_peer_art = None;
    }

    /// The art an announcement is waiting for, to be read off the UI thread and handed to
    /// [`Self::finish_announce`].
    pub fn take_announcement(&mut self) -> Option<ArtRequest> {
        self.pending_art.take()
    }

    /// Announces the board with the art read for it.
    pub fn finish_announce(&mut self, art: BoardArt) {
        // Read for a map the board has since left, which a later request is reading for.
        if self.announcing.as_ref().is_none_or(|map| map.space != art.space) {
            return;
        }
        let Some(map) = self.announcing.take() else { return };
        let Some(session) = self.joining.take() else { return };
        // Another board took the last place while the art was read.
        if !has_room(&session) {
            self.joining = Some(session);
            self.announced = false;
            self.announce();
            return;
        }
        // Read before the swap: what the board holds is on its own end until now.
        let carried = self.collab.annotations_held();
        let caps: Vec<_> = self.caps.iter().map(BoardCapPoint::to_wire).collect();
        session.announce_board(BoardMap {
            space: map.space,
            label: map.label,
            // The wire states a map with no recorded layout as the id zero.
            map_id: map.map_id.unwrap_or(0),
            art_png: art.png,
            info: art.info,
        });
        session.adopt(carried);
        for cap in caps {
            session.set_cap(cap);
        }
        self.collab = session;
        self.follow_session();
        self.redraw();
    }

    /// Says the board is on a different map than the session was told.
    fn announce_again(&mut self) {
        if !self.collab.is_active() && self.joining.is_none() {
            return;
        }
        if self.joining.is_none() {
            self.joining = Some(self.collab.clone());
        }
        self.announced = false;
        self.announce();
    }

    /// Makes a peer's board this reader's own under a fresh id, carrying what is drawn on it and
    /// leaving the peer's as it is. A map chosen for it is then announced as this reader's board
    /// rather than over the peer's.
    fn leave_peers_board(&mut self) {
        if !self.is_a_peers() {
            return;
        }
        let session = self.joining.take().unwrap_or_else(|| self.collab.clone());
        let carried = self.collab.annotations_held();
        self.owner = None;
        self.board_id = BoardId::fresh();
        self.collab = CollabLink::default().on_board(self.board_id);
        self.collab.adopt(carried);
        self.joining = Some(session.on_board(self.board_id));
        self.adopted_caps = None;
        self.adopted_shapes = None;
        self.announced = false;
    }

    /// Carries the pings through their ripple and follows the session once: drops a peer's board
    /// that closed, takes what the session holds that this board has not drawn yet, and says where
    /// the reader's pointer is.
    ///
    /// An open board never turns into a peer's, blank or not: each of theirs is shown in a window
    /// of its own.
    pub fn tick(&mut self) {
        self.follow_pings();
        if !self.in_session() {
            return;
        }
        self.follow_session();
        // A board held back from a full session is shared once a place comes free.
        self.announce();
        // Said here rather than as the pointer moves, so a session hears at most one position a
        // tick however fast the pointer reports.
        let at = self.pointer_at.map(|pos| CursorAt { scope: self.board_id.cursor_scope(), pos });
        self.cursor.report(self.joining.as_ref().unwrap_or(&self.collab), at);
        self.follow_peer_cursors();
    }

    /// Leaves a peer's board that is no longer listed in the session, clearing its ghost state
    /// and telling the reader why the drawing left.
    fn drop_closed_peers_board(&mut self) {
        let session = self.collab.clone();
        self.cursor.report(&session, None);
        self.abandon_text();
        self.owner = None;
        self.board_id = BoardId::fresh();
        self.collab = CollabLink::default().on_board(self.board_id);
        self.joining = Some(session.on_board(self.board_id));
        self.vacated = true;
        self.map = None;
        self.modes.clear();
        self.mode = None;
        self.caps.clear();
        self.selected = None;
        self.dragging = None;
        self.adding = false;
        self.drawing.cancel();
        self.picked.clear();
        self.reshaping = None;
        self.panning = None;
        self.frame = None;
        self.no_art = false;
        self.view = MapViewport::default();
        self.adopted_caps = None;
        self.adopted_shapes = None;
        self.announced = false;
        self.announcing = None;
        self.pending_art = None;
        self.forget_peer_art();
        self.peer_map_info = None;
        self.forget_history();
        self.peer_cursors.clear();
        self.notices.push(BoardNotice::PeerBoardClosed);
        self.redraw();
    }

    /// Takes where the peers' pointers are now, which moves them on the board.
    fn follow_peer_cursors(&mut self) {
        let session = self.joining.as_ref().unwrap_or(&self.collab);
        let shown = self.board_id.cursor_scope();
        // Compared in place first: this runs every tick, and most ticks nobody has moved.
        let mut count = 0;
        let mut same = true;
        session.for_each_peer_cursor(shown, |cursor| {
            same &= self.peer_cursors.get(count).is_some_and(|seen| seen.is(cursor));
            count += 1;
        });
        if same && count == self.peer_cursors.len() {
            return;
        }

        self.peer_cursors.clear();
        session.for_each_peer_cursor(shown, |cursor| {
            let Some(pos) = cursor.pos else { return };
            self.peer_cursors.push(SeenCursor {
                user_id: UserId::new(cursor.user_id),
                name: cursor.name.clone(),
                color: cursor.color,
                pos,
            });
        });
        self.changed();
    }

    /// The peers' pointers that fall in the part of the map on screen.
    pub fn peer_cursors(&self) -> Vec<PeerCursor> {
        self.peer_cursors
            .iter()
            .filter_map(|cursor| {
                Some(PeerCursor {
                    user_id: cursor.user_id,
                    name: cursor.name.clone(),
                    color: cursor.color,
                    at: self.element_point((cursor.pos[0], cursor.pos[1]))?,
                })
            })
            .collect()
    }

    /// Drops a ping on the map, for everyone in the session where there is one.
    pub fn ping(&mut self, at: ElementPos) {
        let Some((x, y)) = self.map_point(at) else { return };
        let link = self.joining.as_ref().unwrap_or(&self.collab);
        // Told first: a peer places the ping by where this pointer is.
        self.cursor.report(link, Some(CursorAt { scope: self.board_id.cursor_scope(), pos: [x, y] }));
        link.send_ping([x, y]);
        let mine = link.my_user_id();
        if let Some(ping) = link.pings().into_iter().rev().find(|ping| ping.by == mine) {
            self.pings.push(SeenPing { ping, here: true });
        }
        self.changed();
    }

    /// The pings dropped on this board that fall in the part of the map on screen.
    pub fn pings(&self) -> Vec<BoardPing> {
        self.pings
            .iter()
            .filter(|seen| seen.here)
            .filter_map(|SeenPing { ping, .. }| {
                Some(BoardPing {
                    by: ping.by,
                    color: ping.color,
                    at: self.element_point((ping.pos[0], ping.pos[1]))?,
                    ring: ping_ring(ping.time.elapsed())?,
                })
            })
            .collect()
    }

    /// Takes up the pings dropped since the last tick and forgets those whose ripple has run out.
    fn follow_pings(&mut self) {
        let link = self.joining.as_ref().unwrap_or(&self.collab);
        if self.pings.is_empty() && !link.has_pings() {
            return;
        }
        link.drop_stale_pings(Duration::from_secs_f32(PING_SECONDS));
        let held = link.pings();
        // Read before the shedding, so the ring that has run out is taken down.
        let mut drawn = self.pings.iter().any(|seen| seen.here);
        self.pings.retain(|seen| held.iter().any(|ping| seen.is(ping)));
        for ping in held {
            if self.pings.iter().any(|seen| seen.is(&ping)) {
                continue;
            }
            // This reader's own pointer is never visited, which leaves out a ping of theirs
            // dropped in another window.
            let mut here = false;
            link.for_each_peer_cursor(self.board_id.cursor_scope(), |cursor| {
                here |= ping.by.is_some_and(|by| by.raw() == cursor.user_id);
            });
            drawn |= here;
            self.pings.push(SeenPing { ping, here });
        }
        // A ring grows and fades from one tick to the next.
        if drawn || self.pings.is_empty() {
            self.changed();
        }
    }

    /// Takes what the session holds that this board has not drawn yet.
    fn follow_session(&mut self) {
        let permissions =
            Permissions { may_steer: self.policy().may_steer(), locked: self.policy().annotations_locked() };
        if self.permissions != Some(permissions) {
            self.permissions = Some(permissions);
            if permissions.locked {
                self.drawing.cancel();
                self.writing = None;
                self.reshaping = None;
                self.redraw();
            }
            if permissions.locked && !permissions.may_steer {
                self.adding = false;
                self.dragging = None;
                self.adopted_caps = None;
            }
            self.changed();
        }
        let Some(versions) = self.collab.board_versions() else {
            if self.is_a_peers() && self.collab.is_active() {
                self.drop_closed_peers_board();
            }
            return;
        };
        let mut changed = false;

        if self.adopted_caps != Some(versions.caps) {
            self.adopted_caps = Some(versions.caps);
            let mut caps: Vec<BoardCapPoint> = self.collab.board_caps().iter().map(BoardCapPoint::from_wire).collect();
            // By letter, so the board reads A to Z whichever order the session holds them in.
            caps.sort_by_key(|cap| cap.index);
            if caps != self.caps {
                // The selection names a place in the list, which a changed letter moves.
                let selected = self.selected_cap().map(|cap| cap.id);
                self.selected = selected.and_then(|id| caps.iter().position(|cap| cap.id == id));
                self.caps = caps;
                self.dragging = None;
                changed = true;
            }
        }

        // The shapes are held by the link, so a bump only means this board is drawing a list that
        // has moved on.
        if self.adopted_shapes != Some(versions.shapes) {
            self.adopted_shapes = Some(versions.shapes);
            self.picked.retain_to(self.collab.annotation_count());
            changed = true;
        }

        if changed {
            self.redraw();
        }
    }

    /// Puts `caps` on the board, telling the session what changed.
    ///
    /// By difference rather than by sending the lot: a session holds capture points by id, and
    /// re-sending an unchanged one would have every peer redraw its board for nothing.
    fn set_caps(&mut self, caps: Vec<BoardCapPoint>) {
        let was: Vec<CapPointId> = self.caps.iter().map(|cap| cap.id).collect();
        for gone in was.iter().filter(|id| !caps.iter().any(|cap| cap.id == **id)) {
            self.collab.remove_cap(*gone);
        }
        for cap in &caps {
            if !self.caps.iter().any(|held| held == cap) {
                self.collab.set_cap(cap.to_wire());
            }
        }
        self.caps = caps;
    }

    /// Says that one capture point changed, so every board in the session shows the same zone.
    fn report_cap(&self, index: usize) {
        if let Some(cap) = self.caps.get(index) {
            self.collab.set_cap(cap.to_wire());
        }
    }

    /// What is on the board, for an undo step to hold.
    fn board_state(&self) -> BoardState {
        BoardState { caps: self.caps.clone(), annotations: self.collab.annotations_held() }
    }

    /// Puts `shapes` on the board in place of what is there.
    fn replace_shapes(&mut self, shapes: Vec<Annotation>) {
        self.collab.replace_annotations(shapes);
        self.drawing.cancel();
        self.picked.clear();
        self.panning = None;
        self.dragging = None;
        self.reshaping = None;
    }

    /// Places a capture point where the reader clicked.
    fn add_cap_at(&mut self, world: WorldPos2D) {
        if !self.can_edit_caps() {
            return;
        }
        self.remember();
        // Lettered past the highest already there, so a cap taken off does not hand its letter to
        // the next one placed.
        let index = self.caps.iter().map(|cap| cap.index + 1).max().unwrap_or(0);
        self.caps.push(BoardCapPoint {
            id: CapPointId::fresh(),
            index,
            world_x: world.x,
            world_z: world.z,
            radius: NEW_CAP_RADIUS,
            team: None,
            frozen: false,
        });
        self.report_cap(self.caps.len() - 1);
        self.selected = Some(self.caps.len() - 1);
        self.adding = false;
        self.redraw();
    }

    /// Drops the capture point the reader is working on. A frozen one stays.
    pub fn remove_selected(&mut self) {
        if !self.can_edit_caps() {
            return;
        }
        let Some(at) = self.selected else { return };
        if self.caps.get(at).is_none_or(|cap| cap.frozen) {
            return;
        }
        self.remember();
        self.selected = None;
        // The letters the others carry stand: renumbering would rename the ones that stayed.
        let gone = self.caps.remove(at);
        self.collab.remove_cap(gone.id);
        self.redraw();
    }

    /// Widens or narrows the selected zone, in kilometres.
    pub fn step_selected_radius(&mut self, by_km: f32) {
        if !self.can_edit_caps() {
            return;
        }
        let Some(at) = self.selected else { return };
        if self.caps.get(at).is_none() {
            return;
        }
        self.remember();
        let Some(cap) = self.caps.get_mut(at) else { return };
        cap.radius = (cap.radius + by_km * WORLD_UNITS_PER_KM).clamp(MIN_CAP_RADIUS, MAX_CAP_RADIUS);
        self.report_cap(at);
        self.redraw();
    }

    /// Hands the selected capture point to the next team round: nobody, the reader's side, then
    /// the other.
    pub fn cycle_selected_team(&mut self) {
        if !self.can_edit_caps() {
            return;
        }
        let Some(at) = self.selected else { return };
        if self.caps.get(at).is_none() {
            return;
        }
        self.remember();
        let Some(cap) = self.caps.get_mut(at) else { return };
        cap.team = match cap.team.map(|team| team.raw()) {
            None => Some(TeamId::new(0)),
            Some(0) => Some(TeamId::new(1)),
            Some(_) => None,
        };
        self.report_cap(at);
        self.redraw();
    }

    /// Labels the selected capture point `letter`. Two may carry the same one.
    pub fn set_selected_letter(&mut self, letter: CapLetter) {
        if !self.can_edit_caps() || self.selected_cap().is_none_or(|cap| cap.letter() == letter) {
            return;
        }
        let Some(at) = self.selected else { return };
        self.remember();
        let Some(cap) = self.caps.get_mut(at) else { return };
        cap.index = letter.index();
        self.report_cap(at);
        self.redraw();
    }

    /// Takes every capture point the reader added off the board.
    pub fn clear_caps(&mut self) {
        if !self.can_edit_caps() || !self.caps.iter().any(|cap| !cap.frozen) {
            return;
        }
        self.remember();
        let selected_id = self.selected_cap().map(|cap| cap.id);
        let removed: Vec<_> = self.caps.iter().filter(|cap| !cap.frozen).map(|cap| cap.id).collect();
        self.caps.retain(|cap| cap.frozen);
        for id in removed {
            self.collab.remove_cap(id);
        }
        self.selected = selected_id.and_then(|id| self.caps.iter().position(|cap| cap.id == id));
        self.redraw();
    }

    /// Takes up a tool, or puts it down again when it is already in hand.
    pub fn set_tool(&mut self, tool: Tool) {
        self.abandon_text();
        if self.policy().annotations_locked() {
            return;
        }
        let putting_down = *self.drawing.tool() == tool;
        let next = if putting_down { Tool::None } else { tool };
        self.drawing.set_tool(next);
        // A tool in hand is not also placing capture points.
        if !putting_down {
            self.adding = false;
            self.selected = None;
        }
        // A ship in hand is drawn under the pointer, and goes with the tool.
        self.redraw();
    }

    /// Takes up a tool as its button does: pressed again, the button of a shape fills the shape or
    /// empties it, and any other puts its tool down.
    pub fn choose_tool(&mut self, tool: Tool) {
        let in_hand = self.drawing.tool();
        let next = if same_tool(in_hand, &tool) { refilled(in_hand).unwrap_or(tool) } else { tool };
        self.set_tool(next);
    }

    /// Takes up a tool by its chord, whatever is in hand.
    fn set_shortcut_tool(&mut self, tool: Tool) {
        self.abandon_text();
        if self.policy().annotations_locked() {
            return;
        }
        self.drawing.set_tool(tool);
        self.adding = false;
        self.selected = None;
        self.picked = Selection::default();
        self.redraw();
    }

    /// The ships whose names match `query`, best first.
    pub fn matching_ships(&mut self, query: &FilterQuery) -> Vec<ShipChoice> {
        if !query.is_active() {
            return Vec::new();
        }
        let Some(ships) = self.ship_list() else { return Vec::new() };

        ships.matching(query)
    }

    /// Every ship the build knows, built the first time one is looked up.
    fn ship_list(&mut self) -> Option<Arc<ShipList>> {
        if let Some(ships) = &self.ships {
            return Some(Arc::clone(ships));
        }
        let loaded = self.game_data.as_ref()?.newest_loaded()?;
        let ships = Arc::new(ShipList::build(loaded.provider()));
        self.ships = Some(Arc::clone(&ships));
        Some(ships)
    }

    /// Takes up the ship the reader picked, so the next click places it.
    pub fn pick_ship(&mut self, ship: &ShipChoice) {
        self.abandon_text();
        if self.policy().annotations_locked() {
            return;
        }
        let Some(loaded) = self.game_data.as_ref().and_then(|data| data.newest_loaded()) else { return };
        let Some(param) = loaded.provider().game_param_by_index(&ship.param_index) else { return };

        let friendly = self.placing.as_ref().map(|placed| placed.friendly).unwrap_or(true);
        self.placing =
            Some(PlacedShip { param_id: param.id(), name: ship.display_name.clone(), species: ship.species, friendly });
        self.drawing.set_tool(Tool::Ship { species: format!("{:?}", ship.species), friendly, yaw: 0.0 });
        self.adding = false;
        self.selected = None;
        self.redraw();
    }

    /// Which side the ship being placed is on.
    pub fn set_placing_friendly(&mut self, friendly: bool) {
        if self.policy().annotations_locked() {
            return;
        }
        let Some(placed) = self.placing.as_mut() else { return };
        placed.friendly = friendly;
        let species = format!("{:?}", placed.species);
        // The bearing the reader has turned the ship to stands; one not in hand faces up.
        let yaw = match self.drawing.tool() {
            Tool::Ship { yaw, .. } => *yaw,
            _ => 0.0,
        };
        self.drawing.set_tool(Tool::Ship { species, friendly, yaw });
        self.redraw();
    }

    /// Names the ship a placement just put down, which is what its ranges are read from.
    fn add_shape(&mut self, mut annotation: Annotation) {
        // Named before it goes over rather than after: in a session the add is a message, and the
        // list it would be named in has not caught up yet.
        if let Annotation::Ship { config, .. } = &mut annotation
            && let Some(placed) = self.placing.clone()
        {
            // Stock hull and no modifiers.
            *config = Some(AnnotationShipConfig {
                range_filter: self.range_filter.clone(),
                ..AnnotationShipConfig::new(placed.param_id, placed.name)
            });
        }
        self.collab.add_annotation(annotation);
    }

    /// Turns circles on or off, for the ships already placed and the ones to come.
    pub fn set_range_circles(&mut self, circles: &[RangeCircle], on: bool) {
        if self.policy().annotations_locked() {
            return;
        }
        for circle in circles {
            circle.set(&mut self.range_filter, on);
        }
        for (at, mut annotation) in self.shapes().into_iter().enumerate() {
            let Annotation::Ship { config: Some(config), .. } = &mut annotation else { continue };
            for circle in circles {
                circle.set(&mut config.range_filter, on);
            }
            self.collab.update_annotation(at, annotation);
        }
        self.redraw();
    }

    /// Every circle on or off.
    pub fn set_all_range_circles(&mut self, on: bool) {
        let all = RANGE_CIRCLES.map(|(circle, _)| circle);
        self.set_range_circles(&all, on);
    }

    /// Puts the picked ship on the hull upgrade `hull`.
    pub fn set_picked_hull(&mut self, hull: String) {
        self.change_picked_ship(|config| config.hull_name = Some(hull));
    }

    /// Turns a modifier of the picked ship on or off.
    pub fn set_picked_modifier(&mut self, modifier: ShipModifier, on: bool) {
        self.change_picked_ship(|config| modifier.set(config, on));
    }

    /// Turns circles of the picked ship on or off, leaving every other ship's as they are.
    pub fn set_picked_range_circles(&mut self, circles: &[RangeCircle], on: bool) {
        self.change_picked_ship(|config| {
            for circle in circles {
                circle.set(&mut config.range_filter, on);
            }
        });
    }

    /// Changes the config of the picked ship, telling the session when it changed.
    fn change_picked_ship(&mut self, change: impl FnOnce(&mut AnnotationShipConfig)) {
        if self.policy().annotations_locked() {
            return;
        }
        self.finish_reshape();
        let Some(index) = self.picked.single() else { return };
        let Some(mut annotation) = self.collab.annotation_at(index) else { return };
        let Annotation::Ship { config: Some(config), .. } = &mut annotation else { return };

        let was = config.clone();
        change(config);
        if *config == was {
            return;
        }

        self.collab.update_annotation(index, annotation);
        self.redraw();
    }

    /// Draws in a different ink from here on. What is already drawn keeps its ink.
    pub fn set_ink(&mut self, ink: [u8; 4]) {
        if self.policy().annotations_locked() {
            return;
        }
        self.drawing.set_color(ink);
        self.changed();
    }

    /// Widens or narrows the nib, within what the board draws with.
    pub fn step_nib(&mut self, by: f32) {
        if self.policy().annotations_locked() {
            return;
        }
        let stepped = (self.drawing.width() + by).clamp(MIN_NIB, MAX_NIB);
        self.drawing.set_width(stepped);
        self.changed();
    }

    /// Makes the next text taller or shorter, within what a session accepts.
    pub fn step_text_size(&mut self, by: f32) {
        if self.policy().annotations_locked() {
            return;
        }
        self.drawing.set_text_size(self.drawing.text_size() + by);
        self.changed();
    }

    /// `[` and `]` step the text size while the text tool is in hand, and the nib otherwise.
    fn step_pen(&mut self, by: f32) {
        if *self.drawing.tool() == Tool::Text {
            self.step_text_size(by * TEXT_SIZE_STEP);
        } else {
            self.step_nib(by);
        }
    }

    /// Takes everything drawn off the board, leaving the capture points.
    pub fn clear_annotations(&mut self) {
        if self.policy().annotations_locked() || self.collab.annotation_count() == 0 {
            return;
        }
        self.remember();
        self.replace_shapes(Vec::new());
        self.redraw();
    }

    /// Hands a pointer event to the tool and keeps what it drew.
    fn stroke(&mut self, stroke: Stroke) {
        if self.policy().annotations_locked() {
            return;
        }
        match self.drawing.handle(stroke, &self.shapes()) {
            Some(Drawn::Added(annotation)) => self.add_shape(annotation),
            Some(Drawn::Erased(index)) => self.collab.erase_annotation(index),
            Some(Drawn::Write { at }) => self.writing = Some(PendingText { at, words: String::new() }),
            None => {}
        }
        self.redraw();
    }

    /// A primary press on the map.
    pub fn pointer_down(&mut self, at: ElementPos, held: Modifiers) {
        self.ping_press.forget();
        self.finish_reshape();
        // A press anywhere on the map ends the typing, as a click outside a field does, and does
        // nothing else: the reader is putting the words down, not starting on the next thing.
        if self.writing.is_some() {
            self.place_text();
            self.pressed_past_text = true;
            return;
        }
        // A tool in hand takes the drag: a reader drawing a line is not asking to move the
        // capture point under it.
        if self.has_tool() {
            let Some(point) = self.map_point(at) else { return };
            // The press of the text tool only opens a field; the step to take back is taken when
            // the words are placed.
            if *self.drawing.tool() != Tool::Text {
                self.remember();
            }
            self.stroke(Stroke::Began { at: [point.0, point.1] });
            return;
        }
        if self.adding && self.can_edit_caps() {
            let Some(world) = self.world_point(at) else { return };
            self.add_cap_at(world);
            return;
        }
        // The handle takes the drag before anything else: it sits above the shape, over map nobody
        // is reaching for.
        if !self.policy().annotations_locked()
            && let Some((index, annotation)) = self.handle_under(at)
            && let Some(id) = self.shape_ids(&[index]).pop()
        {
            let [left, top, right, bottom] = wt_collab_client::drawing::annotation_bounds(&annotation);
            let middle = [(left + right) / 2.0, (top + bottom) / 2.0];
            self.reshaping = Some(Reshape::Turning { id, middle, angle: None });
            return;
        }

        if !self.policy().annotations_locked()
            && let Some(point) = self.map_point(at)
        {
            // A shape already picked out is dragged as a whole.
            if !self.picked.is_empty()
                && self.shape_under(at).is_some_and(|found| self.picked.picked().contains(&found))
            {
                self.reshaping = Some(Reshape::moving(self.shape_ids(self.picked.picked()), [point.0, point.1]));
                return;
            }
            // Otherwise a press on one picks it out, and the modifier adds it to whatever is
            // already picked.
            let was: Vec<usize> = self.picked.picked().to_vec();
            self.picked.click(&self.shapes(), [point.0, point.1], held.secondary);
            if self.picked.picked() != was.as_slice() {
                self.redraw();
                return;
            }
        }

        match self.can_edit_caps().then(|| self.cap_under(at)).flatten() {
            Some((index, what)) => {
                self.selected = Some(index);
                if what != CapDrag::None {
                    // Taken as the drag begins: the pointer moves it many times and all of that is
                    // one change to take back.
                    self.remember();
                }
                self.dragging = Some((index, what));
            }
            // A drag past every zone moves the map; the click alone puts the selection down.
            None => {
                let put_down = self.selected.take().is_some();
                self.panning = Some(at);
                if !put_down {
                    self.ping_press.press([at.x, at.y]);
                }
            }
        }
        self.changed();
    }

    /// The press now held is for something other than the map, so letting it go does not ping.
    pub fn forget_ping(&mut self) {
        self.ping_press.forget();
    }

    /// The ids the shapes at `indexes` are known by.
    fn shape_ids(&self, indexes: &[usize]) -> Vec<u64> {
        let held = self.collab.annotations_held();
        indexes.iter().filter_map(|index| held.get(*index)).map(|held| held.id).collect()
    }

    /// A double press on the map puts the whole map back, which is how the replay viewport is
    /// reset too. Not while a tool or placement takes the press.
    pub fn double_click(&mut self) {
        if self.has_tool() || self.adding {
            return;
        }
        self.panning = None;
        self.reset_view();
    }

    /// A secondary press, which picks out the capture point under it for the menu it opens.
    pub fn context_down(&mut self, at: ElementPos) {
        if let Some((index, _)) = self.cap_under(at)
            && self.selected != Some(index)
        {
            self.selected = Some(index);
            self.changed();
        }
    }

    /// What opening the map's menu does to the board: the tool and placement are put down.
    pub fn menu_opened(&mut self) {
        self.abandon_text();
        if *self.drawing.tool() != Tool::None {
            self.set_tool(Tool::None);
        }
        self.set_adding(false);
    }

    /// The pointer moved over the map. `pressed` is whether a button is held. Shift held keeps an
    /// arrow straight; a line is straight always.
    pub fn pointer_move(&mut self, at: ElementPos, pressed: bool, held: Modifiers) {
        if self.policy().annotations_locked() {
            if self.reshaping.take().is_some() {
                self.redraw();
            }
            if self.drawing.is_drawing() {
                self.drawing.cancel();
            }
        }
        // A drag released off the map never reports its release here, so a pointer moving with
        // nothing held has let go of whatever it had.
        if !pressed {
            self.release();
        }
        self.ping_press.moved([at.x, at.y]);
        let point = self.map_point(at);
        let moved_over = point.map(|(x, y)| [x, y]);
        if self.pointer_at != moved_over {
            self.pointer_at = moved_over;
            // A part-drawn shape and a ship being placed follow the pointer, so the frame is only
            // worth redrawing for those.
            if self.draws_under_pointer() {
                self.redraw();
            }
        }

        if self.drawing.is_drawing() {
            let Some(point) = point else { return };
            if self.policy().annotations_locked() {
                return;
            }
            if let Some(Drawn::Added(annotation)) =
                self.drawing.handle(Stroke::Moved { at: [point.0, point.1], straight: held.shift }, &self.shapes())
            {
                self.add_shape(annotation);
            }
            return;
        }

        if let Some(reshape) = self.reshaping.as_mut() {
            if moved_over.is_some_and(|point| reshape.follow(point)) {
                self.redraw();
            }
            return;
        }

        if let Some(from) = self.panning {
            let delta = (at.x - from.x, at.y - from.y);
            self.panning = Some(at);
            if delta.0 != 0.0 || delta.1 != 0.0 {
                // The view pans in frame pixels, and the element shows the frame scaled.
                let scale = self.letterbox().map_or(1.0, |fit| fit.scale);
                self.view = self.view.dragged((delta.0 / scale, delta.1 / scale));
                self.redraw();
            }
            return;
        }

        if !self.can_edit_caps() {
            self.dragging = None;
            return;
        }
        let Some((index, what)) = self.dragging else { return };
        let Some(world) = self.world_point(at) else { return };
        let Some(cap) = self.caps.get_mut(index) else { return };
        match what {
            CapDrag::None => return,
            CapDrag::Move => {
                cap.world_x = world.x;
                cap.world_z = world.z;
            }
            CapDrag::Resize => {
                let away = ((world.x - cap.world_x).powi(2) + (world.z - cap.world_z).powi(2)).sqrt();
                cap.radius = away.clamp(MIN_CAP_RADIUS, MAX_CAP_RADIUS);
            }
        }
        self.redraw();
    }

    /// The pointer left the map: the part-drawn shape stops following it.
    pub fn pointer_left(&mut self) {
        self.cursor.report(self.joining.as_ref().unwrap_or(&self.collab), None);
        if self.pointer_at.take().is_some() && self.draws_under_pointer() {
            self.redraw();
        }
    }

    /// Whether the frame shows something at the pointer: a part-drawn shape, or a ship being
    /// placed.
    fn draws_under_pointer(&self) -> bool {
        self.has_tool() && (self.drawing.is_drawing() || matches!(self.drawing.tool(), Tool::Ship { .. }))
    }

    /// Lets go of whatever the pointer had hold of.
    pub fn release(&mut self) {
        self.panning = None;
        self.ping_press.forget();
        self.finish_reshape();
        self.pressed_past_text = false;
        let held = self.finish_cap_drag();
        // A shape part way through is abandoned rather than finished somewhere the reader did not
        // put it.
        let drawing = self.drawing.is_drawing();
        if drawing {
            self.drawing.cancel();
        }
        if held || drawing {
            self.redraw();
        }
    }

    /// Sends one completed cap drag, or restores it after a lock change.
    fn finish_cap_drag(&mut self) -> bool {
        // Said once, when it is let go: a drag moves a zone at pointer-event rate, and every peer
        // would redraw its board for each of them.
        let cap_edit_allowed = self.can_edit_caps();
        let Some((index, _)) = self.dragging.take() else { return false };
        if cap_edit_allowed {
            self.report_cap(index);
        } else {
            self.selected = None;
            self.adopted_caps = None;
            self.follow_session();
        }
        true
    }

    /// A primary release on the map.
    pub fn pointer_up(&mut self, at: ElementPos) {
        // A release while words are being typed came from a press in their field: a press on the
        // map would have placed them.
        if std::mem::take(&mut self.pressed_past_text) || self.writing.is_some() {
            return;
        }
        self.panning = None;
        self.finish_reshape();
        if self.policy().annotations_locked() && self.drawing.is_drawing() {
            self.drawing.cancel();
        }
        if self.has_tool() {
            // Released off the map: the shape part way through is abandoned.
            let Some(point) = self.map_point(at) else {
                self.release();
                return;
            };
            let stroke = if self.drawing.is_drawing() {
                Stroke::Ended { at: [point.0, point.1] }
            } else {
                // A ship and the eraser are placed and used by a click, which never begins a drag.
                Stroke::Clicked { at: [point.0, point.1] }
            };
            self.stroke(stroke);
            return;
        }
        if self.finish_cap_drag() {
            self.changed();
        }
        if self.ping_press.let_go([at.x, at.y]) {
            self.ping(at);
        }
    }

    /// The board's keyboard chords.
    ///
    /// The modifier with Z takes a change back and with Y or Shift+Z puts it back; with 1..7, M
    /// and T it selects drawing tools. Escape drops a text being typed, then puts the tool down,
    /// or with no tool in hand puts down the selection and placing a capture point; `[` and `]`
    /// step the text size while the text tool is in hand and the nib otherwise, and Delete erases
    /// what is picked out. `true` when the key was one of these.
    pub fn key(&mut self, key: BoardKey<'_>, held: Modifiers) -> bool {
        if held.secondary {
            let BoardKey::Text(text) = key else { return false };
            match text {
                "z" if !held.shift => self.undo(),
                "y" | "z" => self.redo(),
                other => match crate::tactics::BoardTool::for_shortcut(other) {
                    Some(tool) => self.set_shortcut_tool(tool.tool()),
                    None => return false,
                },
            }
            return true;
        }
        match key {
            BoardKey::Escape => self.escape(),
            BoardKey::Text("[") if self.has_tool() => self.step_pen(-1.0),
            BoardKey::Text("]") if self.has_tool() => self.step_pen(1.0),
            // What is picked out is what a delete is about: a drawn shape if one is picked, and the
            // capture point otherwise.
            BoardKey::Delete | BoardKey::Backspace if !self.picked.picked().is_empty() => self.erase_picked(),
            BoardKey::Delete | BoardKey::Backspace => self.remove_selected(),
            _ => return false,
        }
        true
    }

    /// Drops a text being typed; failing that puts down the tool in hand, or with none in hand
    /// whatever is picked out or selected, as Escape does.
    fn escape(&mut self) {
        if self.writing.is_some() {
            self.abandon_text();
            return;
        }
        if self.has_tool() {
            self.set_tool(Tool::None);
            return;
        }
        self.finish_reshape();
        self.adding = false;
        self.selected = None;
        if self.picked.is_empty() {
            self.changed();
            return;
        }
        // A picked shape is drawn with a halo under it, which goes with the pick.
        self.picked.clear();
        self.redraw();
    }

    /// Sets the board on a map, which replaces whatever was on it.
    pub fn set_map(&mut self, map: MapChoice) {
        if !self.policy().may_steer() || self.map.as_ref() == Some(&map) {
            return;
        }
        self.abandon_text();
        // A peer's board set on another map becomes a new board, which every peer drops from a
        // full session; the reader would be left on a board nobody else sees.
        if self.is_a_peers() && self.collab.session_boards_full() {
            self.notices.push(BoardNotice::SessionBoardsFull { limit: MAX_TACTICS_BOARDS });
            return;
        }
        self.leave_peers_board();
        self.modes = modes(&self.layouts, map.map_id, self.game_data.as_ref());
        // The first mode the map has, so a board opens with capture points on it rather than
        // empty.
        self.mode = self.modes.first().map(|mode| mode.key.clone());
        let caps = self.mode.as_ref().map(|key| caps_of(&self.layouts, key)).unwrap_or_default();
        self.set_caps(caps);
        self.selected = None;
        self.map = Some(map);
        // A peer's art and measurements belong to the map that peer sent.
        self.forget_peer_art();
        self.peer_map_info = None;
        self.forget_history();
        // A board is announced with the map it is on, so a different map is a different
        // announcement under the same board.
        self.announce_again();
        self.redraw();
    }

    /// Sets the board on one of the chosen map's modes.
    ///
    /// Picking the mode already set puts it down, which is the board's blank entry: an
    /// empty map to place capture points on from nothing.
    pub fn set_mode(&mut self, key: CapLayoutKey) {
        if !self.policy().may_steer() {
            return;
        }
        if self.mode.as_ref() == Some(&key) {
            self.set_blank_mode();
            return;
        }
        let caps = caps_of(&self.layouts, &key);
        self.set_caps(caps);
        self.selected = None;
        self.mode = Some(key);
        self.forget_history();
        self.redraw();
    }

    /// Clears the selected layout and its capture points.
    pub fn set_blank_mode(&mut self) {
        if !self.policy().may_steer() || (self.mode.is_none() && self.caps.is_empty()) {
            return;
        }
        self.mode = None;
        self.forget_history();
        self.set_caps(Vec::new());
        self.selected = None;
        self.redraw();
    }

    /// The board is going away, and the session is told it has closed.
    ///
    /// Only this app's own: closing the window on a board a peer shared would take it off their
    /// board too.
    pub fn close(&mut self) {
        self.abandon_text();
        self.finish_reshape();
        if !self.is_a_peers() {
            self.collab.close_board();
        }
    }
}

/// Whether the session `link` speaks to takes its board. Every peer drops one announced past the
/// limit, and what is drawn on it with it.
fn has_room(link: &CollabLink) -> bool {
    link.board_versions().is_some() || !link.session_boards_full()
}

/// `tool` filled where it was hollow and the reverse. `None` for a tool that draws nothing to fill.
fn refilled(tool: &Tool) -> Option<Tool> {
    match tool {
        Tool::Circle { filled } => Some(Tool::Circle { filled: !filled }),
        Tool::Rectangle { filled } => Some(Tool::Rectangle { filled: !filled }),
        Tool::Triangle { filled } => Some(Tool::Triangle { filled: !filled }),
        _ => None,
    }
}

/// What a press at `world` does to `cap`, given how near its edge counts as on it.
///
/// A frozen cap is still pickable, so its figures can be read; it is simply not dragged.
pub fn cap_drag_at(cap: &BoardCapPoint, world: WorldPos2D, band: f32) -> Option<CapDrag> {
    let away = ((world.x - cap.world_x).powi(2) + (world.z - cap.world_z).powi(2)).sqrt();
    if cap.frozen {
        return (away < cap.radius).then_some(CapDrag::None);
    }
    if (away - cap.radius).abs() <= band {
        return Some(CapDrag::Resize);
    }
    (away < cap.radius).then_some(CapDrag::Move)
}

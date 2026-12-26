//! The board's window driven headlessly.

use std::cell::Cell;
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use landaire_ui::Appearance;
use landaire_ui::ThemeChoice;
use landaire_ui::ThemeRootProps;
use landaire_ui::ToastHostProps;
use landaire_ui::test_support::Drawing;
use landaire_ui::test_support::HeadlessOptions;
use landaire_ui::test_support::HeadlessWindow;
use landaire_ui::test_support::WindowSize;
use tokio::runtime::Runtime;
use wows_minimap_renderer::draw_command::DrawCommand;
use wows_minimap_renderer::draw_command::ShipConfigCircleKind;
use wows_replay_insights::cap_layout::CapLayout;
use wows_replay_insights::cap_layout::CapLayoutDb;
use wows_replay_insights::cap_layout::CapLayoutKey;
use wows_replay_insights::cap_layout::CapPointLayout;
use wows_replays::types::GameParamId;
use wows_toolkit_config::WindowSettings;
use wows_toolkit_replay_data::drawing_style::INKS;
use wows_toolkit_replay_data::load::GameDataCache;
use wows_toolkit_replay_data::load::LoadedGameData;
use wows_toolkit_replay_data::replay_render::collab::PING_SECONDS;
use wows_toolkit_replay_data::tactics::BoardTool;
use wows_toolkit_replay_data::tactics::ElementPos;
use wows_toolkit_replay_data::tactics::ElementSize;
use wows_toolkit_replay_data::tactics::MapChoice;
use wows_toolkit_replay_data::tactics::RANGE_CIRCLES;
use wows_toolkit_replay_data::tactics::RangeCircle;
use wows_toolkit_replay_data::tactics::ShipModifier;
use wows_toolkit_replay_data::tactics::board::Board;
use wows_toolkit_replay_data::tactics::board::BoardKey;
use wows_toolkit_replay_data::tactics::board::Modifiers as BoardModifiers;
use wows_toolkit_replay_data::tactics::board::PickedShape;
use wows_toolkit_replay_data::tactics::board::ShapeSize;
use wows_toolkit_services::collab::BoardId;
use wows_toolkit_services::collab::CollabLink;
use wows_toolkit_services::collab::CollabState;
use wows_toolkit_viewmodel::text_filter::FilterQuery;
use wowsunpack::data::Version;
use wowsunpack::game_params::provider::GameMetadataProvider;
use wowsunpack::game_params::types::BigWorldDistance;
use wowsunpack::game_params::types::HullUpgradeConfig;
use wowsunpack::game_params::types::Km;
use wowsunpack::game_params::types::Meters;
use wowsunpack::game_params::types::Param;
use wowsunpack::game_params::types::ParamData;
use wowsunpack::game_params::types::ShipConfigData;
use wowsunpack::game_params::types::Species;
use wowsunpack::game_params::types::Vehicle;
use wowsunpack::game_types::ControlPointType;
use wowsunpack::game_types::WorldPos2D;
use wowsunpack::recognized::Recognized;
use wowsunpack::vfs::MemoryFS;
use wowsunpack::vfs::VfsPath;
use wt_collab_client::TacticsBoardSessionState;
use wt_collab_client::UserCursor;
use wt_collab_client::drawing::Tool;
use wt_collab_client::peer::LocalAnnotationEvent;
use wt_collab_client::peer::LocalEvent;
use wt_collab_client::protocol::MAX_TACTICS_BOARDS;
use wt_collab_client::types::Annotation;
use wt_collab_client::types::AnnotationShipConfig;
use wt_translations::t;
use zgui::component;
use zgui::geom::DevicePx;
use zgui::geom::Point;
use zgui::reactive::Owner;
use zgui::reactive::Signal;
use zgui::reactive::prelude::WithUntracked;
use zgui::reactive::provide_local_context;
use zgui::view;
use zgui::view::IntoView;
use zgui::vocab::Modifiers;
use zgui::vocab::NamedKey;
use zgui::vocab::Role;

use crate::services::Services;
use crate::shell::Appearance as WindowAppearance;
use crate::theme::SemanticTokensProps;
use crate::windows::tactics::BoardStart;
use crate::windows::tactics::CascadeStep;
use crate::windows::tactics::TacticsHost;
use crate::windows::tactics::TacticsWindowProps;
use crate::windows::tactics::model::BoardModel;

thread_local! {
    /// The boards built since the test opened its window, in order.
    static MOUNTED: RefCell<Vec<BoardModel>> = const { RefCell::new(Vec::new()) };
    static HOST: Cell<Option<TacticsHost>> = const { Cell::new(None) };
}

pub(super) fn mounted(model: BoardModel) {
    MOUNTED.with_borrow_mut(|models| models.push(model));
}

/// The board's window content, with the services and the theme a window gives it.
#[component]
fn BoardUnderTest(runtime: Option<Arc<Runtime>>) -> impl IntoView {
    Services::provide(runtime);
    let host = TacticsHost::new();

    view! {
        ThemeRoot(choice = Signal::stored_local(ThemeChoice::System)) {
            SemanticTokens(choice = Signal::stored_local(wows_toolkit_viewmodel::settings::ThemeChoice::System))
            ToastHost {
                TacticsWindow(seat = host.seat(), start = BoardStart::Blank)
            }
        }
    }
}

pub(crate) struct BoardWindow {
    pub(crate) window: HeadlessWindow,
    pub(crate) model: BoardModel,
    _runtime: Arc<Runtime>,
}

impl BoardWindow {
    fn open() -> Self {
        Self::open_drawn(Drawing::Recorded, None)
    }

    fn open_drawn(drawing: Drawing, desktop: Option<Appearance>) -> Self {
        Self::open_with(HeadlessOptions {
            drawing,
            desktop,
            ..HeadlessOptions::new(WindowSize { width: 1200.0, height: 800.0 })
        })
    }

    pub(crate) fn open_with(options: HeadlessOptions) -> Self {
        let runtime = Arc::new(wows_toolkit_services::runtime::build().expect("a tokio runtime starts"));
        let shown = Arc::clone(&runtime);
        MOUNTED.take();
        let mut window = HeadlessWindow::open(options, move || {
            let runtime = Some(Arc::clone(&shown));
            view! { BoardUnderTest(runtime = runtime) }
        })
        .expect("the board opens headlessly");
        window.advance(Duration::from_millis(100));
        let model = MOUNTED.with_borrow(|models| models.last().copied()).expect("the board was built");

        Self { window, model, _runtime: runtime }
    }

    pub(crate) fn settle(&mut self) {
        self.window.advance(Duration::from_millis(300));
    }

    /// Runs the window in real time until `done` holds: work handed to another thread lands only
    /// as time passes.
    fn wait_until(&mut self, done: impl Fn() -> bool) {
        for _ in 0..100 {
            if done() {
                return;
            }
            self.window.advance(Duration::from_millis(100));
            std::thread::sleep(Duration::from_millis(20));
        }
        panic!("the board did not get there in time");
    }

    fn has(&self, test_id: &str) -> bool {
        self.window.by_test_id(test_id).is_some()
    }

    /// Whether the control `test_id` is shown taken up: a chosen control names itself in
    /// `data-chosen`.
    fn chosen(&self, test_id: &str) -> bool {
        self.window.by_attribute("data-chosen", test_id).is_some()
    }

    pub(crate) fn press(&mut self, test_id: &str) {
        let element = self.window.by_test_id(test_id).unwrap_or_else(|| panic!("{test_id} is shown"));
        self.window.click(element).unwrap_or_else(|err| panic!("{test_id} can be pressed: {err}"));
        self.settle();
    }

    fn set_map(&mut self) {
        self.model.update(|board| {
            board.set_map(MapChoice {
                map_id: Some(1),
                space: "spaces/01_solomon_islands".into(),
                label: "Solomon".into(),
            })
        });
        self.settle();
    }
}

/// The main window's end of the boards, which each open in a window of their own.
#[component]
fn MainUnderTest(runtime: Option<Arc<Runtime>>) -> impl IntoView {
    Services::provide(runtime);
    provide_local_context(WindowAppearance::new());
    HOST.set(Some(TacticsHost::new()));

    view! { box {} }
}

struct Boards {
    main: HeadlessWindow,
    host: TacticsHost,
    _runtime: Arc<Runtime>,
}

impl Boards {
    fn open() -> Self {
        let runtime = Arc::new(wows_toolkit_services::runtime::build().expect("a tokio runtime starts"));
        let shown = Arc::clone(&runtime);
        MOUNTED.take();
        let options = HeadlessOptions::new(WindowSize { width: 400.0, height: 300.0 });
        let main = HeadlessWindow::open(options, move || {
            let runtime = Some(Arc::clone(&shown));
            view! { MainUnderTest(runtime = runtime) }
        })
        .expect("the main window opens headlessly");
        let host = HOST.take().expect("the main window was built");

        Self { main, host, _runtime: runtime }
    }

    fn settle(&mut self) {
        self.main.advance(Duration::from_millis(300));
    }

    /// Every board built so far, in the order their windows opened.
    fn models(&self) -> Vec<BoardModel> {
        MOUNTED.with_borrow(Vec::clone)
    }

    fn open_windows(&self) -> usize {
        self.host.windows.with_untracked(Vec::len)
    }

    /// The board whose window was used or brought forward last.
    fn front(&self) -> BoardId {
        let model = self.host.windows.with_untracked(|windows| windows.last().and_then(|window| window.model));
        model.expect("a board window is open").with_untracked(Board::board_id)
    }

    /// Opens a board and lets its window be built.
    fn open_one(&mut self) -> BoardModel {
        self.host.open();
        self.settle();
        *self.models().last().expect("the board was built")
    }
}

/// Sets `model` on a map and draws a line on it.
fn draw_a_line(model: BoardModel) {
    let map = MapChoice { map_id: Some(1), space: "spaces/01_solomon_islands".into(), label: "Solomon".into() };
    model.update(|board| {
        board.set_map(map);
        board.set_element(ElementSize { width: 768.0, height: 768.0 });
        board.drawn(Some((768.0, 768.0)));
        board.set_tool(Tool::Line);
        board.pointer_down(ElementPos { x: 100.0, y: 100.0 }, BoardModifiers::default());
        board.pointer_up(ElementPos { x: 300.0, y: 300.0 });
        board.set_tool(Tool::Line);
    });
}

/// A session with a board peer 9 opened under each of `ids`.
fn session_with(ids: &[u64]) -> (CollabState, CollabLink) {
    let collab = CollabState::default();
    {
        let mut held = collab.state.lock();
        held.my_user_id = 1;
        for id in ids {
            let mut board = TacticsBoardSessionState { owner_user_id: 9, ..TacticsBoardSessionState::default() };
            board.tactics_map.map_name = "spaces/13_OC_new_dawn".to_owned();
            board.tactics_map.map_id = 13;
            held.tactics_boards.insert(*id, board);
        }
    }
    let (link, _sent) = CollabLink::for_test(Arc::clone(&collab.state));

    (collab, link)
}

/// Each open makes a board with a drawing of its own, up to the limit; the open past it brings the
/// board last used forward instead.
#[test]
fn each_open_makes_another_board_up_to_the_limit() {
    let mut boards = Boards::open();
    let first = boards.open_one();
    let second = boards.open_one();
    draw_a_line(first);
    let drawn = |model: BoardModel| model.with_untracked(|board| board.annotation_count());
    assert_eq!((drawn(first), drawn(second)), (1, 0), "the drawing is on the first board alone");
    assert_ne!(first.with_untracked(Board::board_id), second.with_untracked(Board::board_id));

    for _ in 2..MAX_TACTICS_BOARDS {
        boards.open_one();
    }
    assert_eq!(boards.open_windows(), MAX_TACTICS_BOARDS);
    // As the first board's window taking the focus says.
    boards.host.note_used(first.key());
    boards.open_one();
    assert_eq!(boards.models().len(), MAX_TACTICS_BOARDS, "no window past the limit");
    assert_eq!(boards.front(), first.with_untracked(Board::board_id));
}

/// A session's board opens in a window of its own once: asked for again, that window comes
/// forward. A board the session does not hold opens nothing.
#[test]
fn a_session_board_opens_in_one_window() {
    let mut boards = Boards::open();
    let own = boards.open_one();
    let (_collab, link) = session_with(&[42]);
    boards.host.share_session(Some(link));
    boards.settle();
    assert!(own.with_untracked(|board| board.map().is_none()), "the open board does not turn into the peer's");
    let shared = BoardId::new(42);
    assert!(!boards.host.shows_board(shared));

    boards.host.open_session_board(shared);
    assert!(boards.host.shows_board(shared), "shown as soon as it is asked for");
    boards.settle();
    let [_, following] = boards.models()[..] else { panic!("one more window opened") };
    let map_id = following.with_untracked(|board| board.map().and_then(|map| map.map_id));
    assert_eq!(map_id, Some(13), "it shows the peer's map");

    boards.host.note_used(own.key());
    boards.host.open_session_board(shared);
    boards.settle();
    assert_eq!(boards.open_windows(), 2, "the second ask opens nothing");
    assert_eq!(boards.front(), shared, "and brings the board forward");

    boards.host.open_session_board(BoardId::new(43));
    boards.settle();
    assert_eq!(boards.open_windows(), 2, "the session has no such board");
}

/// With every window in use a session's board opens nothing and leaves the windows as they are. A
/// window whose board a peer closed is blank and takes the next one.
#[test]
fn a_session_board_takes_a_window_left_blank() {
    let mut boards = Boards::open();
    let (collab, link) = session_with(&[42, 43]);
    boards.host.share_session(Some(link));
    boards.host.open_session_board(BoardId::new(42));
    boards.settle();
    while boards.open_windows() < MAX_TACTICS_BOARDS {
        boards.open_one();
    }
    let front = boards.front();

    boards.host.open_session_board(BoardId::new(43));
    boards.settle();
    assert!(!boards.host.shows_board(BoardId::new(43)), "there is no window for it");
    assert_eq!(boards.front(), front);

    collab.state.lock().tactics_boards.remove(&42);
    boards.settle();
    assert!(!boards.host.shows_board(BoardId::new(42)), "the closed board is shown nowhere");
    boards.host.open_session_board(BoardId::new(43));
    assert!(boards.host.shows_board(BoardId::new(43)));
    assert_eq!(boards.open_windows(), MAX_TACTICS_BOARDS);
}

/// Later windows open down and to the right of the first one's remembered place, at its size, and
/// not filling the screen over it.
#[test]
fn later_windows_open_beside_the_remembered_place() {
    let remembered = WindowSettings {
        inner_size_points: Some([900.0, 700.0]),
        outer_position_points: Some([100.0, 50.0]),
        maximized: true,
        ..WindowSettings::default()
    };
    assert_eq!(CascadeStep(0).place(Some(remembered)), Some(remembered));
    let third = CascadeStep(2).place(Some(remembered)).expect("the size is remembered");
    assert_eq!(third.outer_position_points, Some([164.0, 114.0]));
    assert_eq!(third.inner_size_points, remembered.inner_size_points);
    assert!(!third.maximized);
}

/// One walk of the replays runs for every board window: the others show it as theirs, and all are
/// done when it is.
#[test]
fn the_boards_share_one_walk_of_the_replays() {
    let mut boards = Boards::open();
    let asking = boards.open_one();
    let other = boards.open_one();
    let empty = std::env::temp_dir().join("wows-toolkit-tactics-no-replays");
    asking.update(|board| {
        board.set_game_data(Some(two_hull_build()));
        board.set_install(Some(empty), None);
    });

    asking.scan_replays();
    assert!(asking.scanning().is_some() && other.scanning().is_some());

    for _ in 0..100 {
        if other.scanning().is_none() {
            break;
        }
        boards.main.advance(Duration::from_millis(100));
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(asking.scanning().is_none() && other.scanning().is_none(), "the walk ends for both");
}

pub(crate) fn tool_id(tool: BoardTool) -> String {
    format!("tactics-tool-{}", tool as u8)
}

/// A board with no map asks for one.
#[test]
fn a_board_with_no_map_asks_for_one() {
    let mut board = BoardWindow::open();
    assert!(board.has("tactics-pick-a-map"));
    assert!(board.has("tactics-map-select"));
    assert!(!board.has("tactics-mode-select"), "the mode picker waits for a map");

    board.set_map();
    assert!(board.has("tactics-mode-select"));
    assert!(!board.has("tactics-pick-a-map"));
}

/// A tool button takes its tool up, and a second press puts it down.
#[test]
fn a_tool_button_takes_its_tool_up_and_puts_it_down() {
    let mut board = BoardWindow::open();
    let line = tool_id(BoardTool::Line);
    assert!(!board.chosen(&line));
    board.press(&line);
    assert!(board.chosen(&line));
    board.press(&line);
    assert!(!board.chosen(&line));
}

/// The selector is shown taken up while no tool is in hand, and a press of it puts down the one
/// that is.
#[test]
fn the_selector_puts_the_tool_down() {
    let mut board = BoardWindow::open();
    assert!(board.chosen("tactics-tool-select"), "nothing is in hand at first");
    let circle = tool_id(BoardTool::Circle);
    board.press(&circle);
    assert!(!board.chosen("tactics-tool-select"));
    board.press("tactics-tool-select");
    assert!(!board.chosen(&circle), "the circle was put down");
    assert!(board.chosen("tactics-tool-select"));
}

/// The chords reach the board with nothing focused, and Escape puts the tool down.
#[test]
fn the_chords_take_up_tools() {
    let mut board = BoardWindow::open();
    board.window.press_character('4', Modifiers::PRIMARY);
    board.settle();
    assert!(board.chosen(&tool_id(BoardTool::Line)));

    board.window.press_character('m', Modifiers::PRIMARY);
    board.settle();
    assert!(board.chosen(&tool_id(BoardTool::Measurement)));

    board.window.press_key(NamedKey::Escape, Modifiers::NONE);
    board.settle();
    assert!(!board.chosen(&tool_id(BoardTool::Measurement)));
}

/// A board opens on a yellow that is none of the presets; an ink pressed is the ink drawn
/// in.
#[test]
fn an_ink_is_chosen() {
    let mut board = BoardWindow::open();
    for ink in INKS {
        assert!(!board.chosen(&format!("tactics-ink-{}", ink.name)), "{} is not chosen at first", ink.name);
    }
    board.press("tactics-ink-white");
    board.press("tactics-ink-blue");
    assert!(board.chosen("tactics-ink-blue"));
    assert!(!board.chosen("tactics-ink-white"), "the earlier ink is no longer chosen");
}

/// The toolbar lays the tools and inks out left to right in their fixed order.
#[test]
fn the_toolbar_follows_the_egui_order() {
    let board = BoardWindow::open();
    let left = |test_id: &str| {
        let element = board.window.by_test_id(test_id).unwrap_or_else(|| panic!("{test_id} is drawn"));
        board.window.bounds(element).unwrap_or_else(|| panic!("{test_id} has a box")).origin.x.0
    };
    let in_order = |ids: &[String]| ids.windows(2).all(|pair| left(&pair[0]) < left(&pair[1]));

    let mut tools: Vec<String> = [
        BoardTool::Arrow,
        BoardTool::Freehand,
        BoardTool::Line,
        BoardTool::Circle,
        BoardTool::Rectangle,
        BoardTool::Triangle,
        BoardTool::Measurement,
        BoardTool::Text,
        BoardTool::Eraser,
    ]
    .into_iter()
    .map(tool_id)
    .collect();
    tools.insert(0, "tactics-tool-select".to_owned());
    assert!(in_order(&tools), "the tools read left to right as egui's do");

    let inks: Vec<String> = ["white", "gray", "red", "orange", "yellow", "green", "blue", "purple", "pink"]
        .into_iter()
        .map(|name| format!("tactics-ink-{name}"))
        .collect();
    assert!(in_order(&inks), "the inks read left to right as egui's presets do");
}

/// The nib steps within its range, and its buttons say when it can go no further.
#[test]
fn the_nib_steps_within_its_range() {
    let mut board = BoardWindow::open();
    board.press("tactics-nib-down");
    assert_eq!(board.model.with_untracked(|board| board.nib()), 1.0);
    board.press("tactics-nib-up");
    board.press("tactics-nib-up");
    assert_eq!(board.model.with_untracked(|board| board.nib()), 3.0);
}

/// The text tool opens a field where the map is clicked: Enter places what was typed there, and
/// Escape drops it.
#[test]
fn a_text_is_typed_onto_the_map() {
    let mut board = BoardWindow::open();
    board.set_map();
    board.model.update(|board| board.drawn(Some((768.0, 768.0))));
    board.settle();
    board.press(&tool_id(BoardTool::Text));

    board.press("tactics-map");
    assert!(board.has("tactics-text-field"), "the click opens a field");
    board.window.type_text("Push A");
    board.settle();
    board.window.press_key(NamedKey::Enter, Modifiers::NONE);
    board.settle();
    let shapes = board.model.with_untracked(|board| board.shapes());
    assert!(
        matches!(&shapes[..], [Annotation::Text { text, .. }] if text == "Push A"),
        "Enter places the words: {shapes:?}"
    );
    assert!(!board.has("tactics-text-field"), "and closes the field");

    board.press("tactics-map");
    assert!(board.has("tactics-text-field"));
    board.window.type_text("Gone");
    board.settle();
    board.window.press_key(NamedKey::Escape, Modifiers::NONE);
    board.settle();
    assert_eq!(board.model.with_untracked(|board| board.annotation_count()), 1, "Escape places nothing");
    assert!(!board.has("tactics-text-field"), "and closes the field");
    assert!(board.chosen(&tool_id(BoardTool::Text)), "the tool stays in hand");
}

/// Undo has nothing to take back on a fresh board, and the clear button waits for a drawing.
#[test]
fn a_fresh_board_has_nothing_to_take_back() {
    let board = BoardWindow::open();
    assert!(!board.has("tactics-clear-drawing"));
    assert!(!board.has("tactics-clear-caps"));
    assert!(board.model.with_untracked(|board| !board.can_undo()));
}

/// A range circle's name toggles it as its checkbox does.
#[test]
fn a_range_circle_name_toggles_it() {
    let mut board = BoardWindow::open();
    let (circle, _) = RANGE_CIRCLES[0];
    let on = |board: &BoardWindow| board.model.with_untracked(|board| circle.is_on(board.range_filter()));
    let was = on(&board);
    board.press("tactics-ranges");
    board.press(&format!("tactics-range-{}-name", circle as u8));
    assert_eq!(on(&board), !was, "the name toggled it");
    board.press(&format!("tactics-range-{}-name", circle as u8));
    assert_eq!(on(&board), was, "and back");
}

/// The shortcuts button opens the list of chords.
#[test]
fn the_shortcuts_button_opens_the_chords() {
    let mut board = BoardWindow::open();
    assert!(!board.has("tactics-shortcuts-menu"));
    board.press("tactics-shortcuts");
    assert!(board.has("tactics-shortcuts-menu"), "the press opens the list");
}

/// Escape in the ship search empties what was typed.
#[test]
fn escape_empties_the_ship_search() {
    let mut board = BoardWindow::open();
    board.set_map();
    let search = board.window.by_test_id("tactics-ship-search").expect("the ship search is shown");
    let typed = |window: &mut HeadlessWindow| window.a11y(search).and_then(|state| state.value).unwrap_or_default();
    board.press("tactics-ship-search");
    board.window.type_text("yam");
    board.settle();
    assert_eq!(typed(&mut board.window), "yam");

    board.window.press_key(NamedKey::Escape, Modifiers::NONE);
    board.settle();
    assert_eq!(typed(&mut board.window), "", "Escape empties the search");
}

/// The board's map at the minimap's own size, so an element point is the same map point.
fn show_at_minimap_size(board: &mut BoardWindow) {
    board.model.update(|board| {
        board.set_element(ElementSize { width: 768.0, height: 768.0 });
        board.drawn(Some((768.0, 768.0)));
    });
    board.settle();
}

/// A peer's pointer is drawn over the map where it points, and follows it as the session is
/// followed.
#[test]
fn a_peers_pointer_is_drawn_where_it_points() {
    let mut board = BoardWindow::open();
    board.set_map();
    show_at_minimap_size(&mut board);
    let state = Arc::default();
    let (link, _sent) = CollabLink::for_test(Arc::clone(&state));
    board.model.update(|board| board.set_collab(link));
    let shown = board.model.with_untracked(|board| board.board_id().cursor_scope());
    let cursor = |at: [f32; 2]| UserCursor {
        pos: Some(at),
        scope: Some(shown),
        ..UserCursor::new(9, "Peer".to_owned(), [0, 200, 255])
    };
    let offset = |board: &BoardWindow| {
        let map = board.window.by_test_id("tactics-map").and_then(|map| board.window.bounds(map)).expect("a map");
        let mark = board
            .window
            .by_test_id("tactics-peer-cursor-9")
            .and_then(|mark| board.window.bounds(mark))
            .expect("a mark");
        (mark.origin.x.0 - map.origin.x.0, mark.origin.y.0 - map.origin.y.0)
    };
    let near = |(x, y): (f32, f32), to: (f32, f32)| (x - to.0).abs() < 1.0 && (y - to.1).abs() < 1.0;

    state.lock().cursors.push(cursor([300.0, 400.0]));
    board.settle();
    let at = offset(&board);
    assert!(near(at, (296.0, 396.0)), "the dot is centered on the pointer, at {at:?}");

    state.lock().cursors[0] = cursor([500.0, 100.0]);
    board.settle();
    let at = offset(&board);
    assert!(near(at, (496.0, 96.0)), "and follows it, to {at:?}");
}

/// Drags `tool` from `from` to `to`, puts it down, then presses `pick` to pick out what is there.
fn draw_and_pick(board: &mut BoardWindow, tool: Tool, from: ElementPos, to: ElementPos, pick: ElementPos) {
    board.model.update(|board| {
        board.set_tool(tool.clone());
        board.pointer_down(from, BoardModifiers::default());
        board.pointer_move(to, true, BoardModifiers::default());
        board.pointer_up(to);
        board.set_tool(tool);
        board.pointer_down(pick, BoardModifiers::default());
        board.pointer_up(pick);
    });
    board.settle();
}

/// A shape picked out alone gets a row of its own: its ink, fill and size change through it, and
/// its delete takes it off the board.
#[test]
fn a_picked_shape_is_edited_from_its_row() {
    let mut board = BoardWindow::open();
    board.set_map();
    show_at_minimap_size(&mut board);
    let picked = |board: &BoardWindow| board.model.with_untracked(|board| board.picked_shape());
    let edge = ElementPos { x: 400.0, y: 300.0 };
    draw_and_pick(&mut board, Tool::Circle { filled: false }, ElementPos { x: 300.0, y: 300.0 }, edge, edge);
    assert!(board.has("tactics-shape-edit"), "the circle picked out shows its row");
    assert!(!board.has("tactics-shape-side"), "a circle has no side");

    board.press("tactics-shape-ink-blue");
    board.press("tactics-shape-filled");
    board.press("tactics-shape-size");
    board.window.press_key(NamedKey::ArrowUp, Modifiers::NONE);
    board.settle();
    let ink = INKS.iter().find(|ink| ink.name == "blue").expect("blue is a preset").rgba;
    assert_eq!(
        picked(&board),
        Some(PickedShape::Outline { color: ink, size: ShapeSize::MapUnits(101.0), filled: true })
    );
    assert!(board.chosen("tactics-shape-ink-blue"), "the ink drawn in reads as chosen");

    board.press("tactics-shape-delete");
    assert_eq!(board.model.with_untracked(|board| board.annotation_count()), 0, "the circle is deleted");
    assert!(!board.has("tactics-shape-edit"), "and its row goes with it");
}

/// A placed ship picked out alone turns to the other side from its row.
#[test]
fn a_picked_ship_turns_side_from_its_row() {
    let mut board = BoardWindow::open();
    board.set_map();
    show_at_minimap_size(&mut board);
    let at = ElementPos { x: 300.0, y: 300.0 };
    let ship = Tool::Ship { species: "Destroyer".to_owned(), friendly: true, yaw: 0.0 };
    draw_and_pick(&mut board, ship, at, at, at);

    board.press("tactics-shape-side");

    let picked = board.model.with_untracked(|board| board.picked_shape());
    assert_eq!(picked, Some(PickedShape::Ship { friendly: false }));
    assert!(!board.has("tactics-shape-ink-white"), "a ship has no ink of its own");
}

/// The picked shape's row and a peer's pointer, in both palettes, for review. Needs no install: the
/// map is left without art.
#[test]
#[ignore = "draws on the graphics device; run by hand to review the shape row and a peer's pointer"]
fn the_shape_row_and_a_peers_pointer_render() {
    for (appearance, name) in [(Appearance::Dark, "tactics-shape-dark"), (Appearance::Light, "tactics-shape-light")] {
        let mut board = BoardWindow::open_drawn(Drawing::Device, Some(appearance));
        board.set_map();
        show_at_minimap_size(&mut board);
        let state = Arc::default();
        let (link, _sent) = CollabLink::for_test(Arc::clone(&state));
        board.model.update(|board| board.set_collab(link));
        let shown = board.model.with_untracked(|board| board.board_id().cursor_scope());
        state.lock().cursors.push(UserCursor {
            pos: Some([500.0, 200.0]),
            scope: Some(shown),
            ..UserCursor::new(9, "Peer".to_owned(), [0, 200, 255])
        });
        let edge = ElementPos { x: 400.0, y: 300.0 };
        draw_and_pick(&mut board, Tool::Circle { filled: false }, ElementPos { x: 300.0, y: 300.0 }, edge, edge);
        assert!(board.has("tactics-shape-edit") && board.has("tactics-peer-cursor-9"));
        let path = crate::interaction_tests::save_shot(&mut board.window, name);
        println!("{}", path.display());
    }
}

/// The wheel zooms the board the way it zooms the replay renderer: turned toward the reader it
/// zooms in, at the renderer's rate of a hundredth per pixel.
#[test]
fn the_wheel_zooms_as_the_renderer_does() {
    let mut board = BoardWindow::open();
    board.set_map();
    // A build with no map art draws no frame, so the board is told the size of one.
    board.model.update(|board| board.drawn(Some((768.0, 768.0))));
    board.settle();
    let map = board.window.by_test_id("tactics-map").expect("the map is drawn");

    board.window.wheel(map, -50.0).expect("the map takes the wheel");
    board.settle();
    let zoom = board.model.with_untracked(|board| board.view().zoom());
    assert!((zoom - 1.5).abs() < 1e-4, "fifty pixels toward the reader zoom in by half: {zoom}");

    board.window.wheel(map, 50.0).expect("the map takes the wheel");
    board.settle();
    let zoom = board.model.with_untracked(|board| board.view().zoom());
    assert!(zoom < 1.5, "and turned away it zooms back out: {zoom}");
}

/// A click that only closes the map's menu does not ping the map under it.
#[test]
fn a_click_that_closes_the_maps_menu_does_not_ping() {
    let mut board = BoardWindow::open();
    board.set_map();
    board.model.update(|board| board.drawn(Some((768.0, 768.0))));
    board.settle();
    let map = board.window.by_test_id("tactics-map").expect("the map is drawn");

    board.window.right_click(map).expect("the map takes a secondary click");
    board.settle();
    assert!(!board.window.by_role(Role::MenuItem).is_empty(), "the menu opens");
    let bounds = board.window.bounds(map).expect("the map has a box");
    let corner = Point::new(DevicePx(bounds.origin.x.0 + 20.0), DevicePx(bounds.origin.y.0 + 20.0));
    board.window.click_at(corner);
    board.settle();
    assert!(board.window.by_role(Role::MenuItem).is_empty(), "the click closes it");
    assert!(board.model.with_untracked(|board| board.pings().is_empty()));
}

/// A click drops a ping, drawn as a ring where the pointer is until its ripple runs out.
#[test]
fn a_click_pings_the_map() {
    let mut board = BoardWindow::open();
    board.set_map();
    board.model.update(|board| board.drawn(Some((768.0, 768.0))));
    board.settle();
    let map = board.window.by_test_id("tactics-map").expect("the map is drawn");

    board.window.click(map).expect("the map takes a click");
    board.window.advance(Duration::from_millis(50));
    let ring = board.window.by_test_id("tactics-ping-alone").expect("the ping is drawn");
    let middle = |element| {
        let bounds = board.window.bounds(element).expect("it has a box");
        (bounds.origin.x.0 + bounds.size.width.0 / 2.0, bounds.origin.y.0 + bounds.size.height.0 / 2.0)
    };
    let (ring, map) = (middle(ring), middle(map));
    assert!((ring.0 - map.0).abs() < 1.5 && (ring.1 - map.1).abs() < 1.5, "at the pointer: {ring:?} on {map:?}");

    // The ripple runs in real time.
    std::thread::sleep(Duration::from_secs_f32(PING_SECONDS + 0.1));
    board.settle();
    assert!(!board.has("tactics-ping-alone"), "and is gone once it has run out");
}

/// The selected capture point's letter is picked from the toolbar, and undo puts it back.
#[test]
fn a_letter_is_picked_from_the_toolbar() {
    let mut board = BoardWindow::open();
    let (collab, link) = session_with(&[42]);
    {
        let mut held = collab.state.lock();
        let shared = held.tactics_boards.get_mut(&42).expect("the peer's board");
        shared.tactics_map.map_info = Some(wows_minimap_renderer::MapInfo { space_size: 1000 });
        shared.cap_point_sync.cap_points = vec![wt_collab_client::protocol::WireCapPoint {
            id: 7,
            index: 0,
            world_x: 0.0,
            world_z: 0.0,
            radius: 60.0,
            team_id: -1,
            frozen: false,
        }];
        shared.cap_point_sync_version = 1;
    }
    let shared = link.session_boards().remove(0);
    board.model.update(|board| board.follow_board(&link, shared));
    show_at_minimap_size(&mut board);
    let middle = ElementPos { x: 384.0, y: 384.0 };
    board.model.update(|board| board.context_down(middle));
    board.settle();
    let letter = |board: &BoardWindow| {
        board.model.with_untracked(|board| board.caps().first().map(|cap| cap.letter().to_string()))
    };
    assert_eq!(letter(&board).as_deref(), Some("A"));

    board.press("tactics-cap-letter");
    assert!(board.chosen("tactics-cap-letter-A"), "the letter it has reads as chosen");
    board.press("tactics-cap-letter-Q");
    assert_eq!(letter(&board).as_deref(), Some("Q"));
    assert!(board.has("tactics-selected-cap"), "the capture point stays selected");

    board.press("tactics-undo");
    assert_eq!(letter(&board).as_deref(), Some("A"));
}

/// Any ink is typed into the picker beside the swatches: the one on the tools row is drawn in from
/// then on, and the one on a picked shape's row recolors that shape.
#[test]
fn a_custom_ink_is_picked_for_the_pen_and_for_a_shape() {
    fn pick(board: &mut BoardWindow, picker: &str, hex: &str) {
        board.press(picker);
        let field = board.window.by_label("Hex").expect("the picker takes a hex color");
        board.window.click(field).expect("the hex field has a box");
        board.window.press_character('a', Modifiers::PRIMARY);
        board.window.type_text(hex);
        board.window.press_key(NamedKey::Enter, Modifiers::NONE);
        board.settle();
        board.press(picker);
        assert!(board.window.by_label("Hex").is_none(), "a second press closes the picker");
    }

    let mut board = BoardWindow::open();
    board.set_map();
    show_at_minimap_size(&mut board);
    pick(&mut board, "tactics-ink-custom", "#123456");
    assert_eq!(board.model.with_untracked(|board| board.ink()), [0x12, 0x34, 0x56, 0xff]);

    let edge = ElementPos { x: 400.0, y: 300.0 };
    draw_and_pick(&mut board, Tool::Circle { filled: false }, ElementPos { x: 300.0, y: 300.0 }, edge, edge);
    pick(&mut board, "tactics-shape-ink-custom", "#654321");
    let shapes = board.model.with_untracked(|board| board.shapes());
    assert!(
        matches!(shapes[..], [Annotation::Circle { color: [0x65, 0x43, 0x21, 0xff], .. }]),
        "the shape is kept in the ink: {shapes:?}"
    );
    assert_eq!(board.model.with_untracked(|board| board.ink()), [0x12, 0x34, 0x56, 0xff], "the pen keeps its own ink");
}

/// A second press of a shape's button keeps it in hand and marks it filled.
#[test]
fn a_second_press_of_a_shape_button_fills_it() {
    let mut board = BoardWindow::open();
    let circle = tool_id(BoardTool::Circle);
    let filled = |board: &BoardWindow| board.window.by_attribute("data-filled", &circle).is_some();
    board.press(&circle);
    assert!(board.chosen(&circle) && !filled(&board));
    board.press(&circle);
    assert!(board.chosen(&circle) && filled(&board));
    board.press(&circle);
    assert!(board.chosen(&circle) && !filled(&board));
}

/// A double click on the map puts the whole map back.
#[test]
fn a_double_click_puts_the_whole_map_back() {
    let mut board = BoardWindow::open();
    board.set_map();
    board.model.update(|board| board.drawn(Some((768.0, 768.0))));
    board.settle();
    let map = board.window.by_test_id("tactics-map").expect("the map is drawn");
    board.window.wheel(map, -50.0).expect("the map takes the wheel");
    board.settle();
    assert!(board.model.with_untracked(|board| board.view().zoom()) > 1.0, "the wheel zoomed in");

    board.window.double_click(map).expect("the map takes a double click");
    board.settle();
    let zoom = board.model.with_untracked(|board| board.view().zoom());
    assert!((zoom - 1.0).abs() < 1e-4, "the whole map is shown again: {zoom}");
}

/// A press on the mode picker lists the map's modes, and the blank entry clears the capture
/// points.
#[test]
fn a_press_on_the_mode_picker_lists_the_modes() {
    let key = CapLayoutKey { map_id: 1, scenario_config_id: 7 };
    let point = CapPointLayout {
        index: 0,
        position: WorldPos2D { x: 0.0, z: 0.0 },
        radius: BigWorldDistance::from(100.0),
        cp_type: ControlPointType::Control,
        team_id: -1,
        initially_enabled: true,
    };
    let layout = CapLayout {
        key: key.clone(),
        map_name: "spaces/01_solomon_islands".to_owned(),
        scenario: "Domination".to_owned(),
        game_mode: 7,
        points: vec![point],
    };
    let mut layouts = CapLayoutDb::default();
    layouts.insert(layout);
    let mut board = BoardWindow::open();
    board.model.update(move |board| board.set_layouts(layouts));
    board.set_map();
    assert_eq!(board.model.with_untracked(|board| board.caps().len()), 1, "the map opens on its mode");

    board.press("tactics-mode-select");
    let blank = t!("ui-replay-hover-blank_mode").into_owned();
    let entry = board.window.by_label(&blank).expect("the press lists the modes");
    board.window.click(entry).expect("the blank entry can be pressed");
    board.settle();

    let (mode, caps) = board.model.with_untracked(|board| (board.mode().cloned(), board.caps().len()));
    assert_eq!((mode, caps), (None, 0), "the blank entry clears the mode and its capture points");
}

/// The board's window from a real install, set on a map with a capture point added and a line
/// drawn, in both palettes. Reads the install named by `WT_WOWS_DIR`.
#[test]
#[ignore = "draws on the graphics device and reads a game install; run by hand to review the board"]
fn the_board_renders_in_dark_and_light() {
    let Some(dir) = std::env::var_os("WT_WOWS_DIR").map(PathBuf::from) else {
        panic!("WT_WOWS_DIR names a game install");
    };
    let cache = wows_toolkit_replay_data::load::GameDataCache::new(dir.clone());
    wows_toolkit_replay_data::load::load_current_build(&dir, &cache).expect("the build loads");

    for (appearance, name) in [(Appearance::Dark, "tactics-dark"), (Appearance::Light, "tactics-light")] {
        let mut board = BoardWindow::open_drawn(Drawing::Device, Some(appearance));
        let cache = cache.clone();
        board.model.update(move |board| board.set_game_data(Some(cache)));
        let map = board
            .model
            .with_untracked(|board| board.maps().iter().find(|map| map.space.contains("16_OC_bees_to_honey")).cloned())
            .or_else(|| board.model.with_untracked(|board| board.maps().first().cloned()))
            .expect("the install has maps");
        board.model.update(|board| board.set_map(map));
        for _ in 0..30 {
            board.window.advance(Duration::from_millis(100));
            std::thread::sleep(Duration::from_millis(50));
        }
        // A capture point placed in the middle of the map, then an arrow drawn out from it.
        board.press("tactics-add-cap");
        board.press("tactics-map");
        board.press(&tool_id(BoardTool::Arrow));
        let map = board.window.by_test_id("tactics-map").expect("the map is drawn");
        let bounds = board.window.bounds(map).expect("the map has a box");
        let to = zgui::geom::Point::new(
            zgui::geom::DevicePx(bounds.origin.x.0 + bounds.size.width.0 * 0.75),
            zgui::geom::DevicePx(bounds.origin.y.0 + bounds.size.height.0 * 0.3),
        );
        board.window.drag(map, to, 8).expect("the arrow is drawn");
        for _ in 0..20 {
            board.window.advance(Duration::from_millis(100));
            std::thread::sleep(Duration::from_millis(50));
        }
        let (caps, shapes) = board.model.with_untracked(|board| (board.caps().len(), board.annotation_count()));
        assert_eq!((caps, shapes), (1, 1), "the capture point and the arrow are on the board");
        let path = crate::interaction_tests::save_shot(&mut board.window, name);
        println!("{}", path.display());
    }
}

const HULL_A: &str = "PRUH610_Moskva_A";
const HULL_B: &str = "PRUH610_Moskva_B";

/// A build whose only ship is a cruiser with a main battery and two hulls that see differently
/// far.
fn two_hull_build() -> GameDataCache {
    let hull = |km: f32| HullUpgradeConfig { detection_km: Some(Km::new(km)), ..HullUpgradeConfig::default() };
    let config = ShipConfigData {
        hull_upgrades: HashMap::from([(HULL_A.to_owned(), hull(12.0)), (HULL_B.to_owned(), hull(10.0))]),
        main_battery_m: Some(Meters::new(15_000.0)),
        ..ShipConfigData::default()
    };
    let vehicle = Vehicle::builder()
        .level(10)
        .group("cruiser".to_owned())
        .maybe_abilities(None)
        .upgrades(Vec::new())
        .maybe_config_data(Some(config))
        .maybe_model_path(None)
        .maybe_armor(None)
        .maybe_hit_locations(None)
        .permoflages(Vec::new())
        .camera_trajectories(Vec::new())
        .maybe_ttx_components(None)
        .innate_skills(Vec::new())
        .build();
    let param = Param::builder()
        .id(GameParamId::from(1u32))
        .index("PRSC610".to_owned())
        .name("PRSC610_Moskva".to_owned())
        .species(Recognized::Known(Species::Cruiser))
        .nation("Russia".to_owned())
        .data(ParamData::Vehicle(vehicle))
        .build();
    let provider = GameMetadataProvider::from_params_no_specs(vec![param]).expect("a one-ship provider builds");
    let vfs: VfsPath = MemoryFS::new().into();

    GameDataCache::holding_for_test(Arc::new(LoadedGameData::for_test(provider, vfs, 1)))
}

/// A placed ship picked out alone is given its own hull, modifiers and circles through the
/// toolbar. Each change goes to the session and moves the circles drawn for that ship.
#[test]
fn a_picked_ship_takes_its_own_hull_modifiers_and_circles() {
    // The map's width in world units, which is what turns a range into a radius.
    const SPACE: f32 = 800.0;

    let mut board = BoardWindow::open();
    let cache = two_hull_build();
    board.model.update(move |board| {
        board.set_game_data(Some(cache));
        board.set_install(None, Some(Version::base(15, 0, 0)));
    });
    board.set_map();

    let state = Arc::default();
    let (link, sent) = CollabLink::for_test(Arc::clone(&state));
    board.model.update(|board| board.set_collab(link));
    // The board speaks to the session once it has told it which map it is on.
    board.wait_until(|| !state.lock().tactics_boards.is_empty());

    let ship = board
        .model
        .change(|board| board.matching_ships(&FilterQuery::new("moskva")))
        .and_then(|found| found.into_iter().next())
        .expect("the ship is found");
    // A build with no map art draws no frame, so the board is told the size of one.
    let at = ElementPos { x: 384.0, y: 384.0 };
    board.model.update(|board| {
        board.set_element(ElementSize { width: 768.0, height: 768.0 });
        board.drawn(Some((768.0, 768.0)));
        board.pick_ship(&ship);
        board.pointer_down(at, BoardModifiers::default());
        board.pointer_up(at);
        board.key(BoardKey::Escape, BoardModifiers::default());
        board.pointer_down(at, BoardModifiers::default());
        board.pointer_up(at);
    });
    board.settle();
    assert_eq!(board.model.with_untracked(|board| board.annotation_count()), 1, "the ship is placed");
    assert!(board.has("tactics-ship-config"), "the ship picked out alone shows its own controls");

    let radius = |board: &BoardWindow, kind: ShipConfigCircleKind| {
        board.model.with_untracked(|board| board.range_circles(SPACE)).into_iter().find_map(|command| match command {
            DrawCommand::ShipConfigCircle { kind: drawn, radius_px, .. } if drawn == kind => Some(radius_px),
            _ => None,
        })
    };
    assert_eq!(radius(&board, ShipConfigCircleKind::Detection), None, "a ship placed with every circle off draws none");

    board.press(&format!("tactics-ship-range-{}", RangeCircle::Detection as u8));
    board.press("tactics-ship-hull");
    board.press("tactics-ship-hull-1");
    let on_b = radius(&board, ShipConfigCircleKind::Detection).expect("the detection circle is drawn");
    board.press("tactics-ship-hull");
    board.press("tactics-ship-hull-0");
    let on_a = radius(&board, ShipConfigCircleKind::Detection).expect("the detection circle is drawn");
    assert!((on_b / on_a - 10.0 / 12.0).abs() < 1e-4, "the circle follows the hull: {on_b} against {on_a}");

    board.press(&format!("tactics-ship-range-{}", RangeCircle::MainBattery as u8));
    let stock = radius(&board, ShipConfigCircleKind::MainBattery).expect("the main battery circle is drawn");
    board.press(&format!("tactics-ship-modifier-{}", ShipModifier::GunRange as u8));
    let modded = radius(&board, ShipConfigCircleKind::MainBattery).expect("the main battery circle is drawn");
    assert!((modded / stock - 1.16).abs() < 1e-4, "the gun range mod widens the circle: {modded} against {stock}");

    let config = board.model.with_untracked(|board| board.picked_ship()).expect("the ship is still picked").config;
    assert_eq!(config.hull_name.as_deref(), Some(HULL_A));
    assert!(ShipModifier::GunRange.is_on(&config));
    assert!(!ShipModifier::ConcealmentExpert.is_on(&config));
    assert!(config.range_filter.detection && config.range_filter.main_battery);
    let told: Vec<AnnotationShipConfig> = sent
        .try_iter()
        .filter_map(|event| match event {
            LocalEvent::Annotation(LocalAnnotationEvent::Set {
                annotation: Annotation::Ship { config, .. }, ..
            }) => config,
            _ => None,
        })
        .collect();
    assert!(told.iter().any(|told| told.hull_name.as_deref() == Some(HULL_B)), "the session heard of each hull");
    assert_eq!(told.last(), Some(&config), "and the last thing it heard is the ship as it stands");
}

/// A draw asked for by a listener whose owner goes at once, as the map picker's row does when the
/// picker closes, still lands on the board.
#[test]
fn a_draw_outlives_the_listener_that_asked_for_it() {
    let mut board = BoardWindow::open();
    let cache = two_hull_build();
    board.model.update(move |board| board.set_game_data(Some(cache)));
    board.settle();

    let listener = Owner::new();
    listener.with(|| {
        board.model.update(|board| {
            board.set_map(MapChoice {
                map_id: Some(1),
                space: "spaces/01_solomon_islands".into(),
                label: "Solomon".into(),
            })
        })
    });
    listener.cleanup();

    // The build ships no art for the map, which is what the finished draw reports.
    let model = board.model;
    board.wait_until(move || model.with_untracked(|board| board.no_art()));
    assert!(board.has("tactics-no-art"));
}

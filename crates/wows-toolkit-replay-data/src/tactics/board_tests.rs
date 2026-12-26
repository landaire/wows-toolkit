//! The board driven as the app drives it, in a session with no peer task behind it.

use std::sync::Arc;
use std::sync::mpsc::Receiver;
use std::time::Duration;

use parking_lot::Mutex;
use wows_replay_insights::cap_layout::CapLayoutDb;
use wows_toolkit_services::collab::BoardId;
use wows_toolkit_services::collab::CollabLink;
use wows_toolkit_services::collab::UserId;
use wows_toolkit_services::collab::push_ping_aged;
use wowsunpack::game_params::provider::GameMetadataProvider;
use wowsunpack::vfs::MemoryFS;
use wowsunpack::vfs::VfsPath;
use wt_collab_client::OpenReplay;
use wt_collab_client::PeerRole;
use wt_collab_client::SessionState;
use wt_collab_client::TacticsBoardSessionState;
use wt_collab_client::TacticsMapInfo;
use wt_collab_client::UserCursor;
use wt_collab_client::drawing::DEFAULT_TEXT_SIZE;
use wt_collab_client::drawing::TEXT_SIZE_STEP;
use wt_collab_client::drawing::Tool;
use wt_collab_client::peer::LocalAnnotationEvent;
use wt_collab_client::peer::LocalCapPointEvent;
use wt_collab_client::peer::LocalEvent;
use wt_collab_client::protocol::CursorAt;
use wt_collab_client::protocol::CursorScope;
use wt_collab_client::protocol::MAX_TACTICS_BOARDS;
use wt_collab_client::protocol::MAX_TEXT_SIZE;
use wt_collab_client::protocol::MIN_TEXT_SIZE;
use wt_collab_client::protocol::WireCapPoint;
use wt_collab_client::types::Annotation;

use crate::drawing_style::INKS;
use crate::load::GameDataCache;
use crate::load::LoadedGameData;
use crate::replay_render::collab::PING_SECONDS;
use crate::replay_render::collab::decode_peer_art;
use crate::tactics::BoardTool;
use crate::tactics::CapLetter;
use crate::tactics::ElementPos;
use crate::tactics::ElementSize;
use crate::tactics::MapChoice;
use crate::tactics::board::Board;
use crate::tactics::board::BoardKey;
use crate::tactics::board::BoardNotice;
use crate::tactics::board::Modifiers;
use crate::tactics::board::PeerArt;
use crate::tactics::board::PickedShape;
use crate::tactics::board::Redraw;
use crate::tactics::board::ShapeSize;

/// This end's user in the session.
const ME: u64 = 1;
/// The peer who opened [`PEERS_BOARD`].
const PEER: u64 = 9;
const PEERS_BOARD: u64 = 42;

/// A build that has loaded, which is what an announcement waits for. It has no map art.
fn loaded_build() -> GameDataCache {
    let provider = GameMetadataProvider::from_params_no_specs(Vec::new()).expect("an empty provider builds");
    let vfs: VfsPath = MemoryFS::new().into();

    GameDataCache::holding_for_test(Arc::new(LoadedGameData::for_test(provider, vfs, 1)))
}

fn session(role: PeerRole) -> (Arc<Mutex<SessionState>>, CollabLink, Receiver<LocalEvent>) {
    let state = Arc::new(Mutex::new(SessionState::default()));
    {
        let mut held = state.lock();
        held.my_user_id = ME;
        held.role = role;
    }
    let (link, sent) = CollabLink::for_test(Arc::clone(&state));

    (state, link, sent)
}

/// Puts a board the peer opened in the session.
fn share_peers_board(state: &Mutex<SessionState>) {
    let board = TacticsBoardSessionState {
        owner_user_id: PEER,
        tactics_map: TacticsMapInfo {
            map_name: "spaces/13_OC_new_dawn".into(),
            display_name: "New Dawn".into(),
            map_id: 13,
            map_image_png: Vec::new(),
            map_info: None,
        },
        ..Default::default()
    };
    state.lock().tactics_boards.insert(PEERS_BOARD, board);
}

/// The boards this end has announced since the last look, by id.
fn announced(sent: &Receiver<LocalEvent>) -> Vec<u64> {
    sent.try_iter()
        .filter_map(|event| match event {
            LocalEvent::TacticsMapOpened { board_id, .. } => Some(board_id),
            _ => None,
        })
        .collect()
}

/// Hands the board the art an announcement asked for, as the app does off the UI thread.
fn finish_announcing(board: &mut Board) {
    if let Some(request) = board.take_announcement() {
        board.finish_announce(request.load());
    }
}

/// A board opened on the peer's.
fn board_on_peers(link: CollabLink) -> Board {
    let mut board = Board::new(Some(loaded_build()), CapLayoutDb::default());
    let shared = link
        .session_boards()
        .into_iter()
        .find(|shared| shared.board_id == BoardId::new(PEERS_BOARD))
        .expect("the session holds the peer's board");
    board.follow_board(&link, shared);
    board.tick();
    assert!(board.is_a_peers(), "the board opened on the peer's");

    board
}

fn owner_of(state: &Mutex<SessionState>, board_id: u64) -> u64 {
    state.lock().tactics_boards[&board_id].owner_user_id
}

/// A board handed a link again while on a peer's board joins that board rather than announcing
/// it, which would make this reader its owner.
#[test]
fn a_new_link_leaves_a_peers_board_with_its_owner() {
    let (state, link, sent) = session(PeerRole::CoHost);
    share_peers_board(&state);
    let mut board = board_on_peers(link.clone());
    announced(&sent);

    board.set_collab(link);
    finish_announcing(&mut board);

    assert_eq!(announced(&sent), Vec::<u64>::new(), "nothing is announced");
    assert_eq!(owner_of(&state, PEERS_BOARD), PEER);
    assert!(board.is_a_peers(), "the board is still the peer's");
}

/// Setting a peer's board on another map makes it this reader's own board under a new id, and
/// leaves the peer's board with the peer.
#[test]
fn a_map_chosen_on_a_peers_board_is_announced_as_a_new_board() {
    let (state, link, sent) = session(PeerRole::CoHost);
    share_peers_board(&state);
    let mut board = board_on_peers(link);
    announced(&sent);

    board.set_map(MapChoice { map_id: Some(1), space: "spaces/01_solomon_islands".into(), label: "Solomon".into() });
    finish_announcing(&mut board);

    let [opened] = announced(&sent)[..] else { panic!("one board is announced") };
    assert_ne!(opened, PEERS_BOARD, "under an id of its own");
    assert_eq!(owner_of(&state, opened), ME);
    assert_eq!(owner_of(&state, PEERS_BOARD), PEER, "the peer's board stays the peer's");
    assert!(!board.is_a_peers());
}

/// A peer's board stays on its map when the session already holds every board it takes: the new
/// board it would become is one every peer drops, and the reader is told why.
#[test]
fn a_full_session_keeps_a_peers_board_on_its_map() {
    let (state, link, sent) = session(PeerRole::CoHost);
    share_peers_board(&state);
    for other in 1..MAX_TACTICS_BOARDS as u64 {
        let board = state.lock().tactics_boards[&PEERS_BOARD].clone();
        state.lock().tactics_boards.insert(PEERS_BOARD + other, board);
    }
    let mut board = board_on_peers(link);
    let was = board.map().cloned();
    announced(&sent);

    board.set_map(MapChoice { map_id: Some(1), space: "spaces/01_solomon_islands".into(), label: "Solomon".into() });
    finish_announcing(&mut board);

    assert_eq!(announced(&sent), Vec::<u64>::new(), "nothing is announced");
    assert_eq!(board.map().cloned(), was, "the board stays on the peer's map");
    assert!(board.is_a_peers());
    assert_eq!(board.take_notices(), [BoardNotice::SessionBoardsFull { limit: MAX_TACTICS_BOARDS }]);
}

/// When the peer who owns a shared board closes it, this board clears the ghost state, tells the
/// reader what happened, and stays connected to the session.
#[test]
fn closing_a_peers_board_clears_it_and_reports_a_notice() {
    let (state, link, _sent) = session(PeerRole::Peer);
    share_peers_board(&state);
    let mut board = board_on_peers(link);
    let _ = board.take_redraw();

    state.lock().tactics_boards.remove(&PEERS_BOARD);
    board.tick();

    assert!(!board.is_a_peers(), "the board is no longer tied to the closed peer board");
    assert!(board.map().is_none(), "the ghost map is cleared");
    assert!(board.caps().is_empty());
    assert!(board.in_session(), "the board remains in the session");
    assert!(matches!(board.take_redraw(), Some(Redraw::Clear)), "the stale frame is cleared");
    assert_eq!(board.take_notices(), [BoardNotice::PeerBoardClosed]);
}

/// A board with no session on a map, shown at the minimap's own size so an element point is the
/// same map point.
fn board_at_minimap_size() -> Board {
    let mut board = Board::new(None, CapLayoutDb::default());
    board.set_map(MapChoice { map_id: Some(1), space: "spaces/01_solomon_islands".into(), label: "Solomon".into() });
    board.set_element(ElementSize { width: 768.0, height: 768.0 });
    board.drawn(Some((768.0, 768.0)));

    board
}

/// Drags `tool` from `from` to `to`, then puts it down.
fn draw(board: &mut Board, tool: Tool, from: ElementPos, to: ElementPos) {
    board.set_tool(tool.clone());
    board.pointer_down(from, Modifiers::default());
    board.pointer_move(to, true, Modifiers::default());
    board.pointer_up(to);
    board.set_tool(tool);
}

/// Presses and lets go at `at` with nothing in hand, which picks out the shape there.
fn click(board: &mut Board, at: ElementPos) {
    board.pointer_down(at, Modifiers::default());
    board.pointer_up(at);
}

/// The first Escape puts the tool down and keeps the pick; the next puts the pick and placing a
/// capture point down too.
#[test]
fn escape_puts_the_tool_down_then_the_selection() {
    let mut board = board_at_minimap_size();
    let corner = ElementPos { x: 200.0, y: 200.0 };
    draw(&mut board, Tool::Rectangle { filled: false }, corner, ElementPos { x: 400.0, y: 300.0 });
    click(&mut board, corner);
    assert!(board.rotation_handle().is_some(), "the rectangle is picked out");

    board.set_tool(Tool::Line);
    board.key(BoardKey::Escape, Modifiers::default());
    assert_eq!(*board.tool(), Tool::None);
    assert!(board.rotation_handle().is_some(), "the pick outlasts the tool");

    board.set_adding(true);
    board.key(BoardKey::Escape, Modifiers::default());
    assert!(board.rotation_handle().is_none(), "the pick is put down");
    assert!(!board.adding(), "and so is placing a capture point");
}

/// Where the session has been told the reader's pointer is since the last look.
fn told_cursor(sent: &Receiver<LocalEvent>) -> Vec<Option<CursorAt>> {
    sent.try_iter()
        .filter_map(|event| match event {
            LocalEvent::CursorPosition(at) => Some(at),
            _ => None,
        })
        .collect()
}

/// The reader's pointer is told to the session once a tick, at the last place it moved to and
/// over this board, and at once when it leaves the map.
#[test]
fn the_pointer_is_told_to_the_session_once_a_tick() {
    let (_state, link, sent) = session(PeerRole::Peer);
    let mut board = board_at_minimap_size();
    board.set_collab(link);

    for x in [100.0, 200.0, 300.0] {
        board.pointer_move(ElementPos { x, y: 400.0 }, false, Modifiers::default());
    }
    assert_eq!(told_cursor(&sent), Vec::<Option<CursorAt>>::new(), "nothing is said between ticks");

    board.tick();
    board.tick();
    let over_board = CursorAt { scope: board.board_id().cursor_scope(), pos: [300.0, 400.0] };
    assert_eq!(told_cursor(&sent), [Some(over_board)], "one tick says the last place, once");

    board.pointer_left();
    assert_eq!(told_cursor(&sent), [None], "leaving is said at once");
}

/// A peer's pointer as the session holds it, over `scope`.
fn peer_cursor(scope: Option<CursorScope>) -> UserCursor {
    UserCursor { pos: Some([300.0, 400.0]), scope, ..UserCursor::new(PEER, "Peer".to_owned(), [0, 200, 255]) }
}

/// A peer's pointer is placed on the board where it is on the map once the session is followed,
/// and goes when the session ends.
#[test]
fn a_peers_pointer_is_placed_on_the_map() {
    let (state, link, _sent) = session(PeerRole::Peer);
    let mut board = board_at_minimap_size();
    board.set_collab(link);
    state.lock().cursors.push(peer_cursor(Some(board.board_id().cursor_scope())));
    assert!(board.peer_cursors().is_empty(), "nothing is shown before the session is followed");

    board.tick();
    let [cursor] = &board.peer_cursors()[..] else { panic!("one pointer is shown") };
    assert_eq!(cursor.user_id, UserId::new(PEER));
    assert_eq!(cursor.name, "Peer");
    assert_eq!(cursor.at, ElementPos { x: 300.0, y: 400.0 });
    let revision = board.revision();
    board.tick();
    assert_eq!(board.revision(), revision, "a pointer that has not moved changes nothing");
    state.lock().cursors[0].pos = Some([310.0, 400.0]);
    board.tick();
    assert_ne!(board.revision(), revision, "one that has moved does");

    board.set_collab(CollabLink::default());
    assert!(board.peer_cursors().is_empty(), "a session that ended shows no one");
}

/// A peer's pointer over another window of the session is not placed on this board.
#[test]
fn a_pointer_over_another_window_is_not_placed() {
    let (state, link, _sent) = session(PeerRole::Peer);
    let mut board = board_at_minimap_size();
    board.set_collab(link);
    let elsewhere = CursorScope::Board(board.board_id().raw().wrapping_add(1));
    state.lock().cursors.push(peer_cursor(Some(elsewhere)));

    board.tick();

    assert!(board.peer_cursors().is_empty());
}

/// A pointer from a peer that names no window is placed only while the session has one open.
#[test]
fn an_unscoped_pointer_is_placed_only_with_one_window_open() {
    let (state, link, _sent) = session(PeerRole::Peer);
    let mut board = board_at_minimap_size();
    board.set_collab(link);
    let replay = |replay_id| OpenReplay {
        replay_id,
        replay_name: String::new(),
        map_image_png: Vec::new(),
        game_version: String::new(),
        map_name: String::new(),
        display_name: String::new(),
    };
    {
        let mut held = state.lock();
        held.cursors.push(peer_cursor(None));
        held.open_replays.push(replay(1));
    }

    board.tick();
    assert_eq!(board.peer_cursors().len(), 1, "one window open: the pointer can only be over it");

    state.lock().open_replays.push(replay(2));
    board.tick();
    assert!(board.peer_cursors().is_empty(), "two open: it could be over either");
}

/// The shapes the session has been told of since the last look.
fn told_shapes(sent: &Receiver<LocalEvent>) -> Vec<Annotation> {
    sent.try_iter()
        .filter_map(|event| match event {
            LocalEvent::Annotation(LocalAnnotationEvent::Set { annotation, .. }) => Some(annotation),
            _ => None,
        })
        .collect()
}

/// A board in a session, announced, so what is drawn on it is the session's.
fn board_in_session(link: CollabLink) -> Board {
    let mut board = board_at_minimap_size();
    board.set_game_data(Some(loaded_build()));
    board.set_collab(link);
    finish_announcing(&mut board);
    assert!(board.in_session());

    board
}

/// The picked shape's ink, size and fill change on the board and reach the session, each as a
/// step that can be taken back.
#[test]
fn a_picked_shape_is_edited_through_the_session() {
    let (_state, link, sent) = session(PeerRole::Host);
    let mut board = board_in_session(link);
    let corner = ElementPos { x: 200.0, y: 200.0 };
    draw(&mut board, Tool::Rectangle { filled: false }, corner, ElementPos { x: 400.0, y: 300.0 });
    click(&mut board, corner);
    told_shapes(&sent);
    let ink = INKS[3].rgba;

    board.set_picked_color(ink);
    board.set_picked_size(ShapeSize::MapUnits(150.0));
    board.set_picked_filled(true);

    let Some(PickedShape::Outline { color, size: ShapeSize::MapUnits(size), filled }) = board.picked_shape() else {
        panic!("the rectangle is still picked: {:?}", board.picked_shape());
    };
    assert_eq!((color, filled), (ink, true));
    assert!((size - 150.0).abs() < 1e-3, "resized to {size}");
    let told = told_shapes(&sent);
    assert_eq!(told.len(), 3, "each change is told");
    let Some(Annotation::Rectangle { half_size, .. }) = told.last() else { panic!("the rectangle is told") };
    assert!((half_size[0] / half_size[1] - 2.0).abs() < 1e-3, "it keeps its shape: {half_size:?}");

    board.undo();
    assert!(matches!(board.shapes()[..], [Annotation::Rectangle { filled: false, .. }]), "the fill is taken back");
}

/// A placed ship picked out alone changes side, and the session hears of it.
#[test]
fn a_picked_ship_changes_side() {
    let (_state, link, sent) = session(PeerRole::Host);
    let mut board = board_in_session(link);
    let at = ElementPos { x: 300.0, y: 300.0 };
    let ship = Tool::Ship { species: "Destroyer".to_owned(), friendly: true, yaw: 0.0 };
    board.set_tool(ship.clone());
    click(&mut board, at);
    board.set_tool(ship);
    click(&mut board, at);
    assert_eq!(board.picked_shape(), Some(PickedShape::Ship { friendly: true }));
    told_shapes(&sent);

    board.set_picked_friendly(false);

    assert_eq!(board.picked_shape(), Some(PickedShape::Ship { friendly: false }));
    assert!(matches!(told_shapes(&sent)[..], [Annotation::Ship { friendly: false, .. }]), "the session is told");
}

/// A board with the text tool in hand, in `ink`.
fn board_writing(ink: [u8; 4]) -> Board {
    let mut board = board_at_minimap_size();
    board.set_ink(ink);
    board.set_tool(Tool::Text);

    board
}

/// A click with the text tool opens a field where it landed; Enter places the words in the ink
/// and at the height in hand, as one step to take back.
#[test]
fn a_text_is_typed_where_the_click_landed() {
    let ink = INKS[2].rgba;
    let mut board = board_writing(ink);
    board.key(BoardKey::Text("]"), Modifiers::default());
    let at = ElementPos { x: 300.0, y: 200.0 };

    click(&mut board, at);
    assert_eq!(board.writing_at(), Some(at), "the field opens at the click");
    assert_eq!(board.typed_words(), Some(""));
    assert!(!board.can_undo(), "opening the field changes nothing");

    board.set_typed_words("Push A".to_owned());
    board.place_text();

    let size = DEFAULT_TEXT_SIZE + TEXT_SIZE_STEP;
    assert_eq!(
        board.shapes(),
        vec![Annotation::Text { pos: [300.0, 200.0], text: "Push A".to_owned(), color: ink, size }]
    );
    assert_eq!(board.typed_words(), None, "the field closes");
    assert_eq!(*board.tool(), Tool::Text, "the tool stays in hand");
    board.undo();
    assert!(board.shapes().is_empty(), "one undo takes the text back");
    assert!(!board.can_undo());
}

/// Blank words place nothing and leave nothing to take back.
#[test]
fn blank_words_place_nothing() {
    let mut board = board_writing(INKS[0].rgba);
    click(&mut board, ElementPos { x: 300.0, y: 200.0 });
    board.set_typed_words("   ".to_owned());
    board.place_text();

    assert!(board.shapes().is_empty());
    assert_eq!(board.typed_words(), None);
    assert!(!board.can_undo());
}

/// A press on the map while a field is open places what was typed there and does nothing else:
/// no second field opens where the press landed.
#[test]
fn a_press_on_the_map_places_the_open_text() {
    let mut board = board_writing(INKS[0].rgba);
    click(&mut board, ElementPos { x: 300.0, y: 200.0 });
    board.set_typed_words("Hold".to_owned());

    click(&mut board, ElementPos { x: 500.0, y: 500.0 });

    assert!(matches!(&board.shapes()[..], [Annotation::Text { pos: [300.0, 200.0], text, .. }] if text == "Hold"));
    assert_eq!(board.typed_words(), None, "the press opened no field of its own");
}

/// Escape drops the text being typed and keeps the tool in hand.
#[test]
fn escape_abandons_the_text() {
    let mut board = board_writing(INKS[0].rgba);
    click(&mut board, ElementPos { x: 300.0, y: 200.0 });
    board.set_typed_words("Gone".to_owned());

    board.key(BoardKey::Escape, Modifiers::default());

    assert!(board.shapes().is_empty());
    assert_eq!(board.typed_words(), None);
    assert_eq!(*board.tool(), Tool::Text);
}

/// A press in the field itself never reaches the board, but its release bubbles to the map: it
/// keeps what was typed rather than opening a fresh field there.
#[test]
fn a_release_from_the_field_keeps_the_words() {
    let mut board = board_writing(INKS[0].rgba);
    let at = ElementPos { x: 300.0, y: 200.0 };
    click(&mut board, at);
    board.set_typed_words("Hold".to_owned());

    board.pointer_up(ElementPos { x: 310.0, y: 200.0 });

    assert_eq!(board.typed_words(), Some("Hold"));
    assert_eq!(board.writing_at(), Some(at));
}

/// The brackets step the next text's height while the text tool is in hand, within what a session
/// accepts, and leave the nib alone.
#[test]
fn the_brackets_step_the_text_size() {
    let mut board = board_writing(INKS[0].rgba);
    let nib = board.nib();
    for _ in 0..100 {
        board.key(BoardKey::Text("["), Modifiers::default());
    }
    assert_eq!(board.text_size(), MIN_TEXT_SIZE);
    board.key(BoardKey::Text("]"), Modifiers::default());
    assert_eq!(board.text_size(), MIN_TEXT_SIZE + TEXT_SIZE_STEP);
    assert_eq!(board.nib(), nib, "the nib is untouched");
}

/// Places "Push A" at `at` and picks it out with the tool put down.
fn place_and_pick_text(board: &mut Board, at: ElementPos) {
    click(board, at);
    board.set_typed_words("Push A".to_owned());
    board.place_text();
    board.set_tool(Tool::Text);
    click(board, at);
}

/// A picked text's height is held to what a session accepts, each change is one step to take
/// back, and the next text is written at the height last set.
#[test]
fn a_picked_texts_size_is_clamped_and_carried() {
    let mut board = board_writing(INKS[0].rgba);
    let at = ElementPos { x: 300.0, y: 200.0 };
    place_and_pick_text(&mut board, at);
    assert_eq!(board.picked_shape(), Some(PickedShape::Text { color: INKS[0].rgba, size: DEFAULT_TEXT_SIZE }));

    board.set_picked_text_size(1000.0);
    assert_eq!(board.picked_shape(), Some(PickedShape::Text { color: INKS[0].rgba, size: MAX_TEXT_SIZE }));
    assert_eq!(board.text_size(), MAX_TEXT_SIZE, "the next text matches");

    board.set_picked_text_size(0.0);
    assert_eq!(board.picked_shape(), Some(PickedShape::Text { color: INKS[0].rgba, size: MIN_TEXT_SIZE }));

    board.undo();
    assert!(matches!(board.shapes()[..], [Annotation::Text { size: MAX_TEXT_SIZE, .. }]), "one step back");
}

/// A picked text's words are rewritten, but not to nothing.
#[test]
fn a_picked_texts_words_refuse_blank() {
    let mut board = board_writing(INKS[0].rgba);
    place_and_pick_text(&mut board, ElementPos { x: 300.0, y: 200.0 });

    board.set_picked_words("  ");
    assert_eq!(board.picked_words().as_deref(), Some("Push A"), "blank words keep the old ones");

    board.set_picked_words(" Hold B ");
    assert_eq!(board.picked_words().as_deref(), Some("Hold B"));
    board.undo();
    assert_eq!(board.picked_words(), None, "the undo puts the pick down");
    assert!(matches!(&board.shapes()[..], [Annotation::Text { text, .. }] if text == "Push A"));
}

const LINE: Tool = Tool::Line;
const LINE_FROM: ElementPos = ElementPos { x: 100.0, y: 100.0 };
const LINE_TO: ElementPos = ElementPos { x: 300.0, y: 300.0 };
const ON_LINE: ElementPos = ElementPos { x: 200.0, y: 200.0 };

/// A session starting with a peer's board in it leaves an open board as it is: a drawn one keeps
/// its map and drawing and is shared under its own id beside the peer's, and a blank one stays
/// blank rather than turning into the peer's.
#[test]
fn an_open_board_keeps_its_drawing_when_a_session_starts() {
    let (state, link, sent) = session(PeerRole::Peer);
    share_peers_board(&state);
    let mut drawn = board_at_minimap_size();
    drawn.set_game_data(Some(loaded_build()));
    draw(&mut drawn, LINE, LINE_FROM, LINE_TO);
    let shapes = drawn.shapes();
    let map = drawn.map().cloned();

    drawn.set_collab(link.clone());
    drawn.tick();
    finish_announcing(&mut drawn);
    drawn.tick();

    assert_eq!(drawn.shapes(), shapes, "the drawing stands");
    assert_eq!(drawn.map().cloned(), map);
    assert!(!drawn.is_a_peers());
    assert_eq!(announced(&sent), [drawn.board_id().raw()]);
    let held = state.lock();
    assert_eq!(held.tactics_boards[&drawn.board_id().raw()].annotation_sync.annotations, shapes, "and is shared");
    assert!(held.tactics_boards[&PEERS_BOARD].annotation_sync.annotations.is_empty(), "not onto the peer's");
    drop(held);

    let mut blank = Board::new(Some(loaded_build()), CapLayoutDb::default());
    blank.set_collab(link);
    blank.tick();
    assert!(blank.map().is_none() && !blank.is_a_peers(), "a blank board waits for a map of its own");
}

/// A board a full session has no place for stays on this end with its drawing, says so once, and
/// is shared when a place comes free.
#[test]
fn a_board_waits_for_a_place_in_a_full_session() {
    let (state, link, sent) = session(PeerRole::Host);
    share_peers_board(&state);
    for other in 1..MAX_TACTICS_BOARDS as u64 {
        let board = state.lock().tactics_boards[&PEERS_BOARD].clone();
        state.lock().tactics_boards.insert(PEERS_BOARD + other, board);
    }
    let mut board = board_at_minimap_size();
    board.set_game_data(Some(loaded_build()));
    draw(&mut board, LINE, LINE_FROM, LINE_TO);

    board.set_collab(link);
    finish_announcing(&mut board);
    board.tick();
    assert_eq!(announced(&sent), Vec::<u64>::new(), "no peer would take it");
    assert_eq!(board.take_notices(), [BoardNotice::BoardNotShared { limit: MAX_TACTICS_BOARDS }]);
    assert_eq!(board.annotation_count(), 1, "the drawing stays here");

    state.lock().tactics_boards.remove(&PEERS_BOARD);
    board.tick();
    finish_announcing(&mut board);
    assert_eq!(announced(&sent), [board.board_id().raw()]);
    assert_eq!(state.lock().tactics_boards[&board.board_id().raw()].annotation_sync.annotations.len(), 1);
}

/// A board waiting for a place is under the session's lock as the shared ones are, or what is drawn
/// on it meanwhile would be refused once it is shared.
#[test]
fn a_board_waiting_for_a_place_obeys_the_sessions_lock() {
    let (state, link, _sent) = session(PeerRole::Peer);
    share_peers_board(&state);
    for other in 1..MAX_TACTICS_BOARDS as u64 {
        let board = state.lock().tactics_boards[&PEERS_BOARD].clone();
        state.lock().tactics_boards.insert(PEERS_BOARD + other, board);
    }
    state.lock().permissions.annotations_locked = true;
    let mut board = board_at_minimap_size();
    board.set_collab(link);
    board.tick();

    draw(&mut board, LINE, LINE_FROM, LINE_TO);

    assert_eq!(board.annotation_count(), 0);
}

/// A drag of a picked shape shows on this board as it goes and reaches the session once, when it
/// is let go, as one step to take back. A press that moves nothing tells nobody.
#[test]
fn a_drag_tells_the_session_once() {
    let (state, link, sent) = session(PeerRole::Host);
    let mut board = board_in_session(link);
    draw(&mut board, LINE, LINE_FROM, LINE_TO);
    click(&mut board, ON_LINE);
    click(&mut board, ON_LINE);
    let before = board.shapes();
    told_shapes(&sent);

    board.pointer_down(ON_LINE, Modifiers::default());
    for step in 1..=10 {
        let at = ElementPos { x: 200.0 + step as f32 * 5.0, y: 200.0 };
        board.pointer_move(at, true, Modifiers::default());
    }
    assert!(told_shapes(&sent).is_empty(), "nothing is told while the shape is held");
    board.pointer_up(ElementPos { x: 250.0, y: 200.0 });

    let told = told_shapes(&sent);
    assert!(
        matches!(told[..], [Annotation::Line { start: [150.0, 100.0], end: [350.0, 300.0], .. }]),
        "one update, at the place it was let go: {told:?}"
    );
    let id = board.board_id().raw();
    assert_eq!(state.lock().tactics_boards[&id].annotation_sync.annotations, told);
    board.undo();
    assert_eq!(board.shapes(), before, "one undo takes the whole drag back");
}

/// A shape turned by its handle turns on this board as the pointer moves, handle and all, and
/// reaches the session once.
#[test]
fn a_turn_tells_the_session_once() {
    let (_state, link, sent) = session(PeerRole::Host);
    let mut board = board_in_session(link);
    let corner = ElementPos { x: 200.0, y: 200.0 };
    draw(&mut board, Tool::Rectangle { filled: false }, corner, ElementPos { x: 400.0, y: 300.0 });
    click(&mut board, corner);
    let handle = board.rotation_handle().expect("the rectangle has a handle").handle;
    told_shapes(&sent);

    board.pointer_down(handle, Modifiers::default());
    for x in [350.0, 400.0, 500.0] {
        board.pointer_move(ElementPos { x, y: 250.0 }, true, Modifiers::default());
    }
    let turned = board.rotation_handle().expect("it is still picked").handle;
    assert_ne!(turned, handle, "the handle follows the turn");
    assert!(told_shapes(&sent).is_empty(), "nothing is told while the handle is held");
    board.pointer_up(ElementPos { x: 500.0, y: 250.0 });

    let told = told_shapes(&sent);
    let [Annotation::Rectangle { rotation, .. }] = told[..] else { panic!("one update: {told:?}") };
    assert!((rotation + std::f32::consts::FRAC_PI_2).abs() < 1e-3, "a quarter turn to the east: {rotation}");
}

/// The inks passed on a color picker show on the picked shape here, and only the one settled on
/// reaches the session, as one step to take back.
#[test]
fn a_picked_ink_tells_the_session_once() {
    let (_state, link, sent) = session(PeerRole::Host);
    let mut board = board_in_session(link);
    draw(&mut board, LINE, LINE_FROM, LINE_TO);
    click(&mut board, ON_LINE);
    let drawn_in = board.ink();
    told_shapes(&sent);

    for red in [10, 20, 30] {
        board.try_picked_color([red, 0, 0, 255]);
    }
    assert_eq!(board.picked_shape(), Some(PickedShape::Stroke { color: [30, 0, 0, 255] }), "it shows here");
    assert!(told_shapes(&sent).is_empty());
    board.keep_picked_color();

    assert!(matches!(told_shapes(&sent)[..], [Annotation::Line { color: [30, 0, 0, 255], .. }]));
    board.undo();
    assert!(matches!(board.shapes()[..], [Annotation::Line { color, .. }] if color == drawn_in));
}

/// A ping is drawn where it was dropped with nobody connected, and is gone once its ripple has
/// run out.
#[test]
fn a_ping_alone_runs_out() {
    let mut board = board_at_minimap_size();
    let at = ElementPos { x: 300.0, y: 200.0 };
    board.ping(at);
    let [ping] = &board.pings()[..] else { panic!("one ping is drawn") };
    assert_eq!((ping.at, ping.by), (at, None));
    assert!(board.needs_tick(), "the ripple has to be carried on");

    std::thread::sleep(Duration::from_secs_f32(PING_SECONDS + 0.1));
    board.tick();
    assert!(board.pings().is_empty());
    assert!(!board.needs_tick(), "and nothing is left to follow");
}

/// A click on bare map pings it. A drag does not, nor does a click that puts down what was picked.
#[test]
fn a_click_on_bare_map_pings_and_a_drag_does_not() {
    let mut board = board_at_minimap_size();
    let bare = ElementPos { x: 300.0, y: 200.0 };
    let held = Modifiers::default();
    board.pointer_down(bare, held);
    board.pointer_move(ElementPos { x: 340.0, y: 200.0 }, true, held);
    board.pointer_up(ElementPos { x: 340.0, y: 200.0 });
    assert!(board.pings().is_empty(), "a drag moves the map");

    let (from, to) = (ElementPos { x: 500.0, y: 500.0 }, ElementPos { x: 600.0, y: 600.0 });
    draw(&mut board, Tool::Rectangle { filled: false }, from, to);
    click(&mut board, from);
    assert!(board.rotation_handle().is_some() && board.pings().is_empty(), "the rectangle is picked out, not pinged");
    click(&mut board, bare);
    assert!(board.rotation_handle().is_none() && board.pings().is_empty(), "the next click puts it down");

    click(&mut board, bare);
    assert_eq!(board.pings().iter().map(|ping| ping.at).collect::<Vec<_>>(), [bare]);
}

/// A ping in a session is told to it, after the pointer that says which window it is on, and is
/// drawn on the board it was dropped on alone.
#[test]
fn a_ping_reaches_the_session_and_stays_on_its_board() {
    let (state, link, sent) = session(PeerRole::Peer);
    let mut board = board_at_minimap_size();
    let mut other = board_at_minimap_size();
    board.set_collab(link.clone());
    other.set_collab(link);

    board.ping(ElementPos { x: 300.0, y: 200.0 });

    let events: Vec<LocalEvent> = sent.try_iter().collect();
    let over_board = CursorAt { scope: board.board_id().cursor_scope(), pos: [300.0, 200.0] };
    let [LocalEvent::CursorPosition(at), LocalEvent::Ping(pos)] = events[..] else {
        panic!("the pointer, then the ping");
    };
    assert_eq!((at, pos), (Some(over_board), [300.0, 200.0]));
    board.tick();
    other.tick();
    assert_eq!(board.pings().iter().map(|ping| ping.by).collect::<Vec<_>>(), [Some(UserId::new(ME))]);
    assert!(other.pings().is_empty(), "the other board draws none");

    let past = Duration::from_secs_f32(PING_SECONDS * 2.0);
    state.lock().pings[0].time -= past;
    board.tick();
    assert!(board.pings().is_empty() && state.lock().pings.is_empty(), "shed once it has run out");
}

/// A peer's ping is drawn on the board their pointer is over and on no other, and one that had
/// already run out is not drawn.
#[test]
fn a_peers_ping_is_drawn_on_the_board_they_point_at() {
    let (state, link, _sent) = session(PeerRole::Peer);
    let mut board = board_at_minimap_size();
    let mut other = board_at_minimap_size();
    board.set_collab(link.clone());
    other.set_collab(link);
    // The user `push_ping_aged` drops as.
    let pinging = UserCursor {
        pos: Some([300.0, 400.0]),
        scope: Some(board.board_id().cursor_scope()),
        ..UserCursor::new(7, "Peer".to_owned(), [255, 0, 0])
    };
    state.lock().cursors.push(pinging);

    push_ping_aged(&state, [300.0, 400.0], Duration::from_secs(5));
    board.tick();
    assert!(board.pings().is_empty(), "its ripple has run out");

    push_ping_aged(&state, [300.0, 400.0], Duration::ZERO);
    board.tick();
    other.tick();
    let [ping] = &board.pings()[..] else { panic!("the peer's ping is drawn") };
    assert_eq!((ping.by, ping.at), (Some(UserId::new(7)), ElementPos { x: 300.0, y: 400.0 }));
    assert!(other.pings().is_empty(), "nothing on the board they are not over");
}

/// The selected capture point's letter is changed and told to the session, it stays selected
/// where the new letter sorts, and one undo puts the old letter back.
#[test]
fn a_capture_points_letter_is_changed_and_taken_back() {
    let (state, link, sent) = session(PeerRole::CoHost);
    share_peers_board(&state);
    let cap = |id, index, world_x| WireCapPoint {
        id,
        index,
        world_x,
        world_z: 0.0,
        radius: 60.0,
        team_id: -1,
        frozen: false,
    };
    {
        let mut held = state.lock();
        let board = held.tactics_boards.get_mut(&PEERS_BOARD).expect("the peer's board");
        board.tactics_map.map_info = Some(wows_minimap_renderer::MapInfo { space_size: 1000 });
        board.cap_point_sync.cap_points = vec![cap(1, 0, -200.0), cap(2, 1, 200.0)];
        board.cap_point_sync_version = 1;
    }
    let mut board = board_on_peers(link);
    board.set_element(ElementSize { width: 768.0, height: 768.0 });
    board.drawn(Some((768.0, 768.0)));
    let letters = |board: &Board| board.caps().iter().map(|cap| cap.letter().to_string()).collect::<Vec<_>>();
    // The middle of the zone lettered A, 200 units west of the map's center.
    board.context_down(ElementPos { x: 384.0 - 200.0 * 768.0 / 1000.0, y: 384.0 });
    assert_eq!(board.selected_cap().map(|cap| cap.letter()), Some(CapLetter::from_index(0)));
    sent.try_iter().for_each(drop);

    board.set_selected_letter(CapLetter::from_index(25));
    board.tick();

    assert_eq!(letters(&board), ["B", "Z"]);
    assert_eq!(board.selected_cap().map(|cap| cap.letter().to_string()).as_deref(), Some("Z"), "still selected");
    let told: Vec<(u64, u32)> = sent
        .try_iter()
        .filter_map(|event| match event {
            LocalEvent::CapPoint { event: LocalCapPointEvent::Set(cap), .. } => Some((cap.id, cap.index)),
            _ => None,
        })
        .collect();
    assert_eq!(told, [(1, 25)]);

    board.undo();
    board.tick();
    assert_eq!(letters(&board), ["A", "B"]);
}

/// The wheel turns a ship being placed, which is then placed at that bearing, and zooms the map
/// with any other tool or none.
#[test]
fn the_wheel_turns_a_ship_being_placed() {
    let mut board = board_at_minimap_size();
    let at = ElementPos { x: 300.0, y: 300.0 };
    board.set_tool(Tool::Ship { species: "Destroyer".to_owned(), friendly: true, yaw: 0.0 });

    board.wheel(100.0, at);
    assert_eq!(board.view().zoom(), 1.0, "the map stays as it is");
    click(&mut board, at);
    let [Annotation::Ship { yaw, .. }] = board.shapes()[..] else { panic!("the ship is placed") };
    assert!((yaw - 0.5).abs() < 1e-4, "a hundred pixels turn it by half a radian: {yaw}");

    board.set_tool(Tool::Line);
    board.wheel(50.0, at);
    assert!(board.view().zoom() > 1.0, "the wheel zooms with a line in hand");
}

/// A shape's button pressed again fills the shape, then empties it; any other tool's button puts
/// it down. The chord always takes up the hollow shape.
#[test]
fn a_repeated_shape_press_toggles_filled() {
    let mut board = board_at_minimap_size();
    for tool in [BoardTool::Circle, BoardTool::Rectangle, BoardTool::Triangle] {
        board.choose_tool(tool.tool());
        assert_eq!(*board.tool(), tool.tool(), "hollow at first");
        board.choose_tool(tool.tool());
        assert_ne!(*board.tool(), tool.tool(), "filled by the second press");
        assert!(board.has_tool(), "and still in hand");
        board.choose_tool(tool.tool());
        assert_eq!(*board.tool(), tool.tool(), "emptied by the third");
    }

    board.choose_tool(BoardTool::Circle.tool());
    board.choose_tool(BoardTool::Circle.tool());
    board.pointer_down(LINE_FROM, Modifiers::default());
    board.pointer_up(LINE_TO);
    assert!(matches!(board.shapes()[..], [Annotation::Circle { filled: true, .. }]), "what is drawn is filled");
    board.key(BoardKey::Text("5"), Modifiers { secondary: true, shift: false });
    assert_eq!(*board.tool(), BoardTool::Circle.tool());

    board.choose_tool(BoardTool::Line.tool());
    board.choose_tool(BoardTool::Line.tool());
    assert!(!board.has_tool());
}

/// Shift held while an arrow is drawn keeps it straight however the pointer wanders; without it
/// the arrow follows the pointer.
#[test]
fn shift_keeps_an_arrow_straight() {
    let mut board = board_at_minimap_size();
    let mut drawn = |shift: bool| {
        let held = Modifiers { secondary: false, shift };
        board.set_tool(Tool::Arrow);
        board.pointer_down(LINE_FROM, held);
        for at in [ElementPos { x: 150.0, y: 300.0 }, ElementPos { x: 250.0, y: 120.0 }, LINE_TO] {
            board.pointer_move(at, true, held);
        }
        board.pointer_up(LINE_TO);
        board.set_tool(Tool::Arrow);
        let Some(Annotation::Arrow { points, .. }) = board.shapes().pop() else { panic!("an arrow is drawn") };
        points
    };

    assert_eq!(drawn(true), [[100.0, 100.0], [300.0, 300.0]]);
    assert!(drawn(false).len() > 2);
}

/// Whether the board's next drawing is over the art a peer sent.
fn draws_peer_art(board: &mut Board) -> bool {
    board.request_redraw();
    match board.take_redraw() {
        Some(Redraw::Draw(request)) => request.art.is_some(),
        Some(Redraw::Clear) | None => false,
    }
}

/// The art a peer sends with its board is handed out to be decoded off the UI thread, and drawn
/// with once it lands; art that lands after the board has left that map is dropped.
#[test]
fn a_peers_art_is_drawn_once_decoded_unless_the_board_left_its_map() {
    let (state, link, _sent) = session(PeerRole::CoHost);
    share_peers_board(&state);
    let mut png = Vec::new();
    image::RgbImage::new(2, 2)
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .expect("the art encodes");
    state.lock().tactics_boards.get_mut(&PEERS_BOARD).expect("the peer's board").tactics_map.map_image_png = png;

    let mut board = board_on_peers(link.clone());
    let PeerArt { space, png } = board.take_peer_art().expect("the peer's art waits to be decoded");
    assert_eq!(space, "spaces/13_OC_new_dawn");
    assert!(!draws_peer_art(&mut board), "nothing is drawn over art not yet decoded");
    board.adopt_peer_art(&space, Some(decode_peer_art(&png).expect("the art decodes")));
    assert!(draws_peer_art(&mut board), "the decoded art is drawn");

    let mut left = board_on_peers(link);
    let PeerArt { space, png } = left.take_peer_art().expect("the peer's art waits to be decoded");
    left.set_map(MapChoice { map_id: Some(1), space: "spaces/01_solomon_islands".into(), label: "Solomon".into() });
    left.adopt_peer_art(&space, Some(decode_peer_art(&png).expect("the art decodes")));
    assert!(!draws_peer_art(&mut left), "art for the map the board left is not drawn");
}

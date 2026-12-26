use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use landaire_ui::Appearance;
use landaire_ui::test_support::Drawing;
use landaire_ui::test_support::HeadlessOptions;
use landaire_ui::test_support::HeadlessWindow;
use landaire_ui::test_support::WindowSize;
use wows_toolkit_services::collab::BoardId;
use wows_toolkit_services::collab::CollabState;
use wows_toolkit_services::collab::ReplayId;
use wows_toolkit_services::settings::StartupSettings;
use wows_toolkit_viewmodel::settings::ThemeChoice;
use wt_collab_client::ConnectedUser;
use wt_collab_client::OpenReplay;
use wt_collab_client::PeerRole;
use wt_collab_client::SessionCommand;
use wt_collab_client::SessionEvent;
use wt_collab_client::SessionStatus;
use wt_collab_client::TacticsBoardSessionState;
use wt_collab_client::TacticsMapInfo;
use wt_collab_client::protocol::ClientType;
use wt_collab_client::protocol::MAX_TACTICS_BOARDS;
use wt_translations::t;
use zgui::component;
use zgui::geom::DevicePx;
use zgui::reactive::prelude::GetUntracked;
use zgui::view;
use zgui::view::IntoView;
use zgui::vocab::Modifiers;
use zgui::vocab::Toggled;

use crate::shell::Shell;
use crate::shell::ShellHarnessProps;
use crate::shell::dialogs::DialogHostProps;
use crate::shell::settings::tests::test_settings;
use crate::shell::status_bar::ShellStatusBarProps;
use crate::shell::tabs::AppTab;
use crate::shell::tabs::TabKey;

/// The shell that `Bar` was built in, for the test to steer.
type Caught = Rc<Cell<Option<Shell>>>;

/// The status bar along the bottom of an otherwise empty page.
#[component]
fn Bar(caught: Caught) -> impl IntoView {
    let shell = Shell::current();
    shell.collab.begin(shell);
    caught.set(Some(shell));
    view! {
        column(style = "width: 100%; height: 100%") {
            box(style = "flex: 1")
            ShellStatusBar(shell = shell)
            DialogHost(dialogs = shell.dialogs)
        }
    }
}

fn open_with(theme: ThemeChoice, options: HeadlessOptions) -> (HeadlessWindow, Shell) {
    let caught: Caught = Rc::new(Cell::new(None));
    let inner = Rc::clone(&caught);
    let mut window = HeadlessWindow::open(options, move || {
        let caught = Rc::clone(&inner);
        view! { ShellHarness(theme = theme) { Bar(caught = caught) } }
    })
    .expect("the status bar opens headlessly");
    window.advance(Duration::from_millis(100));
    let shell = caught.get().expect("the bar is built");

    (window, shell)
}

fn open() -> (HeadlessWindow, Shell) {
    open_with(ThemeChoice::Dark, HeadlessOptions::new(WindowSize { width: 900.0, height: 700.0 }))
}

fn click(window: &mut HeadlessWindow, id: &str) {
    let found = window.by_test_id(id).unwrap_or_else(|| panic!("{id} is on screen"));
    window.click(found).expect("the element takes a click");
    window.advance(Duration::from_millis(300));
}

/// Types `token` into the token field and cuts it, which leaves it on the clipboard and the field
/// empty.
fn cut_token(window: &mut HeadlessWindow, token: &str) {
    click(window, "collab-token");
    window.type_text(token);
    window.press_character('a', Modifiers::PRIMARY);
    window.press_character('x', Modifiers::PRIMARY);
    window.advance(Duration::from_millis(100));
    assert_eq!(window.clipboard_text().as_deref(), Some(token), "the token is on the clipboard");
}

fn user(id: u64, name: &str, role: PeerRole) -> ConnectedUser {
    ConnectedUser {
        id,
        name: name.to_owned(),
        color: [200, 80, 80],
        role,
        client_type: ClientType::Desktop { toolkit_version: "0.0.0".to_owned() },
    }
}

/// A hosted session with a guest and one battle on, as the peer task would leave it.
fn host_a_session(shell: Shell) {
    shell.collab.edit_for_test(shell, |collab| {
        let mut state = collab.state.lock();
        state.status = SessionStatus::Active;
        state.role = PeerRole::Host;
        state.my_user_id = 1;
        state.token = Some("toolkit-abcdef".to_owned());
        state.connected_users = vec![user(1, "Host", PeerRole::Host), user(2, "Guest", PeerRole::Peer)];
        state.open_replays = vec![replay(7)];
    });
}

fn replay(replay_id: u64) -> OpenReplay {
    OpenReplay {
        replay_id,
        replay_name: "20260101_000000_PASC020-Des-Moines_16_OC_bees_to_honey".to_owned(),
        map_image_png: Vec::new(),
        game_version: "15.0".to_owned(),
        map_name: "16_OC_bees_to_honey".to_owned(),
        display_name: "Sleeping Giant".to_owned(),
    }
}

/// The session of [`host_a_session`] as its guest sees it, with nothing on yet.
fn join_a_session(shell: Shell) {
    shell.collab.edit_for_test(shell, |collab| drop(collab.start_for_test()));
    host_a_session(shell);
    shell.collab.edit_for_test(shell, |collab| {
        let mut state = collab.state.lock();
        state.role = PeerRole::Peer;
        state.my_user_id = 2;
        state.token = None;
        state.open_replays.clear();
    });
}

fn decline_auto_open(shell: Shell, declined: bool) {
    let settings = StartupSettings { disable_auto_open_session_windows: declined, ..test_settings() };
    shell.services().settings.adopt_unsaved(settings);
}

/// The host opens `replay_id`, as the peer task passes it on.
fn host_opens(shell: Shell, replay_id: u64) {
    shell.collab.peek(|collab| {
        let opened = replay(replay_id);
        let mut state = collab.state.lock();
        if !state.open_replays.iter().any(|open| open.replay_id == replay_id) {
            state.open_replays.push(opened.clone());
        }
        drop(state);
        collab.raise_for_test(SessionEvent::ReplayOpened {
            replay_id,
            replay_name: opened.replay_name,
            map_image_png: opened.map_image_png,
            game_version: opened.game_version,
            map_name: opened.map_name,
            display_name: opened.display_name,
        });
    });
}

/// User `owner_user_id` puts board `board_id` in the session, as the peer task passes it on.
fn board_opens(shell: Shell, board_id: u64, owner_user_id: u64) {
    shell.collab.peek(|collab| {
        let mut state = collab.state.lock();
        let tactics_map = TacticsMapInfo {
            map_name: "16_OC_bees_to_honey".to_owned(),
            display_name: "Sleeping Giant".to_owned(),
            ..TacticsMapInfo::default()
        };
        let board = TacticsBoardSessionState { owner_user_id, tactics_map, ..TacticsBoardSessionState::default() };
        state.tactics_boards.insert(board_id, board);
        state.wake();
    });
}

/// A host opens window `window_id` for everyone, as the peer task passes it on.
fn opened_for_everyone(shell: Shell, window_id: u64) {
    shell.collab.peek(|collab| {
        let mut state = collab.state.lock();
        state.force_open_window_ids.insert(window_id);
        state.wake();
    });
}

/// The replays asked to be watched since the last look.
fn watched(window: &mut HeadlessWindow, shell: Shell) -> Vec<u64> {
    window.advance(Duration::from_millis(100));
    shell.collab.take_watch_requests().into_iter().map(|shared| shared.replay_id).collect()
}

/// The session belongs to the replays workspace it was started from, so its control is on the
/// bar there and nowhere else.
#[test]
fn the_session_control_is_on_the_replay_tab_only() {
    let (mut window, shell) = open();
    assert!(window.by_test_id("collab-session-toggle").is_some(), "the session control is on the bar");

    shell.select(TabKey::App(AppTab::Stats));
    window.advance(Duration::from_millis(100));
    assert!(window.by_test_id("collab-session-toggle").is_none(), "no session control away from the replays");

    shell.select(TabKey::App(AppTab::ReplayInspector));
    window.advance(Duration::from_millis(100));
    assert!(window.by_test_id("collab-session-toggle").is_some(), "and back with them");
}

/// With no session the popover offers a name and the two ways to start one, and starts neither
/// until a name is given: every peer reads that name.
#[test]
fn the_session_popover_starts_nothing_without_a_display_name() {
    let (mut window, shell) = open();
    click(&mut window, "collab-session-toggle");

    assert!(window.by_test_id("collab-display-name").is_some(), "a name is asked for first");
    assert!(window.by_test_id("collab-token").is_some());
    click(&mut window, "collab-host");
    click(&mut window, "collab-join");

    assert!(window.by_test_id("notice-address").is_none(), "nothing is asked without a name");
    assert!(!shell.collab.is_active(), "nothing started without a name to start it under");
}

/// Hosting tells every peer where this machine is, which the reader is asked about first. Carrying
/// on with no runtime to run a session on says so under the controls.
#[test]
fn hosting_asks_about_the_address_first() {
    let (mut window, shell) = open();
    click(&mut window, "collab-session-toggle");
    click(&mut window, "collab-display-name");
    window.type_text("Reader");
    window.advance(Duration::from_millis(100));

    click(&mut window, "collab-host");
    assert!(window.by_test_id("notice-address").is_some(), "the address notice comes first");
    assert!(!shell.collab.is_active());

    click(&mut window, "notice-continue");
    assert!(window.by_test_id("notice-address").is_none());
    assert!(!shell.collab.is_active(), "the harness has no runtime to run a session on");
    // A press on the notice is outside the popover, which may have closed under it.
    if window.by_test_id("collab-session-body").is_none() {
        click(&mut window, "collab-session-toggle");
    }
    assert!(window.by_test_id("collab-failure").is_some(), "the failure is said under the controls");
}

/// With an empty token field, joining reads the clipboard and reports when it is empty or invalid;
/// a valid clipboard token proceeds to the address notice, and a typed token wins over clipboard.
#[test]
fn joining_reads_the_clipboard_when_empty_and_prefers_a_typed_token() {
    // Canonical Ed25519 basepoint encoded with `encode_token`.
    const VALID_TOKEN: &str = "toolkit-eNqLSMMPANDADLM";

    let (mut window, _shell) = open();
    click(&mut window, "collab-session-toggle");
    click(&mut window, "collab-display-name");
    window.type_text("Reader");
    window.advance(Duration::from_millis(100));

    // Empty token box + empty clipboard -> clipboard empty failure, no address notice.
    click(&mut window, "collab-join");
    assert!(window.by_test_id("notice-address").is_none(), "empty clipboard does not open the address notice");
    let shown = window.texts_by_class("wt-collab__error").concat();
    assert!(shown.contains(t!("ui-collab-clipboard_empty").as_ref()), "got {shown:?}");

    // Empty token box + malformed token on clipboard -> rejected before address notice.
    cut_token(&mut window, "toolkit-not-valid!!!");
    assert_eq!(window.clipboard_text().as_deref(), Some("toolkit-not-valid!!!"));
    click(&mut window, "collab-join");
    assert!(window.by_test_id("notice-address").is_none(), "invalid clipboard token does not open the address notice");
    let shown = window.texts_by_class("wt-collab__error").concat();
    assert!(!shown.contains(t!("ui-collab-clipboard_empty").as_ref()), "the token was read: {shown:?}");

    // Empty token box + valid token on clipboard -> opens address notice.
    cut_token(&mut window, VALID_TOKEN);
    click(&mut window, "collab-join");
    let shown = window.texts_by_class("wt-collab__error").concat();
    assert!(window.by_test_id("notice-address").is_some(), "a valid token opens the address notice: {shown:?}");
    click(&mut window, "notice-cancel");

    // Typed token wins over the valid token sitting on the clipboard.
    if window.by_test_id("collab-session-body").is_none() {
        click(&mut window, "collab-session-toggle");
    }
    click(&mut window, "collab-token");
    window.type_text("toolkit-bad-typed");
    window.advance(Duration::from_millis(100));
    click(&mut window, "collab-join");
    assert!(window.by_test_id("notice-address").is_none(), "typed invalid token overrides valid clipboard");
    assert!(window.by_test_id("collab-failure").is_some());
}

/// A host sees the token masked, the board, the battle on, who is in, and the locks; a guest can
/// be raised, the host cannot. The battle is the host's own, which it has open already.
#[test]
fn a_hosted_session_shows_its_token_roster_and_locks() {
    let (mut window, shell) = open();
    host_a_session(shell);
    click(&mut window, "collab-session-toggle");

    assert!(window.by_test_id("collab-leave").is_some());
    let token = window.by_test_id("collab-token-shown").expect("the token is shown");
    let masked = window.a11y(token).and_then(|state| state.label).unwrap_or_default();
    assert!(!masked.contains("toolkit"), "the token starts masked, not {masked:?}");
    assert!(window.by_test_id("collab-copy-token").is_some());
    assert!(window.by_test_id("collab-copy-web-link").is_some());
    assert!(window.by_test_id("collab-tactics-board").is_some());
    assert!(window.by_test_id("collab-shared-7").is_some(), "the battle on is listed");
    assert!(window.by_test_id("collab-open-shared-7").is_none(), "it is open here already");
    assert!(window.by_test_id("collab-open-for-everyone-7").is_some(), "a host may open it for everyone");
    assert!(window.by_test_id("collab-promote-0").is_none(), "the host is not raised");
    assert!(window.by_test_id("collab-promote-1").is_some(), "a guest can be");
    assert!(window.by_test_id("collab-lock-annotations").is_some());
    assert!(window.by_test_id("collab-reset-overrides").is_some());

    click(&mut window, "collab-leave");
    assert!(window.by_test_id("collab-session-body").is_some(), "the popover stays open");
    assert!(window.by_test_id("collab-host").is_some(), "leaving returns to the start");
}

/// A guest steers nothing: no locks, no raising, no opening for everyone.
#[test]
fn a_guest_steers_nothing() {
    let (mut window, shell) = open();
    host_a_session(shell);
    shell.collab.edit_for_test(shell, |collab| {
        let mut state = collab.state.lock();
        state.role = PeerRole::Peer;
        state.my_user_id = 2;
        state.token = None;
    });
    click(&mut window, "collab-session-toggle");

    assert!(window.by_test_id("collab-leave").is_some());
    assert!(window.by_test_id("collab-copy-token").is_none(), "a guest has no token to hand out");
    assert!(window.by_test_id("collab-open-shared-7").is_some(), "a guest can watch");
    assert!(window.by_test_id("collab-open-for-everyone-7").is_none());
    assert!(window.by_test_id("collab-promote-0").is_none());
    assert!(window.by_test_id("collab-lock-annotations").is_none());

    click(&mut window, "collab-open-shared-7");
    assert_eq!(watched(&mut window, shell), [7], "open asks the replays tab");
}

/// The replay the host has open as a guest joins opens there by itself, once: the host both lists
/// it in the handshake and announces it afterwards.
#[test]
fn joining_opens_the_replay_the_host_has_open_once() {
    let (mut window, shell) = open();
    join_a_session(shell);

    shell.collab.peek(|collab| {
        collab.raise_for_test(SessionEvent::SessionInfoReceived { open_replays: vec![replay(7)] });
        collab.raise_for_test(SessionEvent::Started);
    });
    host_opens(shell, 7);
    assert_eq!(watched(&mut window, shell), [7]);

    host_opens(shell, 7);
    assert!(watched(&mut window, shell).is_empty(), "announced again, it is not opened again");
}

/// The reader's setting stops windows opening by themselves, and one it stopped does not open when
/// it is turned back. What a host opens for everyone opens whatever it says.
#[test]
fn the_setting_stops_only_what_opens_by_itself() {
    let (mut window, shell) = open();
    decline_auto_open(shell, true);
    join_a_session(shell);

    host_opens(shell, 7);
    board_opens(shell, 42, 1);
    assert!(watched(&mut window, shell).is_empty(), "the replay stays closed");
    assert!(!shell.tactics.shows_board(BoardId::new(42)), "and so does the board");

    decline_auto_open(shell, false);
    opened_for_everyone(shell, 999);
    assert!(watched(&mut window, shell).is_empty(), "a window the session does not list opens nothing");
    assert!(!shell.tactics.shows_board(BoardId::new(42)), "the board declined stays closed");

    decline_auto_open(shell, true);
    opened_for_everyone(shell, 7);
    opened_for_everyone(shell, 42);
    assert_eq!(watched(&mut window, shell), [7], "the replay opens for everyone");
    assert!(shell.tactics.shows_board(BoardId::new(42)), "and so does the board");
}

/// The host does not watch its own replay, even as it opens it for everyone.
#[test]
fn a_host_does_not_watch_its_own_replay() {
    let (mut window, shell) = open();
    shell.collab.edit_for_test(shell, |collab| drop(collab.start_for_test()));
    host_a_session(shell);

    opened_for_everyone(shell, 7);

    assert!(watched(&mut window, shell).is_empty());
}

/// Two replays are watched at once. A third closes the first, which stays listed to be opened
/// again by hand.
#[test]
fn a_third_replay_closes_the_oldest_watch() {
    let (mut window, shell) = open();
    join_a_session(shell);

    for replay_id in [7, 8] {
        host_opens(shell, replay_id);
    }
    assert_eq!(watched(&mut window, shell), [7, 8]);
    host_opens(shell, 9);
    assert_eq!(watched(&mut window, shell), [9]);
    assert_eq!(shell.collab.shared_replay_ids(), [8, 9], "the first watch is to close");

    click(&mut window, "collab-session-toggle");
    click(&mut window, "collab-open-shared-7");
    assert_eq!(shell.collab.shared_replay_ids(), [7, 8, 9], "a watch asked for closes nothing");
}

/// A host that opens replays faster than anyone could watch them is left, and the reader is told
/// why.
#[test]
fn a_host_opening_replays_in_a_burst_is_left() {
    let (mut window, shell) = open();
    join_a_session(shell);

    for replay_id in 1..=4 {
        host_opens(shell, replay_id);
    }
    window.advance(Duration::from_millis(100));
    assert!(shell.collab.is_active(), "four are put up with");

    host_opens(shell, 5);
    assert!(watched(&mut window, shell).is_empty(), "nothing opens from a session that was left");
    assert!(!shell.collab.is_active(), "the fifth ends it");

    click(&mut window, "collab-session-toggle");
    let shown = window.texts_by_class("wt-collab__error").concat();
    assert!(shown.contains(t!("ui-messages-replay_spam_protection").as_ref()), "got {shown:?}");
}

/// The count leaves the reader out, and each participant has a dot in the color of their pointer.
#[test]
fn participants_are_counted_without_the_reader_and_marked_with_their_color() {
    let (mut window, shell) = open();
    host_a_session(shell);
    click(&mut window, "collab-session-toggle");

    let shown = window.texts_by_class("wt-collab__hint").concat();
    assert!(shown.contains(t!("ui-collab-connected_count", count = 1).as_ref()), "one guest: {shown:?}");
    for index in 0..2 {
        assert!(window.by_test_id(&format!("collab-peer-color-{index}")).is_some());
    }
}

/// A board a host puts in the session opens here. The reader's own does not, nor one of a peer who
/// steers nothing.
#[test]
fn a_hosts_board_opens_by_itself() {
    let (mut window, shell) = open();
    join_a_session(shell);
    shell.collab.edit_for_test(shell, |collab| {
        collab.state.lock().connected_users.push(user(3, "Third", PeerRole::Peer));
    });

    for (board_id, owner) in [(41, 1), (42, 2), (43, 3)] {
        board_opens(shell, board_id, owner);
    }
    window.advance(Duration::from_millis(100));

    let shows = |board_id: u64| shell.tactics.shows_board(BoardId::new(board_id));
    assert!(shows(41), "the host's");
    assert!(!shows(42), "the reader's own");
    assert!(!shows(43), "another guest's");
}

/// A host's board that finds every board window taken opens once one of them closes, with nothing
/// arriving from the session meanwhile.
#[test]
fn a_hosts_board_opens_when_a_window_closes() {
    let (mut window, shell) = open();
    join_a_session(shell);
    for _ in 0..MAX_TACTICS_BOARDS {
        shell.tactics.open();
    }
    board_opens(shell, 41, 1);
    window.advance(Duration::from_millis(100));
    assert!(!shell.tactics.shows_board(BoardId::new(41)), "there is no room for it");

    shell.tactics.close_one_for_test();
    window.advance(Duration::from_millis(100));
    assert!(shell.tactics.shows_board(BoardId::new(41)));
}

/// The session's boards are listed beside its replays, each with a way to open it until it is.
#[test]
fn a_board_is_listed_and_opened() {
    let (mut window, shell) = open();
    decline_auto_open(shell, true);
    join_a_session(shell);
    board_opens(shell, 42, 1);
    window.advance(Duration::from_millis(100));
    click(&mut window, "collab-session-toggle");

    let row = window.by_test_id("collab-board-42").expect("the board is listed with no replay on");
    let label = window.a11y(row).and_then(|state| state.label);
    assert_eq!(label.as_deref(), Some("Sleeping Giant"), "by its map");
    assert!(window.by_test_id("collab-open-board-for-everyone-42").is_none(), "a guest opens it for no one else");

    click(&mut window, "collab-open-board-42");
    assert!(shell.tactics.shows_board(BoardId::new(42)));
    // The board's window opening may have closed the popover under it.
    if window.by_test_id("collab-session-body").is_none() {
        click(&mut window, "collab-session-toggle");
    }
    assert!(window.by_test_id("collab-board-42").is_some(), "still listed");
    assert!(window.by_test_id("collab-open-board-42").is_none(), "an open board is not offered again");

    shell.collab.edit_for_test(shell, |collab| collab.state.lock().role = PeerRole::CoHost);
    window.advance(Duration::from_millis(100));
    assert!(window.by_test_id("collab-open-board-for-everyone-42").is_some(), "a co-host opens it for everyone");
}

/// A replay with a viewport up here is not offered again until that closes.
#[test]
fn a_watched_replay_is_not_offered_again() {
    let (mut window, shell) = open();
    join_a_session(shell);
    host_opens(shell, 7);
    window.advance(Duration::from_millis(100));
    click(&mut window, "collab-session-toggle");
    assert!(window.by_test_id("collab-open-shared-7").is_some());

    let link = shell.collab.link().get_untracked();
    let _frames = link.watch_window(ReplayId::from_raw(7), || {});
    window.advance(Duration::from_millis(100));
    assert!(window.by_test_id("collab-shared-7").is_some(), "still listed");
    assert!(window.by_test_id("collab-open-shared-7").is_none(), "but not offered");

    link.stop_watching(ReplayId::from_raw(7));
    window.advance(Duration::from_millis(100));
    assert!(window.by_test_id("collab-open-shared-7").is_some(), "offered once its viewport has closed");
}

/// A lock the reader sets shows once the peer task has taken it up, on the task's wake alone.
#[test]
fn a_lock_shows_as_the_session_takes_it_up() {
    let (mut window, shell) = open();
    let mut asked = None;
    shell.collab.edit_for_test(shell, |collab| asked = Some(collab.start_answered_for_test()));
    let asked = asked.expect("a session is running");
    host_a_session(shell);
    click(&mut window, "collab-session-toggle");
    let locked = |window: &mut HeadlessWindow| {
        let lock = window.by_test_id("collab-lock-annotations").expect("the lock is on screen");
        window.a11y(lock).and_then(|state| state.checked)
    };

    click(&mut window, "collab-lock-annotations");
    let Ok(SessionCommand::SetPermissions(permissions)) = asked.try_recv() else {
        panic!("the session is asked for the lock");
    };
    assert!(permissions.annotations_locked);
    assert_eq!(locked(&mut window), Some(Toggled::False), "the session has not taken it up");

    shell.collab.peek(|collab| {
        let mut state = collab.state.lock();
        state.permissions = permissions;
        state.wake();
    });
    window.advance(Duration::from_millis(100));
    assert_eq!(locked(&mut window), Some(Toggled::True));
}

/// Raising this end to co-host hands every viewport a link that broadcasts, but leaves the tactics
/// board on the link it was handed as the session started: a board handed a link announces itself
/// as this reader's, which would take over a peer's board.
#[test]
fn a_promotion_hands_the_tactics_board_no_new_link() {
    let (_window, shell) = open();
    shell.collab.edit_for_test(shell, |collab| {
        drop(collab.start_for_test());
        let mut state = collab.state.lock();
        state.role = PeerRole::Peer;
        state.my_user_id = 2;
    });
    let board_link = || shell.tactics.session_for_test().get_untracked().expect("the board was handed the session");
    assert!(!board_link().broadcasts_frames(), "a reader has nothing to broadcast");

    shell.collab.edit_for_test(shell, |collab| collab.state.lock().role = PeerRole::CoHost);
    assert!(shell.collab.link().get_untracked().broadcasts_frames(), "a viewport is handed a link that broadcasts");
    assert!(!board_link().broadcasts_frames(), "the board keeps the link the session started with");

    shell.collab.edit_for_test(shell, CollabState::leave);
    assert!(shell.tactics.session_for_test().get_untracked().is_none(), "the session ending reaches the board");
}

/// The popover opens above its button: the button is on the bar at the bottom of the window.
#[test]
fn the_session_popover_opens_above_the_status_bar() {
    let (mut window, _shell) = open();
    click(&mut window, "collab-session-toggle");

    let toggle = window.by_test_id("collab-session-toggle").and_then(|found| window.bounds(found)).expect("a toggle");
    let body = window.by_test_id("collab-session-body").and_then(|found| window.bounds(found)).expect("a popover");
    assert!(body.bottom() <= toggle.top(), "the popover {body:?} is above its button {toggle:?}");
    assert!(body.top() >= DevicePx(0.0) && body.left() >= DevicePx(0.0), "the popover {body:?} is inside the window");
}

/// Draws the popover with no session and with a hosted one, in both palettes, for review.
#[test]
#[ignore = "draws on the graphics device; run by hand to review the popover"]
fn the_session_popover_renders_in_dark_and_light() {
    for (theme, appearance, name) in
        [(ThemeChoice::Dark, Appearance::Dark, "dark"), (ThemeChoice::Light, Appearance::Light, "light")]
    {
        let options = HeadlessOptions {
            drawing: Drawing::Device,
            desktop: Some(appearance),
            ..HeadlessOptions::new(WindowSize { width: 900.0, height: 700.0 })
        };
        let (mut window, shell) = open_with(theme, options);
        click(&mut window, "collab-session-toggle");
        let idle = crate::interaction_tests::save_shot(&mut window, &format!("collab_idle_{name}"));

        click(&mut window, "collab-session-toggle");
        host_a_session(shell);
        click(&mut window, "collab-session-toggle");
        let hosted = crate::interaction_tests::save_shot(&mut window, &format!("collab_hosted_{name}"));
        eprintln!("{} {}", idle.display(), hosted.display());
    }
}

//! The tactics boards, each in a window of its own.
//!
//! Windows rather than tabs: a board is drawn beside the battle it
//! is about, not instead of it. [`TacticsHost`] is what the main window holds of them: the open
//! windows, the capture layouts a board starts from, the walk of the replays that finds more, and
//! the collab session the boards join. A board itself is
//! `wows_toolkit_replay_data::tactics::board::Board`.
//!
//! A board open when a session starts stays as it is and is announced to the session under its own
//! id. A peer's board is only ever shown in a window opened for it, or in one left blank by a
//! peer's board that closed.

mod map;
mod model;
mod scan;
#[cfg(test)]
pub(crate) mod tests;
mod toolbar;

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::sync::atomic::Ordering;

use wows_replay_insights::cap_layout::CapLayoutDb;
use wows_toolkit_config::WindowKind;
use wows_toolkit_config::WindowSettings;
use wows_toolkit_replay_data::tactics::ScanProgress;
use wows_toolkit_replay_data::tactics::board::Board;
use wows_toolkit_services::collab::BoardId;
use wows_toolkit_services::collab::CollabLink;
use wows_toolkit_services::collab::SessionBoard;
use wt_collab_client::protocol::MAX_TACTICS_BOARDS;
use wt_translations::t;
use zgui::component;
use zgui::css;
use zgui::prelude::WindowHandle;
use zgui::prelude::try_use_window;
use zgui::reactive::LocalStorage;
use zgui::reactive::Memo;
use zgui::reactive::Owner;
use zgui::reactive::RenderEffect;
use zgui::reactive::RwSignal;
use zgui::reactive::StoredValue;
use zgui::reactive::UnsyncCallback;
use zgui::reactive::on_cleanup_local;
use zgui::reactive::prelude::Get;
use zgui::reactive::prelude::GetUntracked;
use zgui::reactive::prelude::GetValue;
use zgui::reactive::prelude::Set;
use zgui::reactive::prelude::SetValue;
use zgui::reactive::prelude::Update;
use zgui::reactive::prelude::UpdateValue;
use zgui::reactive::prelude::With;
use zgui::reactive::prelude::WithUntracked;
use zgui::reactive::prelude::WithValue;
use zgui::task::spawn_local;
use zgui::view;
use zgui::view::AnyView;
use zgui::view::IntervalHandle;
use zgui::view::IntoView;
use zgui::view::NodeRef;
use zgui::view::ShowProps;
use zgui::view::Timers;
use zgui::view::install_stylesheet;

use crate::services::GameDataState;
use crate::services::Services;
use crate::window_shell::RememberGeometryProps;
use crate::window_shell::secondary_window_options;
use crate::windows::tactics::map::BoardMapProps;
use crate::windows::tactics::model::BoardModel;
use crate::windows::tactics::model::COLLAB_TICK;
use crate::windows::tactics::toolbar::BoardToolbarProps;

/// Where a board's window opens when nothing was remembered, and the smallest it may be made.
const DEFAULT_SIZE: (f32, f32) = (1200.0, 800.0);
const MIN_SIZE: (f32, f32) = (640.0, 480.0);

/// What the main window holds of the tactics boards. A `Copy` handle.
#[derive(Clone, Copy)]
pub struct TacticsHost {
    /// The board windows open, the one last used at the end.
    windows: RwSignal<Vec<BoardWindow>, LocalStorage>,
    next_key: StoredValue<u64>,
    /// The main window's scope, which windows are opened from and the walk of the replays runs
    /// under. A board can be asked for from a timer or a board's own window, which have neither.
    owner: StoredValue<Option<Owner>, LocalStorage>,
    /// How far the walk of the replays has got. `None` with none running.
    scan: RwSignal<Option<ScanProgress>, LocalStorage>,
    /// Stops the walk running, once set.
    scan_cancelled: StoredValue<Arc<AtomicBool>>,
    /// The capture-point layouts a board picks its modes from, read from the store both apps
    /// write. Empty until the read lands, and empty on a machine that has never indexed a replay,
    /// which is a board with maps and no modes rather than no board.
    layouts: StoredValue<CapLayoutDb, LocalStorage>,
    /// Counts changes of the layouts, which every open board follows.
    layouts_read: RwSignal<u64, LocalStorage>,
    layouts_requested: StoredValue<bool>,
    /// What the database remembers of a board's window, kept in step with the first one open.
    remembered: StoredValue<Option<WindowSettings>>,
    /// The session the boards are windows of. `None` outside one.
    session: RwSignal<Option<CollabLink>, LocalStorage>,
}

/// Which board window, among those opened since the app started.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WindowKey(u64);

/// How many steps down and to the right of the remembered place a window opens, so boards opened
/// together do not cover each other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct CascadeStep(u8);

impl CascadeStep {
    const FIRST: Self = Self(0);
    const OFFSET: f32 = 32.0;

    /// The first step no window in `open` stands at.
    fn free(open: &[BoardWindow]) -> Self {
        let mut step = Self::FIRST;
        while open.iter().any(|window| window.seat.step == step) {
            step.0 += 1;
        }
        step
    }

    /// Where a window at this step opens, given what is remembered of the first one.
    fn place(self, remembered: Option<WindowSettings>) -> Option<WindowSettings> {
        if self == Self::FIRST {
            return remembered;
        }
        let by = f32::from(self.0) * Self::OFFSET;
        remembered.map(|first| WindowSettings {
            outer_position_points: first.outer_position_points.map(|[x, y]| [x + by, y + by]),
            // Windows that fill the screen cover each other wherever they were asked to stand.
            maximized: false,
            fullscreen: false,
            ..first
        })
    }
}

/// A window's place among the host's.
#[derive(Clone, Copy)]
pub struct Seat {
    host: TacticsHost,
    key: WindowKey,
    step: CascadeStep,
}

/// What a window opens on.
#[derive(Clone)]
enum BoardStart {
    /// A board of this reader's own, with no map chosen.
    Blank,
    /// A board the session holds.
    Following(SessionBoard),
}

/// One board window.
struct BoardWindow {
    seat: Seat,
    /// `None` for a board a test places in a window of its own.
    window: Option<WindowHandle>,
    /// The board shown. `None` for a new one until its window is built.
    shows: Option<BoardId>,
    /// `None` until the window is built.
    model: Option<BoardModel>,
}

impl TacticsHost {
    pub fn new() -> Self {
        Self {
            windows: RwSignal::new_local(Vec::new()),
            next_key: StoredValue::new(0),
            owner: StoredValue::new_local(Owner::current()),
            scan: RwSignal::new_local(None),
            scan_cancelled: StoredValue::new(Arc::new(AtomicBool::new(false))),
            layouts: StoredValue::new_local(CapLayoutDb::default()),
            layouts_read: RwSignal::new_local(0),
            layouts_requested: StoredValue::new(false),
            remembered: StoredValue::new(None),
            session: RwSignal::new_local(None),
        }
    }

    /// Opens a new board. With as many open as there may be, brings the one last used forward
    /// instead.
    pub fn open(self) {
        if !self.is_full() {
            self.open_window(BoardStart::Blank);
            return;
        }
        if let Some(last) = self.windows.with_untracked(|windows| windows.last().map(|window| window.seat.key)) {
            self.bring_forward(last);
        }
    }

    /// Shows the session's board `board`: in the window already showing it, which comes forward,
    /// or in one left blank by a peer's board that closed, or in a new one. Nothing when the
    /// session has no such board, or when it needs a new window and no more may be open.
    pub fn open_session_board(self, board: BoardId) {
        let showing = self.windows.with_untracked(|windows| {
            windows.iter().find(|window| window.shows == Some(board)).map(|window| window.seat.key)
        });
        if let Some(showing) = showing {
            self.bring_forward(showing);
            return;
        }

        let Some(link) = self.session.get_untracked() else { return };
        let Some(shared) = link.session_boards().into_iter().find(|shared| shared.board_id == board) else { return };
        let vacated = self.windows.with_untracked(|windows| {
            windows.iter().filter_map(|window| window.model).find(|model| model.with_untracked(Board::is_vacated))
        });
        if let Some(model) = vacated {
            model.update(|board| board.follow_board(&link, shared));
            self.bring_forward(model.key());
            return;
        }
        if !self.is_full() {
            self.open_window(BoardStart::Following(shared));
        }
    }

    /// Whether a window here shows the session's board `board`.
    pub fn shows_board(self, board: BoardId) -> bool {
        self.windows.with(|windows| windows.iter().any(|window| window.shows == Some(board)))
    }

    fn is_full(self) -> bool {
        self.windows.with_untracked(Vec::len) >= MAX_TACTICS_BOARDS
    }

    /// Whether another board window may open. Reactive.
    pub fn has_room(self) -> bool {
        self.windows.with(Vec::len) < MAX_TACTICS_BOARDS
    }

    /// A place for another window.
    fn seat(self) -> Seat {
        let key = WindowKey(self.next_key.get_value());
        self.next_key.update_value(|next| *next += 1);
        Seat { host: self, key, step: self.windows.with_untracked(|windows| CascadeStep::free(windows)) }
    }

    fn open_window(self, start: BoardStart) {
        let seat = self.seat();
        let shows = match &start {
            BoardStart::Blank => None,
            BoardStart::Following(shared) => Some(shared.board_id),
        };
        let options = secondary_window_options(
            t!("ui-windows-tactics_board").into_owned(),
            seat.step.place(self.remembered.get_value()),
            DEFAULT_SIZE,
        )
        .with_min_size(MIN_SIZE.0, MIN_SIZE.1);
        let window = self.in_main_window(|| {
            crate::windows::open(options, move || view! { TacticsWindow(seat = seat, start = start.clone()) })
        });
        // Held before the window is built, so a board asked for twice at once is opened once.
        self.windows.update(|windows| {
            windows.push(BoardWindow { seat, window: Some(window), shows, model: None });
        });
    }

    fn bring_forward(self, key: WindowKey) {
        self.note_used(key);
        let window = self.windows.with_untracked(|windows| {
            windows.iter().find(|window| window.seat.key == key).and_then(|window| window.window.clone())
        });
        if let Some(window) = window {
            window.focus();
        }
    }

    /// Runs `work` in the main window's scope.
    fn in_main_window<R>(self, work: impl FnOnce() -> R) -> R {
        match self.owner.get_value() {
            Some(owner) => owner.with(work),
            None => work(),
        }
    }

    /// Takes the board built in `seat`.
    fn note_built(self, seat: Seat, model: BoardModel) {
        let shows = Some(model.with_untracked(Board::board_id));
        self.windows.try_update(|windows| match windows.iter_mut().find(|window| window.seat.key == seat.key) {
            Some(window) => {
                window.shows = shows;
                window.model = Some(model);
            }
            None => {
                windows.push(BoardWindow { seat, window: try_use_window(), shows, model: Some(model) });
            }
        });
    }

    /// Notes that the window `key` is used, which puts it last in line to make way for another.
    fn note_used(self, key: WindowKey) {
        self.windows.try_maybe_update(|windows| {
            let at = windows.iter().position(|window| window.seat.key == key).filter(|at| at + 1 < windows.len());
            if let Some(at) = at {
                let used = windows.remove(at);
                windows.push(used);
            }
            (at.is_some(), ())
        });
    }

    /// Notes which board the window `key` shows: a board leaving a session, or set on another map
    /// than a peer's, goes by another id.
    fn note_board(self, key: WindowKey, shows: BoardId) {
        self.windows.try_maybe_update(|windows| {
            let changed = windows.iter_mut().find(|window| window.seat.key == key && window.shows != Some(shows));
            let moved = changed.is_some();
            if let Some(window) = changed {
                window.shows = Some(shows);
            }
            (moved, ())
        });
    }

    /// Forgets the window `key`, which has closed. The walk of the replays stops with the last.
    fn note_closed(self, key: WindowKey) {
        let left = self.windows.try_update(|windows| {
            windows.retain(|window| window.seat.key != key);
            windows.len()
        });
        if left == Some(0) {
            self.scan_cancelled.with_value(|cancelled| cancelled.store(true, Ordering::Relaxed));
        }
    }

    /// Forgets the board window opened first, as one closing does.
    #[cfg(test)]
    pub(crate) fn close_one_for_test(self) {
        let first = self.windows.with_untracked(|windows| windows.first().map(|window| window.seat.key));
        self.note_closed(first.expect("a board window is open"));
    }

    /// Hands every open board its end of a session, and a board opened later starts in it. `None`
    /// ends the session for the boards, which keep what was drawn.
    pub fn share_session(self, link: Option<CollabLink>) {
        self.session.set(link);
    }

    /// The session handed to the board, for a test to follow.
    #[cfg(test)]
    pub(crate) fn session_for_test(self) -> RwSignal<Option<CollabLink>, LocalStorage> {
        self.session
    }

    /// Takes the layouts every board starts from, and hands them to the boards open.
    fn adopt_layouts(self, found: CapLayoutDb) {
        self.layouts.set_value(found);
        self.layouts_read.update(|read| *read += 1);
    }

    /// Reads the layouts and the remembered window once the database is open, so a board opened
    /// after that starts from them. Called once, from the main window's shell.
    pub fn begin(self, services: Services) {
        let reading = RenderEffect::new(move |_| {
            services.settings.with_state(|_| ());
            self.read_store(services);
        });
        on_cleanup_local(move || drop(reading));
    }

    /// Reads the layouts and the remembered window once, when the database is open.
    fn read_store(self, services: Services) {
        if self.layouts_requested.get_value() {
            return;
        }
        let Some(pool) = services.settings.pool() else { return };
        self.layouts_requested.set_value(true);
        let read = services.on_tokio(async move {
            let layouts = wows_toolkit_replay_data::cap_layout_store::load_from_db(&pool).await;
            let remembered = wows_toolkit_config::load_all_window_settings(&pool).await;
            (layouts, remembered.get(&WindowKind::TacticsBoard).copied())
        });
        spawn_local(async move {
            match read.await {
                Ok((layouts, remembered)) => {
                    self.remembered.set_value(remembered);
                    self.adopt_layouts(layouts);
                }
                Err(err) => tracing::warn!("tactics board: the capture layouts were not read: {err}"),
            }
        });
    }
}

impl Default for TacticsHost {
    fn default() -> Self {
        Self::new()
    }
}

const SHEET: &str = "wt-tactics";

const CSS: &str = css!(
    ".wt-tactics {
        display: flex;
        flex-direction: column;
        width: 100%;
        height: 100%;
        min-width: 0;
        min-height: 0;
        overflow: hidden;
        background-color: var(--lui-color-bg);
        color: var(--lui-color-text);
    }
    .wt-tactics__peer {
        padding: 0 8px 4px 8px;
        font-size: var(--zui-type-size-xs);
        color: var(--wt-color-text-dim);
    }
    .wt-tactics__rule {
        height: 1px;
        flex: none;
        background-color: var(--lui-color-border);
    }"
);

/// The board's window content.
#[component]
fn TacticsWindow(seat: Seat, start: BoardStart) -> impl IntoView {
    install_stylesheet(SHEET, CSS);
    let host = seat.host;
    let services = Services::current();
    let model = BoardModel::new(services, seat, services.game_data.cache_untracked(), host.layouts.get_value());
    #[cfg(test)]
    tests::mounted(model);

    if let BoardStart::Following(shared) = start
        && let Some(link) = host.session.get_untracked()
    {
        model.update(|board| board.follow_board(&link, shared));
    }
    host.note_built(seat, model);
    follow_services(model, services, host);
    // A tick only while there is something to follow. It is quick enough to move a peer's pointer
    // and a ping's ripple smoothly.
    let timers = Timers::current();
    let needs_tick = Memo::new(move |_| model.with(|board| board.needs_tick()));
    let ticking = StoredValue::new_local(None::<IntervalHandle>);
    let following = RenderEffect::new(move |_| {
        let ticker = timers
            .as_ref()
            .filter(|_| needs_tick.get())
            .map(|timers| timers.set_interval(COLLAB_TICK, move || model.update(|board| board.tick())));
        ticking.set_value(ticker);
    });
    let focused = try_use_window().map(|window| window.focused());
    let using = RenderEffect::new(move |_| {
        if focused.is_some_and(|focused| focused.get()) {
            host.note_used(seat.key);
        }
    });
    on_cleanup_local(move || {
        drop(following);
        drop(using);
        ticking.set_value(None);
        model.update(|board| board.close());
        host.note_closed(seat.key);
    });

    // The offset windows are not remembered: each would move the first one's place on.
    let geometry = (seat.step == CascadeStep::FIRST).then(|| {
        let keep = UnsyncCallback::new(move |geometry: WindowSettings| host.remembered.set_value(Some(geometry)));
        AnyView::new(view! {
            RememberGeometry(
                kind = WindowKind::TacticsBoard,
                opened_with = host.remembered.get_value(),
                on_change = keep
            )
        })
    });
    let root = NodeRef::new();
    hear_unfocused_keys(root);
    let peers = Memo::new(move |_| model.with(|board| board.is_a_peers()));
    let locale = services.locale;

    view! {
        column(
            class = "wt-tactics",
            node_ref = root,
            attr:data-testid = "tactics-board",
            on:key_down = move |ev| {
                if ev.repeat {
                    return;
                }
                if map::board_key(model, ev) {
                    ev.prevent_default();
                    ev.stop_propagation();
                }
            }
        ) {
            {geometry}
            BoardToolbar(model = model)
            if move || peers.get() {
                // Says why zones and shapes this reader did not put there are on the board: it is
                // a peer's, opened because the session is on it.
                text(class = "wt-tactics__peer") {{locale.text("ui-tactics-a_peers_board")}}
            } else {}
            box(class = "wt-tactics__rule")
            BoardMap(model = model)
        }
    }
}

/// Keeps the board on the build, the install, the stored layouts and the session the app has.
fn follow_services(model: BoardModel, services: Services, host: TacticsHost) {
    let game_data = RenderEffect::new(move |_| {
        if matches!(services.game_data.state(), GameDataState::Ready(_)) {
            let cache = services.game_data.cache_untracked();
            model.update(|board| board.set_game_data(cache));
        }
    });
    let install = RenderEffect::new(move |_| {
        let Some(wows_dir) = services.settings.read(|settings| settings.wows_dir.clone()) else { return };
        let (dir, version) = if wows_dir.is_empty() {
            (None, None)
        } else {
            let path = Path::new(&wows_dir);
            (
                Some(wows_toolkit_replay_data::install::resolve_replays_dir(path)),
                wows_toolkit_replay_data::install::installed_version(path),
            )
        };
        model.update(|board| board.set_install(dir, version));
    });
    let layouts = RenderEffect::new(move |seen: Option<u64>| {
        let read = host.layouts_read.get();
        if seen.is_some_and(|seen| seen != read) {
            model.update(|board| board.set_layouts(host.layouts.get_value()));
        }
        read
    });
    let session = RenderEffect::new(move |seen: Option<bool>| {
        let link = host.session.get();
        let active = link.as_ref().is_some_and(CollabLink::is_active);
        // A board opened outside a session has nothing to leave, and one opened on a session's
        // board is in it already.
        if seen.is_some() || (active && !model.with_untracked(Board::in_session)) {
            model.update(|board| board.set_collab(link.unwrap_or_default()));
        }
        active
    });
    on_cleanup_local(move || {
        drop(game_data);
        drop(install);
        drop(layouts);
        drop(session);
    });
}

/// Lets the board's chords reach it while nothing in its window has focus.
fn hear_unfocused_keys(root: NodeRef) {
    let held = StoredValue::new_local(None);
    let registering = RenderEffect::new(move |_| {
        if root.get().is_some() && held.with_value(Option::is_none) {
            held.set_value(Some(root.window_shortcut()));
        }
    });
    on_cleanup_local(move || {
        drop(registering);
        held.set_value(None);
    });
}

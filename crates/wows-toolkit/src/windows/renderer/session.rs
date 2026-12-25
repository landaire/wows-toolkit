//! One replay played back on its minimap: the baked track, where playback is, what is drawn, and
//! the work behind each of them.

use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::Weak;
use std::sync::atomic::AtomicBool;
use std::sync::atomic::Ordering;
use std::time::Duration;

use landaire_ui::Notice;
use landaire_ui::ToastKey;
use landaire_ui::Toasts;
use wows_core::pseudonym::NameDisplay;
use wows_minimap_renderer::ExportSettings;
use wows_minimap_renderer::RenderOptions;
use wows_minimap_renderer::SavedRender;
use wows_minimap_renderer::SavedRenderOptions;
use wows_minimap_renderer::draw_command::DrawCommand;
use wows_minimap_renderer::drawing::DrawnRegion;
use wows_minimap_renderer::drawing::MapFocus;
use wows_minimap_renderer::drawing::RosterFocus;
use wows_minimap_renderer::drawing::SidePanelLayout;
use wows_minimap_renderer::toggles::Toggle;
use wows_minimap_renderer::viewport::MapViewport;
use wows_replay_insights::timeline::format_timeline_event;
use wows_replays::types::EntityId;
use wows_replays::types::GameClock;
use wows_toolkit_replay_data::frame::BgraFrame;
use wows_toolkit_replay_data::load::GameDataCache;
use wows_toolkit_replay_data::load::LoadedGameData;
use wows_toolkit_replay_data::minimap_preview::PreviewError;
use wows_toolkit_replay_data::minimap_preview::SharedPreviewRenderer;
use wows_toolkit_replay_data::minimap_preview::layout_for;
use wows_toolkit_replay_data::replay_render::annotate::Annotator;
use wows_toolkit_replay_data::replay_render::annotate::Click;
use wows_toolkit_replay_data::replay_render::annotate::PointerDown;
use wows_toolkit_replay_data::replay_render::annotate::PointerMove;
use wows_toolkit_replay_data::replay_render::annotate::PointerUp;
use wows_toolkit_replay_data::replay_render::annotate::resolve_placed_ships;
use wows_toolkit_replay_data::replay_render::annotate::tool_for_key;
use wows_toolkit_replay_data::replay_render::armor::ArmorFollow;
use wows_toolkit_replay_data::replay_render::armor::ArmorFollowed;
use wows_toolkit_replay_data::replay_render::armor::ShowArmor;
use wows_toolkit_replay_data::replay_render::collab::COLLAB_TICK;
use wows_toolkit_replay_data::replay_render::collab::CursorReport;
use wows_toolkit_replay_data::replay_render::collab::PING_SECONDS;
use wows_toolkit_replay_data::replay_render::collab::PlacedRangesReport;
use wows_toolkit_replay_data::replay_render::collab::adopt_range_overrides;
use wows_toolkit_replay_data::replay_render::collab::adopt_trail_overrides;
use wows_toolkit_replay_data::replay_render::collab::moment_broadcast;
use wows_toolkit_replay_data::replay_render::collab::range_overrides;
use wows_toolkit_replay_data::replay_render::collab::shared_replay;
use wows_toolkit_replay_data::replay_render::collab::track_silhouette;
use wows_toolkit_replay_data::replay_render::export::ExportFrames;
use wows_toolkit_replay_data::replay_render::export::ExportLayers;
use wows_toolkit_replay_data::replay_render::export::ExportProgress;
use wows_toolkit_replay_data::replay_render::export::ExportStage;
use wows_toolkit_replay_data::replay_render::export::ExportTarget;
use wows_toolkit_replay_data::replay_render::export::encode_track;
use wows_toolkit_replay_data::replay_render::export::encoder_status;
use wows_toolkit_replay_data::replay_render::export::must_use_cpu;
use wows_toolkit_replay_data::replay_render::export::suggested_name;
use wows_toolkit_replay_data::replay_render::export::temporary_output;
use wows_toolkit_replay_data::replay_render::hover::AimReading;
use wows_toolkit_replay_data::replay_render::hover::ConsumableHover;
use wows_toolkit_replay_data::replay_render::hover::ConsumableSlotReading;
use wows_toolkit_replay_data::replay_render::hover::SupportReading;
use wows_toolkit_replay_data::replay_render::hover::aim_reading;
use wows_toolkit_replay_data::replay_render::hover::consumable_at;
use wows_toolkit_replay_data::replay_render::hover::hover_changed;
use wows_toolkit_replay_data::replay_render::hover::ship_consumables;
use wows_toolkit_replay_data::replay_render::hover::ship_supports;
use wows_toolkit_replay_data::replay_render::hover::support_badge_at;
use wows_toolkit_replay_data::replay_render::motion::FrameMotion;
use wows_toolkit_replay_data::replay_render::options::adopt_saved_self_ranges;
use wows_toolkit_replay_data::replay_render::options::defaults_to_save;
use wows_toolkit_replay_data::replay_render::options::open_merged_on_rosters;
use wows_toolkit_replay_data::replay_render::options::playback_options;
use wows_toolkit_replay_data::replay_render::options::playback_options_hidden;
use wows_toolkit_replay_data::replay_render::playback::FRAME_INTERVAL;
use wows_toolkit_replay_data::replay_render::playback::Playback;
use wows_toolkit_replay_data::replay_render::playback::SEEK_STEP;
use wows_toolkit_replay_data::replay_render::playback::Tick;
use wows_toolkit_replay_data::replay_render::playback::speed_label;
use wows_toolkit_replay_data::replay_render::raster::Canvas;
use wows_toolkit_replay_data::replay_render::raster::build_canvas;
use wows_toolkit_replay_data::replay_render::raster::fit_to_canvas;
use wows_toolkit_replay_data::replay_render::raster::raster_commands;
use wows_toolkit_replay_data::replay_render::raster::renderers_for_playback;
use wows_toolkit_replay_data::replay_render::roster_focus::RosterPinAt;
use wows_toolkit_replay_data::replay_render::roster_focus::RosterRowAt;
use wows_toolkit_replay_data::replay_render::roster_focus::roster_pins;
use wows_toolkit_replay_data::replay_render::roster_focus::roster_row_at;
use wows_toolkit_replay_data::replay_render::roster_focus::roster_row_of;
use wows_toolkit_replay_data::replay_render::roster_focus::toggled;
use wows_toolkit_replay_data::replay_render::ships::ShipChoices;
use wows_toolkit_replay_data::replay_render::ships::ShipMenu;
use wows_toolkit_replay_data::replay_render::ships::drawn_ships;
use wows_toolkit_replay_data::replay_render::ships::self_player;
use wows_toolkit_replay_data::replay_render::ships::ship_at;
use wows_toolkit_replay_data::replay_render::ships::ship_names;
use wows_toolkit_replay_data::replay_render::timeline::BattleEvents;
use wows_toolkit_replay_data::replay_render::track::FrameIndex;
use wows_toolkit_replay_data::replay_render::track::Track;
use wows_toolkit_replay_data::replay_render::track::bake;
use wows_toolkit_replay_data::replay_render::view::ElementBounds;
use wows_toolkit_replay_data::replay_render::view::ElementPoint;
use wows_toolkit_replay_data::replay_render::view::FrameSize;
use wows_toolkit_replay_data::replay_render::view::MapView;
use wows_toolkit_replay_data::replay_render::view::Placement;
use wows_toolkit_replay_data::replay_render::view::Wheel;
use wows_toolkit_replay_data::replay_render::view::WindowPoint;
use wows_toolkit_services::collab::CollabLink;
use wows_toolkit_services::collab::DisplayVersions;
use wows_toolkit_services::collab::ReplayId;
use wows_toolkit_services::collab::SyncVersion;
use wows_toolkit_services::supervision::PanicReport;
use wt_collab_client::drawing::Tool;
use wt_collab_client::protocol::CollabRenderOptions;
use wt_collab_client::protocol::CursorAt;
use wt_collab_client::protocol::CursorScope;
use wt_collab_client::types::PlacedShipRanges;
use wt_translations::t;
use zgui::prelude::WindowHandle;
use zgui::reactive::LocalStorage;
use zgui::reactive::Owner;
use zgui::reactive::RenderEffect;
use zgui::reactive::RwSignal;
use zgui::reactive::StoredValue;
use zgui::reactive::on_cleanup_local;
use zgui::reactive::prelude::GetUntracked;
use zgui::reactive::prelude::Set;
use zgui::reactive::prelude::Update;
use zgui::reactive::prelude::UpdateValue;
use zgui::reactive::prelude::With;
use zgui::reactive::prelude::WithUntracked;
use zgui::reactive::prelude::WithValue;
use zgui::reactive::provide_local_context;
use zgui::task::Task;
use zgui::task::provide_task_set;
use zgui::task::spawn_local;
use zgui::view::IntervalHandle;
use zgui::view::Timers;
use zgui::vocab::Key;
use zgui::vocab::Modifiers;
use zgui::vocab::NamedKey;

use crate::frames::FrameSink;
use crate::long_job::JobPanicked;
use crate::long_job::long_job;
use crate::services::Job;
use crate::services::Progress;
use crate::services::Services;
use crate::ticker::Ticker;

/// A replay to play back, and other recordings of the same battle read alongside it so the map
/// shows what the primary's team could not see.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RenderRequest {
    pub path: PathBuf,
    pub alts: Vec<PathBuf>,
}

impl RenderRequest {
    /// What a viewport on this replay is called: its file stem.
    pub fn title(&self) -> String {
        self.path
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or_else(|| t!("ui-replay-context-render_replay").into_owned())
    }
}

/// What the viewport is doing.
#[derive(Clone)]
pub enum Status {
    /// Reading the replay and walking the battle.
    Baking,
    Ready(Arc<Track>),
    Failed(String),
}

/// What the viewport draws of what it baked. Applied when a frame is rasterised rather than when
/// it was baked, so a toggle takes effect on the next frame without walking the battle again.
#[derive(Clone)]
pub struct Layers {
    pub options: RenderOptions,
    /// Whether ships that have sunk are still drawn. Not one of [`RenderOptions`]: it gates a
    /// command rather than a layer.
    pub show_dead_ships: bool,
}

impl Layers {
    /// What these layers come to as a collab session's display settings.
    pub fn collab_display(&self) -> CollabRenderOptions {
        CollabRenderOptions::from_render_options(&self.options, self.show_dead_ships)
    }
}

/// The export under way, what it is encoded with, and why the last one stopped.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ExportState {
    pub settings: ExportSettings,
    /// Only one at a time: it holds the renderer the viewport draws through.
    pub progress: Option<ExportProgress>,
    /// A save dialog is open for a file export, refusing a second press until it closes.
    pub choosing_file: bool,
    /// Why the last export stopped, when it did not finish. Cleared when the next one starts.
    pub failure: Option<String>,
}

/// What a viewport asks of the view hosting it.
#[derive(Clone, Debug)]
pub enum ArmorRequest {
    /// Show a ship's armor with what it had taken by where playback is.
    Show(ShowArmor),
    /// Playback moved, and the ship an armor viewer is already open on has taken different hits.
    /// Separate from `Show` because it must not pull the reader to the armor viewer again.
    Followed(ArmorFollowed),
    /// The battle was baked again with its players named differently. The open viewer shows the
    /// same ship with the new names, without pulling the reader to it.
    Renamed(ShowArmor),
}

type ArmorListener = Rc<dyn Fn(ArmorRequest)>;

/// The consumable icon under the pointer, and where its reading is anchored.
pub struct HoveredConsumable {
    pub hover: ConsumableHover,
    pub at: ElementPoint,
}

/// The ship under the pointer, on the map or by its roster row, and where its card is anchored.
/// Where it aims is read again at every draw, so it follows the aim as the battle plays; its
/// consumables are read off the frame as drawn at playback's clock.
#[derive(Clone, Debug, PartialEq)]
pub struct ShipCard {
    pub entity_id: EntityId,
    pub aim: Option<AimReading>,
    pub at: ElementPoint,
}

/// The ship whose support badge is under the pointer, and where the card listing its supports is
/// anchored. The supports themselves are read off the frame as drawn at playback's clock, so the
/// card counts down with the badges.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HoveredSupports {
    pub entity_id: EntityId,
    pub at: ElementPoint,
}

/// A player the reader opened a card of events for, from their roster row or their ship's menu.
#[derive(Clone, Debug, PartialEq)]
pub struct PlayerCard {
    pub entity_id: EntityId,
    pub ship_name: String,
    pub player_name: String,
    pub anchor: CardAnchor,
}

/// What an open card is placed beside.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CardAnchor {
    /// The roster row it was opened from, where the newest frame drew it, in canvas pixels.
    Row([f32; 4]),
    /// The ship it was opened on from the map, where the newest frame drew it, in map pixels.
    Ship((f32, f32)),
}

/// A viewport's state, as one `Copy` handle.
///
/// Its signals and its work belong to a scope of its own, so the view showing it can move between
/// windows: a pop-out keeps the baked track and the renderer. [`Self::close`] ends it.
#[derive(Clone, Copy)]
pub struct RendererSession {
    pub status: RwSignal<Status, LocalStorage>,
    pub playback: RwSignal<Playback, LocalStorage>,
    pub layers: RwSignal<Layers, LocalStorage>,
    pub map: RwSignal<MapView, LocalStorage>,
    /// Where the map's corner sits in the frames being drawn, which moves with the canvas.
    pub map_origin: RwSignal<(f32, f32), LocalStorage>,
    pub choices: RwSignal<ShipChoices, LocalStorage>,
    pub menu: RwSignal<Option<ShipMenu>, LocalStorage>,
    pub events: RwSignal<BattleEvents, LocalStorage>,
    pub export: RwSignal<ExportState, LocalStorage>,
    pub annotator: RwSignal<Annotator, LocalStorage>,
    pub collab: RwSignal<CollabLink, LocalStorage>,
    /// Counts the redraws a running session asks for, which move peers' cursors and pings.
    pub collab_frame: RwSignal<u64, LocalStorage>,
    pub hovered: RwSignal<Option<HoveredConsumable>, LocalStorage>,
    pub hovered_supports: RwSignal<Option<HoveredSupports>, LocalStorage>,
    pub ship_card: RwSignal<Option<ShipCard>, LocalStorage>,
    /// The ship kept in focus, as if under the pointer, until the reader lets it go.
    pub pinned: RwSignal<Option<EntityId>, LocalStorage>,
    /// Where the frame on screen kept room for the pin controls of the hovered and pinned rows.
    pub roster_pins: RwSignal<Vec<RosterPinAt>, LocalStorage>,
    /// The roster row opened into a card of its player's events.
    pub card: RwSignal<Option<PlayerCard>, LocalStorage>,
    /// The canvas of the frame on screen, `None` until the first one lands.
    pub frame_size: RwSignal<Option<FrameSize>, LocalStorage>,
    /// Whether the primary modifier is held, which puts the shortcut sheet up.
    pub ctrl_held: RwSignal<bool, LocalStorage>,
    /// Whether the viewport has a window to itself, which withdraws the pop-out control.
    pub popped_out: RwSignal<bool, LocalStorage>,
    /// The export waiting on the reader to accept a software encode.
    pub export_notice: RwSignal<Option<ExportTarget>, LocalStorage>,
    run: StoredValue<Run, LocalStorage>,
}

/// Keeps session signals valid until a mounted viewport has disposed its consumers.
#[must_use]
pub(super) struct RendererViewLease {
    session: RendererSession,
}

impl Drop for RendererViewLease {
    fn drop(&mut self) {
        let owner = self
            .session
            .run
            .try_update_value(|run| {
                run.views.0 -= 1;
                (run.closing && run.views.0 == 0).then(|| run.owner.clone())
            })
            .flatten();
        if let Some(owner) = owner {
            owner.cleanup();
        }
    }
}

struct ViewCount(usize);

/// The parts of a session the view does not read.
struct Run {
    request: RenderRequest,
    title: String,
    owner: Owner,
    closing: bool,
    views: ViewCount,
    timers: Option<Timers>,
    services: Services,
    game_data: Option<GameDataCache>,
    sink: FrameSink,
    /// The renderers the track is rasterised through that are free. One is taken while a frame is
    /// drawn off the UI thread or an export runs, so frames of a playing battle are drawn side by
    /// side when one takes longer than a frame interval.
    renderers: Vec<SharedPreviewRenderer>,
    /// The number of renderers in the pool when none are drawing.
    renderer_capacity: usize,
    /// Moved on whenever `renderers` is replaced, so a frame drawn on the old canvas, and the old
    /// renderer it brings back, are dropped.
    renderer_generation: Generation,
    /// The layout `renderers` draw on.
    layout: SidePanelLayout,
    /// The layout of the canvas being built off the UI thread, while one is.
    building: Option<SidePanelLayout>,
    /// The canvas build in flight. A newer one, or a return to the canvas there is, drops what an
    /// older one builds.
    canvas_generation: Generation,
    /// Moved on as each draw starts. Draws finish out of order, and one that started before the
    /// frame on screen is dropped.
    draw_generation: Generation,
    /// The draw whose frame is on screen.
    shown_draw: Generation,
    /// A frame was asked for while every renderer was drawing. The first to finish starts another,
    /// so what ends up on screen is the newest thing asked for.
    redraw_wanted: bool,
    /// An export asked for while a frame was being drawn. It starts as the draw hands the
    /// renderer back.
    pending_export: Option<ExportDestination>,
    regions: Vec<DrawnRegion>,
    /// The roster row under the pointer, whose ship the map is focused on.
    hovered_row: Option<EntityId>,
    /// The ship icon under the pointer, which the map is focused on when no roster row is.
    hovered_ship: Option<EntityId>,
    /// Where the pointer last was over the map, `None` once it left, so a new frame can find the
    /// row under a pointer that has not moved.
    pointer: Option<WindowPoint>,
    /// Where the window showing the viewport puts its messages.
    messages: Option<Toasts>,
    /// The main window's messages, which say how an export ended once its viewport has closed.
    app_messages: Option<Toasts>,
    /// The bake in flight. A newer one cancels it and drops whatever it produces.
    bake_generation: Generation,
    bake_cancel: Arc<AtomicBool>,
    /// The event scan in flight. A newer one drops whatever an older one reads.
    event_generation: Generation,
    /// The ship an open armor viewer follows, shown again once a bake for new names lands.
    armor_renamed: Option<EntityId>,
    ticker: Option<Ticker>,
    collab_ticker: Option<IntervalHandle>,
    /// How the frame playback is on moves on to the next, kept for every draw between the two.
    motion: Option<HeldMotion>,
    /// Frames asked for since the session opened, which is what a test reads the redraw rate by.
    #[cfg(test)]
    frames_asked: u64,
    tasks: Vec<Task>,
    names_effect: Option<RenderEffect<NameDisplay>>,
    replay_id: ReplayId,
    /// Whether the session has been told this playback is open.
    shared: bool,
    /// Moved on when the link changes, so an announcement prepared for the old link is not made.
    share_generation: Generation,
    /// What the ships placed on the map draw their range circles from, and what the session was
    /// told of them.
    placed: PlacedRangesReport,
    cursor: CursorReport,
    /// The versions of the session's display settings this viewport has taken up.
    display_seen: DisplayVersions,
    armor: Option<ArmorFollow>,
    on_armor: Option<ArmorListener>,
    /// Where a renderer's window was last, read as the session opens so a pop-out opens there.
    remembered: Option<wows_toolkit_config::WindowSettings>,
    /// The window the viewport was moved into, once it has one to itself.
    window: Option<WindowHandle>,
}

impl RendererSession {
    /// Opens a viewport on `request` and starts baking it. Called from a component's body inside
    /// the main window.
    pub fn open(request: RenderRequest, collab: CollabLink) -> Self {
        let session = Self::new(request, collab);
        session.start_bake();
        session.start_event_scan();
        session.follow_collab();
        session.follow_names();
        session.read_remembered_window();
        session
    }

    fn new(request: RenderRequest, collab: CollabLink) -> Self {
        let services = Services::current();
        let timers = Timers::current();
        let app_messages = Toasts::current();
        // A popped-out view can outlive the tab that requested the session.
        let owner = Owner::default();
        let session = owner.with(|| {
            provide_local_context(services);
            provide_task_set();
            Self::new_in(owner.clone(), services, request, collab, timers, app_messages)
        });
        on_cleanup_local(move || session.close());

        session
    }

    fn new_in(
        owner: Owner,
        services: Services,
        request: RenderRequest,
        collab: CollabLink,
        timers: Option<Timers>,
        app_messages: Option<Toasts>,
    ) -> Self {
        let title = request.title();
        Self {
            status: RwSignal::new_local(Status::Baking),
            playback: RwSignal::new_local(Playback::new()),
            // The options the track was baked under, so what is drawn at first is what is in it.
            layers: RwSignal::new_local(Layers { options: playback_options_hidden(), show_dead_ships: true }),
            map: RwSignal::new_local(MapView::new()),
            map_origin: RwSignal::new_local(wows_toolkit_replay_data::replay_render::track::DEFAULT_MAP_ORIGIN),
            choices: RwSignal::new_local(ShipChoices::new()),
            menu: RwSignal::new_local(None),
            events: RwSignal::new_local(BattleEvents::new()),
            export: RwSignal::new_local(ExportState::default()),
            annotator: RwSignal::new_local(Annotator::new()),
            collab: RwSignal::new_local(collab),
            collab_frame: RwSignal::new_local(0),
            hovered: RwSignal::new_local(None),
            hovered_supports: RwSignal::new_local(None),
            ship_card: RwSignal::new_local(None),
            pinned: RwSignal::new_local(None),
            roster_pins: RwSignal::new_local(Vec::new()),
            card: RwSignal::new_local(None),
            frame_size: RwSignal::new_local(None),
            ctrl_held: RwSignal::new_local(false),
            popped_out: RwSignal::new_local(false),
            export_notice: RwSignal::new_local(None),
            run: StoredValue::new_local(Run {
                title,
                owner,
                closing: false,
                views: ViewCount(0),
                timers,
                services,
                game_data: services.game_data.cache_untracked(),
                sink: FrameSink::new(),
                renderers: Vec::new(),
                renderer_generation: Generation::default(),
                layout: SidePanelLayout::None,
                building: None,
                canvas_generation: Generation::default(),
                draw_generation: Generation::default(),
                shown_draw: Generation::default(),
                redraw_wanted: false,
                renderer_capacity: 0,
                pending_export: None,
                regions: Vec::new(),
                hovered_row: None,
                hovered_ship: None,
                pointer: None,
                messages: None,
                app_messages,
                bake_generation: Generation::default(),
                bake_cancel: Arc::new(AtomicBool::new(false)),
                event_generation: Generation::default(),
                armor_renamed: None,
                ticker: None,
                collab_ticker: None,
                motion: None,
                #[cfg(test)]
                frames_asked: 0,
                tasks: Vec::new(),
                names_effect: None,
                replay_id: ReplayId::fresh(),
                shared: false,
                share_generation: Generation::default(),
                placed: PlacedRangesReport::new(),
                cursor: CursorReport::new(),
                display_seen: DisplayVersions::NONE,
                armor: None,
                on_armor: None,
                remembered: None,
                window: None,
                request,
            }),
        }
    }

    /// A session already holding `track`, with no bake behind it and no renderer to draw through.
    #[cfg(test)]
    pub fn ready_for_test(track: Track) -> Self {
        let request = RenderRequest { path: PathBuf::from("test.wowsreplay"), alts: Vec::new() };
        let session = Self::new(request, CollabLink::default());
        session.map_origin.set(track.map_origin);
        session.status.set(Status::Ready(Arc::new(track)));
        session
    }

    /// Gives the session `game_data` to read the battle and build canvases with, as an opened
    /// session has.
    #[cfg(test)]
    pub fn hold_game_data_for_test(self, game_data: GameDataCache) {
        self.with_run(|run| run.game_data = Some(game_data));
    }

    /// Starts a fixture track on a canvas built from the replay's own assets.
    #[cfg(test)]
    pub(super) fn hold_canvas_for_test(self, path: PathBuf, game_data: GameDataCache, canvas: Canvas) {
        self.with_run(|run| {
            run.request.path = path;
            run.game_data = Some(game_data);
            run.layout = canvas.layout;
            run.renderer_capacity = canvas.renderers.len();
            run.renderers = canvas.renderers;
        });
        self.map_origin.set(canvas.map_origin);
    }

    #[cfg(test)]
    pub(super) fn draws_settled_for_test(self) -> bool {
        self.run.with_value(|run| {
            run.building.is_none() && !run.redraw_wanted && run.renderers.len() == run.renderer_capacity
        })
    }

    #[cfg(test)]
    pub(super) fn regions_for_test(self) -> Vec<DrawnRegion> {
        self.run.with_value(|run| run.regions.clone())
    }

    #[cfg(test)]
    pub(super) fn shown_draw_for_test(self) -> u64 {
        self.run.with_value(|run| run.shown_draw.0)
    }

    #[cfg(test)]
    pub(super) fn draw_status_for_test(self) -> String {
        self.run.with_value(|run| {
            format!(
                "asked={}, started={}, shown={}, available={}/{}, queued={}, building={:?}",
                run.frames_asked,
                run.draw_generation.0,
                run.shown_draw.0,
                run.renderers.len(),
                run.renderer_capacity,
                run.redraw_wanted,
                run.building,
            )
        })
    }

    /// Reads the battle's events, as an opened session does.
    #[cfg(test)]
    pub fn scan_events_for_test(self) {
        self.start_event_scan();
    }

    /// Stops playback and work immediately. Signals remain valid until every viewport unmounts.
    /// An export in flight runs to the end.
    pub fn close(self) {
        let closed = self
            .run
            .try_update_value(|run| {
                if run.closing {
                    return None;
                }

                run.closing = true;
                run.bake_cancel.store(true, Ordering::Relaxed);
                run.ticker = None;
                run.collab_ticker = None;
                run.names_effect = None;
                for task in run.tasks.drain(..) {
                    task.cancel();
                }

                run.renderers.clear();
                run.motion = None;
                run.pending_export = None;
                run.redraw_wanted = false;
                run.regions.clear();
                run.armor = None;
                run.on_armor = None;
                run.game_data = None;
                run.messages = None;
                run.sink.clear();
                let shared = std::mem::take(&mut run.shared).then_some(run.replay_id);
                let owner = (run.views.0 == 0).then(|| run.owner.clone());

                Some((owner, shared))
            })
            .flatten();
        let Some((owner, shared)) = closed else { return };
        if let Some(replay_id) = shared {
            self.collab.with_untracked(|link| link.close_replay(replay_id));
        }
        if let Some(owner) = owner {
            owner.cleanup();
        }
    }

    pub(super) fn lease_view(self) -> RendererViewLease {
        self.run.update_value(|run| run.views.0 += 1);

        RendererViewLease { session: self }
    }

    /// Whether the session still accepts input and work, including while its views unmount.
    pub fn is_open(self) -> bool {
        self.run.try_with_value(|run| !run.closing) == Some(true)
    }

    pub fn title(self) -> String {
        self.run.with_value(|run| run.title.clone())
    }

    /// Where the frames are shown.
    pub fn sink(self) -> FrameSink {
        self.run.with_value(|run| run.sink.clone())
    }

    /// Retains the listener independently of the caller's reactive owner.
    pub fn set_armor_listener(self, listener: Rc<dyn Fn(ArmorRequest)>) {
        self.with_run(|run| run.on_armor = Some(listener));
    }

    /// The baked battle, once the bake has landed. Reactive.
    pub fn track(self) -> Option<Arc<Track>> {
        self.status.with(|status| match status {
            Status::Ready(track) => Some(Arc::clone(track)),
            _ => None,
        })
    }

    /// The baked battle. `None` until the bake lands, and once the session has closed, since a
    /// listener such as the armor viewer's seek can outlive it.
    pub fn track_untracked(self) -> Option<Arc<Track>> {
        if !self.is_open() {
            return None;
        }

        self.status
            .try_with_untracked(|status| match status {
                Status::Ready(track) => Some(Arc::clone(track)),
                _ => None,
            })
            .flatten()
    }

    /// Whether the transport can act: the track is here.
    pub fn is_ready(self) -> bool {
        self.is_open() && self.status.with(|status| matches!(status, Status::Ready(_)))
    }

    /// Bakes this battle again through another set of recordings, for a viewport opened before
    /// one of them was added.
    pub fn rebake_with_alts(self, alts: Vec<PathBuf>) {
        let changed = self.with_run(|run| {
            if run.request.alts == alts {
                return false;
            }
            run.request.alts = alts;
            true
        });
        if changed == Some(true) {
            self.start_bake();
        }
    }

    /// `None` once the session has closed.
    fn with_run<U>(self, change: impl FnOnce(&mut Run) -> U) -> Option<U> {
        self.run.try_update_value(|run| (!run.closing).then(|| change(run))).flatten()
    }

    fn with_run_value<U>(self, read: impl FnOnce(&Run) -> U) -> Option<U> {
        self.run.try_with_value(|run| (!run.closing).then(|| read(run))).flatten()
    }

    /// The game data the session was opened with. `None` once it has closed, or when no build was
    /// loaded.
    pub fn game_data(self) -> Option<GameDataCache> {
        self.with_run_value(|run| run.game_data.clone()).flatten()
    }

    /// The build the battle was played on, once the bake has loaded it. Reactive in the track.
    pub fn loaded_build(self) -> Option<Arc<LoadedGameData>> {
        let build = self.track()?.version.build?;
        self.game_data()?.loaded_build(build.get())
    }

    /// The process's services, for work started from a listener. `None` once the session closed.
    pub fn services(self) -> Option<Services> {
        self.with_run_value(|run| run.services)
    }

    /// Runs `work` on the UI thread until it finishes or the session closes.
    pub fn spawn(self, work: impl Future<Output = ()> + 'static) {
        self.with_run(|run| {
            run.tasks.retain(|task| !task.is_finished());
            let task = run.owner.with(|| spawn_local(work));
            run.tasks.push(task);
        });
    }

    fn start_bake(self) {
        let started = self.with_run(|run| {
            let game_data = run.game_data.clone()?;
            // A bake through the recordings asked for before this is not waited for.
            run.bake_cancel.store(true, Ordering::Relaxed);
            run.bake_cancel = Arc::new(AtomicBool::new(false));
            let generation = run.bake_generation.next();
            Some(BakeStart {
                request: run.request.clone(),
                game_data,
                cancel: Arc::clone(&run.bake_cancel),
                generation,
                names: run.services.settings.name_display_untracked(),
            })
        });
        let Some(started) = started else { return };
        let Some(BakeStart { request, game_data, cancel, generation, names }) = started else {
            self.status.set(Status::Failed(t!("ui-replay-loading_game_data").into_owned()));
            return;
        };
        // A battle already on screen stays there, playing, until the new bake lands.
        let shown = self.track_untracked();
        if shown.is_none() {
            self.status.set(Status::Baking);
        }
        let Some(services) = self.services() else { return };
        self.spawn(async move {
            let options = RenderOptions { player_names: names, ..playback_options() };
            let merged = !request.alts.is_empty();
            let baking = long_job(move || {
                bake(&request.path, &request.alts, &game_data, &cancel, options)
                    .map(|(track, renderer)| (track, renderers_for_playback(renderer)))
            });
            let baked = baking.await;
            let baked = baked.unwrap_or_else(|panicked| Err(PreviewError::Panicked { report: panicked.report }.into()));
            // Read once the bake lands, so the first frame is drawn with what the reader saved.
            let saved = shown.is_none().then(|| saved_defaults(services));
            let current = self.with_run_value(|run| run.bake_generation == generation);
            if current != Some(true) {
                return;
            }
            let (track, renderers) = match baked {
                Ok(baked) => baked,
                // A battle already on screen stays: only the recordings asked for since failed.
                Err(err) if shown.is_some() => {
                    let messages = self.with_run_value(|run| run.messages).flatten();
                    if let Some(messages) = messages {
                        messages.failed(format!("{}: {err}", t!("ui-replay-renderer-failed")));
                    }
                    return;
                }
                Err(err) => {
                    self.status.set(Status::Failed(err.to_string()));
                    return;
                }
            };
            let track = Arc::new(track);
            self.run.update_value(|run| {
                run.renderer_capacity = renderers.len();
                run.renderers = renderers;
                run.renderer_generation.next();
                run.layout = SidePanelLayout::None;
                run.building = None;
                run.canvas_generation.next();
            });
            self.map_origin.set(track.map_origin);
            match shown {
                Some(shown) => {
                    // Playback carries on from the same moment of the battle, on the canvas the
                    // layers on screen need.
                    let clock = self.playback.with_untracked(|playback| playback.clock(&shown));
                    self.status.set(Status::Ready(Arc::clone(&track)));
                    self.change_playback(|playback| playback.go_to_clock(&track, clock));
                    self.follow_armor();
                    self.set_layers(|_| {});
                }
                None => {
                    self.playback.update(|playback| playback.stop());
                    if let Some(saved) = saved {
                        self.adopt_saved_defaults(&saved, &track, merged);
                    }
                    self.status.set(Status::Ready(track));
                }
            }
            // The session's layers stand over the reader's own defaults.
            self.with_run(|run| run.display_seen.settings = SyncVersion::NONE);
            self.follow_session_display();
            self.share_playback();
            self.show_renamed_armor();
        });
    }

    /// Reads what happened in the battle, which the event controls step between. A second walk of
    /// the replay, so the viewport is worth showing before it finishes.
    fn start_event_scan(self) {
        let Some((path, game_data, names, generation)) = self
            .with_run(|run| {
                let names = run.services.settings.name_display_untracked();
                let generation = run.event_generation.next();
                run.game_data.clone().map(|data| (run.request.path.clone(), data, names, generation))
            })
            .flatten()
        else {
            return;
        };
        self.spawn(async move {
            let read = long_job(move || wows_toolkit_replay_data::minimap_preview::extract_events(&path, &game_data))
                .await
                .unwrap_or_else(|panicked| Err(PreviewError::Panicked { report: panicked.report }));
            if self.with_run_value(|run| run.event_generation == generation) != Some(true) {
                return;
            }
            let mut events = match read {
                Ok(mut scan) => {
                    if names.is_pseudonym() {
                        for event in &mut scan.timeline.events {
                            event.kind.anonymize();
                        }
                        scan.players.anonymize();
                    }
                    BattleEvents::from_extraction(scan)
                }
                // The viewport still plays. The timeline says there is nothing to step between
                // rather than reading for ever.
                Err(reason) => {
                    tracing::warn!("replay renderer: the battle's events could not be read: {reason}");
                    BattleEvents::from_read(Vec::new(), None, std::collections::HashMap::new())
                }
            };
            let filter = self.events.with_untracked(|events| events.filter().clone());
            events.set_filter(|kept| *kept = filter);
            self.events.set(events);
        });
    }

    /// Opens showing what the reader last saved as the defaults, and a merged replay on the
    /// rosters, before the first frame of `track` is drawn.
    fn adopt_saved_defaults(self, saved: &SavedRenderOptions, track: &Track, merged: bool) {
        let shown = self.layers.with_untracked(|layers| layers.options.clone());
        let SavedRender { options, show_dead_ships, self_ranges, export } = saved.render(shown);
        self.export.update(|state| state.settings = export);
        self.set_layers(|layers| {
            layers.options = options;
            layers.show_dead_ships = show_dead_ships;
            if merged {
                open_merged_on_rosters(&mut layers.options);
            }
        });
        let Some(ranges) = self_ranges else { return };

        let own = self_player(&track.frames);
        self.change_choices(|choices, _, options| adopt_saved_self_ranges(ranges, own.as_deref(), choices, options));
    }

    /// Writes what this viewport shows back as what a viewport opens with. Resolves to whether it
    /// was written.
    pub async fn save_defaults(self) -> bool {
        let Some(services) = self.with_run_value(|run| run.services) else { return false };
        if services.settings.read_untracked(|_| ()).is_none() {
            return false;
        }

        let settings = self.export.with_untracked(|export| export.settings);
        let own = self.track_untracked().and_then(|track| self_player(&track.frames));
        let self_ranges = own.map(|player| self.choices.with_untracked(|choices| choices.ranges_for(&player)));
        let (written, outcome) = futures::channel::oneshot::channel();
        self.layers.with_untracked(|layers| {
            services.settings.edit_render_defaults(
                |stored| {
                    *stored = defaults_to_save(stored, &layers.options, layers.show_dead_ships, &settings, self_ranges)
                },
                move |result| {
                    let _ = written.send(result.is_ok());
                },
            );
        });

        // No report comes when a newer save of the row overtook this one before its turn: the
        // newer one holds, and this one was taken.
        outcome.await.unwrap_or(true)
    }

    /// Changes what is drawn and redraws the frame on screen, so a toggle shows while paused.
    pub fn set_layers(self, apply: impl FnOnce(&mut Layers)) {
        if !self.is_open() {
            return;
        }

        let Some(mut layers) = self.layers.try_get_untracked() else { return };
        apply(&mut layers);
        self.follow_layout(&mut layers.options);
        self.store_layers(layers);
        self.draw();
    }

    /// Turns one of the display toggles on or off, and tells a session which layers changed. A
    /// peer the host has locked out of the settings keeps what the host shows, since the host
    /// drops the change.
    pub fn toggle_layer(self, toggle: &'static Toggle, on: bool) {
        if !self.is_open() || self.collab.with_untracked(CollabLink::settings_locked) {
            return;
        }
        let was = self.layers.with_untracked(Layers::collab_display);
        self.set_layers(|layers| (toggle.write)(&mut layers.options, &mut layers.show_dead_ships, on));
        let now = self.layers.with_untracked(Layers::collab_display);
        self.collab.with_untracked(|link| link.send_display_toggles(&was, &now));
    }

    /// Puts `layers` up as what is drawn. A host holds them as the session's, so a peer's toggle
    /// lands on what it shows.
    fn store_layers(self, layers: Layers) {
        let shown = layers.collab_display();
        self.layers.set(layers);
        self.collab.with_untracked(|link| link.hold_display(&shown));
    }

    /// Moves onto the canvas the layers now need: the rosters are a wider canvas, not a layer.
    /// The canvas is built off the UI thread, and frames are drawn on the one there is until it
    /// lands.
    fn follow_layout(self, options: &mut RenderOptions) {
        let wanted = layout_for(options);
        let start = self.with_run(|run| {
            if wanted == run.layout {
                // Back on the canvas there is: a build for another one is not wanted.
                run.building = None;
                run.canvas_generation.next();
                return CanvasStart::Unneeded;
            }
            if run.building == Some(wanted) {
                return CanvasStart::Unneeded;
            }
            let Some(game_data) = run.game_data.clone() else { return CanvasStart::NoGameData };
            run.building = Some(wanted);
            CanvasStart::Build { path: run.request.path.clone(), game_data, generation: run.canvas_generation.next() }
        });
        let (path, game_data, generation) = match start {
            Some(CanvasStart::Build { path, game_data, generation }) => (path, game_data, generation),
            Some(CanvasStart::NoGameData) => {
                // Nothing to build a canvas from, so the gutter layers cannot be shown.
                options.show_team_rosters = false;
                options.show_stats_panel = false;
                return;
            }
            Some(CanvasStart::Unneeded) | None => return,
        };
        self.spawn(async move {
            let built = long_job(move || build_canvas(&path, &game_data, wanted))
                .await
                .unwrap_or_else(|panicked| Err(PreviewError::Panicked { report: panicked.report }));
            let current = self.with_run(|run| {
                let current = run.canvas_generation == generation;
                if current {
                    run.building = None;
                }
                current
            });
            if current != Some(true) {
                return;
            }
            match built {
                Ok(Canvas { layout, renderers, map_origin }) => {
                    self.run.update_value(|run| {
                        run.layout = layout;
                        // A draw or an export in flight on an old renderer drops it as it finishes.
                        run.renderer_capacity = renderers.len();
                        run.renderers = renderers;
                        run.renderer_generation.next();
                    });
                    self.map_origin.set(map_origin);
                }
                // Back to the layers the canvas there is can draw, rather than gutter layers with
                // no room for them or empty gutters with nothing in them.
                Err(reason) => {
                    tracing::warn!("replay renderer: the canvas for {wanted:?} could not be built: {reason}");
                    let Some(layout) = self.with_run_value(|run| run.layout) else { return };
                    let mut layers = self.layers.get_untracked();
                    layers.options = fit_to_canvas(&layers.options, layout).into_owned();
                    self.store_layers(layers);
                }
            }
            self.draw();
        });
    }

    /// Moves playback to `at`, follows it with the armor viewer, and draws it.
    pub fn go_to(self, at: FrameIndex) {
        let Some(track) = self.track_untracked() else { return };
        let moved = self.change_playback(|playback| playback.go_to(&track, at));
        if moved || self.frame_size.get_untracked().is_none() {
            self.moved();
        }
    }

    /// Moves playback to game time `clock`.
    pub fn go_to_clock(self, clock: GameClock) {
        let Some(track) = self.track_untracked() else { return };
        let moved = self.change_playback(|playback| playback.go_to_clock(&track, clock));
        if moved || self.frame_size.get_untracked().is_none() {
            self.moved();
        }
    }

    /// Moves playback `delta` seconds of game time from where it is.
    pub fn seek_by(self, delta: f32) {
        let Some(track) = self.track_untracked() else { return };
        let moved = self.change_playback(|playback| playback.seek_by(&track, delta));
        if moved {
            self.moved();
        }
    }

    /// The scrubber's value, a frame index as a float.
    pub fn seek_to_slider(self, value: f32) {
        let Some(track) = self.track_untracked() else { return };
        let moved = self.change_playback(|playback| playback.seek_to_slider(&track, value));
        if moved {
            self.moved();
        }
    }

    /// Moves to `elapsed` seconds into the battle, which is how the timeline names a moment.
    pub fn go_to_elapsed(self, elapsed: f32) {
        let Some(track) = self.track_untracked() else { return };
        let moved = self.change_playback(|playback| playback.go_to_elapsed(&track, elapsed));
        if moved {
            self.moved();
        }
    }

    /// The event before where playback is, in the timeline's filter. Reactive.
    pub fn previous_event_at(self) -> Option<f32> {
        let track = self.track()?;
        let elapsed = self.playback.with(|playback| playback.elapsed(&track));
        self.events.with(|events| events.previous(elapsed).map(|event| event.clock.0))
    }

    /// The event after where playback is. Reactive.
    pub fn next_event_at(self) -> Option<f32> {
        let track = self.track()?;
        let elapsed = self.playback.with(|playback| playback.elapsed(&track));
        self.events.with(|events| events.next(elapsed).map(|event| event.clock.0))
    }

    /// Moves playback to the event before where it is, and says on `toasts` what happened there.
    pub fn jump_to_previous_event(self, toasts: Option<Toasts>) {
        self.jump_to_event(false, toasts);
    }

    /// Moves playback to the event after where it is, and says on `toasts` what happened there.
    pub fn jump_to_next_event(self, toasts: Option<Toasts>) {
        self.jump_to_event(true, toasts);
    }

    fn jump_to_event(self, forward: bool, toasts: Option<Toasts>) {
        let Some((at, said)) = self.neighbour_event(forward) else { return };
        self.go_to_elapsed(at);

        if let Some(toasts) = toasts {
            toasts.info(said);
        }
    }

    /// When the event after, or before, where playback is happened, and what it was.
    fn neighbour_event(self, forward: bool) -> Option<(f32, String)> {
        let track = self.track_untracked()?;
        let elapsed = self.playback.with_untracked(|playback| playback.elapsed(&track));
        self.events.with_untracked(|events| {
            let event = if forward { events.next(elapsed) } else { events.previous(elapsed) };
            event.map(|event| (event.clock.0, format_timeline_event(event)))
        })
    }

    fn moved(self) {
        self.follow_armor();
        self.draw();
    }

    /// Changes playback, telling its readers only when `change` says something changed: a
    /// control bound to it writes its value back as it is built.
    fn change_playback(self, change: impl FnOnce(&mut Playback) -> bool) -> bool {
        if !self.is_open() {
            return false;
        }

        self.playback
            .try_maybe_update(|playback| {
                let changed = change(playback);
                (changed, changed)
            })
            .unwrap_or(false)
    }

    /// [`Self::change_playback`] for the map's view.
    fn change_map(self, change: impl FnOnce(&mut MapView) -> bool) -> bool {
        if !self.is_open() {
            return false;
        }

        self.map
            .try_maybe_update(|map| {
                let changed = change(map);
                (changed, changed)
            })
            .unwrap_or(false)
    }

    pub fn toggle_playing(self) {
        let Some(track) = self.track_untracked() else { return };
        // The playing flag always flips, so readers are always told, moved or not.
        self.change_playback(|playback| {
            playback.toggle_playing(&track);
            true
        });
        if self.playback.with_untracked(Playback::is_playing) {
            // Playing from the end starts again at the beginning, which `toggle_playing` did.
            self.moved();
            self.start_ticker();
        } else {
            self.run.update_value(|run| run.ticker = None);
        }
    }

    pub fn set_speed(self, speed: f32) {
        self.change_playback(|playback| playback.set_speed(speed));
    }

    /// Moves the speed one step along the ladder, and says the new speed on `toasts`.
    pub fn step_speed(self, step: i32, toasts: Option<Toasts>) {
        // The message a speed step says, which the next step's replaces.
        const SPEED_TOAST: &str = "replay-renderer-speed";

        if self.change_playback(|playback| playback.step_speed(step))
            && let Some(toasts) = toasts
        {
            let said = speed_label(self.playback.with_untracked(Playback::speed));
            toasts.show(Notice::info(said).keyed(ToastKey::new(SPEED_TOAST)));
        }
    }

    fn start_ticker(self) {
        self.with_run(|run| {
            run.ticker = run
                .timers
                .as_ref()
                .map(|timers| Ticker::start(timers, FRAME_INTERVAL, move |elapsed| self.tick(elapsed)));
        });
    }

    /// Moves playback on by `elapsed` of real time at its speed, and draws where it got to.
    fn tick(self, elapsed: Duration) {
        let Some(track) = self.track_untracked() else { return };
        // The events either side of a moment, which the event controls are refused by.
        let neighbours = |at: f32| {
            self.events.with_untracked(|events| {
                (events.previous(at).map(|event| event.clock.0), events.next(at).map(|event| event.clock.0))
            })
        };
        let before = self.playback.with_untracked(|playback| playback.elapsed(&track));
        let tick = self
            .playback
            .try_maybe_update(|playback| {
                let tick = playback.advance(&track, elapsed);
                // What reads playback (the scrubber, the clock, the event controls) changes with
                // the frame or the second shown, or as an event is passed, not with every draw
                // between two frames.
                let told = match tick {
                    Tick::Moved => {
                        let now = playback.elapsed(&track);
                        now.floor() != before.floor() || neighbours(now) != neighbours(before)
                    }
                    Tick::Advanced | Tick::Finished => true,
                    Tick::Idle => false,
                };
                (told, tick)
            })
            .unwrap_or(Tick::Idle);
        match tick {
            Tick::Moved => self.ask_frame(),
            Tick::Advanced => self.moved(),
            Tick::Finished => {
                self.run.update_value(|run| run.ticker = None);
                self.moved();
            }
            Tick::Idle => self.run.update_value(|run| run.ticker = None),
        }
    }

    /// Shows a different part of the map, and redraws, so a zoom shows while paused.
    pub fn set_view(self, view: MapViewport) {
        let changed = self.change_map(|map| map.set_view(view));
        if changed {
            self.draw();
        }
    }

    pub fn zoom_to(self, zoom: f32) {
        let changed = self.change_map(|map| map.zoom_to(zoom));
        if changed {
            self.draw();
        }
    }

    /// Records where the frame sits on screen, which every pointer position is read against.
    ///
    /// Draws again when the frame on screen no longer suits the element, paused or not: a resize
    /// reshapes a zoomed view, and changes how many pixels a sharp frame needs.
    pub fn place(self, bounds: ElementBounds) {
        if !self.is_open() {
            return;
        }

        let Some(frame) = self.frame_size.try_get_untracked() else { return };
        let placement = frame.map(|frame| Placement { bounds, frame });
        let suited = |map: &MapView| (map.shaped_view(), map.render_scale());
        let Some(before) = self.map.with_untracked(|map| (map.placement() != placement).then(|| suited(map))) else {
            return;
        };
        self.map.update(|map| map.set_placement(placement));

        if self.map.with_untracked(suited) != before {
            self.ask_frame();
        }
    }

    /// The wheel turns a ship being placed, and otherwise zooms about whatever is under the pointer.
    pub fn wheel(self, position: WindowPoint, delta_y: f32) {
        if !self.is_open() {
            return;
        }

        let turned = self
            .annotator
            .try_maybe_update(|annotator| {
                let turned = annotator.turn_ship_in_hand(delta_y);
                (turned, turned)
            })
            .unwrap_or(false);
        if turned {
            self.draw();
            return;
        }

        let Some(origin) = self.map_origin.try_get_untracked() else { return };
        let wheel = self
            .map
            .try_maybe_update(|map| {
                let wheel = map.zoom_by_wheel(position, delta_y, origin);
                (wheel == Wheel::Zoomed, wheel)
            })
            .unwrap_or(Wheel::Ignored);
        if wheel == Wheel::Zoomed {
            self.draw();
        }
    }

    /// A primary press on the map: the tool in hand, a handle, a move, or a pan.
    pub fn pointer_down(self, position: WindowPoint) {
        if !self.is_open() {
            return;
        }
        self.menu.set(None);
        let origin = self.map_origin.get_untracked();
        let link = self.collab.get_untracked();
        let map = self.map.get_untracked();
        let down = self
            .annotator
            .try_maybe_update(|annotator| {
                let down = annotator.pointer_down(&link, &map, origin, position);
                (!matches!(down, PointerDown::OffMap | PointerDown::Unclaimed), down)
            })
            .unwrap_or(PointerDown::OffMap);
        match down {
            PointerDown::Stroked | PointerDown::Wrote => self.draw(),
            PointerDown::Unclaimed => {
                self.change_map(|map| map.start_pan(position));
            }
            PointerDown::OffMap | PointerDown::Turning | PointerDown::Moving => {}
        }
    }

    /// The pointer moved. `held` is whether the primary button is down, `straight` whether a
    /// straight line is asked for.
    pub fn pointer_move(self, position: WindowPoint, held: bool, straight: bool) {
        if !self.is_open() {
            return;
        }
        self.report_cursor(position);
        self.update_hover(position);

        let origin = self.map_origin.get_untracked();
        let link = self.collab.get_untracked();
        let map = self.map.get_untracked();
        let moved = self
            .annotator
            .try_maybe_update(|annotator| {
                let moved = annotator.pointer_move(&link, &map, origin, position, held, straight);
                (matches!(moved, PointerMove::Turned | PointerMove::Moved | PointerMove::Stroked), moved)
            })
            .unwrap_or(PointerMove::Unclaimed);
        match moved {
            PointerMove::Turned | PointerMove::Moved | PointerMove::Stroked => self.draw(),
            // A part-drawn shape follows the pointer.
            PointerMove::Held => self.draw(),
            PointerMove::Unclaimed => {
                if self.change_map(|map| map.pan_to(position, held)) {
                    self.draw();
                }
            }
        }
    }

    pub fn pointer_up(self, position: WindowPoint) {
        if !self.is_open() {
            return;
        }
        self.change_map(|map| {
            let panning = map.is_panning();
            map.end_pan();
            panning
        });
        let origin = self.map_origin.get_untracked();
        let link = self.collab.get_untracked();
        let map = self.map.get_untracked();
        let changed = self
            .annotator
            .try_maybe_update(|annotator| {
                let before = annotator.pointer_look(&link);
                let up = annotator.pointer_up(&link, &map, origin, position);
                let changed = up != PointerUp::Nothing || annotator.pointer_look(&link) != before;
                (changed, changed)
            })
            .unwrap_or(false);
        if changed {
            self.draw();
        }
    }

    /// A click on the map. `add` adds to what is picked; `count` is how many clicks this ends.
    pub fn click(self, position: WindowPoint, add: bool, count: usize) {
        if !self.is_open() {
            return;
        }

        // A roster row is not the map: a click there opens or closes its card and nothing else,
        // and the second click of a double click does nothing.
        if let Some(row) = self.roster_row_under(position) {
            if count == 1 {
                self.toggle_card(row);
            }
            return;
        }
        if self.card.with_untracked(Option::is_some) {
            self.card.set(None);
        }
        let Some(origin) = self.map_origin.try_get_untracked() else { return };
        // With no tool in hand, a double click on a ship pins it rather than resetting the view.
        let pinning = if count >= 2 && !self.annotator.with_untracked(Annotator::has_tool) {
            self.ship_under(position)
        } else {
            None
        };
        let count = if pinning.is_some() { 1 } else { count };
        let link = self.collab.get_untracked();
        let map = self.map.get_untracked();
        let mut click = Click::Ignored;
        self.annotator.update(|annotator| click = annotator.click(&link, &map, origin, position, add, count));
        match (click, pinning) {
            (Click::ResetView, _) => self.set_view(MapViewport::default()),
            (Click::Ignored, Some(ship)) => self.toggle_pin(ship),
            (Click::Stroked | Click::Picked | Click::Ignored, _) => self.draw(),
        }
    }

    /// Pins `entity_id`'s ship, or lets it go when it is the pinned one.
    pub fn toggle_pin(self, entity_id: EntityId) {
        self.pin(toggled(self.pinned.get_untracked(), entity_id));
    }

    /// Keeps `entity_id`'s ship in focus, or none, drawing again when that changes.
    fn pin(self, entity_id: Option<EntityId>) {
        if self.pinned.get_untracked() != entity_id {
            self.pinned.set(entity_id);
            self.draw();
        }
    }

    /// The roster row the frame on screen drew under `position`.
    fn roster_row_under(self, position: WindowPoint) -> Option<RosterRowAt> {
        let canvas = self.map.with_untracked(|map| map.canvas_point(position))?;
        self.with_run_value(|run| roster_row_at(&run.regions, canvas)).flatten()
    }

    /// Opens `row`'s card, or closes it when it is the one open, and draws the row's new style.
    fn toggle_card(self, row: RosterRowAt) {
        let open = self.card.with_untracked(|card| card.as_ref().map(|card| card.entity_id));
        let card = toggled(open, row.entity_id).and_then(|entity_id| {
            let track = self.track_untracked()?;
            let at = self.playback.with_untracked(Playback::at);
            let (ship_name, player_name) = drawn_names(track.commands(at)?, entity_id)?;
            Some(PlayerCard { entity_id, ship_name, player_name, anchor: CardAnchor::Row(row.rect) })
        });
        self.card.set(card);
        self.draw();
    }

    /// Opens the card of `entity_id`'s events beside its ship on the map, or closes it when it is
    /// the one open, closing the ship's menu.
    pub fn toggle_events(self, entity_id: EntityId) {
        self.menu.set(None);
        let open = self.card.with_untracked(|card| card.as_ref().map(|card| card.entity_id));
        let card = toggled(open, entity_id).and_then(|entity_id| {
            let commands = self.frame_commands()?;
            let (ship_name, player_name) = drawn_names(&commands, entity_id)?;
            let at = ship_point(&commands, entity_id)?;
            Some(PlayerCard { entity_id, ship_name, player_name, anchor: CardAnchor::Ship(at) })
        });
        self.card.set(card);
        self.draw();
    }

    /// Closes the open card, if there is one, and draws its row unopened.
    pub fn close_card(self) {
        if self.card.with_untracked(Option::is_some) {
            self.card.set(None);
            self.draw();
        }
    }

    /// Which roster rows are pointed at, opened and pinned, and which ships the map is focused
    /// on, which is how the next frame draws them. The ships they aim at are focused too, once a
    /// draw has read them off the frame.
    pub fn roster_focus(self) -> RosterFocus {
        let hovered = self.with_run_value(|run| run.hovered_row).flatten();
        let expanded = self.card.try_with_untracked(|card| card.as_ref().map(|card| card.entity_id)).flatten();
        let pinned = self.pinned.try_get_untracked().flatten();
        let map = [pinned, self.hovered_ship()]
            .into_iter()
            .flatten()
            .fold(MapFocus::default(), |map, ship| map.with(ship, None));

        RosterFocus { hovered, expanded, pinned, map }
    }

    /// The ship under the pointer: the one whose roster row is under it, else the one whose icon
    /// is.
    pub fn hovered_ship(self) -> Option<EntityId> {
        self.with_run_value(|run| run.hovered_row.or(run.hovered_ship)).flatten()
    }

    /// The pointer left the map.
    pub fn pointer_left(self) {
        if !self.is_open() {
            return;
        }

        let Some(link) = self.collab.try_get_untracked() else { return };
        self.run.update_value(|run| run.cursor.report(&link, None));
        if self.hovered.with_untracked(Option::is_some) {
            self.hovered.set(None);
        }
        if self.hovered_supports.with_untracked(Option::is_some) {
            self.hovered_supports.set(None);
        }
        self.run.update_value(|run| run.pointer = None);
        self.focus(None, None);
    }

    /// Focuses the map on the ship of the roster row `row`, else on the ship icon `ship`, or on
    /// none, drawing again when that changes.
    fn focus(self, row: Option<EntityId>, ship: Option<EntityId>) {
        let ship = if row.is_some() { None } else { ship };
        let changed = self
            .with_run(|run| {
                let was = (run.hovered_row, run.hovered_ship);
                run.hovered_row = row;
                run.hovered_ship = ship;
                was != (row, ship)
            })
            .unwrap_or(false);
        if changed {
            self.draw();
        }
    }

    /// The live ship whose icon is under `position` in the frame as drawn at playback's clock.
    fn ship_under(self, position: WindowPoint) -> Option<EntityId> {
        let origin = self.map_origin.try_get_untracked()?;
        let at = self.map.with_untracked(|map| map.map_point(position, origin))?;
        let track = self.track_untracked()?;
        let (frame, clock) = self.playback.with_untracked(|playback| (playback.at(), playback.clock(&track)));
        let motion = self.motion(&track, frame)?;
        let ships: Vec<DrawCommand> =
            motion.commands_at(&track, clock, |command| matches!(command, DrawCommand::Ship { .. })).collect();

        ship_at(&ships, at).map(|ship| ship.entity_id)
    }

    /// Focuses the map on the row, and reads the support badge, under where the pointer last was
    /// in the frame on screen: rows move as ships sink, badges move with their ships and come and
    /// go with their supports, and rows go when the rosters are turned off, under a pointer at rest.
    fn refocus_row(self) {
        let Some(pointer) = self.with_run_value(|run| run.pointer).flatten() else { return };
        let Some(canvas) = self.map.with_untracked(|map| map.canvas_point(pointer)) else { return };
        let (row, badge) = self
            .with_run_value(|run| (roster_row_at(&run.regions, canvas), support_badge_at(&run.regions, canvas)))
            .unwrap_or_default();
        let row = row.map(|row| row.entity_id);
        let ship = if row.is_none() { self.ship_under(pointer) } else { None };
        self.focus(row, ship);
        self.hover_supports(badge, pointer);
    }

    /// Shows the supports on `entity_id`'s ship in a card at the pointer, or none.
    fn hover_supports(self, entity_id: Option<EntityId>, position: WindowPoint) {
        let at = self.map.with_untracked(|map| map.to_element(position)).unwrap_or_default();
        let now = entity_id.map(|entity_id| HoveredSupports { entity_id, at });
        if self.hovered_supports.with_untracked(|shown| *shown != now) {
            self.hovered_supports.set(now);
        }
    }

    /// A secondary press on the map: puts down the tool in hand and drops what was half-drawn,
    /// or with no tool opens the per-ship menu on whatever was pressed.
    pub fn secondary_press(self, position: WindowPoint) {
        if !self.is_open() {
            return;
        }

        if self.annotator.with_untracked(Annotator::has_tool) {
            self.take_up(Tool::None);
            return;
        }
        let Some(origin) = self.map_origin.try_get_untracked() else { return };
        let Some(at) = self.map.with_untracked(|map| map.map_point(position, origin)) else { return };
        let picked = self.frame_commands().and_then(|commands| ship_at(&commands, at));
        self.menu.set(picked.map(|ship| ShipMenu::open(ship, position)));
    }

    /// What is drawn of the battle where playback is, every layer included: the baked frame at or
    /// before it, moved on to its clock.
    pub fn frame_commands(self) -> Option<Vec<DrawCommand>> {
        let track = self.track_untracked()?;
        let (at, clock) = self.playback.with_untracked(|playback| (playback.at(), playback.clock(&track)));
        let motion = self.motion(&track, at)?;

        Some(motion.commands_at(&track, clock, |_| true).collect())
    }

    /// Every support working on `entity_id`'s ship as the frame where playback is draws it, moved
    /// on to playback's clock, so a hover reads what the badges show between baked frames.
    /// Reactive.
    pub fn ship_supports_at(self, entity_id: EntityId) -> Vec<SupportReading> {
        let Some(track) = self.track() else { return Vec::new() };
        let (at, clock) = self.playback.with(|playback| (playback.at(), playback.clock(&track)));
        let Some(motion) = self.motion(&track, at) else { return Vec::new() };
        let keep = |command: &DrawCommand| {
            matches!(command, DrawCommand::TeamRoster { .. } | DrawCommand::SupportBadge { .. })
        };
        let commands: Vec<DrawCommand> = motion.commands_at(&track, clock, keep).collect();

        ship_supports(&commands, entity_id)
    }

    /// The consumable slots of `entity_id`'s ship as the frame drawn at playback's clock reads
    /// them. `None` when the ship has no roster row.
    pub fn ship_consumables_at(self, entity_id: EntityId) -> Option<Vec<ConsumableSlotReading>> {
        let track = self.track()?;
        let (at, clock) = self.playback.with(|playback| (playback.at(), playback.clock(&track)));
        let motion = self.motion(&track, at)?;
        let rosters: Vec<DrawCommand> =
            motion.commands_at(&track, clock, |command| matches!(command, DrawCommand::TeamRoster { .. })).collect();

        ship_consumables(&rosters, entity_id)
    }

    /// How frame `at` of `track` moves on to the next, worked out once for every draw between the
    /// two.
    fn motion(self, track: &Arc<Track>, at: FrameIndex) -> Option<Arc<FrameMotion>> {
        self.with_run(|run| {
            if let Some(held) = &run.motion
                && held.motion.base() == at
                && held.track.upgrade().is_some_and(|held_track| Arc::ptr_eq(&held_track, track))
            {
                return Some(Arc::clone(&held.motion));
            }
            let motion = Arc::new(FrameMotion::between(track, at)?);
            run.motion = Some(HeldMotion { track: Arc::downgrade(track), motion: Arc::clone(&motion) });
            Some(motion)
        })
        .flatten()
    }

    /// Drops a ping where the pointer is, shown here and to everyone in the session.
    pub fn ping(self, position: WindowPoint) {
        if !self.is_open() {
            return;
        }

        let Some(origin) = self.map_origin.try_get_untracked() else { return };
        let Some((x, y)) = self.map.with_untracked(|map| map.map_point(position, origin)) else { return };
        self.collab.with_untracked(|link| link.send_ping([x, y]));
        self.follow_collab();
    }

    /// Changes whose trails and ranges are drawn, and redraws. A session is told whichever
    /// changed. Refused, as a toggle is, while the host has locked the settings.
    pub fn choose(self, apply: impl FnOnce(&mut ShipChoices, &[String], &mut RenderOptions)) {
        if !self.is_open() || self.collab.with_untracked(CollabLink::settings_locked) {
            return;
        }
        let was = self.choices.get_untracked();
        self.change_choices(apply);
        self.send_choices(&was);
    }

    /// Changes whose trails and ranges are drawn, and redraws, without telling a session.
    fn change_choices(self, apply: impl FnOnce(&mut ShipChoices, &[String], &mut RenderOptions)) {
        let drawn = self.drawn_ships();
        let mut layers = self.layers.get_untracked();
        self.choices.update(|choices| apply(choices, &drawn, &mut layers.options));
        self.follow_layout(&mut layers.options);
        self.store_layers(layers);
        self.draw();
    }

    /// Tells a session the per-ship choices that differ from `was`.
    fn send_choices(self, was: &ShipChoices) {
        let link = self.collab.get_untracked();
        if !link.is_active() {
            return;
        }
        let now = self.choices.get_untracked();
        if now.trail_hidden() != was.trail_hidden() {
            link.send_trail_overrides(now.trail_hidden().iter().cloned().collect());
        }
        if now.ship_ranges() != was.ship_ranges() {
            let Some(track) = self.track_untracked() else { return };
            link.send_range_overrides(range_overrides(&now, &ship_names(&track.frames)));
        }
    }

    /// The players whose ships are on the frame on screen.
    pub fn drawn_ships(self) -> Vec<String> {
        let Some(track) = self.track_untracked() else { return Vec::new() };
        let at = self.playback.with_untracked(Playback::at);
        track.commands(at).map(drawn_ships).unwrap_or_default()
    }

    /// Changes the annotations through the tool state and the session, and redraws. `None` once
    /// the session has closed.
    pub fn annotate<T>(self, apply: impl FnOnce(&mut Annotator, &CollabLink) -> T) -> Option<T> {
        if !self.is_open() {
            return None;
        }

        let link = self.collab.try_get_untracked()?;
        let out = self.annotator.try_update(|annotator| apply(annotator, &link))?;
        self.draw();

        Some(out)
    }

    /// Takes up `tool`, or puts the one in hand down with `Tool::None`.
    pub fn take_up(self, tool: Tool) {
        if tool != Tool::None && self.collab.with_untracked(CollabLink::annotations_locked) {
            return;
        }
        self.annotate(|annotator, _| annotator.take_up(tool));
    }

    /// Hands this viewport a session to talk to, or takes one away. What was drawn before stays
    /// on the map.
    pub fn set_collab(self, link: CollabLink) {
        if !self.is_open() {
            return;
        }

        let old = self.collab.get_untracked();
        let carried = old.annotations_held();
        let closed = self
            .with_run(|run| {
                run.share_generation.next();
                run.cursor = CursorReport::new();
                // A new session counts its versions afresh.
                run.display_seen = DisplayVersions::NONE;
                run.placed = PlacedRangesReport::new();
                std::mem::take(&mut run.shared).then_some(run.replay_id)
            })
            .flatten();
        // Peers on the old session stop listing this playback.
        if let Some(replay_id) = closed {
            old.close_replay(replay_id);
        }
        link.adopt(carried);
        self.collab.set(link);
        self.share_playback();
        self.follow_collab();
        self.draw();
    }

    /// Starts or stops the redraw a running session or a ping needs: a peer's pointer and a ping's
    /// ripple move without anything here touching them, and the session's display settings change
    /// under it.
    fn follow_collab(self) {
        if !self.is_open() {
            return;
        }

        let link = self.collab.get_untracked();
        if link.is_active() {
            link.hold_display(&self.layers.with_untracked(Layers::collab_display));
            self.follow_session_display();
        }
        self.with_run(|run| {
            if !link.is_active() && !link.has_pings() {
                run.collab_ticker = None;
                return;
            }
            if run.collab_ticker.is_some() {
                return;
            }
            run.collab_ticker = run.timers.as_ref().map(|timers| {
                timers.set_interval(COLLAB_TICK, move || {
                    let (active, pinged) = self.collab.with_untracked(|link| {
                        // Read before the shedding, so the redraw that takes the last ripple off
                        // still happens.
                        let pinged = link.has_pings();
                        link.drop_stale_pings(std::time::Duration::from_secs_f32(PING_SECONDS));
                        (link.is_active(), pinged)
                    });
                    if active {
                        self.follow_session_display();
                        self.report_placed_ranges();
                    }
                    if active || pinged {
                        self.collab_frame.update(|frame| *frame = frame.wrapping_add(1));
                    } else {
                        self.run.update_value(|run| run.collab_ticker = None);
                    }
                })
            });
        });
    }

    /// Takes up the display settings the session holds where they have changed since last
    /// looked at, over whatever the reader had chosen.
    ///
    /// The per-ship ranges name ships by entity, so they wait for the track that says whose ship
    /// each entity is.
    fn follow_session_display(self) {
        let link = self.collab.get_untracked();
        let Some(seen) = self.with_run_value(|run| run.display_seen) else { return };
        let versions = link.display_versions();
        if versions == seen {
            return;
        }
        let track = self.track_untracked();
        let mut layers = self.layers.get_untracked();
        let mut choices = self.choices.get_untracked();
        let mut taken = seen;

        if versions.settings > seen.settings
            && let Some(settings) = link.display_settings()
        {
            settings.value.apply_to(&mut layers.options, &mut layers.show_dead_ships);
            taken.settings = settings.version;
        }
        if versions.ranges > seen.ranges
            && let Some(track) = &track
            && let Some(ranges) = link.range_overrides()
        {
            adopt_range_overrides(&ranges.value, &ship_names(&track.frames), &mut choices, &mut layers.options);
            taken.ranges = ranges.version;
        }
        if versions.trails > seen.trails
            && let Some(trails) = link.trail_overrides()
        {
            adopt_trail_overrides(&trails.value, &mut choices, &mut layers.options);
            taken.trails = trails.version;
        }
        if taken == seen {
            return;
        }

        self.with_run(|run| run.display_seen = taken);
        self.choices.set(choices);
        self.follow_layout(&mut layers.options);
        self.store_layers(layers);
        self.draw();
    }

    /// Bakes and reads the battle again when player names are anonymized or shown again, since
    /// the names are drawn into the baked frames. The per-ship choices are keyed by the names
    /// drawn, so they start over, and an open armor viewer is shown the new names once the bake
    /// lands.
    fn follow_names(self) {
        let Some((owner, settings)) = self.with_run_value(|run| (run.owner.clone(), run.services.settings)) else {
            return;
        };
        let effect = owner.with(|| {
            RenderEffect::new(move |previous: Option<NameDisplay>| {
                let names = settings.name_display();
                if self.is_open() && previous.is_some_and(|previous| previous != names) {
                    self.menu.set(None);
                    self.hovered.set(None);
                    self.choices.set(ShipChoices::new());
                    // The events on screen carry the old names until the new scan lands.
                    self.events.update(BattleEvents::forget_events);
                    self.with_run(|run| run.armor_renamed = run.armor.as_ref().map(ArmorFollow::entity_id));
                    self.start_bake();
                    self.start_event_scan();
                }
                names
            })
        });
        self.with_run(|run| run.names_effect = Some(effect));
    }

    /// Tells the session this playback is open. The map art travels with it, since a peer may not
    /// have the build the replay was recorded on, and so does the recording player's silhouette,
    /// which a web client draws its stats panel with.
    fn share_playback(self) {
        let link = self.collab.get_untracked();
        if !link.broadcasts_frames() {
            return;
        }
        let Some(track) = self.track_untracked() else { return };
        let Some((replay_id, title, game_data)) = self
            .with_run(|run| {
                if run.shared {
                    return None;
                }
                let game_data = run.game_data.clone()?;
                run.shared = true;
                Some((run.replay_id, run.title.clone(), game_data))
            })
            .flatten()
        else {
            return;
        };
        let Some(generation) = self.with_run_value(|run| run.share_generation) else { return };
        self.spawn(async move {
            let prepared =
                long_job(move || (shared_replay(replay_id, title, &track, &game_data), track_silhouette(&track))).await;
            let (shared, silhouette) = match prepared {
                Ok(prepared) => prepared,
                Err(err) => {
                    tracing::warn!(%err, "replay renderer: the replay was not prepared for the session");
                    return;
                }
            };
            // The link this was prepared for has been replaced.
            if self.with_run_value(|run| run.share_generation) != Some(generation) {
                return;
            }
            if let Some(shared) = shared {
                link.announce_replay(shared);
            }
            if let Some(silhouette) = silhouette {
                link.send_silhouette(silhouette);
            }
        });
    }

    fn report_cursor(self, position: WindowPoint) {
        let link = self.collab.get_untracked();
        if !link.is_active() {
            return;
        }
        let origin = self.map_origin.get_untracked();
        let pos = self.map.with_untracked(|map| map.map_point(position, origin)).map(|(x, y)| [x, y]);
        let at = self.cursor_scope().zip(pos).map(|(scope, pos)| CursorAt { scope, pos });
        self.run.update_value(|run| run.cursor.report(&link, at));
    }

    /// This playback as the window a pointer is over, by the id the session is told it under.
    pub fn cursor_scope(self) -> Option<CursorScope> {
        self.with_run_value(|run| run.replay_id.cursor_scope())
    }

    /// Reads the roster icon or support badge under the pointer, and focuses the map on the ship
    /// whose row it is over.
    fn update_hover(self, position: WindowPoint) {
        self.run.update_value(|run| run.pointer = Some(position));
        let Some(track) = self.track_untracked() else { return };
        let at = self.playback.with_untracked(Playback::at);
        let (canvas, element) = self.map.with_untracked(|map| (map.canvas_point(position), map.to_element(position)));
        let (found, row, badge) = match (canvas, track.commands(at)) {
            (Some(canvas), Some(commands)) => self
                .with_run_value(|run| {
                    (
                        consumable_at(&run.regions, commands, canvas),
                        roster_row_at(&run.regions, canvas),
                        support_badge_at(&run.regions, canvas),
                    )
                })
                .unwrap_or_default(),
            _ => (None, None, None),
        };
        let row = row.map(|row| row.entity_id);
        let ship = if row.is_none() { self.ship_under(position) } else { None };
        self.focus(row, ship);
        self.hover_supports(badge, position);
        let changed = self
            .hovered
            .with_untracked(|hovered| hover_changed(hovered.as_ref().map(|shown| &shown.hover), found.as_ref()));
        let anchor = element.unwrap_or_default();
        if changed {
            self.hovered.set(found.map(|hover| HoveredConsumable { hover, at: anchor }));
        } else if found.is_some() {
            // The same icon: the reading follows the pointer.
            self.hovered.update(|hovered| {
                if let Some(hovered) = hovered.as_mut() {
                    hovered.at = anchor;
                }
            });
        }
        // The ship card follows the pointer, which may move without the ship under it changing.
        if self.ship_card.with_untracked(|card| card.as_ref().is_some_and(|card| card.at != anchor)) {
            self.ship_card.update(|card| {
                if let Some(card) = card.as_mut() {
                    card.at = anchor;
                }
            });
        }
    }

    /// Opens the armor viewer on a ship and follows it from then on, closing the ship's menu. The
    /// menu stays open when there is no armor to show.
    pub fn show_armor(self, entity_id: EntityId) {
        let Some((shown, listener)) = self.follow_armor_of(entity_id) else { return };
        if let Some(listener) = listener {
            listener(ArmorRequest::Show(shown));
        }
        self.menu.set(None);
    }

    /// Shows the ship an open armor viewer followed again, from the bake that renamed its players.
    fn show_renamed_armor(self) {
        let Some(entity_id) = self.with_run(|run| run.armor_renamed.take()).flatten() else { return };
        let Some((shown, Some(listener))) = self.follow_armor_of(entity_id) else { return };
        listener(ArmorRequest::Renamed(shown));
    }

    /// Follows `entity_id` with the armor viewer from where playback is, and says what to show and
    /// who to tell. `None` when the ship has no armor to show.
    fn follow_armor_of(self, entity_id: EntityId) -> Option<(ShowArmor, Option<ArmorListener>)> {
        let track = self.track_untracked()?;
        let at = self.playback.with_untracked(Playback::at);
        let clock = GameClock(track.seconds_at(at));
        let commands = track.commands(at)?;
        let game_data = self.run.with_value(|run| run.game_data.clone())?;
        let (follow, shown) = self
            .events
            .with_untracked(|events| ArmorFollow::start(entity_id, commands, events.shots(), clock, &game_data))?;
        let listener = self.with_run(|run| {
            run.armor = Some(follow);
            run.on_armor.as_ref().map(Rc::clone)
        });

        Some((shown, listener.flatten()))
    }

    fn follow_armor(self) {
        let Some(track) = self.track_untracked() else { return };
        // Hits are what the viewer shows, and a frame shows the hits taken by its own clock.
        let clock = GameClock(track.seconds_at(self.playback.with_untracked(Playback::at)));
        let followed = self.with_run(|run| {
            let followed = run.armor.as_mut()?.follow(clock)?;
            Some((followed, Rc::clone(run.on_armor.as_ref()?)))
        });
        if let Some((followed, listener)) = followed.flatten() {
            listener(ArmorRequest::Followed(followed));
        }
    }

    /// Draws where playback is, and puts it in front of the session, unless a frame is already
    /// being drawn, in which case that one draws again as it finishes.
    ///
    /// Every draw is sent, at its own clock: a playing viewport draws at `FRAME_INTERVAL`, the rate
    /// a host sends frames at, so a watcher sees the battle move as smoothly as the host does.
    pub fn draw(self) {
        self.ask_frame();
    }

    fn ask_frame(self) {
        #[cfg(test)]
        self.with_run(|run| run.frames_asked += 1);
        self.draw_shared();
    }

    /// How many frames have been asked for since the session opened.
    #[cfg(test)]
    pub fn frames_asked(self) -> u64 {
        self.run.with_value(|run| run.frames_asked)
    }

    fn draw_shared(self) {
        let Some(track) = self.track_untracked() else { return };
        let Some(game_data) = self.with_run_value(|run| run.game_data.clone()).flatten() else { return };
        let Some(DrawStart { renderer, generation, draw, layout }) = self
            .with_run(|run| {
                let Some(renderer) = run.renderers.pop() else {
                    run.redraw_wanted = true;
                    return None;
                };
                // This draw is of the newest state, which is what any earlier ask wanted.
                run.redraw_wanted = false;
                Some(DrawStart {
                    renderer,
                    generation: run.renderer_generation,
                    draw: run.draw_generation.next(),
                    layout: run.layout,
                })
            })
            .flatten()
        else {
            return;
        };

        let (at, clock, animation_clock) = self
            .playback
            .with_untracked(|playback| (playback.at(), playback.clock(&track), playback.animation_clock(&track)));
        let Some(motion) = self.motion(&track, at) else {
            self.run.update_value(|run| run.renderers.push(renderer));
            return;
        };
        let link = self.collab.get_untracked();
        let placed = resolve_placed_ships(&link.annotations(), &track, &game_data);
        let aim_of = |ship: EntityId| {
            let aimed = move |command: &DrawCommand| matches!(command, DrawCommand::ShipAim { entity_id, .. } if *entity_id == ship);
            motion.commands_at(&track, clock, aimed).next()
        };
        let target_of = |aim: &Option<DrawCommand>| match aim {
            Some(DrawCommand::ShipAim { target, .. }) => target.map(|target| target.entity_id),
            _ => None,
        };
        let pinned = self.pinned.get_untracked();
        let hovered = self.hovered_ship();
        let pinned_aim = pinned.and_then(aim_of);
        // A hovered ship that is the pinned one has its aim read already.
        let hovered_aim = hovered.filter(|ship| pinned != Some(*ship)).and_then(aim_of);
        let mut focus = self.roster_focus();
        focus.map = [(pinned, target_of(&pinned_aim)), (hovered, target_of(&hovered_aim))]
            .into_iter()
            .filter_map(|(ship, target)| Some((ship?, target)))
            .fold(MapFocus::default(), |map, (ship, target)| map.with(ship, target));
        // The hovered ship's card: the pinned one has none of its own.
        let card_aim = if hovered == pinned { pinned_aim.as_ref() } else { hovered_aim.as_ref() };
        self.read_card(hovered, card_aim, track.commands(at).unwrap_or_default());
        let drawn_on = self.annotator.with_untracked(|annotator| {
            let mut drawn_on = annotator.picked_halos(&link);
            drawn_on.extend(annotator.overlay_commands(&link, &track, &placed));
            // Over the battle's own layers, so the line is not lost under the icons it crosses.
            drawn_on.extend(pinned_aim);
            drawn_on.extend(hovered_aim);
            drawn_on
        });
        let (options, show_dead_ships, animation) = self.layers.with_untracked(|layers| {
            let options = fit_to_canvas(&layers.options, layout).into_owned();
            let animation = animation_clock.filter(|_| options.animations);
            (options, layers.show_dead_ships, animation)
        });
        let choices = self.choices.get_untracked();
        self.broadcast(&track, &motion, clock, placed);
        // The ship of a card opened from the map, where this frame draws it: the card follows the
        // frame on screen, not playback, which may have moved on by the time the frame lands.
        let card_ship = self
            .card
            .with_untracked(|card| {
                card.as_ref().filter(|card| matches!(card.anchor, CardAnchor::Ship(_))).map(|card| card.entity_id)
            })
            .and_then(|entity_id| {
                let ship =
                    |command: &DrawCommand| matches!(command, DrawCommand::Ship { .. } | DrawCommand::DeadShip { .. });
                let ships: Vec<DrawCommand> = motion.commands_at(&track, clock, ship).collect();
                Some(CardShip { entity_id, at: ship_point(&ships, entity_id)? })
            });

        let (view, scale) = self.map.with_untracked(|map| (map.shaped_view(), map.render_scale()));
        let ui = zgui::task::ui();

        // Start raster work without waiting for another UI frame, and wake the UI when it lands. The
        // frame's commands are gathered there too: that copies every command the frame draws.
        drop(long_job(move || {
            let drawn = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let shown = raster_commands(&track, &motion, clock, &options, show_dead_ships, &choices, drawn_on);
                let mut drawing = renderer.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                let mut bgra = Vec::new();
                let drawn = drawing.render_regions_bgra(view, scale, focus, animation, &shown, &mut bgra);
                let (width, height) = drawn.pixels;
                let size = FrameSize { width: drawn.canvas.0, height: drawn.canvas.1 };

                RasterOutput {
                    frame: BgraFrame::from_bgra(width, height, bgra),
                    size,
                    regions: drawn.regions,
                    drawn_at: at,
                    card_ship,
                }
            }))
            .map_err(|payload| JobPanicked { report: PanicReport::caught(payload.as_ref()) });
            ui.post(move || {
                if !self.is_open() {
                    return;
                }
                match drawn {
                    Ok(drawn) => self.finish_draw(generation, draw, renderer, drawn),
                    Err(err) => self.fail_draw(generation, &err),
                }
            });
        }));
    }

    /// Ends the viewport's playback after a draw panicked. The renderer it drew with is dropped,
    /// as the panic may have left it half way through a frame, and drawing again would panic on
    /// every frame.
    fn fail_draw(self, generation: Generation, err: &JobPanicked) {
        if self.with_run_value(|run| run.renderer_generation == generation) != Some(true) {
            return;
        }
        self.playback.update(|playback| playback.stop());
        self.status.set(Status::Failed(t!("ui-replay-renderer-draw_failed", reason = err.to_string()).into_owned()));
    }

    /// Shows the card for `ship`, with what its `aim` reads, named as the frame `commands` names
    /// its target, at the pointer; or none.
    fn read_card(self, ship: Option<EntityId>, aim: Option<&DrawCommand>, commands: &[DrawCommand]) {
        let pointer = self.with_run_value(|run| run.pointer).flatten();
        let at = pointer.and_then(|pointer| self.map.with_untracked(|map| map.to_element(pointer)));
        let aim = aim.and_then(|aim| aim_reading(commands, aim));
        let now = ship.zip(at).map(|(entity_id, at)| ShipCard { entity_id, aim, at });
        if self.ship_card.with_untracked(|shown| *shown != now) {
            self.ship_card.set(now);
        }
    }

    fn finish_draw(
        self,
        generation: Generation,
        draw: Generation,
        renderer: SharedPreviewRenderer,
        drawn: RasterOutput,
    ) {
        let RasterOutput { frame, size, regions, drawn_at, card_ship } = drawn;
        let newest = self.with_run(|run| {
            // Drawn on a canvas a layout change replaced: neither the frame nor the renderer is wanted.
            if run.renderer_generation != generation {
                return false;
            }
            run.renderers.push(renderer);
            // A draw that started later has already put a newer frame on screen.
            if draw < run.shown_draw {
                return false;
            }
            run.shown_draw = draw;
            run.regions = regions;
            true
        });
        let Some(newest) = newest else { return };
        if newest {
            self.sink().push(frame);
            if self.frame_size.get_untracked() != Some(size) {
                self.frame_size.set(Some(size));
                let bounds = self.map.with_untracked(|map| map.placement().map(|placement| placement.bounds));
                if let Some(bounds) = bounds {
                    self.place(bounds);
                }
            }
            self.follow_card(drawn_at, card_ship);
            self.follow_roster_pins();
            self.refocus_row();
        }
        self.after_renderer_returned();
    }

    /// Puts the pin controls where the newest frame kept room for them.
    fn follow_roster_pins(self) {
        let Some(pins) = self.with_run_value(|run| roster_pins(&run.regions)) else { return };
        if self.roster_pins.with_untracked(|shown| *shown != pins) {
            self.roster_pins.set(pins);
        }
    }

    /// Moves the open card with its row, which moves as ships sink to the bottom of the roster, or
    /// with its ship as `card_ship` finds it in the frame drawn at `drawn_at`, and names the player
    /// as that frame does, which changes when names are anonymized. A frame with no roster closes a
    /// row's card: there is no row left to anchor it to.
    fn follow_card(self, drawn_at: FrameIndex, card_ship: Option<CardShip>) {
        let Some((entity_id, anchor)) =
            self.card.with_untracked(|card| card.as_ref().map(|card| (card.entity_id, card.anchor)))
        else {
            return;
        };
        let anchor = match anchor {
            CardAnchor::Row(_) => {
                let Some(row) = self.with_run_value(|run| roster_row_of(&run.regions, entity_id)).flatten() else {
                    self.card.set(None);
                    return;
                };
                CardAnchor::Row(row.rect)
            }
            // A frame that does not draw the ship, or was asked for before the card opened, leaves
            // the card where the ship was last drawn.
            CardAnchor::Ship(at) => {
                CardAnchor::Ship(card_ship.filter(|ship| ship.entity_id == entity_id).map_or(at, |ship| ship.at))
            }
        };
        let names = self.track_untracked().and_then(|track| drawn_names(track.commands(drawn_at)?, entity_id));
        let stale = self.card.with_untracked(|card| {
            card.as_ref().is_some_and(|card| {
                card.anchor != anchor
                    || names
                        .as_ref()
                        .is_some_and(|(ship, player)| (ship, player) != (&card.ship_name, &card.player_name))
            })
        });
        if stale {
            self.card.update(|card| {
                if let Some(card) = card {
                    card.anchor = anchor;
                    if let Some((ship_name, player_name)) = names {
                        card.ship_name = ship_name;
                        card.player_name = player_name;
                    }
                }
            });
        }
    }

    /// Starts what waited on the renderer: an export asked for while it was busy, or else the
    /// newest frame asked for.
    fn after_renderer_returned(self) {
        let Some(export) = self.with_run(|run| run.pending_export.take()) else { return };
        if let Some(destination) = export {
            self.begin_export(destination);
            return;
        }
        if self.with_run(|run| std::mem::take(&mut run.redraw_wanted)) == Some(true) {
            self.draw_shared();
        }
    }

    /// Puts back the renderer an export held, unless a layout change replaced it meanwhile.
    fn give_back(self, generation: Generation, renderer: SharedPreviewRenderer) {
        self.with_run(|run| {
            if run.renderer_generation == generation {
                run.renderers.push(renderer);
            }
        });
    }

    /// Puts the moment at `clock` in front of the session, where this end is the one the rest
    /// watches, with what the ships placed on the map draw their range circles from.
    fn broadcast(self, track: &Track, motion: &FrameMotion, clock: GameClock, placed: PlacedShipRanges) {
        let Some((shared, replay_id)) = self.with_run_value(|run| (run.shared, run.replay_id)) else { return };
        if !shared {
            return;
        }
        let broadcast =
            self.layers.with_untracked(|layers| moment_broadcast(replay_id, track, motion, clock, &layers.options));
        let link = self.collab.get_untracked();
        link.broadcast_frame(broadcast);
        self.run.update_value(|run| run.placed.hold(&link, replay_id, placed));
    }

    /// Tells the session the placed ships' ranges once this end has become the frame source, which
    /// may be after the draw that read them.
    fn report_placed_ranges(self) {
        let link = self.collab.get_untracked();
        self.with_run(|run| {
            if run.shared {
                run.placed.report(&link, run.replay_id);
            }
        });
    }

    /// The transport's keyboard, saying on `toasts` the speed a step reaches and where an event
    /// jump lands. Returns whether the key was taken.
    pub fn key(self, key: &Key, unmodified: &Key, modifiers: Modifiers, toasts: Option<Toasts>) -> bool {
        if !self.is_open() {
            return false;
        }

        let ready = self.status.try_with_untracked(|status| matches!(status, Status::Ready(_)));
        if ready != Some(true) {
            return false;
        }
        let locked = self.collab.with_untracked(CollabLink::annotations_locked);
        let (has_tool, has_picked) =
            self.annotator.with_untracked(|annotator| (annotator.has_tool(), !annotator.picked().is_empty()));
        if modifiers.primary()
            && let Key::Character(text) = unmodified
        {
            let text = text.to_lowercase();
            if text == "z" && !modifiers.shift() {
                if !locked {
                    self.annotate(|annotator, link| annotator.undo(link));
                }
                return true;
            }
            if let Some(tool) = tool_for_key(&text) {
                if !locked {
                    self.take_up(tool);
                }
                return true;
            }
        }
        match key {
            Key::Named(NamedKey::Space) => self.toggle_playing(),
            Key::Named(NamedKey::ArrowUp) => self.step_speed(1, toasts),
            Key::Named(NamedKey::ArrowDown) => self.step_speed(-1, toasts),
            Key::Named(NamedKey::ArrowLeft) if !modifiers.shift() => self.seek_by(-SEEK_STEP),
            Key::Named(NamedKey::ArrowRight) if !modifiers.shift() => self.seek_by(SEEK_STEP),
            Key::Named(NamedKey::ArrowLeft) => self.jump_to_previous_event(toasts),
            Key::Named(NamedKey::ArrowRight) => self.jump_to_next_event(toasts),
            // Puts the tool down and drops what was half-drawn, or with no tool puts down the pick.
            Key::Named(NamedKey::Escape) if has_tool || has_picked => {
                self.annotate(|annotator, _| annotator.escape());
            }
            Key::Named(NamedKey::Escape) if self.card.with_untracked(Option::is_some) => self.close_card(),
            Key::Named(NamedKey::Escape) if self.pinned.with_untracked(Option::is_some) => self.pin(None),
            Key::Named(NamedKey::Delete | NamedKey::Backspace) => {
                self.annotate(|annotator, link| annotator.erase_picked(link));
            }
            Key::Character(text) if !locked && has_tool && text.as_str() == "[" => {
                self.annotate(|annotator, _| annotator.step_size_in_hand(false));
            }
            Key::Character(text) if !locked && has_tool && text.as_str() == "]" => {
                self.annotate(|annotator, _| annotator.step_size_in_hand(true));
            }
            _ => return false,
        }
        true
    }

    /// Whether an export would have to encode in software although the reader did not ask for it,
    /// which is worth saying before a wait several times as long.
    pub fn export_needs_notice(self) -> bool {
        let Some(settings) = self.export.try_with_untracked(|export| export.settings) else { return false };
        must_use_cpu(&settings, encoder_status()) && !settings.prefer_cpu
    }

    /// Asks where to write before borrowing a renderer or showing progress, then encodes the baked
    /// track there, or to a temporary file handed to the clipboard.
    pub fn start_export(self, target: ExportTarget) {
        if !self.is_open() {
            return;
        }
        if self.export.try_with_untracked(|export| export.progress.is_some() || export.choosing_file) != Some(false) {
            return;
        }
        if self.with_run_value(|run| run.pending_export.is_some()) == Some(true) {
            return;
        }
        let Some(track) = self.track_untracked() else { return };
        if track.is_empty() {
            return;
        }
        let settings = self.export.with_untracked(|export| export.settings);
        if track.export_window(settings.include_pre_battle).is_none() {
            return;
        }

        match target {
            ExportTarget::Clipboard => self.begin_export(ExportDestination::Clipboard),
            ExportTarget::File => {
                let suggested = suggested_name(&track.video_stem);
                self.export.update(|export| {
                    export.failure = None;
                    export.choosing_file = true;
                });
                let title = t!("ui-replay-renderer-export_video").into_owned();
                zgui::task::spawn_detached(async move {
                    let asked = wows_toolkit_services::dialog::save_file(
                        Some(&title),
                        &suggested,
                        Some(wows_toolkit_services::dialog::Filter { label: "MP4", extensions: &["mp4"] }),
                    )
                    .await;
                    let _ = self.export.try_update(|export| export.choosing_file = false);
                    match asked {
                        Ok(Some(output)) => {
                            if self.is_open() {
                                self.begin_export(ExportDestination::File(output));
                            }
                        }
                        Ok(None) => {}
                        Err(err) => {
                            let _ = self.export.try_update(|export| export.failure = Some(err.to_string()));
                        }
                    }
                });
            }
        }
    }

    /// Borrows a renderer, shows progress, and runs the encode to `destination`.
    fn begin_export(self, destination: ExportDestination) {
        if !self.is_open() {
            return;
        }
        if self.export.try_with_untracked(|export| export.progress.is_some()) != Some(false) {
            return;
        }
        let Some(track) = self.track_untracked() else { return };
        if track.is_empty() {
            return;
        }
        let settings = self.export.with_untracked(|export| export.settings);
        let link = self.collab.get_untracked();
        let Some((game_data, layout)) = self.with_run_value(|run| (run.game_data.clone(), run.layout)) else {
            return;
        };
        let drawn_on = match game_data {
            Some(game_data) => {
                let placed = resolve_placed_ships(&link.annotations(), &track, &game_data);
                self.annotator.with_untracked(|annotator| annotator.overlay_commands(&link, &track, &placed))
            }
            None => Vec::new(),
        };
        // Filmed on the canvas the renderer it holds draws on.
        let layers = self.layers.with_untracked(|layers| ExportLayers {
            options: fit_to_canvas(&layers.options, layout).into_owned(),
            show_dead_ships: layers.show_dead_ships,
            choices: self.choices.get_untracked(),
            drawn_on,
        });
        let suggested = suggested_name(&track.video_stem);
        let Some(frames) = ExportFrames::new(track, settings.include_pre_battle, settings.timing, layers) else {
            return;
        };
        let (temp_dir, output, to_clipboard) = match destination {
            ExportDestination::File(path) => (None, path, false),
            ExportDestination::Clipboard => match temporary_output(&suggested) {
                Some((dir, path)) => (Some(dir), path, true),
                None => {
                    self.export.update(|export| {
                        export.failure = Some(t!("ui-replay-renderer-export_path_unusable").into_owned());
                    });
                    return;
                }
            },
        };
        // One renderer is held for the encode. A one-renderer pool keeps its renderer and exports
        // through a copy so the viewport can continue to draw; the copy is made by the encode job.
        let Some((renderer, generation, borrowed)) = self
            .with_run(|run| {
                let Some(renderer) = run.renderers.pop() else {
                    // Every renderer is drawing; the export starts as the first draw hands one back.
                    run.pending_export = Some(if to_clipboard {
                        ExportDestination::Clipboard
                    } else {
                        ExportDestination::File(output.clone())
                    });
                    return None;
                };
                let borrowed = run.renderer_capacity > 1;
                if !borrowed {
                    run.renderers.push(Arc::clone(&renderer));
                }
                Some((renderer, run.renderer_generation, borrowed))
            })
            .flatten()
        else {
            return;
        };
        let Some((services, app_messages)) = self.with_run_value(|run| (run.services, run.app_messages)) else {
            if borrowed {
                self.give_back(generation, renderer);
            }
            return;
        };
        let total = frames.len() as u64;

        self.export.update(|export| {
            export.failure = None;
            export.progress = Some(ExportProgress { done: 0, total, stage: ExportStage::Encoding });
        });

        // Detached, and every write to the session tried: an export runs to the end even when the
        // viewport that asked for it closes, since the file was asked for.
        zgui::task::spawn_detached(async move {
            let job = services.jobs.start(Job { name: export_job_name(ExportStage::Encoding), progress: None });
            let (progress_tx, mut progress_rx) = futures::channel::mpsc::unbounded::<ExportProgress>();
            let written = output.clone();
            let encode = long_job(move || {
                let drawing = if borrowed {
                    renderer
                } else {
                    let copy = renderer.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
                    Arc::new(Mutex::new(copy))
                };
                // Nothing stops an export once it has started.
                let cancel = AtomicBool::new(false);
                let outcome = encode_track(&drawing, frames, &written, settings, &cancel, |step| {
                    let _ = progress_tx.unbounded_send(step);
                });
                // A copy is freed here rather than on the UI thread.
                (borrowed.then_some(drawing), outcome)
            });
            let follow = async {
                use futures::StreamExt as _;
                while let Some(step) = progress_rx.next().await {
                    job.report(Job {
                        name: export_job_name(step.stage),
                        progress: Progress::new(step.done, step.total),
                    });
                    self.export.try_update(|export| export.progress = Some(step));
                }
            };
            let (encoded, ()) = futures::join!(encode, follow);
            drop(job);

            let encoded = match encoded {
                Ok((returned, outcome)) => {
                    if let Some(renderer) = returned {
                        self.give_back(generation, renderer);
                    }
                    outcome.map_err(|err| err.to_string())
                }
                // A renderer the encode panicked in is not given back: the panic may have left it half
                // way through a frame.
                Err(err) => Err(err.to_string()),
            };
            let outcome = encoded.and_then(|()| {
                if to_clipboard {
                    copy_file_to_clipboard(output).map(|()| ExportDone::Copied)
                } else {
                    Ok(ExportDone::Saved(output))
                }
            });
            // Keep the temporary directory only once the clipboard holds a path inside it.
            if matches!(outcome, Ok(ExportDone::Copied))
                && let Some(dir) = temp_dir
            {
                dir.keep();
            }
            let shown = self.export.try_update(|export| {
                export.progress = None;
                export.failure = outcome.as_ref().err().cloned();
            });
            // The window that asked, or the main window once the viewport has closed.
            let messages = self.with_run_value(|run| run.messages).flatten().or(app_messages);
            if let Some(messages) = messages {
                match outcome {
                    Ok(ExportDone::Saved(path)) => {
                        messages.ok(t!("ui-replay-renderer-export_saved", path = path.display()).into_owned());
                    }
                    Ok(ExportDone::Copied) => {
                        messages.ok(t!("ui-replay-renderer-export_copied").into_owned());
                    }
                    // An open viewport says why above its scrubber.
                    Err(reason) if shown.is_none() => {
                        messages.failed(t!("ui-replay-renderer-export_not_written", reason = reason).into_owned());
                    }
                    Err(_) => {}
                }
            }
            self.after_renderer_returned();
        });
    }

    /// Says on `messages` how this viewport's exports end, while it is shown in their window.
    pub fn show_messages_on(self, messages: Option<Toasts>) {
        self.with_run(|run| run.messages = messages);
    }

    /// Where a renderer's window was last, once that has been read.
    pub fn remembered_window(self) -> Option<wows_toolkit_config::WindowSettings> {
        self.with_run_value(|run| run.remembered).flatten()
    }

    fn read_remembered_window(self) {
        let Some(services) = self.with_run_value(|run| run.services) else { return };
        let Some(pool) = services.settings.pool() else { return };
        let read = services.on_tokio(async move { wows_toolkit_config::load_all_window_settings(&pool).await });
        self.spawn(async move {
            if let Ok(remembered) = read.await {
                let remembered = remembered.get(&wows_toolkit_config::WindowKind::ReplayRenderer).copied();
                self.with_run(|run| run.remembered = remembered);
            }
        });
    }

    /// Records that the viewport has a window to itself.
    pub fn mark_popped_out(self) {
        self.popped_out.set(true);
    }

    /// Records the window the viewport was moved into, which [`Self::raise`] brings forward.
    pub fn hold_window(self, window: WindowHandle) {
        self.with_run(|run| run.window = Some(window));
    }

    /// Brings forward the window the viewport has to itself, if it has one.
    pub fn raise(self) {
        if let Some(window) = self.with_run_value(|run| run.window.clone()).flatten() {
            window.focus();
        }
    }

    /// The replay this viewport plays. `None` once it has closed.
    pub fn path(self) -> Option<PathBuf> {
        self.with_run_value(|run| run.request.path.clone())
    }
}

/// How a frame of a track moves on to the next. Held by the track it was worked out for, so a
/// track baked again is not drawn with the old one's.
struct HeldMotion {
    track: Weak<Track>,
    motion: Arc<FrameMotion>,
}

/// Counts the starts of one kind of work, so a result that a newer start replaced is recognised
/// and dropped.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
struct Generation(u64);

impl Generation {
    /// Moves on to the next generation and returns it.
    fn next(&mut self) -> Self {
        self.0 += 1;
        *self
    }
}

/// What a draw takes from the session as it starts.
struct DrawStart {
    renderer: SharedPreviewRenderer,
    generation: Generation,
    /// Which draw this is, so a frame that finishes after a later one's is dropped.
    draw: Generation,
    /// The layout `renderer` draws on.
    layout: SidePanelLayout,
}

/// What following the layers onto their canvas comes to.
enum CanvasStart {
    /// The canvas there is suits them, or the one they need is being built.
    Unneeded,
    /// No game data to build a canvas from.
    NoGameData,
    Build {
        path: PathBuf,
        game_data: GameDataCache,
        generation: Generation,
    },
}

/// What a bake needs, read as it starts.
struct BakeStart {
    request: RenderRequest,
    game_data: GameDataCache,
    cancel: Arc<AtomicBool>,
    generation: Generation,
    names: NameDisplay,
}

/// Where an export whose save dialog has already settled will write.
enum ExportDestination {
    File(PathBuf),
    Clipboard,
}

/// Where a finished export went.
enum ExportDone {
    Saved(PathBuf),
    Copied,
}

/// A frame rasterised off the UI thread, and where its pieces landed on the canvas.
struct RasterOutput {
    frame: BgraFrame,
    size: FrameSize,
    regions: Vec<DrawnRegion>,
    /// The baked frame it was drawn from.
    drawn_at: FrameIndex,
    card_ship: Option<CardShip>,
}

/// Where a frame draws the ship of a card opened from the map, in map pixels.
#[derive(Clone, Copy)]
struct CardShip {
    entity_id: EntityId,
    at: (f32, f32),
}

/// The ship and player names `commands` show for `entity_id`: its roster row's, else its icon's
/// labels.
fn drawn_names(commands: &[DrawCommand], entity_id: EntityId) -> Option<(String, String)> {
    let row = commands.iter().find_map(|command| match command {
        DrawCommand::TeamRoster { rows, .. } => rows
            .iter()
            .find(|row| row.entity_id == entity_id)
            .map(|row| (row.ship_name.to_string(), row.player_name.to_string())),
        _ => None,
    });

    row.or_else(|| {
        commands.iter().find_map(|command| match command {
            DrawCommand::Ship { entity_id: drawn, ship_name: Some(ship), player_name: Some(player), .. }
            | DrawCommand::DeadShip { entity_id: drawn, ship_name: Some(ship), player_name: Some(player), .. }
                if *drawn == entity_id =>
            {
                Some((ship.to_string(), player.to_string()))
            }
            _ => None,
        })
    })
}

/// Where `commands` draw `entity_id`'s ship, or its wreck, in map pixels.
fn ship_point(commands: &[DrawCommand], entity_id: EntityId) -> Option<(f32, f32)> {
    commands.iter().find_map(|command| match command {
        DrawCommand::Ship { entity_id: drawn, pos, .. } | DrawCommand::DeadShip { entity_id: drawn, pos, .. }
            if *drawn == entity_id =>
        {
            Some((pos.x, pos.y))
        }
        _ => None,
    })
}

/// What the reader saved as the defaults a viewport opens with.
fn saved_defaults(services: Services) -> SavedRenderOptions {
    // No settings to read: what the renderer itself defaults to, as an unwritten row reads.
    services.settings.read_untracked(|settings| settings.render_defaults.clone()).unwrap_or_default()
}

/// What the status bar calls an export at `stage`.
fn export_job_name(stage: ExportStage) -> String {
    format!("{}: {}", t!("ui-replay-renderer-export_video"), t!(stage.label_key()))
}

/// Puts `path` on the clipboard as a file, which is what a chat client pastes as an attachment.
fn copy_file_to_clipboard(path: PathBuf) -> Result<(), String> {
    arboard::Clipboard::new().and_then(|mut board| board.set().file_list(&[path])).map_err(|err| err.to_string())
}

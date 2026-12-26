//! A battle someone else is playing back.
//!
//! A peer with no copy of the replay cannot open it, so the end of the session that has it sends
//! what it draws. A frame on that wire is a list of draw commands rather than an image, so this
//! draws the battle with its own art at whatever size its own window is, and a peer on a different
//! build sees the same battle rather than a picture of someone else's window.
//!
//! It does not steer: the clock belongs to the end that owns the replay, and this reports where
//! that end has reached rather than offering a transport of its own. It does draw on the map, with
//! the renderer's own tools, while the host allows it.

use std::sync::Arc;
use std::time::Duration;

use futures::channel::mpsc::UnboundedReceiver;
use landaire_ui::LoadingPace;
use landaire_ui::LoadingProps;
use landaire_ui::TooltipContentProps;
use landaire_ui::TooltipProps;
use landaire_ui::TooltipTriggerProps;
use wows_minimap_renderer::SavedRender;
use wows_minimap_renderer::SavedRenderOptions;
use wows_minimap_renderer::assets;
use wows_minimap_renderer::draw_command::DrawCommand;
use wows_minimap_renderer::draw_command::ShipConfigFilter;
use wows_minimap_renderer::drawing::SidePanelLayout;
use wows_minimap_renderer::toggles::Toggle;
use wows_minimap_renderer::viewport::MapViewport;
use wows_replays::types::EntityId;
use wows_replays::types::GameClock;
use wows_toolkit_icons::Glyph;
use wows_toolkit_replay_data::load::GameDataCache;
use wows_toolkit_replay_data::minimap_preview::layout_for;
use wows_toolkit_replay_data::replay_render::annotate::Annotator;
use wows_toolkit_replay_data::replay_render::annotate::Click;
use wows_toolkit_replay_data::replay_render::annotate::PointerDown;
use wows_toolkit_replay_data::replay_render::annotate::PointerMove;
use wows_toolkit_replay_data::replay_render::collab::COLLAB_TICK;
use wows_toolkit_replay_data::replay_render::collab::CursorReport;
use wows_toolkit_replay_data::replay_render::collab::PING_SECONDS;
use wows_toolkit_replay_data::replay_render::collab::adopt_range_overrides;
use wows_toolkit_replay_data::replay_render::collab::adopt_trail_overrides;
use wows_toolkit_replay_data::replay_render::collab::decode_peer_art;
use wows_toolkit_replay_data::replay_render::collab::every_range;
use wows_toolkit_replay_data::replay_render::collab::opening_ranges;
use wows_toolkit_replay_data::replay_render::collab::override_of;
use wows_toolkit_replay_data::replay_render::collab::own_ship;
use wows_toolkit_replay_data::replay_render::collab::ranges_by_player;
use wows_toolkit_replay_data::replay_render::collab::set_override;
use wows_toolkit_replay_data::replay_render::options::playback_options_hidden;
use wows_toolkit_replay_data::replay_render::raster::WatchedCanvas;
use wows_toolkit_replay_data::replay_render::raster::WatchedFrame;
use wows_toolkit_replay_data::replay_render::raster::shown_commands;
use wows_toolkit_replay_data::replay_render::ships::RangeSwitch;
use wows_toolkit_replay_data::replay_render::ships::ShipChoices;
use wows_toolkit_replay_data::replay_render::ships::ship_names;
use wows_toolkit_replay_data::replay_render::track::DEFAULT_MAP_ORIGIN;
use wows_toolkit_replay_data::replay_render::view::ElementBounds;
use wows_toolkit_replay_data::replay_render::view::FrameSize;
use wows_toolkit_replay_data::replay_render::view::MapView;
use wows_toolkit_replay_data::replay_render::view::SCROLL_LINE_PX;
use wows_toolkit_replay_data::replay_render::view::Wheel;
use wows_toolkit_replay_data::replay_render::view::WindowPoint;
use wows_toolkit_services::collab::CollabLink;
use wows_toolkit_services::collab::DisplayVersions;
use wows_toolkit_services::collab::LatestFrame;
use wows_toolkit_services::collab::ReplayId;
use wows_toolkit_services::collab::SharedWindow;
use wows_toolkit_services::collab::SyncVersion;
use wt_collab_client::protocol::CursorAt;
use wt_collab_client::protocol::CursorScope;
use wt_collab_client::types::PlacedShipRanges;
use wt_translations::t;
use zgui::component;
use zgui::css;
use zgui::elements::Focus;
use zgui::reactive::LocalStorage;
use zgui::reactive::Owner;
use zgui::reactive::RenderEffect;
use zgui::reactive::RwSignal;
use zgui::reactive::Signal;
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
use zgui::view::IntoView;
use zgui::view::NodeRef;
use zgui::view::ShowProps;
use zgui::view::install_stylesheet;
use zgui::view::set_interval;
use zgui::vocab::Key;
use zgui::vocab::Modifiers;
use zgui::vocab::PointerButton;
use zgui_ui::ButtonSize;
use zgui_ui::ButtonVariant;
use zgui_ui::PopoverContentProps;
use zgui_ui::PopoverProps;
use zgui_ui::PopoverTriggerProps;
use zgui_ui_primitives::Align;
use zgui_ui_primitives::LayerStack;
use zgui_ui_primitives::Placement;
use zgui_ui_primitives::Side;

use crate::frames::FrameSink;
use crate::frames::FrameViewProps;
use crate::icons::AppIconProps;
use crate::long_job::long_job;
use crate::services::Services;
use crate::windows::renderer::options;
use crate::windows::renderer::options::LayerListProps;
use crate::windows::renderer::overlays::AnnotationOverlayProps;
use crate::windows::renderer::session::Layers;
use crate::windows::renderer::surface::DrawingSurface;
use crate::windows::renderer::tools::ChooserState;
use crate::windows::renderer::tools::PinnedShipChooserProps;
use crate::windows::renderer::tools::ToolsBarProps;
use crate::windows::renderer::tools::ToolsPopoverProps;
use crate::windows::renderer::tools::tools_pinned;
use crate::windows::renderer::view::element_bounds;
use crate::windows::renderer::view::window_point;

const SHEET: &str = "wt-watched";

const CSS: &str = css!(
    ".wt-watched { display: flex; flex-direction: column; flex: 1; min-height: 0; min-width: 0; }
    .wt-watched__clock {
        display: flex;
        flex: none;
        align-items: center;
        gap: 8px;
        padding: 4px 8px;
        font-size: 12px;
        color: var(--wt-color-text-dim);
    }
    .wt-watched__bar {
        flex: 1;
        min-width: 0;
        height: 3px;
        border-radius: var(--lui-radius);
        background-color: var(--lui-color-border);
    }
    .wt-watched__fill { height: 100%; border-radius: var(--lui-radius); background-color: var(--lui-color-accent); }
    .wt-watched__rule { flex: none; height: 1px; background-color: var(--lui-color-border); }
    .wt-watched__stage { position: relative; display: flex; flex: 1; min-height: 0; }
    .wt-watched__body { position: relative; flex: 1; min-width: 0; min-height: 0; }
    .wt-watched__body[data-zoomed] { cursor: grab; }
    .wt-watched__body[data-pointer=\"grab\"] { cursor: grab; }
    .wt-watched__body[data-pointer=\"grabbing\"] { cursor: grabbing; }
    .wt-watched__body[data-pointer=\"aiming\"] { cursor: crosshair; }
    .wt-watched__frame { position: absolute; left: 0; top: 0; right: 0; bottom: 0; }"
);

/// What the end that owns the replay says about where it has reached.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HostClock {
    pub clock: GameClock,
    pub frame: usize,
    pub total_frames: usize,
}

impl HostClock {
    /// How far through the battle it is, as a fraction.
    ///
    /// `None` before the host has said how many frames there are, which is not the same as a
    /// battle with none.
    pub fn through(self) -> Option<f32> {
        (self.total_frames > 0).then(|| (self.frame as f32 / self.total_frames as f32).clamp(0.0, 1.0))
    }

    /// The host's clock as the strip reads it, minutes and seconds.
    pub fn label(self) -> String {
        let seconds = self.clock.0.max(0.0);
        format!("{}:{:02}", (seconds / 60.0).floor() as i32, (seconds % 60.0) as i32)
    }
}

/// Which of the reader's own layer changes a watch is on. Moves on with each one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LayerEdits(u64);

/// The saved self ranges, held until a frame says whose ships they go on.
#[derive(Clone, Copy)]
struct SavedRanges(Option<ShipConfigFilter>);

/// One watched window's state, as one `Copy` handle.
#[derive(Clone, Copy)]
pub struct WatchSession {
    /// Where the host was when it drew the last frame that arrived. `None` until one has.
    pub clock: RwSignal<Option<HostClock>, LocalStorage>,
    /// Whether a frame has been drawn into the sink.
    pub drawn: RwSignal<bool, LocalStorage>,
    /// What this end draws of the frames the host sends. The host sends every layer it baked.
    pub layers: RwSignal<Layers, LocalStorage>,
    /// The ranges each ship shows, by entity. Matched to players frame by frame, since a frame
    /// names only the ships in it.
    pub ranges: RwSignal<Vec<(EntityId, ShipConfigFilter)>, LocalStorage>,
    /// The recording player's ship. `None` until a frame has drawn it.
    pub own_ship: RwSignal<Option<EntityId>, LocalStorage>,
    /// Which part of the map is shown, and where the frame was last painted.
    pub map: RwSignal<MapView, LocalStorage>,
    /// Where the map's corner sits in the frame on screen, which moves with the canvas.
    pub map_origin: RwSignal<(f32, f32), LocalStorage>,
    /// The size of the frame on screen, `None` until the first one lands.
    pub frame_size: RwSignal<Option<FrameSize>, LocalStorage>,
    pub annotator: RwSignal<Annotator, LocalStorage>,
    /// This end of the session.
    pub collab: RwSignal<CollabLink, LocalStorage>,
    /// Moves on with each look at the session, which is what moves the peers' pointers and pings.
    pub collab_frame: RwSignal<u64, LocalStorage>,
    /// Whether the primary modifier is held, which puts the shortcut sheet up.
    pub ctrl_held: RwSignal<bool, LocalStorage>,
    run: StoredValue<WatchRun, LocalStorage>,
}

/// The parts of a watch the view does not read.
struct WatchRun {
    /// Which of the session's windows this is, which is what its frames are addressed to and what
    /// its sink is registered under.
    replay_id: ReplayId,
    /// The map's space name, for drawing with this build's own art where it has it.
    space: String,
    /// How wide the map is in world units. `None` where this build has no such map.
    space_size: Option<f32>,
    /// The art the owning end sent, for a map this build ships none of.
    art: Option<Arc<image::RgbImage>>,
    game_data: Option<GameDataCache>,
    /// The canvas the last frame was drawn on, while no draw has it.
    canvas: Option<WatchedCanvas>,
    /// The newest frame the host has sent, taken as it is drawn.
    frames: LatestFrame,
    /// The session's nudges, each a frame or a change to what is drawn. Taken by the view.
    wakes: Option<UnboundedReceiver<()>>,
    /// The commands the last frame carried.
    latest: Option<Vec<DrawCommand>>,
    /// Whose trails are drawn.
    choices: ShipChoices,
    /// `None` once the ranges the battle opens with are on its ships, or others were chosen.
    opening: Option<SavedRanges>,
    /// The versions of the session's display settings this window has taken up.
    display_seen: DisplayVersions,
    /// The reader's own layer changes made here.
    layer_edits: LayerEdits,
    /// The version of the session's shapes the last raster drew.
    shapes_seen: SyncVersion,
    /// The version of the placed ships' ranges the last raster drew.
    placed_seen: SyncVersion,
    /// Where this end's pointer was last said to be.
    cursor: CursorReport,
    sink: FrameSink,
    /// One raster at a time: frames arrive faster than a map-sized image is drawn on a fast
    /// playback. A frame that arrives during one is drawn when it finishes.
    rasterising: bool,
    stale: bool,
    /// Draws asked for since the watch opened, which is what a test reads a redraw by.
    #[cfg(test)]
    redraws_asked: u64,
    owner: Owner,
}

impl WatchSession {
    /// Asks the session for the frames of `shared`. Called from a component's body.
    pub fn open(shared: SharedWindow, link: CollabLink, game_data: Option<GameDataCache>) -> Self {
        let (nudge, wakes) = futures::channel::mpsc::unbounded();
        let replay_id = ReplayId::from_raw(shared.replay_id);
        let frames = link.watch_window(replay_id, move || {
            // The view is gone once nothing reads the nudges, and then there is nobody to wake.
            let _ = nudge.unbounded_send(());
        });

        let space_size = game_data
            .as_ref()
            .and_then(GameDataCache::newest_loaded)
            .and_then(|loaded| assets::load_map_info(&shared.map_name, loaded.vfs()))
            .map(|info| info.space_size as f32);

        let watch = Self {
            clock: RwSignal::new_local(None),
            drawn: RwSignal::new_local(false),
            // What a renderer opens with, so a battle watched here starts as one played here does.
            layers: RwSignal::new_local(Layers { options: playback_options_hidden(), show_dead_ships: true }),
            ranges: RwSignal::new_local(Vec::new()),
            own_ship: RwSignal::new_local(None),
            map: RwSignal::new_local(MapView::new()),
            map_origin: RwSignal::new_local(DEFAULT_MAP_ORIGIN),
            frame_size: RwSignal::new_local(None),
            annotator: RwSignal::new_local(Annotator::new()),
            collab: RwSignal::new_local(link),
            collab_frame: RwSignal::new_local(0),
            ctrl_held: RwSignal::new_local(false),
            run: StoredValue::new_local(WatchRun {
                replay_id,
                space: shared.map_name,
                space_size,
                art: None,
                game_data,
                canvas: None,
                frames,
                wakes: Some(wakes),
                latest: None,
                choices: ShipChoices::new(),
                opening: None,
                display_seen: DisplayVersions::NONE,
                layer_edits: LayerEdits(0),
                shapes_seen: SyncVersion::NONE,
                placed_seen: SyncVersion::NONE,
                cursor: CursorReport::new(),
                sink: FrameSink::new(),
                rasterising: false,
                stale: false,
                #[cfg(test)]
                redraws_asked: 0,
                owner: Owner::current().expect("a watch is opened from a component's body"),
            }),
        };
        if let Some(png) = shared.art_png {
            watch.decode_art(png);
        }

        watch
    }

    /// Decodes the art the host sent off the UI thread, and draws with it once it is read.
    fn decode_art(self, png: Vec<u8>) {
        spawn_local(async move {
            match long_job(move || decode_peer_art(&png)).flattened().await {
                Ok(art) => {
                    if self.run.try_update_value(|run| run.art = Some(Arc::new(art))).is_some() {
                        self.redraw();
                    }
                }
                // Art that will not decode leaves this drawing with the build's own, which is what
                // a peer that has the map does anyway.
                Err(err) => tracing::warn!("watched playback: the art the host sent was not used: {err}"),
            }
        });
    }

    /// How many draws have been asked for since the watch opened.
    #[cfg(test)]
    pub fn redraws_asked(self) -> u64 {
        self.run.with_value(|run| run.redraws_asked)
    }

    /// Whether the watch is still up: its state goes with the component that opened it.
    pub fn is_open(self) -> bool {
        self.run.try_with_value(|_| ()).is_some()
    }

    /// The battle as the drawing tools see it.
    pub fn drawing(self) -> DrawingSurface {
        DrawingSurface::watched(self)
    }

    pub fn sink(self) -> FrameSink {
        self.run.with_value(|run| run.sink.clone())
    }

    /// The game data the watch was opened with. `None` when no build was loaded.
    pub fn game_data(self) -> Option<GameDataCache> {
        self.run.try_with_value(|run| run.game_data.clone()).flatten()
    }

    /// How wide the map is in world units: as this build has it, or as the end playing the battle
    /// said with the placed ships' ranges.
    pub fn space_size(self) -> Option<f32> {
        self.run
            .try_with_value(|run| run.space_size)
            .flatten()
            .or_else(|| self.placed_ranges().map(|placed| placed.space_size))
            .filter(|size| *size > 0.0)
    }

    /// What the ships placed on the map draw their range circles from, read out of the battle's
    /// build by the end playing it. `None` until it has said.
    fn placed_ranges(self) -> Option<PlacedShipRanges> {
        let replay_id = self.run.try_with_value(|run| run.replay_id)?;
        self.collab.with_untracked(|link| link.placed_ship_ranges(replay_id))
    }

    /// The session's nudges, for the view to follow. `None` once taken.
    pub fn take_wakes(self) -> Option<UnboundedReceiver<()>> {
        self.run.try_update_value(|run| run.wakes.take()).flatten()
    }

    /// Takes up what the session has changed: the host's newest frame, its display settings and
    /// the shapes drawn on the map.
    pub fn follow_session(self) {
        if !self.is_open() {
            return;
        }

        self.follow_session_display();
        self.follow_shapes();
        self.take_frames();
    }

    /// Draws again when the session's shapes, or the ranges its placed ships are drawn from, have
    /// changed.
    fn follow_shapes(self) {
        let (shapes, placed) =
            self.collab.with_untracked(|link| (link.annotations_version(), link.placed_ship_ranges_version()));
        let changed = self.run.try_update_value(|run| {
            let changed = shapes != run.shapes_seen || placed != run.placed_seen;
            run.shapes_seen = shapes;
            run.placed_seen = placed;

            changed
        });
        if changed == Some(true) {
            self.redraw();
        }
    }

    /// Takes the newest frame the host has sent. The ones before it are moments the host has
    /// already left, and drawing them would put this viewport behind it.
    fn take_frames(self) {
        let newest = self.run.try_with_value(|run| run.frames.take()).flatten();
        let Some(frame) = newest else { return };

        if self.own_ship.with_untracked(Option::is_none)
            && let Some(own) = own_ship(&frame.commands)
        {
            self.own_ship.set(Some(own));
        }
        self.run.update_value(|run| run.latest = Some(frame.commands));
        self.clock.set(Some(HostClock {
            clock: frame.clock,
            frame: frame.frame_index,
            total_frames: frame.total_frames,
        }));
        self.open_ranges();
        self.redraw();
    }

    /// Says the session can stop sending frames nobody is drawing.
    pub fn stop(self) {
        let Some(replay_id) = self.run.try_with_value(|run| run.replay_id) else { return };
        self.collab.try_with_untracked(|link| link.stop_watching(replay_id));
    }

    /// The commands the next raster draws: the last frame, less what the layers leave out, with
    /// what is drawn on the map over it. `None` until a frame has arrived.
    pub fn shown(self) -> Option<Vec<DrawCommand>> {
        let (space_size, placed) = (self.space_size(), self.placed_ranges());
        self.run
            .try_with_value(|run| {
                let latest = run.latest.as_ref()?;
                let mut choices = run.choices.clone();
                let names = ship_names(std::slice::from_ref(latest));
                choices.replace_ranges(self.ranges.with_untracked(|ranges| ranges_by_player(ranges, &names)));
                let mut shown = self.layers.with_untracked(|layers| {
                    shown_commands(latest.iter().cloned(), &layers.options, layers.show_dead_ships, &choices)
                });
                // Not filtered, and over the battle, as the renderer draws them.
                self.collab.with_untracked(|link| {
                    self.annotator.with_untracked(|annotator| {
                        shown.extend(annotator.picked_halos(link));
                        shown.extend(annotator.overlay_commands(link, space_size, placed.as_ref()));
                    });
                });
                Some(shown)
            })
            .flatten()
    }

    /// Takes up what the reader saved as the renderer's defaults, as a renderer opens on them, with
    /// the session's display settings over them where it holds some.
    ///
    /// `since` is which of the reader's own changes the defaults were asked for at. A layer
    /// toggled here while they were read is the reader's later choice, so they are then dropped.
    pub fn adopt_defaults(self, saved: &SavedRenderOptions, since: LayerEdits) {
        if self.layer_edits() != since {
            return;
        }
        let shown = self.layers.with_untracked(|layers| layers.options.clone());
        // Nothing is exported from here.
        let SavedRender { options, show_dead_ships, self_ranges, export: _ } = saved.render(shown);
        self.layers.set(Layers { options, show_dead_ships });

        self.run.update_value(|run| {
            run.display_seen.settings = SyncVersion::NONE;
            run.opening = Some(SavedRanges(self_ranges));
        });
        self.follow_session_display();
        self.open_ranges();
        self.redraw();
    }

    /// Puts the ranges the battle opens with on its ships, once a frame says which those are. The
    /// session's own ranges, where it holds some, stand instead.
    fn open_ranges(self) {
        let held = self.collab.with_untracked(|link| link.range_overrides().is_some());
        let mut layers = self.layers.get_untracked();
        let opened = self.run.try_update_value(|run| {
            if held {
                run.opening = None;
                return None;
            }
            let SavedRanges(saved) = run.opening?;
            let ranges = opening_ranges(saved, run.latest.as_ref()?, &mut layers.options);
            // Saved self ranges wait for a frame that draws the ship they go on.
            if !ranges.is_empty() || saved.is_none() {
                run.opening = None;
            }

            (!ranges.is_empty()).then_some(ranges)
        });
        if let Some(ranges) = opened.flatten() {
            self.ranges.set(ranges);
            self.layers.set(layers);
        }
    }

    /// Which of the reader's own layer changes this watch is on.
    pub fn layer_edits(self) -> LayerEdits {
        self.run.with_value(|run| run.layer_edits)
    }

    /// Changes what is drawn and draws the last frame again, so a toggle shows before the host
    /// sends another.
    pub fn set_layers(self, apply: impl FnOnce(&mut Layers)) {
        let mut layers = self.layers.get_untracked();
        apply(&mut layers);
        self.layers.set(layers);
        self.run.update_value(|run| run.layer_edits.0 += 1);
        self.redraw();
    }

    /// Turns one of the display toggles on or off, and tells the session which layers changed,
    /// so every peer draws the same layers. Refused while the host has locked the
    /// settings, since the host drops the change.
    ///
    /// Turning the ranges on while no ship shows any gives every ship all of its own, as in the
    /// renderer.
    pub fn toggle_layer(self, toggle: &'static Toggle, on: bool) {
        if self.collab.with_untracked(CollabLink::settings_locked) {
            return;
        }
        let had_ranges = self.layers.with_untracked(|layers| layers.options.show_ship_config);
        self.change_layers(|layers| (toggle.write)(&mut layers.options, &mut layers.show_dead_ships, on));
        let has_ranges = self.layers.with_untracked(|layers| layers.options.show_ship_config);
        if has_ranges
            && !had_ranges
            && self.ranges.with_untracked(Vec::is_empty)
            && let Some(every) = self.run.with_value(|run| run.latest.as_deref().map(every_range))
        {
            self.change_ranges(every);
        }
    }

    /// The ranges the recording player's ship shows. `None` while no frame has drawn one.
    /// Reactive.
    pub fn own_ranges(self) -> Option<ShipConfigFilter> {
        let own = self.own_ship.get()?;
        Some(self.ranges.with(|ranges| override_of(ranges, own)))
    }

    /// Changes one of the ranges the recording player's ship shows, for the whole session. The
    /// range layer goes on with any ship's ranges and off with the last. Refused as a toggle is.
    pub fn set_own_range(self, range: &'static RangeSwitch, on: bool) {
        if self.collab.with_untracked(CollabLink::settings_locked) {
            return;
        }
        let Some(own) = self.own_ship.get_untracked() else { return };
        let mut ranges = self.ranges.get_untracked();
        let mut filter = override_of(&ranges, own);
        (range.write)(&mut filter, on);
        set_override(&mut ranges, own, filter);

        self.change_layers(|layers| layers.options.show_ship_config = !ranges.is_empty());
        self.change_ranges(ranges);
    }

    /// Changes the layers and tells the session which changed.
    fn change_layers(self, apply: impl FnOnce(&mut Layers)) {
        let was = self.layers.with_untracked(Layers::collab_display);
        self.set_layers(apply);
        let now = self.layers.with_untracked(Layers::collab_display);
        self.collab.with_untracked(|link| link.send_display_toggles(&was, &now));
    }

    /// Changes which ranges each ship shows and tells the session.
    fn change_ranges(self, ranges: Vec<(EntityId, ShipConfigFilter)>) {
        self.collab.with_untracked(|link| link.send_range_overrides(ranges.clone()));
        self.ranges.set(ranges);
        // What the reader chose here stands over the saved ranges.
        self.run.update_value(|run| run.opening = None);
        self.redraw();
    }

    /// Takes up the display settings the session holds where they have changed since last
    /// looked at, over whatever was chosen here.
    fn follow_session_display(self) {
        let Some(seen) = self.run.try_with_value(|run| run.display_seen) else { return };
        let link = self.collab.get_untracked();
        let versions = link.display_versions();
        if versions == seen {
            return;
        }
        let mut layers = self.layers.get_untracked();
        let mut taken = seen;

        if versions.settings > seen.settings
            && let Some(settings) = link.display_settings()
        {
            settings.value.apply_to(&mut layers.options, &mut layers.show_dead_ships);
            taken.settings = settings.version;
        }
        let ranges = (versions.ranges > seen.ranges).then(|| link.range_overrides()).flatten();
        let trails = (versions.trails > seen.trails).then(|| link.trail_overrides()).flatten();
        self.run.update_value(|run| {
            if let Some(ranges) = &ranges {
                // Before any frame there are no ships to name; `shown` matches them per frame.
                let names =
                    run.latest.as_ref().map(|latest| ship_names(std::slice::from_ref(latest))).unwrap_or_default();
                adopt_range_overrides(&ranges.value, &names, &mut run.choices, &mut layers.options);
                taken.ranges = ranges.version;
            }
            if let Some(trails) = trails {
                adopt_trail_overrides(&trails.value, &mut run.choices, &mut layers.options);
                taken.trails = trails.version;
            }
            run.display_seen = taken;
        });

        if let Some(ranges) = ranges {
            self.ranges.set(ranges.value);
        }
        self.layers.set(layers);
        self.redraw();
    }

    /// Records where the frame sits on screen, which every pointer position is read against, and
    /// draws again when that reshapes the window onto the map, as a resize does while zoomed in.
    ///
    /// Drawn at one pixel per canvas pixel whatever the screen, so the scale the renderer's own
    /// frames follow is not asked about here.
    pub fn place(self, bounds: ElementBounds) {
        // Named in full: `Placement` here is the popover's.
        let placement = self
            .frame_size
            .get_untracked()
            .map(|frame| wows_toolkit_replay_data::replay_render::view::Placement { bounds, frame });
        let Some(before) = self.map.with_untracked(|map| (map.placement() != placement).then(|| map.shaped_view()))
        else {
            return;
        };
        self.map.update(|map| map.set_placement(placement));

        if self.map.with_untracked(MapView::shaped_view) != before {
            self.redraw();
        }
    }

    /// The wheel turns a ship being placed, and otherwise zooms about whatever is under the
    /// pointer.
    pub fn wheel(self, position: WindowPoint, delta_y: f32) {
        if self.drawing().turn_ship_in_hand(delta_y) {
            return;
        }

        let origin = self.map_origin.get_untracked();
        let wheel = self
            .map
            .try_maybe_update(|map| {
                let wheel = map.zoom_by_wheel(position, delta_y, origin);
                (wheel == Wheel::Zoomed, wheel)
            })
            .unwrap_or(Wheel::Ignored);
        if wheel == Wheel::Zoomed {
            self.redraw();
        }
    }

    /// A primary press: the tool in hand, a handle, a move, or a drag of the map.
    pub fn pointer_down(self, position: WindowPoint) {
        if self.drawing().pointer_down(position) == PointerDown::Unclaimed {
            self.change_map(|map| map.start_pan(position));
        }
    }

    /// The pointer moved. `held` is whether the primary button is down, `straight` whether a
    /// straight line is asked for.
    pub fn pointer_move(self, position: WindowPoint, held: bool, straight: bool) {
        self.report_cursor(self.map_point(position));
        if self.drawing().pointer_move(position, held, straight) == PointerMove::Unclaimed
            && self.change_map(|map| map.pan_to(position, held))
        {
            self.redraw();
        }
    }

    pub fn pointer_up(self, position: WindowPoint) {
        self.change_map(|map| {
            let panning = map.is_panning();
            map.end_pan();
            panning
        });
        self.drawing().pointer_up(position);
    }

    /// The pointer left the map, which the session is told.
    pub fn pointer_left(self) {
        self.report_cursor(None);
    }

    /// A click on the map. `add` adds to what is picked; `count` is how many clicks this ends.
    pub fn click(self, position: WindowPoint, add: bool, count: usize) {
        match self.drawing().click(position, add, count) {
            Click::ResetView => self.reset_view(),
            Click::Empty => self.ping(position),
            Click::Stroked | Click::Picked | Click::Ignored => self.redraw(),
        }
    }

    /// The drawing tools' keyboard, once there is a battle to draw on. Returns whether the key was
    /// taken.
    pub fn key(self, key: &Key, unmodified: &Key, modifiers: Modifiers) -> bool {
        self.clock.with_untracked(Option::is_some) && self.drawing().key(key, unmodified, modifiers)
    }

    /// The map point under `position`.
    fn map_point(self, position: WindowPoint) -> Option<[f32; 2]> {
        let origin = self.map_origin.get_untracked();
        self.map.with_untracked(|map| map.map_point(position, origin)).map(|(x, y)| [x, y])
    }

    /// Tells the session the map point this end's pointer is at, `None` once it has left the map.
    fn report_cursor(self, pos: Option<[f32; 2]>) {
        let link = self.collab.get_untracked();
        self.run.update_value(|run| {
            let at = pos.map(|pos| CursorAt { scope: run.replay_id.cursor_scope(), pos });
            run.cursor.report(&link, at);
        });
    }

    /// The watched replay as the window a pointer is over.
    pub fn cursor_scope(self) -> Option<CursorScope> {
        self.run.try_with_value(|run| run.replay_id.cursor_scope())
    }

    /// Drops a ping where the pointer is, for everyone in the session.
    pub fn ping(self, position: WindowPoint) {
        let Some(at) = self.map_point(position) else { return };
        self.collab.with_untracked(|link| link.send_ping(at));
    }

    /// Puts the whole map back.
    fn reset_view(self) {
        if self.change_map(MapView::reset) {
            self.redraw();
        }
    }

    /// Changes the map's view, telling its readers only when `change` says it changed.
    fn change_map(self, change: impl FnOnce(&mut MapView) -> bool) -> bool {
        self.map
            .try_maybe_update(|map| {
                let changed = change(map);
                (changed, changed)
            })
            .unwrap_or(false)
    }

    /// Draws the frame this viewport last had, off the UI thread.
    pub fn redraw(self) {
        let ready = self.run.try_update_value(|run| {
            #[cfg(test)]
            {
                run.redraws_asked += 1;
            }
            // The fonts and icons a frame needs are this build's own: without them there is
            // nothing to draw the commands with.
            if run.game_data.is_none() || run.latest.is_none() {
                return false;
            }
            if run.rasterising {
                run.stale = true;
                return false;
            }

            true
        });
        if ready != Some(true) {
            return;
        }
        let Some(commands) = self.shown() else { return };
        let layout = self.layers.with_untracked(|layers| layout_for(&layers.options));
        let view = self.map.with_untracked(MapView::shaped_view);
        let started = self.run.try_update_value(|run| {
            let game_data = run.game_data.clone()?;
            run.rasterising = true;
            let job = RasterJob {
                commands,
                game_data,
                space: run.space.clone(),
                art: run.art.clone(),
                canvas: run.canvas.take(),
                layout,
                view,
            };
            Some((job, run.owner.clone()))
        });
        let Some((job, owner)) = started.flatten() else { return };

        owner.with(|| {
            spawn_local(async move {
                match long_job(move || job.run()).await {
                    Ok(drawn) => self.finish(drawn),
                    // Left marked as drawing, so no later frame is drawn: the host's next frames
                    // would panic the same way. The last frame drawn stays on screen.
                    Err(err) => tracing::error!(%err, "watched playback: a frame was not drawn; drawing stopped"),
                }
            });
        });
    }

    fn finish(self, drawn: Option<(WatchedCanvas, WatchedFrame)>) {
        let (canvas, frame) = drawn.unzip();
        let again = self.run.try_update_value(|run| {
            run.rasterising = false;
            run.canvas = canvas;
            std::mem::take(&mut run.stale)
        });
        let Some(again) = again else { return };
        if let Some(WatchedFrame { image, size, map_origin }) = frame {
            self.sink().push(image);
            if !self.drawn.get_untracked() {
                self.drawn.set(true);
            }
            if self.map_origin.get_untracked() != map_origin {
                self.map_origin.set(map_origin);
            }
            // The view places the frame again as its size changes.
            if self.frame_size.get_untracked() != Some(size) {
                self.frame_size.set(Some(size));
            }
        }
        if again {
            self.redraw();
        }
    }
}

/// One frame to rasterise, carried off the UI thread.
struct RasterJob {
    commands: Vec<DrawCommand>,
    game_data: GameDataCache,
    space: String,
    art: Option<Arc<image::RgbImage>>,
    /// The canvas the last frame was drawn on.
    canvas: Option<WatchedCanvas>,
    /// The layout the layers drawn now need.
    layout: SidePanelLayout,
    view: MapViewport,
}

impl RasterJob {
    /// Draws the frame, on the canvas there is where it still suits. Returns the canvas with it for
    /// the next, or `None` when there was nothing to draw it over.
    fn run(self) -> Option<(WatchedCanvas, WatchedFrame)> {
        let Self { commands, game_data, space, art, canvas, layout, view } = self;
        let mut canvas = canvas
            .filter(|canvas| canvas.suits(layout, art.is_some()))
            .or_else(|| WatchedCanvas::build(&space, art.as_deref(), &game_data, layout))?;
        let frame = canvas.draw(view, commands);

        Some((canvas, frame))
    }
}

/// A viewport onto a battle the session is playing elsewhere.
#[component]
pub fn WatchedPlayback(shared: SharedWindow, link: CollabLink) -> impl IntoView {
    let services = Services::current();
    let watch = WatchSession::open(shared, link, services.game_data.cache_untracked());
    let since = watch.layer_edits();
    // No settings to read: what the renderer itself defaults to, as an unwritten row reads.
    let saved = services.settings.read_untracked(|settings| settings.render_defaults.clone()).unwrap_or_default();
    watch.adopt_defaults(&saved, since);

    view! { WatchedView(watch = watch) }
}

/// What `watch` shows, following the session while it is up and stopping the watch as it goes.
#[component]
pub(super) fn WatchedView(watch: WatchSession) -> impl IntoView {
    install_stylesheet(SHEET, CSS);
    watch.follow_session();
    if let Some(mut wakes) = watch.take_wakes() {
        spawn_local(async move {
            use futures::StreamExt as _;

            while wakes.next().await.is_some() {
                // A burst of nudges is one look at the session.
                while wakes.try_recv().is_ok() {}
                watch.follow_session();
            }
        });
    }
    // The peers' pointers fade and their pings ripple without the session saying so, so a running
    // session is looked at on the renderer's tick as well as on its nudges.
    let ticking = watch.collab.with_untracked(CollabLink::is_active).then(|| {
        set_interval(COLLAB_TICK, move || {
            watch.collab.with_untracked(|link| link.drop_stale_pings(Duration::from_secs_f32(PING_SECONDS)));
            watch.follow_session();
            watch.collab_frame.update(|frame| *frame = frame.wrapping_add(1));
        })
    });
    on_cleanup_local(move || {
        drop(ticking);
        watch.stop();
    });
    let sink = watch.sink();
    let root = NodeRef::new();
    let body = NodeRef::new();
    // The keys reach the window as it opens, as they do a renderer.
    let focusing = RenderEffect::new(move |focused: Option<bool>| {
        if focused == Some(true) || root.get().is_none() {
            return false;
        }
        root.focus();
        true
    });
    on_cleanup_local(move || drop(focusing));
    // The frame's placement follows the element's size and the frame's. Observed once: each call
    // makes another observer.
    let border = body.observe_border_box();
    let placing = RenderEffect::new(move |_| {
        let _ = watch.frame_size.get();
        let _ = border.get();
        place(watch, body);
    });
    on_cleanup_local(move || drop(placing));
    let zoomed = move || watch.map.with(|map| !map.view().is_whole_map()).then(|| "true".to_owned());
    let pressed = StoredValue::new_local(false);
    let drawing = watch.drawing();
    let layers = LayerStack::current();
    let pinned = tools_pinned();
    let chooser = ChooserState::new(drawing);
    // There is nothing to draw on until the host has sent a frame.
    let drawable = move || watch.clock.with(Option::is_some);

    view! {
        column(
            class = "wt-watched",
            node_ref = root,
            attr:data-testid = "watched-playback",
            tabindex = {Focus::Programmatic},
            on:key_down = move |ev| {
                watch.ctrl_held.set(ev.modifiers.primary());
                if watch.key(&ev.key, &ev.key_without_modifiers, ev.modifiers) {
                    ev.prevent_default();
                    ev.stop_propagation();
                }
            },
            on:key_up = move |ev| watch.ctrl_held.set(ev.modifiers.primary()),
            on:focus_out = move |_| watch.ctrl_held.set(false)
        ) {
            HostClockStrip(watch = watch, tools_pinned = pinned, chooser = chooser)
            box(class = "wt-watched__rule")
            Show(when = move || pinned.get() && drawable()) {
                ToolsBar(surface = drawing, chooser = chooser)
            }
            row(class = "wt-watched__stage") {
                box(
                    class = "wt-watched__body",
                    node_ref = body,
                    attr:data-testid = "watched-playback-viewport",
                    attr:data-zoomed = zoomed,
                    attr:data-pointer = move || drawing.pointer_attribute(),
                    on:pointer_down = move |ev| {
                        place(watch, body);
                        let position = window_point(ev.position);
                        match ev.button {
                            // Not captured: a captured release is not over the pressed element, so
                            // no click would follow it. Leaving the map ends the press instead.
                            Some(PointerButton::Primary) => {
                                pressed.set_value(true);
                                root.focus();
                                watch.pointer_down(position);
                                // A layer this press closes is still open here.
                                if layers.answering_escape().is_some() {
                                    drawing.forget_ping();
                                }
                            }
                            // The renderer's ping button, so a watcher points things out the same way.
                            Some(PointerButton::Middle) => watch.ping(position),
                            Some(PointerButton::Secondary) => {
                                drawing.put_down_tool();
                            }
                            _ => {}
                        }
                    },
                    on:pointer_move = move |ev| {
                        watch.pointer_move(window_point(ev.position), pressed.get_value(), ev.modifiers.shift());
                    },
                    on:pointer_up = move |ev| {
                        // Only a press the map took is ended here: a release reaches it from the
                        // edit popup too.
                        if ev.button == Some(PointerButton::Primary) && pressed.get_value() {
                            pressed.set_value(false);
                            watch.pointer_up(window_point(ev.position));
                        }
                    },
                    on:pointer_cancel = move |ev| {
                        pressed.set_value(false);
                        watch.pointer_up(window_point(ev.position));
                    },
                    on:pointer_leave = move |ev| {
                        if pressed.get_value() {
                            pressed.set_value(false);
                            watch.pointer_up(window_point(ev.position));
                        }
                        watch.pointer_left();
                    },
                    on:click = move |ev| watch.click(window_point(ev.position), ev.modifiers.primary(), 1),
                    on:double_click = move |ev| watch.click(window_point(ev.position), ev.modifiers.primary(), 2),
                    on:context_menu = move |ev| ev.prevent_default(),
                    on:wheel = move |ev| {
                        place(watch, body);
                        let delta = ev.delta.to_pixels(zgui::geom::CssPx(SCROLL_LINE_PX)).height.0;
                        // A wheel turned away from the reader scrolls down, which zooms out.
                        watch.wheel(window_point(ev.position), -delta);
                        ev.prevent_default();
                    }
                ) {
                    Show(when = move || watch.drawn.get()) {
                        FrameView(sink = sink.clone(), class = "wt-watched__frame")
                    }
                    Show(when = move || !watch.drawn.get()) {
                        // The host may never send a frame, so the wait has no end.
                        Loading(
                            label = t!("ui-collab-waiting_for_frames").into_owned(),
                            pace = LoadingPace::Unbounded,
                            attr:data-testid = "watched-playback-waiting"
                        )
                    }
                    AnnotationOverlay(surface = drawing, root = root)
                }
                Show(when = move || pinned.get() && drawable()) {
                    PinnedShipChooser(surface = drawing, chooser = chooser)
                }
            }
        }
    }
}

/// Records where the frame's element sits.
fn place(watch: WatchSession, body: NodeRef) {
    if let Some(bounds) = element_bounds(body) {
        watch.place(bounds);
    }
}

/// Where the end that owns the replay has reached, as a strip to read, with what this end draws
/// of it, and the drawing tools while they are not pinned above the map.
#[component]
fn HostClockStrip(
    watch: WatchSession,
    tools_pinned: Signal<bool, LocalStorage>,
    chooser: ChooserState,
) -> impl IntoView {
    let clock = move || watch.clock.get();
    let label = move || clock().map(HostClock::label).unwrap_or_default();
    let through = move || clock().and_then(HostClock::through);

    view! {
        Show(when = move || clock().is_some()) {
            row(class = "wt-watched__clock", attr:data-testid = "watched-playback-clock") {
                text {{t!("ui-collab-watching").into_owned()}}
                text(attr:data-testid = "watched-playback-clock-time") {{label}}
                Show(when = move || through().is_some()) {
                    box(class = "wt-watched__bar") {
                        box(
                            class = "wt-watched__fill",
                            attr:data-testid = "watched-playback-progress",
                            style:width = move || through().map(|through| format!("{}%", through * 100.0))
                        )
                    }
                }
                Show(when = move || !tools_pinned.get()) {
                    ToolsPopover(surface = watch.drawing(), chooser = chooser)
                }
                WatchedLayers(watch = watch)
            }
        }
    }
}

/// The renderer's display toggles over the host's frames.
#[component]
fn WatchedLayers(watch: WatchSession) -> impl IntoView {
    install_stylesheet(options::SHEET, options::CSS);
    let label = t!("ui-renderer-settings-title").into_owned();
    let named = label.clone();
    let set = UnsyncCallback::new(move |(toggle, on): (&'static Toggle, bool)| watch.toggle_layer(toggle, on));
    let own_ranges = Signal::derive_local(move || watch.own_ranges());
    let set_own_range =
        UnsyncCallback::new(move |(range, on): (&'static RangeSwitch, bool)| watch.set_own_range(range, on));

    view! {
        Popover {
            PopoverTrigger(
                variant = ButtonVariant::Outline,
                size = ButtonSize::IconXs,
                attr:data-testid = "watched-playback-layers-toggle",
                a11y:label = label.clone()
            ) {
                Tooltip {
                    TooltipTrigger {
                        AppIcon(glyph = Glyph::Settings)
                    }
                    TooltipContent {{named.clone()}}
                }
            }
            PopoverContent(
                placement = Placement::new(Side::Bottom, Align::End),
                class = "wt-renderer-options__panel",
                attr:data-testid = "watched-playback-layers-list"
            ) {
                LayerList(layers = watch.layers, set = set, own_ranges = own_ranges, set_own_range = set_own_range)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use wows_replays::types::GameClock;

    use super::HostClock;

    /// How far through reads as a fraction, and says nothing at all before the host has said how
    /// long the battle is.
    #[test]
    fn progress_needs_a_length_to_be_a_fraction() {
        let at = |frame, total_frames| HostClock { clock: GameClock(10.0), frame, total_frames };

        assert_eq!(HostClock { clock: GameClock(0.0), frame: 0, total_frames: 0 }.through(), None);
        assert_eq!(at(5, 10).through(), Some(0.5));
        assert_eq!(at(0, 10).through(), Some(0.0));
    }

    /// A frame past the end reads as the end rather than as more than all of it.
    #[test]
    fn a_frame_past_the_end_reads_as_the_end() {
        assert_eq!(HostClock { clock: GameClock(10.0), frame: 30, total_frames: 10 }.through(), Some(1.0));
    }
}

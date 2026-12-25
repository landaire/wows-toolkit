//! Which of a baked frame's commands are drawn, and the canvas they are drawn
//! on.

use std::borrow::Cow;
use std::path::Path;
use std::sync::Arc;
use std::sync::Mutex;

use image::RgbImage;
use image::RgbaImage;
use wows_minimap_renderer::RenderOptions;
use wows_minimap_renderer::RenderScale;
use wows_minimap_renderer::assets;
use wows_minimap_renderer::config::hide_command_parts;
use wows_minimap_renderer::config::should_draw_command;
use wows_minimap_renderer::draw_command::DrawCommand;
use wows_minimap_renderer::drawing::RosterFocus;
use wows_minimap_renderer::drawing::SidePanelLayout;
use wows_minimap_renderer::preview::PreviewRenderer;
use wows_minimap_renderer::viewport::MapViewport;
use wows_replays::types::GameClock;
use wows_replays::types::GameParamId;
use wows_toolkit_services::memory;
use wows_toolkit_services::memory::MemoryMode;
use wowsunpack::game_params::types::GameParamProvider;

use crate::frame::BgraFrame;
use crate::load::GameDataCache;
use crate::load::LoadedGameData;
use crate::minimap_preview::PreviewError;
use crate::minimap_preview::SharedPreviewRenderer;
use crate::minimap_preview::layout_for;
use crate::minimap_preview::renderer_for_replay;
use crate::replay_render::motion::FrameMotion;
use crate::replay_render::motion::reach_ships;
use crate::replay_render::ships::ShipChoices;
use crate::replay_render::track::Track;
use crate::replay_render::view::FrameSize;

/// A canvas built for one side-panel layout: the renderers that draw on it,
/// and where the map's corner sits on it.
pub struct Canvas {
    pub layout: SidePanelLayout,
    pub renderers: Vec<SharedPreviewRenderer>,
    pub map_origin: (f32, f32),
}

/// The most frames a viewport rasterises at once. One frame of a large window at a high pixel
/// density takes a single core more than two frame intervals of playback.
const MOST_DRAWS_AT_ONCE: usize = 3;

/// How many frames a viewport rasterises at once on a machine with `cores` cores: at most half
/// of them, and one when memory is constrained, as each draw has a renderer copy of its own.
fn draws_at_once(mode: MemoryMode, cores: usize) -> usize {
    match mode {
        MemoryMode::Normal => (cores / 2).clamp(1, MOST_DRAWS_AT_ONCE),
        MemoryMode::Constrained => 1,
    }
}

/// `renderer` and copies of it, one for each frame a viewport may rasterise at once, so a playing
/// battle is drawn at its frame rate even where one frame takes longer than a frame interval.
///
/// Always `renderer` itself first.
pub fn renderers_for_playback(renderer: SharedPreviewRenderer) -> Vec<SharedPreviewRenderer> {
    // One core is the safe reading of a machine that will not say how many it has.
    let cores = std::thread::available_parallelism().map_or(1, std::num::NonZeroUsize::get);
    let count = draws_at_once(memory::mode(), cores);
    let copies: Vec<SharedPreviewRenderer> = {
        let held = renderer.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        (1..count).map(|_| Arc::new(Mutex::new(held.clone()))).collect()
    };

    std::iter::once(renderer).chain(copies).collect()
}

/// The commands drawn at `clock`, between `motion`'s frame and the next.
///
/// Filtered here rather than at bake time: a toggle then costs one frame
/// rather than another walk of the battle. Trails are read from the track's
/// recorded positions up to the clock, end at their ships and go first, so
/// they sit behind everything. `drawn_on` is
/// what is drawn over the battle rather than by it (annotations, placed
/// ranges): it is not filtered and goes on after the battle's own map layers,
/// so a drawn line is not buried under a ship.
pub fn raster_commands(
    track: &Track,
    motion: &FrameMotion,
    clock: GameClock,
    options: &RenderOptions,
    show_dead_ships: bool,
    choices: &ShipChoices,
    drawn_on: Vec<DrawCommand>,
) -> Vec<DrawCommand> {
    let keep =
        |command: &DrawCommand| should_draw_command(command, options, show_dead_ships) && choices.allows(command);
    let frame: Vec<DrawCommand> = motion
        .commands_at(track, clock, keep)
        .map(|mut command| {
            hide_command_parts(&mut command, options);
            command
        })
        .collect();
    let mut trails = track.trails.trails_at(clock, options);
    reach_ships(&mut trails, &frame);

    let mut shown = shown_commands(trails.into_iter(), options, show_dead_ships, choices);
    shown.reserve(frame.len() + drawn_on.len());
    shown.extend(frame);
    shown.extend(drawn_on);

    shown
}

/// What of `commands` the layer switches and the per-ship choices let through, with the parts
/// they hide cleared.
pub fn shown_commands(
    commands: impl Iterator<Item = DrawCommand>,
    options: &RenderOptions,
    show_dead_ships: bool,
    choices: &ShipChoices,
) -> Vec<DrawCommand> {
    commands
        .filter(|command| should_draw_command(command, options, show_dead_ships))
        .filter(|command| choices.allows(command))
        .map(|mut command| {
            hide_command_parts(&mut command, options);
            command
        })
        .collect()
}

/// Builds the canvas `layout` needs for the replay at `path`. Blocks while the
/// replay, the map and the fonts are read, so it runs off the UI thread.
///
/// The rosters sit in gutters either side of the map, so turning them on is
/// not a layer but a wider canvas. The renderer for one is kept, so switching
/// back and forth costs little after the first time.
pub fn build_canvas(path: &Path, game_data: &GameDataCache, layout: SidePanelLayout) -> Result<Canvas, PreviewError> {
    let (renderer, origin) = renderer_for_replay(path, game_data, layout)?;
    Ok(Canvas { layout, renderers: renderers_for_playback(renderer), map_origin: (origin.0 as f32, origin.1 as f32) })
}

/// The canvas a battle a session is playing elsewhere is drawn on: this
/// build's fonts and icons, over the art the end playing it sent or this
/// build's own.
pub struct WatchedCanvas {
    renderer: PreviewRenderer,
    layout: SidePanelLayout,
    over_sent_art: bool,
    loaded: Arc<LoadedGameData>,
    /// The ship the stats panel last showed, and its silhouette where this
    /// build has one.
    silhouette: Option<(GameParamId, Option<Arc<RgbaImage>>)>,
}

/// One frame of a watched battle, and how it is laid out.
pub struct WatchedFrame {
    pub image: BgraFrame,
    pub size: FrameSize,
    /// Where the map's corner sits on the canvas.
    pub map_origin: (f32, f32),
}

impl WatchedCanvas {
    /// Builds the canvas `layout` needs for the map at `space`, over `art`
    /// where some was sent. Blocks while the art and icons are read, so it
    /// runs off the UI thread.
    ///
    /// `None` when no build is loaded to read the fonts and icons from, or
    /// there is no art for the map either way.
    pub fn build(
        space: &str,
        art: Option<&RgbImage>,
        game_data: &GameDataCache,
        layout: SidePanelLayout,
    ) -> Option<Self> {
        let loaded = game_data.newest_loaded()?;
        let fonts = loaded.fonts().clone();
        let renderer = match art {
            Some(art) => PreviewRenderer::with_art(art.clone(), loaded.vfs(), fonts, None, layout),
            None => PreviewRenderer::with_layout(loaded.vfs(), fonts, None, space, layout).ok()?,
        };

        Some(Self { renderer, layout, over_sent_art: art.is_some(), loaded, silhouette: None })
    }

    /// Whether this is the canvas for `layout`, over sent art or not as
    /// `over_sent_art` says.
    pub fn suits(&self, layout: SidePanelLayout, over_sent_art: bool) -> bool {
        self.layout == layout && self.over_sent_art == over_sent_art
    }

    /// Draws one frame of `commands` over the part of the map `view` shows.
    pub fn draw(&mut self, view: MapViewport, mut commands: Vec<DrawCommand>) -> WatchedFrame {
        self.add_silhouette(&mut commands);
        watched_frame(&mut self.renderer, view, &commands)
    }

    /// Puts this build's silhouette in the stats panel: a session names the
    /// ship and leaves the image out.
    fn add_silhouette(&mut self, commands: &mut [DrawCommand]) {
        for command in commands {
            let DrawCommand::StatsSilhouette { ship_param_id: Some(ship), silhouette: silhouette @ None, .. } = command
            else {
                continue;
            };
            if self.silhouette.as_ref().is_none_or(|(held, _)| held != ship) {
                self.silhouette = Some((*ship, ship_silhouette(&self.loaded, *ship).map(Arc::new)));
            }
            *silhouette = self.silhouette.as_ref().and_then(|(_, image)| image.clone());
        }
    }
}

/// The whole canvas `renderer` draws `commands` on, HUD strip included.
pub(crate) fn watched_frame(
    renderer: &mut PreviewRenderer,
    view: MapViewport,
    commands: &[DrawCommand],
) -> WatchedFrame {
    let mut bgra = Vec::new();
    let drawn = renderer.render_regions_bgra(
        view,
        RenderScale::ONE,
        RosterFocus::default(),
        // A peer is sent frames without the speed they play at, so they are drawn settled.
        None,
        commands,
        &mut bgra,
    );
    let ((width, height), origin) = (drawn.pixels, renderer.map_origin());

    WatchedFrame {
        image: BgraFrame::from_bgra(width, height, bgra),
        size: FrameSize { width: drawn.canvas.0, height: drawn.canvas.1 },
        map_origin: (origin.0 as f32, origin.1 as f32),
    }
}

/// The silhouette of the ship `param_id` names, where `loaded` has one.
fn ship_silhouette(loaded: &LoadedGameData, param_id: GameParamId) -> Option<RgbaImage> {
    let param = loaded.provider().game_param_by_id(param_id)?;
    let path = format!("gui/ships_silhouettes/{}.png", param.index());

    Some(assets::load_packed_image(&path, loaded.vfs())?.into_rgba8())
}

/// `options` as a canvas laid out for `layout` can draw them: the gutter
/// layers it has no room for are off. Borrowed when they already fit, which
/// is every draw but those while a wider canvas is being built.
pub fn fit_to_canvas(options: &RenderOptions, layout: SidePanelLayout) -> Cow<'_, RenderOptions> {
    if layout_for(options) == layout {
        return Cow::Borrowed(options);
    }
    let mut fitted = options.clone();
    match layout {
        SidePanelLayout::None => {
            fitted.show_team_rosters = false;
            fitted.show_stats_panel = false;
        }
        SidePanelLayout::StatsPanel => {
            fitted.show_team_rosters = false;
            fitted.show_stats_panel = true;
        }
        SidePanelLayout::TeamRosters => {
            fitted.show_team_rosters = true;
            fitted.show_stats_panel = false;
        }
    }
    Cow::Owned(fitted)
}

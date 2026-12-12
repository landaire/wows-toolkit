//! The minimap hover preview: a replay's battle played back as a small
//! animation while the pointer rests on its row.
//!
//! When the preview appears is [`wows_toolkit_viewmodel::preview_dwell`].
//! What it draws is [`wows_minimap_renderer::preview`], the same command set
//! the video export encodes, rasterised to an image here because the app
//! shows it as a stream of frames. Every function here blocks.

use std::num::NonZeroU32;
use std::path::Path;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;
use std::sync::atomic::Ordering;
use std::time::SystemTime;

use image::RgbImage;
use wows_battle_world::ids::ShotTracking;
use wows_battle_world::merged::MergedReplays;
use wows_minimap_renderer::HUD_HEIGHT;
use wows_minimap_renderer::MINIMAP_SIZE;
use wows_minimap_renderer::assets;
use wows_minimap_renderer::battle_scans::BattleScans;
use wows_minimap_renderer::config::RenderOptions;
use wows_minimap_renderer::config::should_draw_command;
use wows_minimap_renderer::draw_command::DrawCommand;
use wows_minimap_renderer::drawing::SidePanelLayout;
use wows_minimap_renderer::frame_track::PREVIEW_FPS;
use wows_minimap_renderer::frame_track::PREVIEW_MAX_FRAMES;
use wows_minimap_renderer::frame_track::SNAPSHOTS_PER_SECOND;
use wows_minimap_renderer::frame_track::TrackSink;
use wows_minimap_renderer::frame_track::TrailRecording;
use wows_minimap_renderer::frame_track::build_frame_track;
use wows_minimap_renderer::frame_track::paint_options;
use wows_minimap_renderer::preview::PreviewRenderer;
use wows_minimap_renderer::renderer::MinimapRenderer;
use wows_minimap_renderer::trail::BakedTrails;
use wows_replay_insights::timeline::BattleScan;
use wows_replay_insights::timeline::TimelineExtractionResult;
use wows_replays::ReplayFile;
use wows_replays::game_constants::GameConstants;
use wows_replays::types::GameClock;
use wows_toolkit_services::memory;
use wows_toolkit_services::memory::MemoryMode;
use wows_toolkit_viewmodel::video_name::video_file_stem;
use wowsunpack::data::ResourceLoader;
use wowsunpack::data::Version;
use wowsunpack::game_params::provider::GameMetadataProvider;
use wowsunpack::game_params::types::GameParamProvider;
use wowsunpack::vfs::VfsPath;
use wt_translations::t;

use crate::frame::BgraFrame;
use crate::load::GameDataCache;
use crate::load::LoadedGameData;
use crate::load::decode_constants;

/// A renderer shared between the previews that draw the same map.
///
/// Behind a mutex because rendering a frame mutates it; two previews of one
/// map therefore take turns, which is what they already did when each held
/// its own copy.
pub type SharedPreviewRenderer = Arc<Mutex<PreviewRenderer>>;

/// Which map's art a kept renderer carries.
///
/// The build is part of the name because a map's art changes between builds;
/// `None` is the entry a caller drawing against whichever build happens to be
/// open takes, which claims no build of its own.
#[derive(Clone, Debug, PartialEq, Eq)]
struct RendererKey {
    build: Option<NonZeroU32>,
    /// The map drawn, or the board whose art was handed over. A board's art
    /// comes off the wire rather than out of a build, so it cannot share the
    /// entry a map name names.
    map: String,
    /// The canvas a renderer was built for. A viewport showing the team
    /// rosters needs gutters the hover previews have no room for, so the two
    /// cannot share one.
    layout: SidePanelLayout,
}

/// One kept renderer and the map it draws.
struct CachedRenderer {
    key: RendererKey,
    renderer: SharedPreviewRenderer,
}

/// The renderers already built, least recently asked for first.
///
/// A `PreviewRenderer` carries the whole art set for one map, read out of one
/// build's VFS; building a fresh one per hover is what made sweeping the
/// listing cost hundreds of megabytes.
static RENDERERS: Mutex<Vec<CachedRenderer>> = Mutex::new(Vec::new());

/// How many maps' art is kept. A reader sweeping a listing moves between a
/// handful of maps, and every entry held is that map's whole art set.
fn renderer_cache_size(mode: MemoryMode) -> usize {
    match mode {
        MemoryMode::Normal => 4,
        MemoryMode::Constrained => 1,
    }
}

/// The renderer for `map_name` on `build`, built once and kept.
///
/// `build` is `None` for a caller drawing against whichever build happens to
/// be open ([`map_frame`]), which keys its own entry rather than claiming a
/// build's.
fn renderer_for(
    build: Option<NonZeroU32>,
    map_name: &str,
    loaded: &LoadedGameData,
    version: Option<&Version>,
    layout: SidePanelLayout,
) -> Result<SharedPreviewRenderer, PreviewError> {
    let key = RendererKey { build, map: map_name.to_owned(), layout };
    let built_in = track_generation();
    {
        let mut cache = RENDERERS.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(at) = cache.iter().position(|held| held.key == key) {
            // Moved to the end, so the least recently asked for is the one
            // dropped when the cache is full.
            let entry = cache.remove(at);
            let renderer = Arc::clone(&entry.renderer);
            cache.push(entry);
            return Ok(renderer);
        }
    }

    // Built outside the lock: reading a build's art takes long enough that
    // holding the cache through it would stall every other preview. Two
    // callers racing on the same map build it twice and the second wins,
    // which costs one extra read rather than a stall.
    let renderer: SharedPreviewRenderer = Arc::new(Mutex::new(PreviewRenderer::with_layout(
        loaded.vfs(),
        loaded.fonts().clone(),
        version,
        map_name,
        layout,
    )?));
    keep_renderer(key, &renderer, built_in);
    Ok(renderer)
}

/// Keeps `renderer`, unless the kept previews were forgotten after it was begun `built_in`: it
/// may have read the install they were forgotten for.
fn keep_renderer(key: RendererKey, renderer: &SharedPreviewRenderer, built_in: TrackGeneration) {
    // Held through the generation check, as `forget_kept_previews` holds it through the bump.
    let mut cache = RENDERERS.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if track_generation() != built_in {
        return;
    }
    cache.retain(|held| held.key != key);
    cache.push(CachedRenderer { key, renderer: Arc::clone(renderer) });
    let size = renderer_cache_size(memory::mode());
    while cache.len() > size {
        cache.remove(0);
    }
}

/// The renderer `path`'s battle is drawn through on `layout`'s canvas.
///
/// Kept per layout, so asking for the rosters' canvas builds it once and
/// switching back is free. Reads the replay's header again to find its build,
/// which is what a deliberate toggle can afford.
pub fn renderer_for_replay(
    path: &std::path::Path,
    game_data: &GameDataCache,
    layout: SidePanelLayout,
) -> Result<(SharedPreviewRenderer, (u32, u32)), PreviewError> {
    let replay = ReplayFile::from_file(path).map_err(PreviewError::UnreadableReplay)?;
    let version = Version::try_from_client_exe(&replay.meta.clientVersionFromExe)
        .ok_or_else(|| PreviewError::UnknownBuild { raw: replay.meta.clientVersionFromExe.clone() })?;
    let build =
        version.build.ok_or_else(|| PreviewError::UnknownBuild { raw: replay.meta.clientVersionFromExe.clone() })?;
    let loaded = game_data
        .get_or_load_build_for(build.get(), Some(&version))
        .map_err(|err| PreviewError::NoGameData { version: version.to_path(), reason: err.to_string() })?;

    let renderer = renderer_for(Some(build), &replay.meta.mapName, &loaded, Some(&version), layout)?;
    let origin = renderer.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).map_origin();
    Ok((renderer, origin))
}

/// The canvas `options` need.
///
/// Rosters live in gutters either side of the map, so a canvas that shows
/// them is wider and its map does not start at the left edge.
pub fn layout_for(options: &RenderOptions) -> SidePanelLayout {
    if options.show_team_rosters {
        SidePanelLayout::TeamRosters
    } else if options.show_stats_panel {
        SidePanelLayout::StatsPanel
    } else {
        SidePanelLayout::None
    }
}

/// Drops every kept renderer and walked track, for a caller that would rather
/// have the memory back than the next preview's speed, or whose install or
/// language has changed under them.
pub fn forget_kept_previews() {
    let mut renderers = RENDERERS.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    renderers.clear();
    let mut kept = TRACKS.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    kept.tracks.clear();
    kept.generation = TrackGeneration(kept.generation.0 + 1);
}

/// Which replay a kept track was walked from.
///
/// The modification time is part of it so a replay replaced in place is
/// walked again rather than playing the battle it replaced.
#[derive(Clone, Debug, PartialEq, Eq)]
struct TrackKey {
    path: PathBuf,
    modified: SystemTime,
}

impl TrackKey {
    /// `None` when the file's modification time cannot be read, which leaves
    /// nothing to tell a replaced file by; such a replay is walked every time.
    fn of(path: &Path) -> Option<Self> {
        let modified = std::fs::metadata(path).and_then(|metadata| metadata.modified()).ok()?;
        Some(Self { path: path.to_owned(), modified })
    }
}

/// A battle walked for the hover preview, kept as commands.
///
/// Commands rather than frames: a track's frames are tens of megabytes and its
/// commands a fraction of that, and rasterising them again is far quicker than
/// walking the battle.
struct WalkedTrack {
    frames: Vec<Vec<DrawCommand>>,
    build: NonZeroU32,
    version: Version,
    map_name: String,
}

/// One kept track and the replay it was walked from.
struct CachedTrack {
    key: TrackKey,
    track: Arc<WalkedTrack>,
}

/// How many times the kept previews have been forgotten.
///
/// A walk or a renderer build notes it before it starts, so one that was
/// running when the previews were forgotten, and may carry names in the
/// language or art from the install they were forgotten for, is not kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct TrackGeneration(u64);

/// The tracks walked most recently, least recently asked for first, and the
/// generation they belong to.
struct KeptTracks {
    tracks: Vec<CachedTrack>,
    generation: TrackGeneration,
}

static TRACKS: Mutex<KeptTracks> = Mutex::new(KeptTracks { tracks: Vec::new(), generation: TrackGeneration(0) });

/// How many walked tracks are kept, so a reader moving back over the last few
/// rows does not wait.
fn track_cache_size(mode: MemoryMode) -> usize {
    match mode {
        MemoryMode::Normal => 8,
        MemoryMode::Constrained => 1,
    }
}

/// How many frames a hover preview's track keeps. Every frame stays decoded while the track
/// plays, so a constrained session keeps half.
fn preview_frame_budget(mode: MemoryMode) -> usize {
    match mode {
        MemoryMode::Normal => PREVIEW_MAX_FRAMES,
        MemoryMode::Constrained => PREVIEW_MAX_FRAMES / 2,
    }
}

fn track_generation() -> TrackGeneration {
    TRACKS.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).generation
}

fn kept_track(key: &TrackKey) -> Option<Arc<WalkedTrack>> {
    let mut kept = TRACKS.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let at = kept.tracks.iter().position(|held| &held.key == key)?;
    // Moved to the end, so the least recently asked for is the one dropped.
    let entry = kept.tracks.remove(at);
    let track = Arc::clone(&entry.track);
    kept.tracks.push(entry);
    Some(track)
}

/// Keeps `track`, unless the kept tracks were forgotten after it was
/// `walked_in`.
fn keep_track(key: TrackKey, track: Arc<WalkedTrack>, walked_in: TrackGeneration) {
    let mut kept = TRACKS.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if kept.generation != walked_in {
        return;
    }
    kept.tracks.retain(|held| held.key != key);
    kept.tracks.push(CachedTrack { key, track });
    let size = track_cache_size(memory::mode());
    while kept.tracks.len() > size {
        kept.tracks.remove(0);
    }
}

/// Whether `path`'s battle is kept walked, so its preview costs only the
/// rasterising.
pub fn is_walked(path: &Path) -> bool {
    let Some(key) = TrackKey::of(path) else { return false };
    TRACKS.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).tracks.iter().any(|held| held.key == key)
}

/// How long each baked frame is shown. The bake keeps an evenly spaced subset
/// of the battle, so this is a display rate rather than the replay's own
/// clock. Taken from the shared preview rate.
pub const FRAME_INTERVAL: std::time::Duration = std::time::Duration::from_nanos((1_000_000_000.0 / PREVIEW_FPS) as u64);

/// Why a preview could not be produced.
#[derive(Debug, thiserror::Error)]
pub enum PreviewError {
    /// The file itself: missing, moved, or a container that will not parse.
    #[error("the replay could not be read: {0}")]
    UnreadableReplay(rootcause::Report<wows_replays::ParseError>),
    /// The packet stream read, but no battle could be walked from it. A
    /// different failure from [`Self::UnreadableReplay`], and it was reported
    /// as that one until the two were separated: this is what a replay whose
    /// game data does not match its packets looks like.
    #[error("the replay's battle could not be walked: {0}")]
    UnwalkableBattle(#[from] wows_battle_world::merged::MergeError),
    #[error("the replay reports an unreadable client version {raw:?}")]
    UnknownBuild { raw: String },
    #[error("this replay's build {version} is not loaded: {reason}")]
    NoGameData { version: String, reason: String },
    #[error("the build ships no map info for {map:?}")]
    NoMapInfo { map: String },
    #[error("the preview was superseded")]
    Cancelled,
    #[error("the preview work panicked: {report}")]
    Panicked { report: wows_toolkit_services::supervision::PanicReport },
    #[error(transparent)]
    Render(#[from] wows_minimap_renderer::preview::PreviewRenderError),
}

impl PreviewError {
    /// What a surface says instead of a map.
    ///
    /// `None` for a superseded bake, which is not something to tell the reader:
    /// another bake is already running for the row they moved to.
    pub fn said(&self) -> Option<String> {
        match self {
            // The report's own rendering carries the source location, the
            // attached path and every frame under it. That belongs in the log,
            // not in a hover popup, so only the error it wraps is shown.
            Self::UnreadableReplay(err) => {
                Some(t!("ui-replay-preview_unreadable_because", value = err.current_context().to_string()).into_owned())
            }
            Self::UnwalkableBattle(err) => {
                Some(t!("ui-replay-preview_unwalkable", value = err.to_string()).into_owned())
            }
            Self::UnknownBuild { raw } => Some(t!("ui-replay-preview_unknown_version", value = raw).into_owned()),
            Self::NoGameData { version, .. } => {
                Some(t!("ui-replay-preview_no_game_data", value = version).into_owned())
            }
            Self::NoMapInfo { map } => Some(t!("ui-replay-preview_no_map", value = map).into_owned()),
            Self::Render(err) => Some(t!("ui-replay-preview_render_failed", value = err.to_string()).into_owned()),
            Self::Panicked { report } => {
                Some(t!("ui-replay-preview_panicked", value = report.to_string()).into_owned())
            }
            Self::Cancelled => None,
        }
    }
}

/// Reads the replay at `path` and plays its preview against its own build.
///
/// The build is loaded through the shared cache, so a replay from a build
/// already open costs nothing extra and one from a build that is not
/// installed simply has no preview. A replay walked recently is not walked
/// again; only its rasterising is repeated.
///
/// `on_map` is handed the map on its own, with nothing drawn over it, as soon
/// as the art is loaded and before the battle is walked, so the preview shows
/// the map rather than an empty box.
///
/// `on_frame` is handed each frame as it is rasterised rather than the track
/// at the end: rasterising a whole track costs seconds, and a preview that
/// waits for all of it shows a still map for the whole time.
pub fn bake_from_file(
    path: &Path,
    game_data: &GameDataCache,
    edge: PreviewEdge,
    cancel: &AtomicBool,
    on_map: impl FnOnce(PreviewFrames),
    on_frame: impl FnMut(BgraFrame),
) -> Result<(), PreviewError> {
    // Noted before anything is read, so a forget at any point in the bake is
    // seen by the check after the walk.
    let started_in = track_generation();
    let key = TrackKey::of(path);
    if let Some(track) = key.as_ref().and_then(kept_track) {
        let loaded = load_build(game_data, track.build, &track.version)?;
        let renderer =
            renderer_for(Some(track.build), &track.map_name, &loaded, Some(&track.version), SidePanelLayout::None)?;
        on_map(map_only_frames(&renderer, edge));
        return rasterise(&renderer, &track.frames, edge, cancel, on_frame);
    }

    let replay = ReplayFile::from_file(path).map_err(PreviewError::UnreadableReplay)?;
    let version = Version::try_from_client_exe(&replay.meta.clientVersionFromExe)
        .ok_or_else(|| PreviewError::UnknownBuild { raw: replay.meta.clientVersionFromExe.clone() })?;
    // A replay whose header carries no build number names no build to load.
    let build =
        version.build.ok_or_else(|| PreviewError::UnknownBuild { raw: replay.meta.clientVersionFromExe.clone() })?;

    // Before the build: loading one that is not open is seconds of work a
    // preview the pointer has already left should not start.
    if cancel.load(Ordering::Relaxed) {
        return Err(PreviewError::Cancelled);
    }
    let loaded = load_build(game_data, build, &version)?;

    let map_name = replay.meta.mapName.clone();
    let renderer = renderer_for(Some(build), &map_name, &loaded, Some(&version), SidePanelLayout::None)?;
    on_map(map_only_frames(&renderer, edge));

    // Forgotten while walking: the commands came from a source or language
    // that has since been replaced, and so did `loaded`, so walking again
    // with it would only repeat that. The owner bakes afresh on the next
    // hover, against the cache it holds then.
    let constants = decode_constants(&loaded, build.get(), version, game_data);
    let frames = walk(&replay, &loaded, &constants, cancel)?;
    if track_generation() != started_in {
        return Err(PreviewError::Cancelled);
    }
    let track = Arc::new(WalkedTrack { frames, build, version, map_name });
    if let Some(key) = key {
        keep_track(key, Arc::clone(&track), started_in);
    }
    rasterise(&renderer, &track.frames, edge, cancel, on_frame)
}

fn load_build(
    game_data: &GameDataCache,
    build: NonZeroU32,
    version: &Version,
) -> Result<Arc<LoadedGameData>, PreviewError> {
    game_data
        .get_or_load_build_for(build.get(), Some(version))
        .map_err(|err| PreviewError::NoGameData { version: version.to_path(), reason: err.to_string() })
}

/// A battle walked once: every kept frame's draw commands, the clock each was
/// drawn at, and the renderer they are rasterised through.
/// A whole battle, ready to be played back.
pub struct BakedTrack {
    /// One entry per kept frame, each the commands that draw it.
    pub frames: Vec<Vec<DrawCommand>>,
    /// The game clock each of those frames was taken at.
    pub clocks: Vec<GameClock>,
    /// The renderer they are drawn through, bound to the build and map the
    /// replay was recorded on.
    pub renderer: SharedPreviewRenderer,
    /// When the battle proper began. A replay starts recording during the
    /// loading screen, so the clock a frame carries runs ahead of the clock
    /// the game showed by this much.
    pub battle_start: GameClock,
    /// When `BattleEnd` arrived, if it did. Absent on a replay that was cut
    /// short.
    pub battle_end: Option<GameClock>,
    /// The clock of the replay's last packet. The kept frames are decimated,
    /// so the last of them can fall short of it.
    pub replay_end: GameClock,
    /// How wide the map is in the game's own world units, which is what
    /// turns a range in metres into a distance on the minimap.
    pub space_size: f32,
    /// The map's space name, which is what a peer loads art by.
    pub map_name: String,
    /// The build the replay was recorded on, which some of a ship's ranges
    /// are gated on.
    pub version: Version,
    /// Where the map's top-left corner sits in these frames. The layout
    /// decides it, and a side panel moves it.
    pub map_origin: (u32, u32),
    /// What an exported video of this battle is called, without its extension.
    pub video_stem: String,
    /// Where every ship went, at a finer step than the kept frames.
    pub trails: BakedTrails,
}

/// The events of `path`'s battle, in the order they happened.
///
/// A second walk of the replay rather than part of the bake: the viewport is
/// useful without it, and a reader who never presses the event controls should
/// not wait for it.
pub fn extract_events(path: &std::path::Path, game_data: &GameDataCache) -> Result<BattleScan, PreviewError> {
    let replay = ReplayFile::from_file(path).map_err(PreviewError::UnreadableReplay)?;
    let version = Version::try_from_client_exe(&replay.meta.clientVersionFromExe)
        .ok_or_else(|| PreviewError::UnknownBuild { raw: replay.meta.clientVersionFromExe.clone() })?;
    let build =
        version.build.ok_or_else(|| PreviewError::UnknownBuild { raw: replay.meta.clientVersionFromExe.clone() })?;
    let loaded = game_data
        .get_or_load_build_for(build.get(), Some(&version))
        .map_err(|err| PreviewError::NoGameData { version: version.to_path(), reason: err.to_string() })?;

    // One walk for both: the shots come off the same scan as the events, so
    // reading them costs nothing beyond keeping them.
    Ok(wows_replay_insights::timeline::extract_timeline_and_shots(
        &replay,
        loaded.provider(),
        Some(&decode_constants(&loaded, build.get(), version, game_data)),
    ))
}

/// The events of `path`'s battle merged with those its `alts` recorded of the same battle, in the
/// order they happened, for the inspector's timeline. An alt that cannot be read is skipped: the
/// primary's events are still worth showing.
pub fn extract_merged_timeline(
    path: &std::path::Path,
    alts: &[std::path::PathBuf],
    game_data: &GameDataCache,
) -> Result<TimelineExtractionResult, PreviewError> {
    let replay = ReplayFile::from_file(path).map_err(PreviewError::UnreadableReplay)?;
    let version = Version::try_from_client_exe(&replay.meta.clientVersionFromExe)
        .ok_or_else(|| PreviewError::UnknownBuild { raw: replay.meta.clientVersionFromExe.clone() })?;
    let build =
        version.build.ok_or_else(|| PreviewError::UnknownBuild { raw: replay.meta.clientVersionFromExe.clone() })?;
    let loaded = load_build(game_data, build, &version)?;
    let constants = decode_constants(&loaded, build.get(), version, game_data);
    let extract = |replay: &ReplayFile| {
        wows_replay_insights::timeline::extract_timeline_events(replay, loaded.provider(), Some(&constants))
    };

    let primary = extract(&replay);
    let alts = alts
        .iter()
        .filter_map(|alt| match ReplayFile::from_file(alt) {
            Ok(alt) => Some(extract(&alt)),
            Err(err) => {
                tracing::warn!("timeline: skipping alt replay {}: {err}", alt.display());
                None
            }
        })
        .collect();

    Ok(wows_replay_insights::timeline::merge_timelines(primary, alts))
}

/// Walks `path`'s battle once, keeping the draw commands of up to `budget`
/// frames and the renderer they are drawn through.
///
/// The same pass the hover preview makes, kept as commands rather than
/// rasterised: a playback viewport draws one frame at a time and rasterising
/// a whole battle up front would cost gigabytes. `frame_interval` is how much
/// game time one frame covers; `budget` bounds the track, so a long battle is
/// sampled more coarsely rather than costing more.
pub fn bake_track(
    path: &std::path::Path,
    alts: &[std::path::PathBuf],
    game_data: &GameDataCache,
    cancel: &AtomicBool,
    budget: usize,
    frame_interval: f32,
    options: RenderOptions,
) -> Result<BakedTrack, PreviewError> {
    let replay = ReplayFile::from_file(path).map_err(PreviewError::UnreadableReplay)?;
    // Other recordings of the same battle, so the map shows what the primary's
    // team never saw. They were checked against this battle before they reached
    // the tab that asked for this (`replay_inspector::load::check_alt`).
    let mut merged = Vec::with_capacity(alts.len());
    for alt in alts {
        merged.push(ReplayFile::from_file(alt).map_err(PreviewError::UnreadableReplay)?);
    }
    let version = Version::try_from_client_exe(&replay.meta.clientVersionFromExe)
        .ok_or_else(|| PreviewError::UnknownBuild { raw: replay.meta.clientVersionFromExe.clone() })?;
    let build =
        version.build.ok_or_else(|| PreviewError::UnknownBuild { raw: replay.meta.clientVersionFromExe.clone() })?;
    let loaded = game_data
        .get_or_load_build_for(build.get(), Some(&version))
        .map_err(|err| PreviewError::NoGameData { version: version.to_path(), reason: err.to_string() })?;

    let provider = loaded.provider().as_ref();
    let vfs = loaded.vfs();
    let map_name = replay.meta.mapName.clone();
    let map_info =
        assets::load_map_info(&map_name, vfs).ok_or_else(|| PreviewError::NoMapInfo { map: map_name.clone() })?;
    let translated_map = wowsunpack::game_params::translations::translate_map_name(&map_name, provider);
    let source_stem = path.file_stem().map(|stem| stem.to_string_lossy());
    let video_stem = video_file_stem(&replay.meta, &translated_map, source_stem.as_deref());
    let session_version = Version::from_client_exe(&replay.meta.clientVersionFromExe);

    let space_size = map_info.space_size as f32;
    let mut renderer = MinimapRenderer::new(Some(map_info), provider, session_version, options);
    renderer.set_fonts(loaded.fonts().clone());
    // With another team's recording merged, an enemy icon no longer implies it was spotted.
    renderer.set_merged_perspectives(!merged.is_empty());
    if let Some(silhouette) = self_silhouette(&replay, provider, vfs) {
        renderer.set_self_silhouette(silhouette);
    }
    let target = renderer_for(Some(build), &map_name, &loaded, Some(&version), SidePanelLayout::None)?;

    let constants = decode_constants(&loaded, build.get(), version, game_data);
    let mut session =
        MergedReplays::new(provider.entity_specs(), provider, &constants, session_version, &replay, &merged)
            .map_err(PreviewError::UnwalkableBattle)?;
    session.world_mut().set_shot_tracking(ShotTracking::Tracked);

    // The roster's damage column reads only these scans: without them every
    // player's damage stays at zero for the whole track.
    let scans = BattleScans::gather(provider, &constants, session_version, &replay, &merged);
    scans.install(&mut renderer, &session);
    let vehicle_facts = session.vehicle_facts().clone();
    wows_replay_insights::build::seed_consumable_inventories_from_facts(
        session.world_mut(),
        &vehicle_facts,
        provider,
        session_version,
    );

    // The scans are whole-replay passes that do not poll `cancel`, so a bake
    // superseded during them stops here rather than walking the battle again.
    if cancel.load(std::sync::atomic::Ordering::Relaxed) {
        return Err(PreviewError::Cancelled);
    }

    let mut sink = TrackSink::with_budget(budget);
    build_frame_track(&mut session, &mut renderer, frame_interval, cancel, &mut sink, TrailRecording::EveryStep);
    let (battle_start, battle_end, trails) = {
        let view = session.world_mut().view();
        // A replay with no BattleStart packet was recorded from the loading
        // screen onwards with nothing to offset against, so its clock is
        // already elapsed time.
        let start = view.battle_start_clock().unwrap_or(GameClock(0.0));
        (start, view.battle_end_clock(), renderer.take_trails(view.dead_ships()))
    };
    let replay_end = session.total_duration();
    session.finish();

    if cancel.load(std::sync::atomic::Ordering::Relaxed) {
        return Err(PreviewError::Cancelled);
    }

    let clocks = sink.kept_clocks().to_vec();
    let map_origin = target.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).map_origin();
    Ok(BakedTrack {
        frames: sink.finish(),
        clocks,
        renderer: target,
        battle_start,
        battle_end,
        replay_end,
        space_size,
        map_name: map_name.clone(),
        version,
        map_origin,
        video_stem,
        trails,
    })
}

/// The silhouette of the recording player's ship, which the stats panel draws.
///
/// The image target tints it per region, so it is used as the game ships it.
fn self_silhouette(replay: &ReplayFile, provider: &GameMetadataProvider, vfs: &VfsPath) -> Option<image::RgbaImage> {
    let vehicle = replay.meta.vehicles.iter().find(|vehicle| vehicle.relation == 0)?;
    let param = GameParamProvider::game_param_by_id(provider, vehicle.shipId)?;
    let path = format!("gui/ships_silhouettes/{}.png", param.index());

    Some(assets::load_packed_image(&path, vfs)?.into_rgba8())
}

/// The map `map_name` names, with nothing drawn over it.
///
/// Rendered from whichever build is already open rather than the one the
/// replay was recorded on: loading that build is the slow half of a preview,
/// and the map is what the hover needs on screen first. `None` when no build
/// is open yet, or when the open one ships no art for that map -- a preview
/// that was recorded on a build with a map since removed then waits for its
/// own bake, which carries the art it was recorded against.
pub fn map_frame(map_name: &str, game_data: &GameDataCache, edge: PreviewEdge) -> Option<PreviewFrames> {
    let loaded = game_data.newest_loaded()?;
    // The art alone, not a rendered frame of it: building a `PreviewRenderer`
    // reads this build's fonts and six icon sets and then runs a full render
    // pass, none of which draws anything on an empty command slice. The art is
    // uploaded as decoded. The art is the map itself
    // rather than a canvas the renderer drew it into, so there is no HUD
    // strip to crop.
    let art = assets::load_map_image(map_name, loaded.vfs())?;
    Some(PreviewFrames { frames: vec![scaled_frame(&art, edge)], complete: true })
}

/// Draws one map with `commands` on it, and nothing else.
///
/// What the tactics board shows: the same renderer the battle is drawn through,
/// with capture points and annotations on it rather than a replay's own frame.
/// The battle's HUD strip is cropped off and the art is handed over at its own
/// size, so one pixel of the image is one pixel of the minimap: a board turns a
/// pointer position back into a world one, and a resample would put every press
/// somewhere else.
///
/// `None` when no build is open, or the open one ships no art for that map.
pub fn render_map(
    map_name: &str,
    game_data: &GameDataCache,
    view: wows_minimap_renderer::viewport::MapViewport,
    commands: &[DrawCommand],
) -> Option<BgraFrame> {
    let loaded = game_data.newest_loaded()?;
    let renderer = renderer_for(None, map_name, &loaded, None, SidePanelLayout::None).ok()?;
    let canvas = {
        let mut renderer = renderer.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        renderer.render_at(view, commands)
    };
    Some(map_only_frame(&canvas))
}

/// The same, over art the caller holds rather than art this build ships.
///
/// What a collab peer draws a shared tactics board with: the board's art is sent
/// to it, because the reader who opened the board may be on a build this one does
/// not have. `held_as` names the entry the built renderer is kept under, and is
/// the board's own id rather than a map name for that reason.
///
/// `None` when no build is open: the fonts and icons drawn over the art are this
/// build's, and a board with neither is not worth drawing.
pub fn render_map_art(
    held_as: &str,
    art: &image::RgbImage,
    game_data: &GameDataCache,
    view: wows_minimap_renderer::viewport::MapViewport,
    commands: &[DrawCommand],
) -> Option<BgraFrame> {
    let loaded = game_data.newest_loaded()?;
    let renderer = renderer_for_art(held_as, art, &loaded);
    let canvas = {
        let mut renderer = renderer.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        renderer.render_at(view, commands)
    };
    Some(map_only_frame(&canvas))
}

/// The renderer kept for `held_as`, built over `art` if there is not one yet.
fn renderer_for_art(held_as: &str, art: &image::RgbImage, loaded: &LoadedGameData) -> SharedPreviewRenderer {
    let key = RendererKey { build: None, map: held_as.to_owned(), layout: SidePanelLayout::None };
    let built_in = track_generation();
    {
        let mut cache = RENDERERS.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(at) = cache.iter().position(|held| held.key == key) {
            let entry = cache.remove(at);
            let renderer = Arc::clone(&entry.renderer);
            cache.push(entry);
            return renderer;
        }
    }

    // Built outside the lock, as `renderer_for` builds its own and for the same
    // reason: reading a build's icons takes long enough to stall every other
    // preview if the cache were held through it.
    let renderer: SharedPreviewRenderer = Arc::new(Mutex::new(PreviewRenderer::with_art(
        art.clone(),
        loaded.vfs(),
        loaded.fonts().clone(),
        None,
        SidePanelLayout::None,
    )));
    keep_renderer(key, &renderer, built_in);
    renderer
}

/// The map layer of a rendered canvas, at its own size.
///
/// The renderer draws the map at `(0, HUD_HEIGHT)` in a canvas that is taller
/// than the map by that strip, so the crop is the strip taken off the top.
fn map_only_frame(canvas: &RgbImage) -> BgraFrame {
    let side = MINIMAP_SIZE.min(canvas.width()).min(canvas.height().saturating_sub(HUD_HEIGHT));
    BgraFrame::from_rgb_square(canvas, HUD_HEIGHT, side)
}

/// One moment of a battle someone else is playing: the map with `commands` on it, and the HUD
/// strip above it, where the score bar and the timer are drawn.
///
/// What a collab peer draws the frames it is sent with, over this build's own art for
/// `map_name`. `None` when no build is open, or the open one ships no art for that map.
pub fn render_battle(
    map_name: &str,
    game_data: &GameDataCache,
    view: wows_minimap_renderer::viewport::MapViewport,
    commands: &[DrawCommand],
) -> Option<BgraFrame> {
    let loaded = game_data.newest_loaded()?;
    let renderer = renderer_for(None, map_name, &loaded, None, SidePanelLayout::None).ok()?;
    let mut renderer = renderer.lock().unwrap_or_else(|poisoned| poisoned.into_inner());

    Some(battle_frame(&mut renderer, view, commands))
}

/// The same, over art the end playing the battle sent. `held_as` names the entry the built
/// renderer is kept under. `None` when no build is open to draw the fonts and icons with.
pub fn render_battle_art(
    held_as: &str,
    art: &image::RgbImage,
    game_data: &GameDataCache,
    view: wows_minimap_renderer::viewport::MapViewport,
    commands: &[DrawCommand],
) -> Option<BgraFrame> {
    let loaded = game_data.newest_loaded()?;
    let renderer = renderer_for_art(held_as, art, &loaded);
    let mut renderer = renderer.lock().unwrap_or_else(|poisoned| poisoned.into_inner());

    Some(battle_frame(&mut renderer, view, commands))
}

/// The whole canvas `renderer` draws `commands` on, HUD strip included.
fn battle_frame(
    renderer: &mut PreviewRenderer,
    view: wows_minimap_renderer::viewport::MapViewport,
    commands: &[DrawCommand],
) -> BgraFrame {
    let mut bgra = Vec::new();
    let drawn = renderer.render_regions_bgra(
        view,
        wows_minimap_renderer::RenderScale::ONE,
        wows_minimap_renderer::drawing::RosterFocus::default(),
        // A peer is sent frames without the speed they play at, so they are drawn settled.
        None,
        commands,
        &mut bgra,
    );
    let (width, height) = drawn.pixels;

    BgraFrame::from_bgra(width, height, bgra)
}

/// Walks `replay`'s battle once, keeping the commands of the frames a preview
/// plays.
///
/// One forward pass sampled by the shared [`TrackSink`]. Baked with the paint
/// preset rather than
/// [`bake_options`](wows_minimap_renderer::frame_track::bake_options): these
/// commands are only ever rasterised through it, so a class it hides is not
/// worth emitting, and player names, which a preview does not show, never
/// reach a ship's command, which this renderer would draw.
fn walk(
    replay: &ReplayFile,
    loaded: &LoadedGameData,
    constants: &GameConstants,
    cancel: &AtomicBool,
) -> Result<Vec<Vec<DrawCommand>>, PreviewError> {
    let provider = loaded.provider().as_ref();
    let vfs = loaded.vfs();
    let map_name = &replay.meta.mapName;
    let map_info =
        assets::load_map_info(map_name, vfs).ok_or_else(|| PreviewError::NoMapInfo { map: map_name.clone() })?;

    let session_version = Version::from_client_exe(&replay.meta.clientVersionFromExe);
    let mut renderer = MinimapRenderer::new(Some(map_info), provider, session_version, paint_options());
    renderer.set_fonts(loaded.fonts().clone());

    let mut session = MergedReplays::new(provider.entity_specs(), provider, constants, session_version, replay, &[])
        .map_err(PreviewError::UnwalkableBattle)?;
    // Tracked, not Untracked: the tracer commands come from `active_shots()`,
    // which stays empty unless shot recording is on.
    session.world_mut().set_shot_tracking(ShotTracking::Tracked);

    let budget = TrackSink::with_budget(preview_frame_budget(memory::mode()));
    // A recording that never shows the countdown end keeps it all rather than nothing.
    let mut sink = match session.battle_start_clock() {
        Some(start) => budget.starting_at(start),
        None => budget,
    };
    build_frame_track(&mut session, &mut renderer, 1.0 / SNAPSHOTS_PER_SECOND, cancel, &mut sink, TrailRecording::Skip);
    session.finish();

    if cancel.load(Ordering::Relaxed) {
        return Err(PreviewError::Cancelled);
    }

    let mut frames = sink.finish();
    let options = paint_options();
    for command in frames.iter_mut().flatten() {
        if matches!(command, DrawCommand::DeadShip { .. }) {
            wows_minimap_renderer::config::hide_command_parts(command, &options);
        }
    }
    Ok(frames)
}

/// Rasterises `frames` one at a time through the paint preset, handing each
/// to `on_frame` as it is done.
///
/// The renderer is locked per frame rather than for the track: it is shared
/// with every other preview of the map and with the playback viewport, which
/// would otherwise wait out the whole track.
fn rasterise(
    renderer: &SharedPreviewRenderer,
    frames: &[Vec<DrawCommand>],
    edge: PreviewEdge,
    cancel: &AtomicBool,
    mut on_frame: impl FnMut(BgraFrame),
) -> Result<(), PreviewError> {
    let options = paint_options();
    let edge = edge.for_track(frames.len(), preview_frame_budget(memory::mode()));
    for commands in frames {
        if cancel.load(Ordering::Relaxed) {
            return Err(PreviewError::Cancelled);
        }
        let painted = commands.iter().filter(|command| preview_paints(command, &options));
        let canvas = renderer.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).render(painted);
        on_frame(to_frame(&canvas, edge));
    }
    Ok(())
}

/// Whether a hover preview painting through `options`, the paint preset, draws `command`.
///
/// Dead ships are shown. The reader's saved renderer defaults play
/// no part: a preview is a glance at the battle rather than a render the reader set up.
pub(crate) fn preview_paints(command: &DrawCommand, options: &RenderOptions) -> bool {
    should_draw_command(command, options, true)
}

/// The map `renderer` draws, with nothing over it, as a track of one frame.
fn map_only_frames(renderer: &SharedPreviewRenderer, edge: PreviewEdge) -> PreviewFrames {
    let canvas = renderer.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).render(std::iter::empty());
    PreviewFrames { frames: vec![to_frame(&canvas, edge)], complete: true }
}

/// The edge length, in logical pixels, a preview is drawn at.
pub const PREVIEW_PX: u32 = 384;

/// The edge length, in physical pixels, a preview's frames are rasterised at.
///
/// [`PREVIEW_PX`] times the window's scale factor, so one image pixel lands on
/// one screen pixel and a frame is not resampled again when it is painted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PreviewEdge(u32);

impl PreviewEdge {
    pub fn for_scale_factor(scale_factor: f32) -> Self {
        let edge = (PREVIEW_PX as f32 * scale_factor).round() as u32;
        // Capped at the canvas the renderer composes: past it a frame would
        // only be enlarged.
        Self(edge.clamp(1, MINIMAP_SIZE))
    }

    /// The largest edge, no larger than this one, at which a track of `frames`
    /// frames fits the decoded budget of `frame_budget` frames at [`PREVIEW_PX`];
    /// never below [`PREVIEW_PX`].
    ///
    /// A track's frames stay decoded for as long as it plays, so the budget
    /// holds every track to what a full one costs at scale one, whatever the
    /// display: a short battle is drawn at the display's own size, a long one
    /// on a dense display smaller, and enlarged when it is painted.
    pub fn for_track(self, frames: usize, frame_budget: usize) -> Self {
        let budget_pixels = frame_budget as u64 * u64::from(PREVIEW_PX) * u64::from(PREVIEW_PX);
        let pixels_per_frame = budget_pixels / frames.max(1) as u64;
        let fitting = u32::try_from(pixels_per_frame.isqrt()).unwrap_or(u32::MAX);
        Self(self.0.min(fitting.max(PREVIEW_PX)))
    }

    pub fn pixels(self) -> u32 {
        self.0
    }
}

/// A rendered preview: every frame as BGRA pixels, ready to upload.
///
/// Decoded, not encoded: a track is played by writing its current frame into
/// one texture per tick, and decoding a frame on every pass of the loop would
/// cost more than the upload.
pub struct PreviewFrames {
    frames: Vec<BgraFrame>,
    /// Whether every frame of the track is here. An unfinished track plays
    /// forward and holds on its newest frame; looping a track that is two
    /// frames long so far reads as a stutter, not as playback.
    complete: bool,
}

impl PreviewFrames {
    /// An empty track, for a preview whose frames are still arriving.
    pub fn streaming() -> Self {
        Self { frames: Vec::new(), complete: false }
    }

    /// Adopts one more rasterised frame.
    pub fn push(&mut self, frame: BgraFrame) {
        self.frames.push(frame);
    }

    /// Says every frame has arrived, so playback loops.
    pub fn finish(&mut self) {
        self.complete = true;
    }

    /// Whether every frame of the track has been rasterised. Only the tests
    /// read this back; playback asks [`Self::index_at`].
    #[cfg(any(test, feature = "test-support"))]
    pub fn is_complete(&self) -> bool {
        self.complete
    }

    /// How many frames the bake produced. Only the tests and the Search
    /// tab's own test accessor read this back; what plays is decided by
    /// [`Self::index_at`].
    #[cfg(any(test, feature = "test-support"))]
    pub fn len(&self) -> usize {
        self.frames.len()
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn is_empty(&self) -> bool {
        self.frames.is_empty()
    }

    /// Which frame to show `elapsed` into the preview, looping.
    ///
    /// `None` only when there are no frames at all, which is a track that
    /// baked nothing.
    pub fn index_at(&self, elapsed: std::time::Duration) -> Option<usize> {
        if self.frames.is_empty() {
            return None;
        }
        let step = (elapsed.as_millis() / FRAME_INTERVAL.as_millis().max(1)) as usize;
        let index = if self.complete { step % self.frames.len() } else { step.min(self.frames.len() - 1) };

        Some(index)
    }

    pub fn frame(&self, index: usize) -> Option<&BgraFrame> {
        self.frames.get(index)
    }
}

/// The map out of a rendered canvas, at `edge`.
///
/// The renderer draws the map at `(0, HUD_HEIGHT)` in a canvas taller than the
/// map by that strip, so the strip is cropped off: scaling the canvas whole
/// would squash the map, since the canvas is not square and the preview is.
fn to_frame(canvas: &RgbImage, edge: PreviewEdge) -> BgraFrame {
    let side = MINIMAP_SIZE.min(canvas.width()).min(canvas.height().saturating_sub(HUD_HEIGHT));
    if side == edge.pixels() {
        return BgraFrame::from_rgb_square(canvas, HUD_HEIGHT, side);
    }
    let map = image::imageops::crop_imm(canvas, 0, HUD_HEIGHT, side, side);

    BgraFrame::from_rgb(&scaled(&*map, edge))
}

/// `art` at `edge`.
fn scaled_frame(art: &RgbImage, edge: PreviewEdge) -> BgraFrame {
    if art.dimensions() == (edge.pixels(), edge.pixels()) {
        return BgraFrame::from_rgb(art);
    }

    BgraFrame::from_rgb(&scaled(art, edge))
}

/// `map` resampled to `edge` square.
///
/// Lanczos rather than a triangle filter: on a scale-one display the renderer
/// composes at twice the drawn size, and a triangle filter halves that into a
/// blur over every name and icon edge.
fn scaled(map: &impl image::GenericImageView<Pixel = image::Rgb<u8>>, edge: PreviewEdge) -> RgbImage {
    image::imageops::resize(map, edge.pixels(), edge.pixels(), image::imageops::FilterType::Lanczos3)
}

#[cfg(test)]
mod tests {
    use super::FRAME_INTERVAL;
    use super::PreviewFrames;
    use crate::frame::BgraFrame;
    use std::sync::Arc;
    use std::time::Duration;

    /// The pixels are irrelevant to the timing rule; a one pixel frame stands
    /// in for a rendered one.
    fn pixel() -> BgraFrame {
        BgraFrame::from_rgb(&image::RgbImage::new(1, 1))
    }

    fn frames(count: usize) -> PreviewFrames {
        PreviewFrames { frames: (0..count).map(|_| pixel()).collect(), complete: true }
    }

    /// A track still being rasterised plays forward and holds on its newest
    /// frame; a finished one loops.
    #[test]
    fn an_unfinished_track_holds_on_its_newest_frame_and_a_finished_one_loops() {
        let mut track = PreviewFrames::streaming();
        track.push(pixel());
        track.push(pixel());

        // Two frames in, well past the end of what has been rasterised.
        let past_the_end = FRAME_INTERVAL * 5;
        assert_eq!(track.index_at(past_the_end), Some(1), "an unfinished track holds on its newest frame");
        assert!(!track.is_complete());

        track.finish();
        assert!(track.is_complete());
        assert_eq!(track.index_at(past_the_end), Some(1), "a finished track loops");
        assert_eq!(track.index_at(FRAME_INTERVAL * 4), Some(0));
    }

    /// A frame is handed over decoded and at the physical size it is drawn:
    /// an encoded image is decoded when painted and cached by id, and a
    /// track holds more frames than that cache does, so an encoded track would
    /// decode a frame afresh on every pass of the loop. Sized for the window's
    /// scale factor, a frame lands one image pixel per screen pixel instead of
    /// being resampled again when it is painted.
    #[test]
    fn a_frame_is_scaled_to_the_physical_drawn_size_and_stored_as_pixels() {
        use super::PreviewEdge;
        use wows_minimap_renderer::CANVAS_HEIGHT;
        use wows_minimap_renderer::MINIMAP_SIZE;

        let rendered = image::RgbImage::from_pixel(MINIMAP_SIZE, CANVAS_HEIGHT, image::Rgb([9, 9, 9]));
        let edge_at = |scale_factor: f32| {
            let frame = super::to_frame(&rendered, PreviewEdge::for_scale_factor(scale_factor));
            assert_eq!(frame.width(), frame.height(), "the preview is square");
            assert_eq!(
                frame.bytes().len(),
                (frame.width() * frame.height() * 4) as usize,
                "four bytes per pixel, ready to upload"
            );
            frame.width()
        };

        assert_eq!(edge_at(1.0), super::PREVIEW_PX);
        assert_eq!(edge_at(1.5), super::PREVIEW_PX * 3 / 2);
        assert_eq!(edge_at(2.0), MINIMAP_SIZE);
        assert_eq!(edge_at(3.0), MINIMAP_SIZE, "never enlarged past the canvas the renderer composes");
    }

    /// The HUD strip above the map is cropped off, not squeezed into the square.
    #[test]
    fn a_frame_shows_the_map_without_the_hud_strip() {
        use super::PreviewEdge;
        use wows_minimap_renderer::CANVAS_HEIGHT;
        use wows_minimap_renderer::HUD_HEIGHT;
        use wows_minimap_renderer::MINIMAP_SIZE;

        let hud = image::Rgb([255, 0, 0]);
        let map = image::Rgb([0, 0, 255]);
        let rendered =
            image::RgbImage::from_fn(MINIMAP_SIZE, CANVAS_HEIGHT, |_, y| if y < HUD_HEIGHT { hud } else { map });

        let frame = super::to_frame(&rendered, PreviewEdge::for_scale_factor(2.0));

        assert!(
            frame.bytes().chunks(4).all(|pixel| pixel == [255, 0, 0, 255]),
            "every pixel is the map's blue, stored BGRA"
        );
    }

    #[test]
    fn a_track_with_no_frames_shows_nothing() {
        let empty = frames(0);
        assert_eq!(empty.len(), 0);
        assert!(empty.index_at(Duration::ZERO).is_none());
    }

    /// Each frame is held for the display interval, and the track loops
    /// rather than stopping on its last frame.
    #[test]
    fn frames_advance_on_the_interval_and_then_loop() {
        let track = frames(3);
        let shown = |elapsed: Duration| track.index_at(elapsed).expect("a frame");

        assert_eq!(shown(Duration::ZERO), 0);
        assert_eq!(shown(FRAME_INTERVAL / 2), 0, "a frame is held for the whole interval");
        assert_eq!(shown(FRAME_INTERVAL), 1);
        assert_eq!(shown(FRAME_INTERVAL * 2), 2);
        assert_eq!(shown(FRAME_INTERVAL * 3), 0, "and it loops");
        assert_eq!(shown(FRAME_INTERVAL * 7), 1);
    }

    /// A walked battle is kept for the next hover of its row, until its file
    /// is replaced, enough other battles have been walked since, or the kept
    /// tracks are forgotten for a change of language.
    #[test]
    fn a_walked_track_is_kept_until_its_file_changes_it_is_evicted_or_forgotten() {
        use std::num::NonZeroU32;
        use std::time::SystemTime;

        let dir = tempfile::tempdir().expect("a temporary directory can be made");
        let replay = |name: &str| {
            let path = dir.path().join(name);
            std::fs::write(&path, b"replay").expect("the file can be written");
            path
        };
        let keep_walked_in = |path: &std::path::Path, walked_in: super::TrackGeneration| {
            let track = super::WalkedTrack {
                frames: Vec::new(),
                build: NonZeroU32::new(1).expect("nonzero"),
                version: wowsunpack::data::Version::from_client_exe("0,15,7,0"),
                map_name: String::new(),
            };
            let key = super::TrackKey::of(path).expect("the file has a modification time");
            super::keep_track(key, Arc::new(track), walked_in);
        };
        let keep = |path: &std::path::Path| keep_walked_in(path, super::track_generation());

        let replaced = replay("replaced.wowsreplay");
        keep(&replaced);
        assert!(super::is_walked(&replaced));
        std::fs::File::options()
            .write(true)
            .open(&replaced)
            .and_then(|file| file.set_modified(SystemTime::now() + Duration::from_secs(60)))
            .expect("the modification time can be moved");
        assert!(!super::is_walked(&replaced), "a file replaced in place is walked again");

        let oldest = replay("oldest.wowsreplay");
        keep(&oldest);
        for index in 0..super::track_cache_size(wows_toolkit_services::memory::mode()) {
            keep(&replay(&format!("{index}.wowsreplay")));
        }
        assert!(!super::is_walked(&oldest), "the battle walked longest ago makes room");
        let newest = dir.path().join("0.wowsreplay");
        assert!(super::is_walked(&newest));

        let in_flight = replay("in_flight.wowsreplay");
        let walked_in = super::track_generation();
        super::forget_kept_previews();
        assert!(!super::is_walked(&newest), "a change of language forgets every kept track");
        keep_walked_in(&in_flight, walked_in);
        assert!(!super::is_walked(&in_flight), "and a walk begun before it is not kept");
    }

    /// A track's decoded frames cost no more than a full track does at scale
    /// one, whatever the display: a full track on a scale-two display would
    /// otherwise hold four times that.
    #[test]
    fn a_tracks_decoded_frames_stay_within_the_scale_one_footprint() {
        use super::PREVIEW_MAX_FRAMES;
        use super::PREVIEW_PX;
        use super::PreviewEdge;
        use super::preview_frame_budget;
        use wows_minimap_renderer::MINIMAP_SIZE;
        use wows_toolkit_services::memory::MemoryMode;

        let bytes = |frames: usize, edge: u32| frames as u64 * u64::from(edge) * u64::from(edge) * 4;
        let scale_one = bytes(PREVIEW_MAX_FRAMES, PREVIEW_PX);
        let dense = PreviewEdge::for_scale_factor(2.0);
        let budget = preview_frame_budget(MemoryMode::Normal);

        let full = dense.for_track(PREVIEW_MAX_FRAMES, budget).pixels();
        assert!(bytes(PREVIEW_MAX_FRAMES, full) <= scale_one, "{full}px frames exceed the budget");
        assert_eq!(full, PREVIEW_PX, "and are never drawn below the preview's own size");

        let short = dense.for_track(PREVIEW_MAX_FRAMES / 4, budget).pixels();
        assert_eq!(short, MINIMAP_SIZE, "a short battle fits at the display's own size");
        assert!(bytes(PREVIEW_MAX_FRAMES / 4, short) <= scale_one);

        let between = dense.for_track(PREVIEW_MAX_FRAMES / 2, budget).pixels();
        assert!(between > PREVIEW_PX && between < MINIMAP_SIZE, "a middling one takes what fits: {between}px");
        assert!(bytes(PREVIEW_MAX_FRAMES / 2, between) <= scale_one);

        // A constrained session's full track holds half the frames at the same size.
        let constrained = preview_frame_budget(MemoryMode::Constrained);
        let full = dense.for_track(constrained, constrained).pixels();
        assert_eq!(full, PREVIEW_PX);
        assert!(bytes(constrained, full) <= scale_one / 2);
    }

    /// The team rosters show what each player has dealt by the frame's clock,
    /// teammates and enemies alike. The recording player's figure is the
    /// server's running total for them.
    ///
    /// Reads a fixture replay against the dumped build it was recorded on. Run with:
    ///
    /// ```text
    /// WOWS_GAME_DATA=/path/to/game_data \
    /// cargo test -p wows-toolkit-replay-data -- --ignored a_baked_roster_shows_each_players_damage
    /// ```
    #[test]
    #[ignore = "needs the dumped game data for build 11965230; see the doc comment for the run command"]
    fn a_baked_roster_shows_each_players_damage() {
        use std::fmt::Write;
        use std::sync::atomic::AtomicBool;

        use wows_minimap_renderer::RenderOptions;
        use wows_minimap_renderer::draw_command::DrawCommand;

        use crate::load::GameDataCache;

        let replay = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/fixtures/replays/20260213_143518_PASB110-Vermont_22_tierra_del_fuego.wowsreplay");
        let dump = wows_data_mgr::game_dir_for_build(11965230).expect("build 11965230 is dumped under WOWS_GAME_DATA");
        let dump_base = dump.parent().expect("a dump sits in a dump base");
        let game_data = GameDataCache::without_install().with_cache_dir(&dump_base.to_string_lossy());
        let options = RenderOptions { show_team_rosters: true, ..RenderOptions::default() };
        // Room for one frame per second of a 20 minute battle, so the track
        // keeps every frame and ends on the battle's last one.
        let budget = 1200;

        let baked = super::bake_track(&replay, &[], &game_data, &AtomicBool::new(false), budget, 1.0, options)
            .expect("the replay bakes");

        let last = baked.frames.len() - 1;
        let mut rosters = format!("clock={:.1}\n", baked.clocks[last].seconds());
        for command in &baked.frames[last] {
            let DrawCommand::TeamRoster { side, rows, .. } = command else { continue };
            for row in rows {
                writeln!(
                    rosters,
                    "{side:?} {} damage={} kills={} dead={}",
                    row.player_name,
                    row.damage_dealt.round(),
                    row.kills,
                    row.is_dead
                )
                .expect("writing to a string");
            }
        }
        insta::assert_snapshot!(rosters);
    }

    /// A watched battle is drawn with the strip above the map, where the score bar and the timer
    /// are, rather than cropped to the map.
    ///
    /// The renderer needs a face to draw its text with and a test has no game files, so any
    /// TrueType face on the machine stands in. A machine with none skips.
    #[test]
    fn a_watched_battle_keeps_its_hud_strip() {
        use std::io::Write as _;

        use wows_minimap_renderer::CANVAS_HEIGHT;
        use wows_minimap_renderer::HUD_HEIGHT;
        use wows_minimap_renderer::MINIMAP_SIZE;
        use wows_minimap_renderer::draw_command::DrawCommand;
        use wows_minimap_renderer::drawing::SidePanelLayout;
        use wows_minimap_renderer::preview::PreviewRenderer;
        use wows_minimap_renderer::viewport::MapViewport;
        use wowsunpack::vfs::MemoryFS;
        use wowsunpack::vfs::VfsPath;

        const FACES: &[&str] = &[
            "/usr/share/fonts/liberation-sans-fonts/LiberationSans-Regular.ttf",
            "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "/usr/share/fonts/TTF/DejaVuSans.ttf",
        ];
        let Some(face) = FACES.iter().find_map(|path| std::fs::read(path).ok()) else {
            eprintln!("skipped: no TrueType face on this machine");
            return;
        };
        let vfs: VfsPath = MemoryFS::new().into();
        let font = vfs.join("gui/fonts/Warhelios.ttf").expect("the font's path is valid");
        font.parent().create_dir_all().expect("the font's directory is made");
        font.create_file().expect("the font is made").write_all(&face).expect("the font is written");
        let art = image::RgbImage::from_pixel(MINIMAP_SIZE, MINIMAP_SIZE, image::Rgb([0, 0, 255]));
        let fonts = wows_minimap_renderer::assets::load_game_fonts(&vfs);
        let mut renderer = PreviewRenderer::with_art(art, &vfs, fonts, None, SidePanelLayout::None);
        let score = DrawCommand::ScoreBar {
            team0: 600,
            team1: 400,
            team0_color: [0, 255, 0],
            team1_color: [255, 0, 0],
            max_score: 1000,
            team0_timer: None,
            team1_timer: None,
            advantage: None,
            team0_track: None,
            team1_track: None,
        };

        let frame = super::battle_frame(&mut renderer, MapViewport::default(), &[score]);

        assert_eq!((frame.width(), frame.height()), (MINIMAP_SIZE, CANVAS_HEIGHT), "the whole canvas");
        let strip = &frame.bytes()[..(frame.bytes_per_row() * HUD_HEIGHT) as usize];
        let green = strip.as_chunks::<4>().0.iter().any(|bgra| bgra[1] > 200 && bgra[0] < 60 && bgra[2] < 60);
        assert!(green, "the friendly team's score is drawn in the strip");
    }
}

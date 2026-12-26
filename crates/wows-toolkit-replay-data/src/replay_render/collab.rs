//! What a playback says to a collab session, and how a peer's pings are
//! drawn over it.

use std::collections::HashMap;
use std::io::Read as _;
use std::time::Duration;

use wows_minimap_renderer::RenderOptions;
use wows_minimap_renderer::assets;
use wows_minimap_renderer::draw_command::DrawCommand;
use wows_minimap_renderer::draw_command::ShipConfigFilter;
use wows_replays::types::EntityId;
use wows_replays::types::GameClock;
use wows_toolkit_services::collab::CollabLink;
use wows_toolkit_services::collab::ReplayId;
use wows_toolkit_services::collab::SharedReplay;
use wows_toolkit_services::collab::Silhouette;
use wowsunpack::game_assets::GuiAssetDir;
use wowsunpack::vfs::VfsPath;
use wt_collab_client::peer::FrameBroadcast;
use wt_collab_client::protocol::CursorAt;
use wt_collab_client::protocol::GameFontsWire;
use wt_collab_client::protocol::PeerMessage;
use wt_collab_client::protocol::RgbaAssetWire;
use wt_collab_client::protocol::frame_peer_message;
use wt_collab_client::types::PlacedShipRanges;

use crate::load::GameDataCache;
use crate::load::LoadedGameData;
use crate::replay_render::motion::FrameMotion;
use crate::replay_render::motion::reach_ships;
use crate::replay_render::ships::ALL_RANGES;
use crate::replay_render::ships::NO_RANGES;
use crate::replay_render::ships::ShipChoices;
use crate::replay_render::track::Track;

/// How long a ping stays on the map, in seconds.
pub const PING_SECONDS: f32 = 1.0;

/// How often a running session redraws, which is what moves a peer's cursor
/// and carries a ping through its ripple.
pub const COLLAB_TICK: Duration = Duration::from_millis(33);

/// How wide a ping's ring grows, in element pixels.
pub const PING_RADIUS: f32 = 26.0;

/// How a ping is drawn at one moment of its ripple.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PingRing {
    /// The ring's radius, in element pixels.
    pub radius: f32,
    /// How opaque its border is, from 1 down to 0.
    pub opacity: f32,
}

/// Where this end's pointer was last told to the session, so an unmoved pointer
/// is not sent again.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CursorReport {
    reported: Option<CursorAt>,
}

impl CursorReport {
    pub fn new() -> Self {
        Self { reported: None }
    }

    /// Tells the session where this end's pointer is, `None` once it has left
    /// the map.
    ///
    /// Sent only while a session is running, and only when it has moved to a
    /// different map point or window: a pointer crossing a zoomed-in map would
    /// otherwise send a message per pixel.
    pub fn report(&mut self, link: &CollabLink, at: Option<CursorAt>) {
        if !link.is_active() {
            return;
        }
        let moved = match (self.reported, at) {
            (Some(was), Some(now)) => {
                was.scope != now.scope
                    || (was.pos[0] - now.pos[0]).abs() >= 1.0
                    || (was.pos[1] - now.pos[1]).abs() >= 1.0
            }
            (None, None) => false,
            _ => true,
        };
        if !moved {
            return;
        }
        self.reported = at;
        link.report_cursor(at);
    }
}

/// What the ships placed on this end's playback draw their range circles from, and what the
/// session was last told of them.
///
/// The session hears them only from the frame source, so they are told only while this end is
/// it, and told again once it becomes it: what was sent before then was dropped.
#[derive(Clone, Debug)]
pub struct PlacedRangesReport {
    /// The newest ranges read. `None` before the first draw.
    held: Option<PlacedShipRanges>,
    /// What the session was told while this end was the frame source.
    told: Option<PlacedShipRanges>,
}

impl PlacedRangesReport {
    pub fn new() -> Self {
        Self { held: None, told: None }
    }

    /// Holds `placed` as the newest ranges and tells the session of them where needed.
    pub fn hold(&mut self, link: &CollabLink, replay_id: ReplayId, placed: PlacedShipRanges) {
        self.held = Some(placed);
        self.report(link, replay_id);
    }

    /// Tells the session the ranges held, where this end is the frame source and has not told it
    /// them since it became so.
    pub fn report(&mut self, link: &CollabLink, replay_id: ReplayId) {
        if !link.is_frame_source() {
            self.told = None;
            return;
        }
        let Some(held) = &self.held else { return };
        if self.told.as_ref() == Some(held) {
            return;
        }

        self.told = Some(held.clone());
        link.send_placed_ship_ranges(replay_id, held.clone());
    }
}

impl Default for PlacedRangesReport {
    fn default() -> Self {
        Self::new()
    }
}

/// How a ping `age` old is drawn, or `None` once its ripple has run out.
///
/// A ring that grows and fades over its first second.
pub fn ping_ring(age: Duration) -> Option<PingRing> {
    let age = age.as_secs_f32();
    if age > PING_SECONDS {
        return None;
    }

    Some(PingRing { radius: PING_RADIUS * (0.3 + age / PING_SECONDS), opacity: 1.0 - age / PING_SECONDS })
}

/// How opaque a peer's pointer that last moved `age` ago is drawn, from 1 down to 0, or `None`
/// once it has stood still long enough to be taken down.
///
/// A peer whose app froze, or that left without saying its pointer had left the map, would
/// otherwise leave its name on the map for good.
pub fn cursor_opacity(age: Duration) -> Option<f32> {
    const FADES_AFTER: Duration = Duration::from_secs(3);
    const GONE_AFTER: Duration = Duration::from_secs(5);

    if age > GONE_AFTER {
        return None;
    }
    let Some(fading) = age.checked_sub(FADES_AFTER) else { return Some(1.0) };

    Some(1.0 - fading.as_secs_f32() / (GONE_AFTER - FADES_AFTER).as_secs_f32())
}

/// What a session watching this playback is sent at `clock`, between `motion`'s frame and the
/// next: every layer, moved on to the clock as the host's own frame is, so a watcher sees the
/// battle move between baked frames rather than in their steps.
///
/// Draw commands rather than pixels, so each peer draws the battle with its own art at its own
/// size. The trails `options` ask for go behind it: a watcher has no track to read trails from,
/// and a baked frame holds none, so they travel with it. Every ship's
/// trail is sent; a watcher hides the ones the session hides.
pub fn moment_broadcast(
    replay_id: ReplayId,
    track: &Track,
    motion: &FrameMotion,
    clock: GameClock,
    options: &RenderOptions,
) -> FrameBroadcast {
    let frame: Vec<DrawCommand> = motion.commands_at(track, clock, |_| true).collect();
    let mut commands = track.trails.trails_at(clock, options);
    reach_ships(&mut commands, &frame);
    commands.extend(frame);

    FrameBroadcast {
        replay_id: replay_id.raw(),
        clock: clock.seconds(),
        frame_index: motion.base().get() as u32,
        total_frames: track.len() as u32,
        game_duration: track.duration_seconds(),
        commands,
    }
}

/// What a session is told about this playback when it opens, map art
/// included. Blocks while the art is read and encoded.
///
/// The art travels with it: a peer may not have the build the replay was
/// recorded on, and it still has to draw the battle. `None` for a track with
/// no map to name.
pub fn shared_replay(
    replay_id: ReplayId,
    replay_name: String,
    track: &Track,
    game_data: &GameDataCache,
) -> Option<SharedReplay> {
    if track.space.is_empty() {
        return None;
    }

    let own = track.version.build.and_then(|build| game_data.loaded_build(build.get()));
    let newest = game_data.newest_loaded();
    let art_png = own
        .as_ref()
        .and_then(|loaded| assets::load_map_image(&track.space, loaded.vfs()))
        .or_else(|| {
            newest
                .as_ref()
                .filter(|newest| own.as_ref().is_none_or(|own| own.build() != newest.build()))
                .and_then(|loaded| assets::load_map_image(&track.space, loaded.vfs()))
        })
        .and_then(|art| {
            let mut png = Vec::new();
            art.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).ok().map(|()| png)
        });
    let metadata = own.as_ref().or(newest.as_ref()).map(|loaded| loaded.provider().as_ref());

    Some(SharedReplay {
        replay_id,
        replay_name,
        map_label: wows_toolkit_viewmodel::tactics::naming::map_label(&track.space, metadata),
        map_name: track.space.clone(),
        game_version: track.version.to_path(),
        art_png,
    })
}

/// The largest map art accepted from a peer, on either side. The art is peer-sent, and decoded
/// whole into memory.
const MAX_PEER_ART_EDGE: u32 = 4096;

/// Why the map art a peer sent was not used.
#[derive(Debug, thiserror::Error)]
pub enum PeerArtError {
    #[error("the art is {width}x{height} pixels, larger than {MAX_PEER_ART_EDGE} on a side")]
    Oversized { width: u32, height: u32 },
    #[error("the art could not be read: {0}")]
    Unreadable(#[from] image::ImageError),
}

/// Decodes the PNG map art a peer sent, refusing art too large to hold before it is decoded.
pub fn decode_peer_art(png: &[u8]) -> Result<image::RgbImage, PeerArtError> {
    let reader = || image::ImageReader::with_format(std::io::Cursor::new(png), image::ImageFormat::Png);
    let (width, height) = reader().into_dimensions()?;
    if width > MAX_PEER_ART_EDGE || height > MAX_PEER_ART_EDGE {
        return Err(PeerArtError::Oversized { width, height });
    }

    Ok(reader().decode()?.to_rgb8())
}

/// The ranges each ship shows, as a session is told them: by entity, leaving out the ships that
/// show none and the players `names` has no ship for.
pub fn range_overrides(choices: &ShipChoices, names: &HashMap<EntityId, String>) -> Vec<(EntityId, ShipConfigFilter)> {
    let mut overrides: Vec<(EntityId, ShipConfigFilter)> = names
        .iter()
        .map(|(entity_id, name)| (*entity_id, choices.ranges_for(name)))
        .filter(|(_, filter)| *filter != NO_RANGES)
        .collect();
    // In one order, so the same choices always read the same on the wire.
    overrides.sort_by_key(|(entity_id, _)| *entity_id);

    overrides
}

/// The ranges a session says each ship shows, by the player names the commands carry. An entity
/// `names` has no ship for has nothing drawn to show them on.
pub fn ranges_by_player(
    overrides: &[(EntityId, ShipConfigFilter)],
    names: &HashMap<EntityId, String>,
) -> HashMap<String, ShipConfigFilter> {
    overrides.iter().filter_map(|(entity_id, filter)| Some((names.get(entity_id)?.clone(), *filter))).collect()
}

/// Takes up the ranges a session says each ship shows, in place of every ship's own. The range
/// layer goes on when any ship shows one.
pub fn adopt_range_overrides(
    overrides: &[(EntityId, ShipConfigFilter)],
    names: &HashMap<EntityId, String>,
    choices: &mut ShipChoices,
    options: &mut RenderOptions,
) {
    choices.replace_ranges(ranges_by_player(overrides, names));
    if !overrides.is_empty() {
        options.show_ship_config = true;
    }
}

/// The ship of the recording player in one frame a session sent. `None` where the frame draws no
/// such ship, as a spectator's never does.
pub fn own_ship(commands: &[DrawCommand]) -> Option<EntityId> {
    commands.iter().find_map(|command| match command {
        DrawCommand::Ship { is_self: true, entity_id, .. } | DrawCommand::DeadShip { is_self: true, entity_id, .. } => {
            Some(*entity_id)
        }
        _ => None,
    })
}

/// Every ship one frame a session sent names, all its ranges on. The rosters name the ships not
/// spotted yet, which the map does not draw.
pub fn every_range(commands: &[DrawCommand]) -> Vec<(EntityId, ShipConfigFilter)> {
    let mut ships: Vec<EntityId> = Vec::new();
    for command in commands {
        match command {
            DrawCommand::Ship { entity_id, .. } | DrawCommand::DeadShip { entity_id, .. } => ships.push(*entity_id),
            DrawCommand::TeamRoster { rows, .. } => ships.extend(rows.iter().map(|row| row.entity_id)),
            _ => {}
        }
    }
    ships.sort_unstable();
    ships.dedup();

    ships.into_iter().map(|ship| (ship, ALL_RANGES)).collect()
}

/// The ranges a battle played elsewhere opens with here, from its first frame and the saved
/// `ranges`, by the rule [`open_ranges`](crate::replay_render::options::open_ranges) opens a track
/// with.
pub fn opening_ranges(
    ranges: Option<ShipConfigFilter>,
    commands: &[DrawCommand],
    options: &mut RenderOptions,
) -> Vec<(EntityId, ShipConfigFilter)> {
    if let Some(ranges) = ranges {
        // A frame may come before that ship is drawn. The caller asks again until it is.
        let Some(own) = own_ship(commands) else { return Vec::new() };
        options.show_ship_config = true;
        return vec![(own, ranges)];
    }

    if options.show_ship_config { every_range(commands) } else { Vec::new() }
}

/// The ranges `ship` shows in `overrides`. A ship that is not listed shows none.
pub fn override_of(overrides: &[(EntityId, ShipConfigFilter)], ship: EntityId) -> ShipConfigFilter {
    overrides.iter().find(|(listed, _)| *listed == ship).map_or(NO_RANGES, |(_, filter)| *filter)
}

/// Changes the ranges `ship` shows in `overrides`. A ship showing none is left out, as a session
/// is told them.
pub fn set_override(overrides: &mut Vec<(EntityId, ShipConfigFilter)>, ship: EntityId, filter: ShipConfigFilter) {
    overrides.retain(|(listed, _)| *listed != ship);
    if filter.any_enabled() {
        overrides.push((ship, filter));
    }
}

/// Takes up whose trails a session hides. The trail layer goes on when some are hidden, since
/// the rest are still meant to be drawn.
pub fn adopt_trail_overrides(hidden: &[String], choices: &mut ShipChoices, options: &mut RenderOptions) {
    choices.replace_trail_hidden(hidden.iter().cloned().collect());
    if !hidden.is_empty() {
        options.show_trails = true;
    }
}

/// The recording player's ship silhouette as a track's stats panel draws it, for a web client
/// that has no game files to read it from. `None` for a track baked without one.
pub fn track_silhouette(track: &Track) -> Option<Silhouette> {
    let image = track.frames.iter().flatten().find_map(|command| match command {
        DrawCommand::StatsSilhouette { silhouette: Some(silhouette), .. } => Some(silhouette),
        _ => None,
    })?;

    Some(Silhouette { width: image.width(), height: image.height(), rgba: image.as_raw().clone() })
}

/// Builds a pre-serialized `PeerMessage::AssetBundle` for web clients from the newest loaded game
/// data. Returns `None` when no build is loaded or serialization fails.
pub fn build_web_asset_bundle(game_data: &GameDataCache) -> Option<Vec<u8>> {
    let loaded = game_data.newest_loaded()?;
    build_web_asset_bundle_from_loaded(&loaded)
}

/// Builds a pre-serialized `PeerMessage::AssetBundle` from one loaded build's VFS.
pub fn build_web_asset_bundle_from_loaded(loaded: &LoadedGameData) -> Option<Vec<u8>> {
    let vfs = loaded.vfs();
    let version = loaded.version();
    let version_ref = version.as_ref();

    let convert = |icons: HashMap<String, image::RgbaImage>| -> Vec<(String, RgbaAssetWire)> {
        icons
            .into_iter()
            .map(|(key, img)| {
                let (width, height) = (img.width(), img.height());
                (key, RgbaAssetWire { data: img.into_raw(), width, height })
            })
            .collect()
    };

    let ship_icons = convert(
        assets::load_ship_icons(vfs, version_ref).into_iter().map(|(key, icon)| (key, icon.into_raster())).collect(),
    );
    let plane_icons = convert(assets::load_plane_icons(vfs, version_ref));
    let consumable_icons = convert(assets::load_consumable_icons(vfs, version_ref));
    let ribbon_icons = convert(assets::load_ribbon_icons(vfs, GuiAssetDir::Ribbons, version_ref));
    let subribbon_icons = convert(assets::load_ribbon_icons(vfs, GuiAssetDir::SubRibbons, version_ref));
    let death_cause_icons = convert(assets::load_death_cause_icons(vfs, 16, version_ref));
    let powerup_icons = convert(assets::load_powerup_icons(vfs, 16, version_ref));
    let game_fonts = read_game_fonts_wire(vfs);

    let msg = PeerMessage::AssetBundle {
        ship_icons,
        plane_icons,
        consumable_icons,
        ribbon_icons,
        subribbon_icons,
        death_cause_icons,
        powerup_icons,
        game_fonts,
    };

    match frame_peer_message(&msg) {
        Ok(bytes) => Some(bytes),
        Err(err) => {
            tracing::warn!("collab: failed to serialize AssetBundle: {err}");
            None
        }
    }
}

fn read_vfs_bytes(vfs: &VfsPath, path: &str) -> Option<Vec<u8>> {
    let mut buf = Vec::new();
    vfs.join(path).ok()?.open_file().ok()?.read_to_end(&mut buf).ok()?;
    (!buf.is_empty()).then_some(buf)
}

fn read_game_fonts_wire(vfs: &VfsPath) -> Option<GameFontsWire> {
    let primary = read_vfs_bytes(vfs, "gui/fonts/Warhelios.ttf")
        .or_else(|| read_vfs_bytes(vfs, "gui/fonts/Warhelios_Regular.ttf"))
        .or_else(|| read_vfs_bytes(vfs, "gui/fonts/Warhelios_Bold.ttf"))?;

    Some(GameFontsWire {
        primary,
        fallback_ko: read_vfs_bytes(vfs, "gui/fonts/WarheliosKO_Bold.ttf"),
        fallback_ja: read_vfs_bytes(vfs, "gui/fonts/Source_Han_Sans_JP_Bold_WH.ttf"),
        fallback_zh: read_vfs_bytes(vfs, "gui/fonts/Source_Han_Sans_CN_Bold_WH.ttf"),
    })
}

#[cfg(test)]
mod tests {
    use std::io::Write as _;
    use std::sync::Arc;

    use wowsunpack::data::Version;
    use wowsunpack::game_params::provider::GameMetadataProvider;
    use wowsunpack::vfs::MemoryFS;
    use wt_collab_client::protocol::deserialize_message;

    use super::*;
    use crate::replay_render::track::DEFAULT_MAP_ORIGIN;

    fn write_vfs_file(vfs: &VfsPath, path: &str, bytes: &[u8]) {
        let entry = vfs.join(path).expect("the vfs path is valid");
        entry.parent().create_dir_all().expect("parent directories are created");
        entry.create_file().expect("the file is created").write_all(bytes).expect("the file is written");
    }

    fn png_bytes(rgb: [u8; 3]) -> Vec<u8> {
        let mut bytes = Vec::new();
        image::RgbImage::from_pixel(4, 4, image::Rgb(rgb))
            .write_to(&mut std::io::Cursor::new(&mut bytes), image::ImageFormat::Png)
            .expect("the png encodes");
        bytes
    }

    /// Art a peer sends past the size cap is refused rather than decoded; art within it is used.
    #[test]
    fn peer_art_past_the_size_cap_is_refused() {
        let png = |width, height| {
            let mut bytes = Vec::new();
            image::RgbImage::new(width, height)
                .write_to(&mut std::io::Cursor::new(&mut bytes), image::ImageFormat::Png)
                .expect("the art encodes");
            bytes
        };

        let refused = decode_peer_art(&png(MAX_PEER_ART_EDGE + 1, 1));
        assert!(matches!(refused, Err(PeerArtError::Oversized { width: 4097, height: 1 })), "{refused:?}");
        let decoded = decode_peer_art(&png(2, 3)).expect("art within the cap decodes");
        assert_eq!(decoded.dimensions(), (2, 3));
    }

    /// `build_web_asset_bundle_from_loaded` frames a `PeerMessage::AssetBundle` carrying fonts and
    /// icons from the loaded VFS.
    #[test]
    fn web_asset_bundle_frames_fonts_and_icons() {
        let vfs: VfsPath = MemoryFS::new().into();
        write_vfs_file(&vfs, "gui/fonts/Warhelios.ttf", b"primary-ttf");
        write_vfs_file(&vfs, "gui/fonts/WarheliosKO_Bold.ttf", b"ko-ttf");
        write_vfs_file(&vfs, "gui/battle_hud/icon_frag/icon_frag_main_caliber.png", &png_bytes([10, 20, 30]));
        let provider = GameMetadataProvider::from_params_no_specs(Vec::new()).expect("empty provider builds");
        let loaded = LoadedGameData::for_test(provider, vfs, 1);

        let framed = build_web_asset_bundle_from_loaded(&loaded).expect("bundle serializes");
        let len = u32::from_le_bytes(framed[..4].try_into().expect("4-byte frame header")) as usize;
        assert_eq!(len, framed.len() - 4);
        let msg = deserialize_message(&framed[4..]).expect("bundle deserializes");
        let PeerMessage::AssetBundle { death_cause_icons, game_fonts, .. } = msg else {
            panic!("expected AssetBundle");
        };
        assert_eq!(death_cause_icons.len(), 1);
        assert_eq!(death_cause_icons[0].0, "main_caliber");
        let fonts = game_fonts.expect("fonts are included");
        assert_eq!(fonts.primary, b"primary-ttf");
        assert_eq!(fonts.fallback_ko.as_deref(), Some(&b"ko-ttf"[..]));
        assert!(fonts.fallback_ja.is_none());
        assert!(fonts.fallback_zh.is_none());
    }

    /// `shared_replay` reads map art from the replay's own build when loaded, and falls back to
    /// the newest loaded build otherwise.
    #[test]
    fn shared_replay_prefers_the_replays_build_and_falls_back_to_newest() {
        let vfs: VfsPath = MemoryFS::new().into();
        write_vfs_file(&vfs, "spaces/13_OC_new_dawn/minimap.png", &png_bytes([10, 200, 30]));
        let provider = GameMetadataProvider::from_params_no_specs(Vec::new()).expect("empty provider builds");
        let version = Version { major: 15, minor: 0, patch: 0, build: std::num::NonZeroU32::new(100) };
        let loaded = Arc::new(LoadedGameData::for_test_with_version(provider, vfs, version));
        let cache = GameDataCache::holding_for_test(loaded);

        let mut track = Track {
            frames: Vec::new(),
            clocks: Vec::new(),
            battle_start: GameClock(0.0),
            battle_end: None,
            replay_end: GameClock(0.0),
            space_size: 1400.0,
            version,
            space: "spaces/13_OC_new_dawn".to_owned(),
            video_stem: String::new(),
            trails: Default::default(),
            builds: Default::default(),
            map_origin: DEFAULT_MAP_ORIGIN,
        };

        let own = shared_replay(ReplayId::from_raw(1), "match".to_owned(), &track, &cache).expect("shared replay");
        assert!(own.art_png.is_some(), "art is read from the replay's build");

        track.version.build = std::num::NonZeroU32::new(999);
        let fallback = shared_replay(ReplayId::from_raw(1), "match".to_owned(), &track, &cache).expect("shared replay");
        assert!(fallback.art_png.is_some(), "falls back to newest loaded build when replay's build is absent");
    }
}

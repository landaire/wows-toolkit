use std::collections::BTreeMap;
use std::collections::HashMap;
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use wows_minimap_renderer::CANVAS_HEIGHT;
use wows_minimap_renderer::EncoderKind;
use wows_minimap_renderer::ExportSettings;
use wows_minimap_renderer::ExportSpeed;
use wows_minimap_renderer::ExportTiming;
use wows_minimap_renderer::MINIMAP_SIZE;
use wows_minimap_renderer::PlaybackRate;
use wows_minimap_renderer::RenderOptions;
use wows_minimap_renderer::RenderScale;
use wows_minimap_renderer::SavedRender;
use wows_minimap_renderer::SavedRenderOptions;
use wows_minimap_renderer::ShipVisibility;
use wows_minimap_renderer::VideoCodec;
use wows_minimap_renderer::VideoLength;
use wows_minimap_renderer::activity_feed;
use wows_minimap_renderer::advantage::AdvantageBreakdown;
use wows_minimap_renderer::config::should_draw_command;
use wows_minimap_renderer::draw_command::ActivityFeedEntry;
use wows_minimap_renderer::draw_command::ActivityFeedKind;
use wows_minimap_renderer::draw_command::AimTarget;
use wows_minimap_renderer::draw_command::AimWeapon;
use wows_minimap_renderer::draw_command::AnnotationShape;
use wows_minimap_renderer::draw_command::ChargeCount;
use wows_minimap_renderer::draw_command::ChatEntry;
use wows_minimap_renderer::draw_command::ConsumableAvailability;
use wows_minimap_renderer::draw_command::DrawCommand;
use wows_minimap_renderer::draw_command::FontHint;
use wows_minimap_renderer::draw_command::HitPoints;
use wows_minimap_renderer::draw_command::RosterBadge;
use wows_minimap_renderer::draw_command::RosterConsumable;
use wows_minimap_renderer::draw_command::RosterRow;
use wows_minimap_renderer::draw_command::RosterSide;
use wows_minimap_renderer::draw_command::RowShade;
use wows_minimap_renderer::draw_command::Seconds;
use wows_minimap_renderer::draw_command::ShipConfigCircleKind;
use wows_minimap_renderer::draw_command::SupportBuff;
use wows_minimap_renderer::draw_command::SupportPhase;
use wows_minimap_renderer::draw_command::TargetCertainty;
use wows_minimap_renderer::drawing::DrawnRegion;
use wows_minimap_renderer::drawing::RegionKind;
use wows_minimap_renderer::drawing::SidePanelLayout;
use wows_minimap_renderer::encoder::CodecSupport;
use wows_minimap_renderer::encoder::EncoderStatus;
use wows_minimap_renderer::frame_track::FrameSink;
use wows_minimap_renderer::frame_track::TrackSink;
use wows_minimap_renderer::map_data::MinimapPos;
use wows_minimap_renderer::timing::FPS;
use wows_minimap_renderer::timing::SPEED_LADDER;
use wows_minimap_renderer::toggles::TOGGLES;
use wows_minimap_renderer::toggles::Toggle;
use wows_minimap_renderer::trail::BakedTrails;
use wows_minimap_renderer::transition::AnimationClock;
use wows_minimap_renderer::transition::Change;
use wows_minimap_renderer::transition::Fade;
use wows_minimap_renderer::viewport::MapViewport;
use wows_replay_insights::timeline::HealthSnapshot;
use wows_replay_insights::timeline::KIND_COUNT;
use wows_replay_insights::timeline::ShipShotTimeline;
use wows_replay_insights::timeline::TimelineEvent;
use wows_replay_insights::timeline::TimelineEventKind;
use wows_replay_insights::timeline::kind_index;
use wows_replays::types::ElapsedClock;
use wows_replays::types::EntityId;
use wows_replays::types::GameClock;
use wows_replays::types::PlaneId;
use wows_replays::types::TimeRemaining;
use wows_toolkit_services::collab::CollabLink;
use wows_toolkit_services::collab::ReplayId;
use wows_toolkit_services::collab::push_ping_aged;
use wowsunpack::data::Version;
use wowsunpack::game_params::types::Meters;
use wowsunpack::game_params::types::Species;
use wowsunpack::game_types::AdvantageLevel;
use wt_collab_client::AnnotationSyncState;
use wt_collab_client::SessionState;
use wt_collab_client::drawing::DEFAULT_TEXT_SIZE;
use wt_collab_client::drawing::Stroke;
use wt_collab_client::drawing::Tool;
use wt_collab_client::peer::LocalAnnotationEvent;
use wt_collab_client::peer::LocalEvent;
use wt_collab_client::protocol::MAX_TEXT_SIZE;
use wt_collab_client::protocol::MIN_TEXT_SIZE;
use wt_collab_client::types::Annotation;
use wt_collab_client::types::PlacedShipRanges;

use crate::drawing_style::MAX_NIB;
use crate::drawing_style::MIN_NIB;
use crate::load::GameDataCache;
use crate::replay_render::annotate::Annotator;
use crate::replay_render::annotate::Click;
use crate::replay_render::annotate::PointerDown;
use crate::replay_render::annotate::PointerMove;
use crate::replay_render::annotate::PointerUp;
use crate::replay_render::annotate::ShapeEdit;
use crate::replay_render::annotate::SizeUnit;
use crate::replay_render::annotate::TOOLS;
use crate::replay_render::annotate::resolve_placed_ships;
use crate::replay_render::annotate::tool_for_key;
use crate::replay_render::armor::Advance;
use crate::replay_render::armor::ArmorFollow;
use crate::replay_render::armor::ArmorFollowed;
use crate::replay_render::armor::RealtimeArmorFeed;
use crate::replay_render::armor::has_armor_to_show;
use crate::replay_render::collab::PING_SECONDS;
use crate::replay_render::collab::PlacedRangesReport;
use crate::replay_render::collab::adopt_range_overrides;
use crate::replay_render::collab::adopt_trail_overrides;
use crate::replay_render::collab::cursor_opacity;
use crate::replay_render::collab::moment_broadcast;
use crate::replay_render::collab::range_overrides;
use crate::replay_render::export::BatchStep;
use crate::replay_render::export::ExportFrames;
use crate::replay_render::export::ExportLayers;
use crate::replay_render::export::ExportProgress;
use crate::replay_render::export::ExportStage;
use crate::replay_render::export::approximate_speed;
use crate::replay_render::export::batch_export;
use crate::replay_render::export::batch_layers;
use crate::replay_render::export::must_use_cpu;
use crate::replay_render::export::temporary_batch_dir;
use crate::replay_render::export::temporary_output;
use crate::replay_render::export::video_length_label;
use crate::replay_render::hover::advantage_hover;
use crate::replay_render::hover::consumable_at;
use crate::replay_render::hover::ship_consumables;
use crate::replay_render::hover::ship_supports;
use crate::replay_render::hover::support_badge_at;
use crate::replay_render::motion::FrameMotion;
use crate::replay_render::options::defaults_to_save;
use crate::replay_render::options::open_ranges;
use crate::replay_render::options::playback_options;
use crate::replay_render::options::playback_options_hidden;
use crate::replay_render::options::self_ranges_to_save;
use crate::replay_render::playback::FRAME_INTERVAL;
use crate::replay_render::playback::Playback;
use crate::replay_render::playback::Tick;
use crate::replay_render::playback::mmss;
use crate::replay_render::raster::WatchedCanvas;
use crate::replay_render::raster::raster_commands;
use crate::replay_render::roster_focus::roster_row_at;
use crate::replay_render::ships::ALL_RANGES;
use crate::replay_render::ships::NO_RANGES;
use crate::replay_render::ships::ShipChoices;
use crate::replay_render::ships::ShipMenu;
use crate::replay_render::ships::per_ship_allows;
use crate::replay_render::ships::self_player;
use crate::replay_render::ships::ship_at;
use crate::replay_render::ships::ship_names;
use crate::replay_render::timeline::BattleEvents;
use crate::replay_render::track::BAKE_INTERVAL;
use crate::replay_render::track::DEFAULT_MAP_ORIGIN;
use crate::replay_render::track::FrameIndex;
use crate::replay_render::track::Track;
use crate::replay_render::track::track_budget;
use crate::replay_render::view::ElementBounds;
use crate::replay_render::view::FrameSize;
use crate::replay_render::view::MapView;
use crate::replay_render::view::PixelDensity;
use crate::replay_render::view::Placement;
use crate::replay_render::view::Wheel;
use crate::replay_render::view::WindowPoint;

/// A track holding `clocks`' worth of empty frames, with the battle starting
/// at the first of them and the replay ending at the last.
fn track(clocks: Vec<f32>) -> Track {
    Track {
        frames: vec![Vec::new(); clocks.len()],
        replay_end: GameClock(clocks.last().copied().unwrap_or(0.0)),
        clocks: clocks.into_iter().map(GameClock).collect(),
        battle_start: GameClock(0.0),
        battle_end: None,
        // A middling map, so a range in metres lands somewhere sensible on
        // the minimap.
        space_size: 1400.0,
        version: Version::base(99, 0, 0),
        space: String::new(),
        video_stem: String::new(),
        map_origin: DEFAULT_MAP_ORIGIN,
        trails: BakedTrails::default(),
        builds: HashMap::new(),
    }
}

/// What frame `at` of `track` draws, as playback draws it when it is on that frame.
fn drawn_at(
    track: &Track,
    at: FrameIndex,
    options: &RenderOptions,
    show_dead_ships: bool,
    choices: &ShipChoices,
    drawn_on: Vec<DrawCommand>,
) -> Option<Vec<DrawCommand>> {
    let motion = FrameMotion::between(track, at)?;

    Some(raster_commands(track, &motion, GameClock(track.seconds_at(at)), options, show_dead_ships, choices, drawn_on))
}

/// What the first frame of `track` moves to `clock`, with every layer drawn.
fn moved_to(track: &Track, clock: f32) -> Vec<DrawCommand> {
    let motion = FrameMotion::between(track, FrameIndex::FIRST).expect("the track has a first frame");

    motion.commands_at(track, GameClock(clock), |_| true).collect()
}

/// Where the tracers of `commands` have their tails and heads.
fn tracer_ends(commands: &[DrawCommand]) -> Vec<(f32, f32, f32, f32)> {
    commands
        .iter()
        .filter_map(|command| match command {
            DrawCommand::ShotTracer { from, to, .. } => Some((from.x, from.y, to.x, to.y)),
            _ => None,
        })
        .collect()
}

fn tracer(from: (f32, f32), to: (f32, f32)) -> DrawCommand {
    DrawCommand::ShotTracer {
        from: MinimapPos { x: from.0, y: from.1 },
        to: MinimapPos { x: to.0, y: to.1 },
        color: [255, 0, 0],
    }
}

fn tip(at: (f32, f32)) -> DrawCommand {
    DrawCommand::ShotTracerTip { at: MinimapPos { x: at.0, y: at.1 }, color: [0, 0, 255] }
}

fn torpedo(at: (f32, f32)) -> DrawCommand {
    DrawCommand::Torpedo { pos: MinimapPos { x: at.0, y: at.1 }, color: [0, 255, 0] }
}

/// Trails recorded for ship 1, `me`, at each `(clock, x)` along the top edge, as a bake records
/// them.
fn recorded_trail(samples: &[(f32, f32)]) -> BakedTrails {
    let recorded = samples.iter().map(|&(clock, x)| (MinimapPos { x, y: 0.0 }, GameClock(clock), 0)).collect();
    let history = HashMap::from([(EntityId::from(1u32), recorded)]);

    BakedTrails::from_history(history, |_| Some("me".into()), |_| None)
}

/// Says when the battle inside a track ran.
fn set_battle_window(track: &mut Track, start: f32, end: Option<f32>) {
    track.battle_start = GameClock(start);
    track.battle_end = end.map(GameClock);
}

/// Events at the elapsed clocks given.
fn seeded_events(at: &[f32]) -> Vec<TimelineEvent> {
    at.iter()
        .map(|seconds| TimelineEvent {
            clock: ElapsedClock(*seconds),
            kind: TimelineEventKind::AdvantageChanged { label: format!("at {seconds}"), is_friendly: true },
        })
        .collect()
}

/// A view whose frame is the size the renderer produces, painted at exactly
/// that size at the window's corner, so a window position is a frame
/// position.
fn painted() -> MapView {
    let mut view = MapView::new();
    view.set_placement(Some(Placement {
        bounds: ElementBounds {
            origin: WindowPoint { x: 0.0, y: 0.0 },
            width: MINIMAP_SIZE as f32,
            height: CANVAS_HEIGHT as f32,
            density: PixelDensity(1.0),
        },
        frame: FrameSize { width: MINIMAP_SIZE, height: CANVAS_HEIGHT },
    }));
    view
}

/// Where the map point `at` is in the window.
fn window_point(view: &MapView, at: (f32, f32)) -> Option<WindowPoint> {
    view.to_window(view.element_point(at, DEFAULT_MAP_ORIGIN)?)
}

/// A press on the map as the app handles it: the annotator first, and a
/// pan when nothing there wants it.
fn press(annotator: &mut Annotator, link: &CollabLink, view: &mut MapView, at: WindowPoint) -> PointerDown {
    let down = annotator.pointer_down(link, view, DEFAULT_MAP_ORIGIN, at);
    if down == PointerDown::Unclaimed {
        view.start_pan(at);
    }
    down
}

fn session() -> (Arc<parking_lot::Mutex<SessionState>>, CollabLink, std::sync::mpsc::Receiver<LocalEvent>) {
    let state = Arc::new(parking_lot::Mutex::new(SessionState::default()));
    let (link, sent) = CollabLink::for_test(Arc::clone(&state));
    (state, link, sent)
}

fn toggle(id: &str) -> &'static Toggle {
    TOGGLES.iter().find(|toggle| toggle.id == id).expect("the toggle is offered")
}

fn feed() -> RealtimeArmorFeed {
    let mut health_history = BTreeMap::new();
    health_history.insert(GameClock(0.0), HealthSnapshot { health: 15400.0, max_health: 15400.0 });
    health_history.insert(GameClock(30.0), HealthSnapshot { health: 12000.0, max_health: 15400.0 });
    RealtimeArmorFeed::new(ShipShotTimeline { hits: Vec::new(), health_history, hull: None })
}

/// The drawing tools answer to the number keys and `m`.
#[test]
fn the_tool_shortcuts_are_the_egui_boards() {
    assert_eq!(tool_for_key("1"), Some(Tool::Arrow));
    assert_eq!(tool_for_key("2"), Some(Tool::Freehand));
    assert_eq!(tool_for_key("3"), Some(Tool::Eraser));
    assert_eq!(tool_for_key("4"), Some(Tool::Line));
    assert_eq!(tool_for_key("5"), Some(Tool::Circle { filled: false }));
    assert_eq!(tool_for_key("6"), Some(Tool::Rectangle { filled: false }));
    assert_eq!(tool_for_key("7"), Some(Tool::Triangle { filled: false }));
    assert_eq!(tool_for_key("m"), Some(Tool::Measurement));
    assert_eq!(tool_for_key("t"), Some(Tool::Text));
    assert_eq!(tool_for_key("8"), None, "a key that is not a tool takes nothing up");
}

/// The transport reads in the clock the game shows, not in seconds.
#[test]
fn game_time_reads_as_minutes_and_seconds() {
    assert_eq!(mmss(0.0), "00:00");
    assert_eq!(mmss(9.4), "00:09");
    assert_eq!(mmss(75.0), "01:15");
    assert_eq!(mmss(1205.0), "20:05");
    // The battle clock runs backwards from the loading screen, so a frame
    // before the battle started reads as its beginning rather than as a
    // minus sign.
    assert_eq!(mmss(-3.0), "00:00");
}

/// The transport opens at 20x, one of the speeds the ladder offers. Real
/// time is too slow to watch a battle through, so a
/// viewport that opens at 1x reads as broken.
#[test]
fn the_transport_opens_at_the_speed_the_egui_renderer_does() {
    let playback = Playback::new();

    assert_eq!(playback.speed(), 20.0);
    assert!(SPEED_LADDER.contains(&playback.speed()), "and it is one of the offered speeds");
    assert_eq!(SPEED_LADDER, [1.0, 5.0, 10.0, 20.0, 40.0, 60.0], "the egui ladder");
}

/// The clock reads the battle's own time, not the recording's.
///
/// A replay starts recording on the loading screen, so the raw clock of the
/// first frame is already a good half-minute in. Without subtracting the
/// battle's start, a battle would open at 00:40.
#[test]
fn the_clock_counts_from_the_battle_rather_than_the_recording() {
    let mut track = track((0..40).map(|frame| frame as f32 * 5.0).collect());
    let mut playback = Playback::new();

    set_battle_window(&mut track, 40.0, Some(160.0));
    assert_eq!(playback.clock_label(&track), "00:00", "the first frame is the loading screen, not minus 40s");

    // Frame 10 is 50s of recording, which is 10s of battle.
    playback.go_to(&track, FrameIndex::new(10));
    assert_eq!(playback.clock_label(&track), "00:10");
}

/// The skip controls move by game time, not by frames.
///
/// A track is sampled at a fixed interval, so ten seconds is however many
/// frames that interval divides into; a control that stepped frames would
/// move a different distance on every replay.
#[test]
fn a_ten_second_skip_moves_ten_seconds() {
    // Half-second frames, as a bake produces.
    let track = track((0..200).map(|frame| frame as f32 * 0.5).collect());
    let mut playback = Playback::new();

    playback.go_to(&track, FrameIndex::FIRST);
    playback.seek_by(&track, 10.0);
    assert_eq!(playback.at(), FrameIndex::new(20), "twenty half-second frames");

    playback.seek_by(&track, -10.0);
    assert_eq!(playback.at(), FrameIndex::FIRST);

    // Neither end runs off the track.
    playback.seek_by(&track, -10.0);
    assert_eq!(playback.at(), FrameIndex::FIRST);
    playback.go_to(&track, FrameIndex::new(199));
    playback.seek_by(&track, 10.0);
    assert_eq!(playback.at(), FrameIndex::new(199));
}

/// The speed keys walk the offered ladder and stop at its ends.
#[test]
fn the_speed_keys_walk_the_ladder() {
    let mut playback = Playback::new();

    assert_eq!(playback.speed(), 20.0);
    playback.step_speed(1);
    assert_eq!(playback.speed(), 40.0);
    playback.step_speed(1);
    assert_eq!(playback.speed(), 60.0);
    playback.step_speed(1);
    assert_eq!(playback.speed(), 60.0, "there is no rung past the top of the ladder");

    for _ in 0..5 {
        playback.step_speed(-1);
    }
    assert_eq!(playback.speed(), 1.0, "nor below its bottom");
}

/// The bar marks where the battle began and ended.
///
/// A replay records from the loading screen on and often past the last shot,
/// so those marks are what tell a reader which stretch of the bar is the
/// battle.
#[test]
fn the_seek_bar_marks_the_battle_inside_the_recording() {
    // A hundred half-second frames: fifty seconds of recording.
    let mut track = track((0..101).map(|frame| frame as f32 * 0.5).collect());

    set_battle_window(&mut track, 10.0, Some(40.0));
    assert_eq!(track.battle_marks().len(), 2);
    assert_eq!(track.position_of(GameClock(10.0)), Some(0.2));
    assert_eq!(track.position_of(GameClock(40.0)), Some(0.8));

    // A replay cut short before the battle ended has one mark.
    set_battle_window(&mut track, 10.0, None);
    assert_eq!(track.battle_marks().len(), 1);
}

/// A move of the scrubber is a frame to go to.
#[test]
fn a_scrubber_move_lands_on_the_frame_it_names() {
    let track = track((0..40).map(|frame| frame as f32 * 5.0).collect());
    let mut playback = Playback::new();

    playback.seek_to_slider(&track, 17.0);
    assert_eq!(playback.at(), FrameIndex::new(17), "the middle of the track is reachable");

    playback.seek_to_slider(&track, 3.0);
    assert_eq!(playback.at(), FrameIndex::new(3));

    // Past the end clamps rather than panicking on the index.
    playback.seek_to_slider(&track, 999.0);
    assert_eq!(playback.at(), FrameIndex::new(39));
}

/// A viewport opens showing what was last saved as the defaults, and the
/// gear's Save Defaults writes what it is showing back.
#[test]
fn a_viewport_opens_showing_what_was_saved_as_the_defaults() {
    let stored = SavedRenderOptions {
        show_torpedoes: false,
        show_player_names: true,
        include_pre_battle: true,
        prefer_cpu_encoder: true,
        export_timing: ExportTiming::Speed(ExportSpeed::new(40.0).expect("an export speed")),
        show_stats_panel: true,
        // Not read here, so a save must not clear it.
        show_self_radar_range: true,
        ..SavedRenderOptions::default()
    };
    let SavedRender { mut options, show_dead_ships, export, .. } = stored.render(playback_options_hidden());

    assert!(!options.show_torpedoes, "a layer turned off stays off");
    assert!(options.show_player_names, "and one turned on comes back on");
    assert!(options.show_stats_panel, "the saved stats panel is drawn");
    assert!(export.include_pre_battle);
    assert!(export.prefer_cpu);
    assert_eq!(export.timing, stored.export_timing, "the saved video timing");

    options.show_smoke = false;
    options.show_stats_panel = false;
    let thirty_seconds = ExportTiming::Length(VideoLength::new(30.0).expect("a positive length"));
    let export = ExportSettings { timing: thirty_seconds, ..export };
    let saved = defaults_to_save(&stored, &options, show_dead_ships, &export, None);

    assert!(!saved.show_smoke, "what the viewport shows is what is saved");
    assert!(!saved.show_torpedoes);
    assert!(saved.show_self_radar_range, "the ranges this app does not read are left as they were");
    assert!(saved.include_pre_battle, "as are the export settings it did not change");
    assert!(!saved.show_stats_panel, "and the stats panel is saved as the viewport shows it");
    assert_eq!(saved.export_timing, thirty_seconds, "and the video timing chosen since is saved");
}

/// The saved self ranges go on the recording player's ship when a viewport
/// opens, and what that ship shows is saved back as them.
#[test]
fn the_saved_self_ranges_follow_the_recording_players_ship() {
    let stored = SavedRenderOptions {
        show_self_detection_range: true,
        show_self_main_battery_range: true,
        ..SavedRenderOptions::default()
    };
    let mut track = track(vec![0.0, 0.5]);
    track.frames[0] = vec![drawn_ship(1, "someone", 10.0, false), drawn_ship(2, "me", 20.0, true)];
    let own = self_player(&track.frames);
    assert_eq!(own.as_deref(), Some("me"));
    let SavedRender { mut options, self_ranges, .. } = stored.render(playback_options_hidden());
    let ranges = self_ranges.expect("the saved self ranges");
    let mut choices = ShipChoices::new();

    open_ranges(Some(ranges), &track.frames, &mut choices, &mut options);

    let mine = choices.ranges_for("me");
    assert!(mine.detection && mine.main_battery, "the saved ranges are on the recording player's ship");
    assert!(!mine.secondary_battery && !mine.torpedo, "and only those");
    assert_eq!(choices.ranges_for("someone"), NO_RANGES, "nobody else's");
    assert!(options.show_ship_config, "so the range layer is drawn");

    choices.set_ranges_for("me", |filter| filter.torpedo = true, &mut options);
    let own_ranges = self_ranges_to_save(&choices, &track.frames);
    let saved = defaults_to_save(&stored, &options, true, &ExportSettings::default(), own_ranges);
    assert!(saved.show_self_torpedo_range, "what the ship shows is saved");
    assert!(saved.show_self_detection_range);
    assert!(!saved.show_self_radar_range);
}

/// A ship drawn at `x` along the top of the map.
fn drawn_ship(entity: u32, player: &str, x: f32, is_self: bool) -> DrawCommand {
    DrawCommand::Ship {
        entity_id: EntityId::from(entity),
        pos: MinimapPos { x, y: 0.0 },
        yaw: 0.0,
        species: None,
        color: None,
        visibility: ShipVisibility::Visible,
        opacity: 1.0,
        is_self,
        player_name: Some(player.into()),
        ship_name: None,
        is_detected_teammate: false,
        is_disconnected: false,
        name_color: None,
    }
}

/// The ranges one end chooses reach another by entity and land on the same players there, and
/// the range layer goes on to draw them.
#[test]
fn range_choices_travel_by_entity_and_land_by_player() {
    let frames = vec![vec![drawn_ship(7, "seven", 10.0, false), drawn_ship(9, "nine", 20.0, true)]];
    let names = ship_names(&frames);
    let mut sent = ShipChoices::new();
    let mut options = RenderOptions { show_ship_config: false, ..RenderOptions::default() };
    sent.set_every_range_for("nine", true, &mut options);
    sent.set_every_range_for("seven", false, &mut options);

    let overrides = range_overrides(&sent, &names);
    assert_eq!(overrides, vec![(EntityId::from(9u32), ALL_RANGES)], "a ship showing none is left out");

    let mut taken = ShipChoices::new();
    taken.set_every_range_for("seven", true, &mut options);
    let mut their_options = RenderOptions { show_ship_config: false, ..RenderOptions::default() };
    adopt_range_overrides(&overrides, &names, &mut taken, &mut their_options);

    assert_eq!(taken.ranges_for("nine"), ALL_RANGES);
    assert_eq!(taken.ranges_for("seven"), NO_RANGES, "every ship's own choice is replaced");
    assert!(their_options.show_ship_config, "and the range layer is drawn");
}

/// Hidden trails land as they were sent, and the trail layer goes on to draw the rest.
#[test]
fn hidden_trails_land_and_the_rest_are_drawn() {
    let mut choices = ShipChoices::new();
    let mut options = RenderOptions { show_trails: false, ..RenderOptions::default() };

    adopt_trail_overrides(&["seven".to_owned()], &mut choices, &mut options);

    assert!(!choices.trail_shown("seven"));
    assert!(choices.trail_shown("nine"));
    assert!(options.show_trails);
}

/// A watcher is sent the battle where the host's clock is, part of the way between two baked
/// frames, with the trails up to that clock behind it and none while the trail layer is off.
#[test]
fn a_watched_moment_is_moved_on_to_the_hosts_clock() {
    let mut track = track(vec![0.0, 10.0, 20.0]);
    track.frames[1] = vec![drawn_ship(1, "me", 100.0, true)];
    track.frames[2] = vec![drawn_ship(1, "me", 200.0, true)];
    track.trails = recorded_trail(&[(0.0, 0.0), (10.0, 100.0), (20.0, 200.0)]);
    let motion = FrameMotion::between(&track, FrameIndex::new(1)).expect("a frame to move from");
    let on = RenderOptions { show_trails: true, ..playback_options_hidden() };

    let sent = moment_broadcast(ReplayId::from_raw(1), &track, &motion, GameClock(15.0), &on);

    assert_eq!((sent.clock, sent.frame_index), (15.0, 1), "the clock itself, from the frame before it");
    let DrawCommand::PositionTrail { points, .. } = &sent.commands[0] else {
        panic!("the trail goes first: {:?}", sent.commands)
    };
    assert_eq!(points.iter().map(|(pos, _)| pos.x).collect::<Vec<_>>(), [0.0, 100.0, 150.0], "ending at the ship");
    let [_, DrawCommand::Ship { pos, .. }] = sent.commands.as_slice() else {
        panic!("the ship follows the trail: {:?}", sent.commands)
    };
    assert_eq!(pos.x, 150.0, "halfway to where the next frame has it");

    let off = RenderOptions { show_trails: false, ..on };
    let sent = moment_broadcast(ReplayId::from_raw(1), &track, &motion, GameClock(15.0), &off);
    assert!(!sent.commands.iter().any(|command| matches!(command, DrawCommand::PositionTrail { .. })));
}

/// The bracket keys widen and narrow the nib, within its range.
#[test]
fn the_bracket_keys_move_the_nib_within_its_range() {
    let mut annotator = Annotator::new();
    let opened_at = annotator.drawing().width();

    annotator.take_up(Tool::Freehand);
    annotator.step_nib(1.0);
    assert!(annotator.drawing().width() > opened_at, "] draws thicker");

    for _ in 0..20 {
        annotator.step_nib(1.0);
    }
    assert_eq!(annotator.drawing().width(), MAX_NIB, "and stops at the thickest the board offers");

    for _ in 0..20 {
        annotator.step_nib(-1.0);
    }
    assert_eq!(annotator.drawing().width(), MIN_NIB, "as it does at the thinnest");
}

/// Every chord the cheat sheet lists is one the viewport answers to, so the
/// sheet cannot drift from the keys.
#[test]
fn the_cheat_sheet_lists_the_chords_that_work() {
    for button in TOOLS {
        let Some(chord) = button.chord else { continue };
        let key = chord.strip_prefix("Ctrl+").expect("every tool chord is a ctrl one").to_ascii_lowercase();
        assert_eq!(
            tool_for_key(&key).map(|tool| std::mem::discriminant(&tool)),
            Some(std::mem::discriminant(&(button.tool)())),
            "{chord} is listed as {}",
            button.label_key
        );
    }
}

/// A fresh viewport draws in yellow at its opening width.
#[test]
fn a_fresh_annotator_draws_in_the_egui_default_ink() {
    let annotator = Annotator::new();
    assert_eq!(annotator.drawing().color(), [255, 255, 0, 255]);
    assert_eq!(annotator.drawing().width(), 2.0);
}

/// A batch says which replay it has reached before it reads it, in order,
/// and a replay it cannot read is reported as failed rather than stopping
/// the rest.
#[test]
fn a_batch_says_which_replay_it_has_reached() {
    let dir = tempfile::tempdir().expect("a temp directory");
    // Not replays, so every one of them fails to bake: what is under test is
    // the reporting and the walk, not what a battle looks like.
    let paths: Vec<PathBuf> = ["first", "second"]
        .into_iter()
        .map(|stem| {
            let path = dir.path().join(format!("{stem}.wowsreplay"));
            std::fs::write(&path, b"not a replay").expect("the file is written");
            path
        })
        .collect();

    let mut reached = Vec::new();
    let outcome = batch_export(
        paths,
        &GameDataCache::new(dir.path().to_path_buf()),
        dir.path(),
        &SavedRenderOptions::default(),
        playback_options(),
        |step| reached.push(step),
    );

    assert!(outcome.written.is_empty(), "nothing renders out of files that are not replays");
    assert_eq!(outcome.failed.len(), 2, "and both are reported rather than the walk stopping at the first");
    assert_eq!(
        reached,
        vec![
            BatchStep { done: 0, total: 2, replay: "first".to_owned(), frames: None },
            BatchStep { done: 1, total: 2, replay: "second".to_owned(), frames: None },
        ],
        "each replay is named as the batch reaches it"
    );
}

/// A batch draws the reader's saved layers, the stats panel among them.
#[test]
fn a_batch_draws_the_saved_layers() {
    let saved = SavedRenderOptions {
        show_torpedoes: false,
        show_stats_panel: true,
        show_ship_config: true,
        show_dead_ships: false,
        ..SavedRenderOptions::default()
    };
    let SavedRender { options, show_dead_ships, .. } = saved.render(playback_options());

    assert!(!options.show_torpedoes, "a layer the reader turned off is not filmed");
    assert!(!show_dead_ships);
    assert!(options.stats_panel_visible(), "the saved stats panel is filmed");
    assert_eq!(crate::minimap_preview::layout_for(&options), SidePanelLayout::StatsPanel, "on its own canvas");
    assert!(options.show_ship_config, "the saved range circles are filmed");
    assert!(
        !should_draw_command(&DrawCommand::KillFeed { entries: Vec::new(), arrival: None }, &options, show_dead_ships),
        "and the kill feed it replaces is not"
    );
}

/// A batch with range circles saved on and no self ranges films every ship's, and one with them
/// off films none.
#[test]
fn a_batch_films_every_ships_ranges_when_they_are_saved_on() {
    // The last written frame sits a frame's step before the window's end, so the second ship is
    // kept through a third frame for it to land on.
    let mut track = track(vec![0.0, 0.5, 1.0]);
    track.frames[0] = vec![drawn_ship(1, "someone", 10.0, false), range_circle(1, "someone")];
    track.frames[1] = vec![drawn_ship(2, "me", 20.0, true), range_circle(2, "me")];
    track.frames[2] = track.frames[1].clone();
    let on = SavedRenderOptions { show_ship_config: true, ..Default::default() };
    let SavedRender { options, show_dead_ships, self_ranges, .. } = on.render(playback_options());

    let layers = batch_layers(&options, show_dead_ships, self_ranges, &track);
    assert!(layers.choices.ranges_for("someone").detection && layers.choices.ranges_for("me").detection);
    let frames: Vec<_> =
        ExportFrames::new(Arc::new(track), true, ExportTiming::default(), layers).expect("there are frames").collect();
    assert_eq!(range_circles(&frames[0]), ["someone"], "the first ship's ranges are filmed");
    assert_eq!(range_circles(frames.last().expect("a last frame")), ["me"], "and the second's");

    let mut off_track = self::track(vec![0.0]);
    off_track.frames[0] = vec![drawn_ship(1, "someone", 10.0, false), range_circle(1, "someone")];
    let SavedRender { options, show_dead_ships, self_ranges, .. } =
        SavedRenderOptions::default().render(playback_options());
    let layers = batch_layers(&options, show_dead_ships, self_ranges, &off_track);
    let first = ExportFrames::new(Arc::new(off_track), true, ExportTiming::default(), layers)
        .and_then(|mut frames| frames.next());
    assert_eq!(first.map(|frame| range_circles(&frame).len()), Some(0), "none while they are saved off");
}

/// A viewport and a batch opened on the same saved row draw the same ships' range circles: the
/// recording player's where self ranges are saved, whether or not the layer is, and otherwise every
/// ship's while the layer is on.
#[test]
fn a_viewport_and_a_batch_draw_the_same_saved_ranges() {
    let mut battle = track(vec![0.0]);
    battle.frames[0] = vec![
        drawn_ship(1, "me", 10.0, true),
        drawn_ship(2, "someone", 20.0, false),
        range_circle(1, "me"),
        range_circle(2, "someone"),
    ];
    let cases: [(bool, bool, &[&str]); 4] =
        [(true, true, &["me"]), (false, true, &["me"]), (true, false, &["me", "someone"]), (false, false, &[])];

    for (layer, own_detection, expected) in cases {
        let saved = SavedRenderOptions {
            show_ship_config: layer,
            show_self_detection_range: own_detection,
            ..SavedRenderOptions::default()
        };
        let SavedRender { mut options, show_dead_ships, self_ranges, .. } = saved.render(playback_options_hidden());
        let mut choices = ShipChoices::new();
        open_ranges(self_ranges, &battle.frames, &mut choices, &mut options);
        let viewport = drawn_at(&battle, FrameIndex::FIRST, &options, show_dead_ships, &choices, Vec::new());
        let viewport = viewport.expect("the first frame is drawn");
        assert_eq!(range_circles(&viewport), expected, "a viewport, layer {layer}, own detection {own_detection}");

        let SavedRender { options, show_dead_ships, self_ranges, .. } = saved.render(playback_options());
        let layers = batch_layers(&options, show_dead_ships, self_ranges, &battle);
        let filmed =
            drawn_at(&battle, FrameIndex::FIRST, &layers.options, show_dead_ships, &layers.choices, Vec::new());
        let filmed = filmed.expect("the first frame is filmed");
        assert_eq!(range_circles(&filmed), expected, "a batch, layer {layer}, own detection {own_detection}");

        // Saved back, the viewport opens the same again.
        let again = self_ranges_to_save(&choices, &battle.frames);
        assert_eq!(again, Some(saved.self_range_filter()), "layer {layer}, own detection {own_detection}");
    }
}

/// A watched battle's canvas has room for the gutter its layers ask for, over the art the host
/// sent, and is built again only when the layers or the art change.
#[test]
fn a_watched_canvas_makes_room_for_the_rosters() {
    let provider = wowsunpack::game_params::provider::GameMetadataProvider::from_params_no_specs(Vec::new())
        .expect("an empty provider builds");
    let vfs: wowsunpack::vfs::VfsPath = wowsunpack::vfs::MemoryFS::new().into();
    let loaded = crate::load::LoadedGameData::for_test(provider, vfs, 1);
    let game_data = GameDataCache::holding_for_test(Arc::new(loaded));
    let art = image::RgbImage::new(MINIMAP_SIZE, MINIMAP_SIZE);

    assert!(
        WatchedCanvas::build("spaces/unknown", None, &game_data, SidePanelLayout::None).is_none(),
        "no art for the map either way"
    );
    let mut canvas = WatchedCanvas::build("spaces/unknown", Some(&art), &game_data, SidePanelLayout::TeamRosters)
        .expect("the sent art is drawn over");
    assert!(canvas.suits(SidePanelLayout::TeamRosters, true));
    assert!(!canvas.suits(SidePanelLayout::StatsPanel, true) && !canvas.suits(SidePanelLayout::TeamRosters, false));

    let frame = canvas.draw(MapView::new().view(), vec![torpedo((30.0, 30.0))]);
    let roster = wows_minimap_renderer::TEAM_ROSTER_WIDTH;
    assert_eq!(frame.size, FrameSize { width: MINIMAP_SIZE + 2 * roster, height: CANVAS_HEIGHT });
    assert_eq!(frame.map_origin.0, roster as f32, "the map starts past the left roster");
    assert_eq!((frame.image.width(), frame.image.height()), (frame.size.width, frame.size.height));
}

/// A default written to the settings store reaches a batch export, the path every render to a
/// file or the clipboard from the listing and Search takes, while a hover preview of the same
/// frame paints as it did.
#[test]
fn a_saved_default_reaches_a_batch_export_but_not_a_hover_preview() {
    let frame = vec![
        drawn_ship(1, "me", 10.0, true),
        range_circle(1, "me"),
        drawn_ship(2, "someone", 20.0, false),
        range_circle(2, "someone"),
        dead_ship(3, "sunk"),
        torpedo((30.0, 30.0)),
    ];
    let film = |saved: &SavedRenderOptions| {
        let mut track = track(vec![0.0, 0.5]);
        track.frames = vec![frame.clone(), frame.clone()];
        let SavedRender { options, show_dead_ships, self_ranges, export } = saved.render(playback_options());
        let layers = batch_layers(&options, show_dead_ships, self_ranges, &track);
        ExportFrames::new(Arc::new(track), export.include_pre_battle, export.timing, layers)
            .and_then(|mut frames| frames.next())
            .expect("a first frame")
    };
    let is_torpedo = |command: &DrawCommand| matches!(command, DrawCommand::Torpedo { .. });
    let is_dead = |command: &DrawCommand| matches!(command, DrawCommand::DeadShip { .. });

    let before = film(&SavedRenderOptions { show_ship_config: true, ..SavedRenderOptions::default() });
    assert!(before.iter().any(is_torpedo) && before.iter().any(is_dead), "the built-in defaults film both");
    assert_eq!(range_circles(&before), ["me", "someone"], "and every ship's ranges");

    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().expect("a tokio runtime");
    let pool = runtime.block_on(wows_toolkit_config::test_pool());
    let changed = SavedRenderOptions {
        show_torpedoes: false,
        show_dead_ships: false,
        show_ship_config: true,
        show_self_detection_range: true,
        ..SavedRenderOptions::default()
    };
    let json = serde_json::to_string(&changed).expect("the row serializes");
    runtime.block_on(wows_toolkit_config::queries::save_render_options(&pool, &json)).expect("the row is written");
    let stored = runtime.block_on(wows_toolkit_services::settings::load_render_defaults(&pool));

    let after = film(&stored);
    assert!(!after.iter().any(is_torpedo), "a layer saved off is not filmed");
    assert!(!after.iter().any(is_dead), "nor are sunk ships once they are saved off");
    assert_eq!(range_circles(&after), ["me"], "and only the saved self ranges are");

    let options = wows_minimap_renderer::frame_track::paint_options();
    let previewed: Vec<&DrawCommand> =
        frame.iter().filter(|command| crate::minimap_preview::preview_paints(command, &options)).collect();
    assert!(previewed.iter().any(|command| is_torpedo(command)), "a hover preview still paints torpedoes");
    assert!(previewed.iter().any(|command| is_dead(command)), "and sunk ships");
}

/// Whose range circles a frame draws, in the order drawn.
fn range_circles(frame: &[DrawCommand]) -> Vec<&str> {
    frame
        .iter()
        .filter_map(|command| match command {
            DrawCommand::ShipConfigCircle { player_name, .. } => Some(player_name.as_str()),
            _ => None,
        })
        .collect()
}

/// A sunk ship at the middle of the map.
fn dead_ship(entity: u32, player: &str) -> DrawCommand {
    DrawCommand::DeadShip {
        entity_id: EntityId::from(entity),
        pos: MinimapPos { x: 50.0, y: 50.0 },
        yaw: 0.0,
        species: None,
        color: None,
        is_self: false,
        player_name: Some(player.into()),
        ship_name: None,
        sinking: None,
    }
}

fn range_circle(entity: u32, player: &str) -> DrawCommand {
    DrawCommand::ShipConfigCircle {
        entity_id: EntityId::from(entity),
        pos: MinimapPos { x: 10.0, y: 0.0 },
        radius_px: 40.0,
        color: [255, 255, 255],
        alpha: 0.5,
        dashed: true,
        label: None,
        kind: ShipConfigCircleKind::Detection,
        player_name: player.into(),
        is_self: false,
    }
}

/// A toggle changes what is drawn without re-baking: the commands are
/// filtered as a frame is rasterised, so the track is untouched and the
/// options are what moved.
#[test]
fn a_display_toggle_changes_what_is_drawn_without_rebaking() {
    let mut track = track(vec![0.0, 30.0]);
    track.frames[0] = vec![DrawCommand::Torpedo { pos: MinimapPos { x: 10.0, y: 10.0 }, color: [0, 0, 0] }];
    let mut options = playback_options_hidden();
    let mut show_dead_ships = true;
    let choices = ShipChoices::new();
    let baked = track.len();

    assert!(options.show_torpedoes, "the track was baked with them on");
    let drawn = drawn_at(&track, FrameIndex::FIRST, &options, show_dead_ships, &choices, Vec::new());
    assert_eq!(drawn.map(|drawn| drawn.len()), Some(1));

    (toggle("renderer-opt-torpedoes").write)(&mut options, &mut show_dead_ships, false);

    assert!(!options.show_torpedoes);
    let drawn = drawn_at(&track, FrameIndex::FIRST, &options, show_dead_ships, &choices, Vec::new());
    assert_eq!(drawn.map(|drawn| drawn.len()), Some(0), "the torpedo is no longer drawn");
    assert_eq!(track.len(), baked, "the track is untouched; only what is drawn of it moved");
}
/// Player and ship names are fields of ship commands rather than separate commands, so their
/// switches clear those fields without another bake.
#[test]
fn the_name_toggles_hide_names_without_rebaking() {
    let mut track = track(vec![0.0, 30.0]);
    let mut ship = drawn_ship(1, "player", 10.0, true);
    let DrawCommand::Ship { ship_name, .. } = &mut ship else { unreachable!() };
    *ship_name = Some("ship".into());
    track.frames[0] = vec![ship];
    let mut options = RenderOptions { show_player_names: true, show_ship_names: true, ..playback_options_hidden() };
    let mut show_dead_ships = true;
    let names = |options: &RenderOptions, show_dead_ships: bool| {
        let drawn = drawn_at(&track, FrameIndex::FIRST, options, show_dead_ships, &ShipChoices::new(), Vec::new())
            .expect("the first frame draws");
        let DrawCommand::Ship { player_name, ship_name, .. } = &drawn[0] else {
            panic!("the ship is drawn");
        };
        (player_name.clone(), ship_name.clone())
    };

    assert_eq!(names(&options, show_dead_ships), (Some("player".into()), Some("ship".into())));

    (toggle("renderer-opt-player-names").write)(&mut options, &mut show_dead_ships, false);
    assert_eq!(names(&options, show_dead_ships), (None, Some("ship".into())));

    (toggle("renderer-opt-ship-names").write)(&mut options, &mut show_dead_ships, false);
    assert_eq!(names(&options, show_dead_ships), (None, None));
}

/// Dead ships are gated beside the options rather than in them, so the
/// toggle has to reach its own flag.
#[test]
fn the_dead_ship_toggle_reaches_its_own_flag() {
    let dead_ships = toggle("renderer-opt-dead-ships");
    let mut options = playback_options_hidden();
    let mut show_dead_ships = true;

    assert!((dead_ships.read)(&options, show_dead_ships));
    (dead_ships.write)(&mut options, &mut show_dead_ships, false);
    assert!(!show_dead_ships);
    assert!(!(dead_ships.read)(&options, show_dead_ships));
}

/// A wheel over the map zooms about what is under the pointer, which is what
/// makes a zoom feel like it is following the reader rather than the corner
/// of the map.
#[test]
fn the_wheel_zooms_about_what_is_under_the_pointer() {
    let mut view = painted();
    // A point on the map, and the same point in window coordinates: the
    // frame reserves a strip above the map.
    let on_map = (200.0_f32, 300.0_f32);
    let at = WindowPoint { x: on_map.0, y: on_map.1 + DEFAULT_MAP_ORIGIN.1 };
    let before = view.view().to_map(on_map.0, on_map.1);

    assert_eq!(view.zoom_by_wheel(at, 120.0, DEFAULT_MAP_ORIGIN), Wheel::Zoomed);

    assert!(view.view().zoom() > 1.0, "the wheel zoomed in");
    let after = view.view().to_map(on_map.0, on_map.1);
    assert!(
        (before.0 - after.0).abs() < 1.0 && (before.1 - after.1).abs() < 1.0,
        "the map did not slide out from under the pointer: {before:?} then {after:?}"
    );
}

/// A wheel outside the map does nothing.
///
/// The strip above the map carries the score bar and the timer, which do not
/// zoom; a wheel there has no map point to zoom about.
#[test]
fn a_wheel_over_the_hud_does_not_zoom() {
    let mut view = painted();

    assert_eq!(view.zoom_by_wheel(WindowPoint { x: 200.0, y: 4.0 }, 120.0, DEFAULT_MAP_ORIGIN), Wheel::Ignored);
    assert!(view.view().is_whole_map());
}

/// The zoom control moves the view, and Reset puts the whole map back.
#[test]
fn the_zoom_control_and_reset_agree_with_the_view() {
    let mut view = painted();

    view.zoom_to(4.0);
    assert_eq!(view.view().zoom(), 4.0);
    assert!(!view.view().is_whole_map());

    view.reset();
    assert!(view.view().is_whole_map());
}

/// Dragging the whole map does nothing: there is nowhere to drag to.
#[test]
fn the_whole_map_does_not_drag() {
    let mut view = painted();

    assert!(!view.start_pan(WindowPoint { x: 200.0, y: 300.0 }));
    assert!(!view.is_panning(), "the whole map has nowhere to drag to");
}

/// The event controls step to the next thing that happened, and stop at each
/// end of the battle.
///
/// Stepping back looks half a second behind the clock:
/// without that, landing on an event and pressing back again would find
/// the same one and never move.
#[test]
fn the_event_controls_step_between_what_happened() {
    // Half-second frames over two minutes of recording.
    let mut track = track((0..240).map(|frame| frame as f32 * 0.5).collect());
    // The battle starts forty seconds into the recording, so an event at 10s
    // of battle is at 50s of track.
    set_battle_window(&mut track, 40.0, Some(110.0));
    let events = BattleEvents::from_read(seeded_events(&[10.0, 30.0, 60.0]), None, HashMap::new());
    let mut playback = Playback::new();

    assert!(events.previous(playback.elapsed(&track)).is_none(), "nothing happened before the battle began");
    let next = events.next(playback.elapsed(&track)).expect("an event follows").clock.seconds();
    playback.go_to_elapsed(&track, next);
    assert_eq!(playback.clock_label(&track), "00:10");

    let next = events.next(playback.elapsed(&track)).expect("another follows").clock.seconds();
    playback.go_to_elapsed(&track, next);
    assert_eq!(playback.clock_label(&track), "00:30");

    // Back from an event finds the one before it, not itself.
    let previous = events.previous(playback.elapsed(&track)).expect("one precedes it").clock.seconds();
    playback.go_to_elapsed(&track, previous);
    assert_eq!(playback.clock_label(&track), "00:10");

    playback.go_to(&track, FrameIndex::new(239));
    assert!(events.next(playback.elapsed(&track)).is_none(), "nothing happened after the last one");
}

/// On a long battle's coarser track, an event between two kept frames is landed on exactly, so
/// the next event control moves on from it rather than finding it again.
#[test]
fn the_next_event_moves_on_from_one_between_kept_frames() {
    // Two-second frames, as a twenty-minute battle keeps them, with the battle starting at 40s.
    let mut track = track((0..100).map(|frame| frame as f32 * 2.0).collect());
    set_battle_window(&mut track, 40.0, None);
    let events = BattleEvents::from_read(seeded_events(&[10.7, 30.0]), None, HashMap::new());
    let mut playback = Playback::new();

    let next = events.next(playback.elapsed(&track)).expect("an event follows").clock.seconds();
    playback.go_to_elapsed(&track, next);
    assert_eq!(playback.at(), FrameIndex::new(25), "the kept frame before it is what is drawn from");
    assert!((playback.elapsed(&track) - 10.7).abs() < 1e-4, "and playback is at the event itself");

    let next = events.next(playback.elapsed(&track)).expect("another follows").clock.seconds();
    assert_eq!(next, 30.0, "the event after it, not the same one");
}

/// With no events read yet, the controls have nowhere to go.
///
/// The second walk of the replay lands after the viewport opens, and a
/// control that jumped to the start of the battle in the meantime would read
/// as broken.
#[test]
fn the_event_controls_do_nothing_until_the_battle_has_been_read() {
    let track = track((0..40).map(|frame| frame as f32 * 0.5).collect());
    let events = BattleEvents::new();
    let mut playback = Playback::new();

    playback.go_to(&track, FrameIndex::new(10));
    assert!(events.previous(playback.elapsed(&track)).is_none());
    assert!(events.next(playback.elapsed(&track)).is_none());
    assert_eq!(playback.at(), FrameIndex::new(10), "playback stayed where it was");
}

/// An export starts at the battle unless the reader asked for what came
/// before it.
///
/// A replay records the loading screen and the countdown; exporting those by
/// default would put most of a minute of a still map at the front of every
/// video.
#[test]
fn an_export_leaves_out_the_pre_battle_phase_unless_it_is_asked_for() {
    // Half-second frames: the battle starts forty seconds in, at frame 80.
    let mut track = track((0..200).map(|frame| frame as f32 * 0.5).collect());
    set_battle_window(&mut track, 40.0, Some(95.0));
    let track = Arc::new(track);
    let layers = || ExportLayers {
        options: playback_options_hidden(),
        show_dead_ships: true,
        choices: ShipChoices::new(),
        drawn_on: Vec::new(),
    };

    assert_eq!(track.export_start(false), FrameIndex::new(80), "the eighty frames before the battle are cut");
    let battle =
        ExportFrames::new(Arc::clone(&track), false, ExportTiming::default(), layers()).expect("there are frames");
    assert_eq!(battle.duration_seconds(), 59.5, "the video covers the battle");

    assert_eq!(track.export_start(true), FrameIndex::FIRST, "and kept when asked for");
    let whole =
        ExportFrames::new(Arc::clone(&track), true, ExportTiming::default(), layers()).expect("there are frames");
    assert_eq!(whole.duration_seconds(), 99.5, "the video covers the recording");
}

/// Every export at a length is that length at the same rate, however few frames the bake kept: a
/// long battle's track is sampled more coarsely, and the time it covers is read off its own clocks.
#[test]
fn an_export_is_a_fixed_length_whatever_the_track_kept() {
    let layers = || ExportLayers {
        options: playback_options_hidden(),
        show_dead_ships: true,
        choices: ShipChoices::new(),
        drawn_on: Vec::new(),
    };
    // A twenty-minute battle decimated to a frame every two seconds.
    let coarse = Arc::new(track((0..600).map(|frame| frame as f32 * 2.0).collect()));
    let short = Arc::new(track((0..120).map(|frame| frame as f32 * 0.5).collect()));
    let timing = ExportTiming::Length(VideoLength::DEFAULT);

    let coarse = ExportFrames::new(coarse, true, timing, layers()).expect("there are frames");
    assert_eq!(coarse.duration_seconds(), 1198.0, "the time the track's clocks span");
    let frames = (f64::from(VideoLength::DEFAULT.seconds()) * FPS) as usize;
    assert_eq!(coarse.len(), frames, "a minute at the video's frame rate");
    assert_eq!(coarse.count(), frames, "every frame is written");

    let short = ExportFrames::new(short, true, timing, layers()).expect("there are frames");
    assert_eq!(short.duration_seconds(), 59.5);
    assert_eq!(short.count(), frames, "a short battle is stretched to the same length");
}

/// What a video timing comes to reads as a clock reads a length, and as a whole number of times
/// faster unless that would read as none.
#[test]
fn a_video_timing_reads_as_a_length_and_a_speed() {
    let rate = |speed: f32| PlaybackRate::new(speed).expect("a positive rate");

    assert_eq!(video_length_label(28.7), "0:29");
    assert_eq!(video_length_label(60.0), "1:00");
    assert_eq!(video_length_label(300.0), "5:00");
    assert_eq!(approximate_speed(rate(19.11)), "19");
    assert_eq!(approximate_speed(rate(40.0)), "40");
    assert_eq!(approximate_speed(rate(0.66)), "0.7");
}

/// An export at a speed plays the battle at that rate, so its length follows the battle's.
#[test]
fn an_export_at_a_speed_runs_as_long_as_the_battle_takes() {
    let layers = || ExportLayers {
        options: playback_options_hidden(),
        show_dead_ships: true,
        choices: ShipChoices::new(),
        drawn_on: Vec::new(),
    };
    let track = Arc::new(track((0..600).map(|frame| frame as f32 * 2.0).collect()));
    let twenty = ExportTiming::Speed(ExportSpeed::new(20.0).expect("an export speed"));

    let frames = ExportFrames::new(Arc::clone(&track), true, twenty, layers()).expect("there are frames");
    // 1198 game seconds at twenty a second is 59.9 seconds of video, rounded up to a whole frame.
    assert_eq!(frames.len(), 1797);
    assert_eq!(frames.count(), 1797, "every frame is written");

    let short = Arc::new(self::track((0..120).map(|frame| frame as f32 * 0.5).collect()));
    let short = ExportFrames::new(short, true, twenty, layers()).expect("there are frames");
    assert_eq!(short.len(), 90, "59.5 game seconds is three seconds of video");
}

/// An export runs to the replay's end rather than to the last frame the track kept, so a
/// decimated track exports as many frames as the CLI writes for the replay.
#[test]
fn an_export_runs_to_the_replay_end_past_the_last_kept_frame() {
    let layers = || ExportLayers {
        options: playback_options_hidden(),
        show_dead_ships: true,
        choices: ShipChoices::new(),
        drawn_on: Vec::new(),
    };
    // Twenty minutes drawn every half second, kept within a small budget.
    let mut sink = TrackSink::with_budget(125);
    for index in 0..2400 {
        sink.push(index, GameClock(index as f32 * 0.5), Vec::new());
    }
    let clocks: Vec<f32> = sink.kept_clocks().iter().map(|clock| clock.seconds()).collect();
    let mut track = track(clocks);
    track.frames = sink.finish();
    track.replay_end = GameClock(1200.0);
    let last_kept = track.seconds_at(track.last());
    assert!(last_kept < 1190.0, "the budget dropped the tail: the last kept frame is at {last_kept}");
    let twenty = ExportTiming::Speed(ExportSpeed::new(20.0).expect("an export speed"));

    let frames = ExportFrames::new(Arc::new(track), true, twenty, layers()).expect("there are frames");

    assert_eq!(frames.duration_seconds(), 1200.0);
    assert_eq!(frames.len(), twenty.frame_count(1200.0));
    assert_eq!(frames.count(), 1800, "every frame is written, the tail from the last kept frame");
}

/// Past the last kept frame the timer counts on from it, and stops where the battle ended.
#[test]
fn the_timer_counts_on_past_the_last_kept_frame_until_the_battle_ends() {
    let layers = || ExportLayers {
        options: playback_options_hidden(),
        show_dead_ships: true,
        choices: ShipChoices::new(),
        drawn_on: Vec::new(),
    };
    let timer = |left: f32| DrawCommand::Timer {
        time_remaining: Some(TimeRemaining(left).shown_seconds()),
        elapsed: ElapsedClock(0.0),
        remaining: Some(TimeRemaining(left)),
    };
    let baked = |battle_end: Option<f32>| {
        let mut track = track(vec![0.0, 2.0]);
        track.frames = vec![vec![timer(600.0)], vec![timer(598.0)]];
        track.battle_end = battle_end.map(GameClock);
        track.replay_end = GameClock(8.0);
        Arc::new(track)
    };
    // A game second per video frame.
    let second_a_frame = ExportTiming::Speed(ExportSpeed::new(FPS as f32).expect("an export speed"));

    let running = ExportFrames::new(baked(None), true, second_a_frame, layers()).expect("there are frames");
    assert_eq!(shown_countdown(running), [600, 599, 598, 597, 596, 595, 594, 593]);

    let ended = ExportFrames::new(baked(Some(5.0)), true, second_a_frame, layers()).expect("there are frames");
    assert_eq!(shown_countdown(ended), [600, 599, 598, 597, 596, 595, 595, 595]);
}

/// A written frame between two baked ones has each ship part of the way along, with what is
/// drawn at the ship moved with it.
#[test]
fn an_export_moves_ships_between_the_frames_the_bake_kept() {
    let mut track = track(vec![0.0, 10.0]);
    track.frames[0] = vec![drawn_ship(1, "me", 0.0, true), range_circle(1, "me")];
    track.frames[1] = vec![drawn_ship(1, "me", 100.0, true), range_circle(1, "me")];
    let mut choices = ShipChoices::new();
    let mut options = playback_options_hidden();
    choices.set_ranges_for("me", |filter| filter.detection = true, &mut options);
    let layers = ExportLayers { options, show_dead_ships: true, choices, drawn_on: Vec::new() };

    let frames: Vec<_> =
        ExportFrames::new(Arc::new(track), true, ExportTiming::default(), layers).expect("there are frames").collect();
    let middle = &frames[frames.len() / 2];
    let ship_x = middle.iter().find_map(|command| match command {
        DrawCommand::Ship { pos, .. } => Some(pos.x),
        _ => None,
    });
    let circle_x = middle.iter().find_map(|command| match command {
        DrawCommand::ShipConfigCircle { pos, .. } => Some(pos.x),
        _ => None,
    });
    let ship_x = ship_x.expect("the ship is drawn");
    assert!((ship_x - 50.0).abs() < 1.0, "halfway along: {ship_x}");
    assert!(circle_x.is_some_and(|x| (x - (ship_x + 10.0)).abs() < 1e-3), "its range moved with it: {circle_x:?}");
}

/// A trail in a written frame between two baked ones runs up to the ship, not to where the ship
/// was in the baked frame before.
#[test]
fn an_exported_trail_ends_at_its_ship_between_baked_frames() {
    let mut track = track(vec![0.0, 10.0, 20.0]);
    for (frame, x) in [0.0, 100.0, 200.0].into_iter().enumerate() {
        track.frames[frame] = vec![drawn_ship(1, "me", x, true)];
    }
    track.trails = recorded_trail(&[(0.0, 0.0), (10.0, 100.0), (20.0, 200.0)]);
    let layers = ExportLayers {
        options: RenderOptions { show_trails: true, ..playback_options_hidden() },
        show_dead_ships: true,
        choices: ShipChoices::new(),
        drawn_on: Vec::new(),
    };

    let frames: Vec<_> =
        ExportFrames::new(Arc::new(track), true, ExportTiming::default(), layers).expect("there are frames").collect();
    let frame = &frames[frames.len() * 3 / 4];
    let ship_x = frame.iter().find_map(|command| match command {
        DrawCommand::Ship { pos, .. } => Some(pos.x),
        _ => None,
    });
    let trail_end = frame.iter().find_map(|command| match command {
        DrawCommand::PositionTrail { points, .. } => points.last().map(|(pos, _)| pos.x),
        _ => None,
    });
    let ship_x = ship_x.expect("the ship is drawn");
    assert!(ship_x > 100.0 && ship_x < 200.0, "between the baked frames: {ship_x}");
    assert_eq!(trail_end, Some(ship_x));
}

/// The viewport's trail turns where the ship turned between two kept frames, because it is read
/// from the positions the bake recorded at every step rather than from the kept frames.
#[test]
fn a_trail_follows_the_ship_between_the_frames_the_bake_kept() {
    let mut track = track(vec![0.0, 10.0]);
    track.frames[0] = vec![drawn_ship(1, "me", 0.0, true)];
    track.frames[1] = vec![drawn_ship(1, "me", 100.0, true)];
    track.trails = recorded_trail(&[(0.0, 0.0), (2.0, 20.0), (4.0, 60.0), (6.0, 30.0), (8.0, 70.0), (10.0, 100.0)]);
    let options = RenderOptions { show_trails: true, ..playback_options_hidden() };
    let trail_xs = |at: FrameIndex| -> Option<Vec<f32>> {
        drawn_at(&track, at, &options, true, &ShipChoices::new(), Vec::new())?.into_iter().find_map(|command| {
            match command {
                DrawCommand::PositionTrail { points, .. } => Some(points.iter().map(|(pos, _)| pos.x).collect()),
                _ => None,
            }
        })
    };

    assert_eq!(trail_xs(FrameIndex::FIRST), None, "one position is not a trail");
    assert_eq!(
        trail_xs(FrameIndex::new(1)),
        Some(vec![0.0, 20.0, 60.0, 30.0, 70.0, 100.0]),
        "every recorded turn is drawn, not a straight line between the kept frames"
    );
}

/// Playing at 1x draws a frame every frame interval, each with the ship further along than the
/// last, between two baked frames half a second apart.
#[test]
fn real_time_playback_moves_a_ship_on_every_frame_between_two_baked_ones() {
    let mut track = track(vec![0.0, 0.5, 1.0]);
    for (frame, x) in [0.0, 10.0, 20.0].into_iter().enumerate() {
        track.frames[frame] = vec![drawn_ship(1, "me", x, true)];
    }
    let mut playback = Playback::new();
    playback.set_speed(1.0);
    playback.toggle_playing(&track);

    let mut xs = Vec::new();
    while playback.advance(&track, FRAME_INTERVAL) == Tick::Moved {
        let motion = FrameMotion::between(&track, playback.at()).expect("playback stays on the track");
        let drawn = raster_commands(
            &track,
            &motion,
            playback.clock(&track),
            &playback_options_hidden(),
            true,
            &ShipChoices::new(),
            Vec::new(),
        );
        xs.extend(drawn.iter().find_map(|command| match command {
            DrawCommand::Ship { pos, .. } => Some(pos.x),
            _ => None,
        }));
    }

    assert_eq!(playback.at(), FrameIndex::new(1), "the next baked frame ends the stretch");
    assert!(xs.len() >= 14, "half a second at thirty frames a second: {xs:?}");
    assert!(xs.windows(2).all(|pair| pair[1] > pair[0]), "every frame moves the ship on: {xs:?}");
    assert!(xs.iter().all(|x| *x > 0.0 && *x < 10.0), "between the two baked positions: {xs:?}");
}

/// A ship turning through due south turns the short way, not the long way round.
#[test]
fn a_ship_turns_the_short_way_between_frames() {
    let mut track = track(vec![0.0, 1.0]);
    let heading = |yaw: f32| {
        let mut ship = drawn_ship(1, "me", 0.0, true);
        if let DrawCommand::Ship { yaw: at, .. } = &mut ship {
            *at = yaw;
        }
        ship
    };
    track.frames[0] = vec![heading(3.0)];
    track.frames[1] = vec![heading(-3.0)];

    let yaw = moved_to(&track, 0.5).iter().find_map(|command| match command {
        DrawCommand::Ship { yaw, .. } => Some(*yaw),
        _ => None,
    });

    let yaw = yaw.expect("the ship is drawn");
    assert!((yaw - std::f32::consts::PI).abs() < 1e-3, "halfway is due south: {yaw}");
}

/// A shell flies along its line between frames, with its tip at its head. One that landed before
/// the next frame is gone past halfway, and one fired before it is out from halfway.
#[test]
fn shells_fly_between_frames_and_land_and_fire_halfway() {
    let mut track = track(vec![0.0, 1.0]);
    track.frames[0] = vec![tracer((0.0, 0.0), (10.0, 0.0)), tip((10.0, 0.0)), tracer((0.0, 50.0), (10.0, 52.0))];
    track.frames[1] = vec![tracer((20.0, 0.0), (30.0, 0.0)), tip((30.0, 0.0)), tracer((90.0, 90.0), (95.0, 90.0))];

    let early = moved_to(&track, 0.25);
    assert_eq!(
        tracer_ends(&early),
        [(5.0, 0.0, 15.0, 0.0), (0.0, 50.0, 10.0, 52.0)],
        "a quarter of the way along, and the one that lands still in the air"
    );
    assert!(
        early.iter().any(|command| matches!(command, DrawCommand::ShotTracerTip { at, .. } if at.x == 15.0)),
        "the tip rides the head"
    );

    let late = moved_to(&track, 0.75);
    assert_eq!(
        tracer_ends(&late),
        [(15.0, 0.0, 25.0, 0.0), (90.0, 90.0, 95.0, 90.0)],
        "three quarters of the way along, the landed one gone and the new one out"
    );
}

/// Of two salvos flying one line, each shell pairs with the one just ahead of it in the next frame
/// rather than the one past it.
#[test]
fn two_salvos_on_one_line_keep_to_their_own_shells() {
    let mut track = track(vec![0.0, 1.0]);
    track.frames[0] = vec![tracer((100.0, 0.0), (110.0, 0.0)), tracer((10.0, 0.0), (20.0, 0.0))];
    track.frames[1] = vec![tracer((120.0, 0.0), (130.0, 0.0)), tracer((30.0, 0.0), (40.0, 0.0))];

    assert_eq!(tracer_ends(&moved_to(&track, 0.5)), [(110.0, 0.0, 120.0, 0.0), (20.0, 0.0, 30.0, 0.0)]);
}

/// Torpedoes pair with the nearest of their colour, and one that hit is gone past halfway.
#[test]
fn torpedoes_run_between_frames() {
    let mut track = track(vec![0.0, 1.0]);
    track.frames[0] = vec![torpedo((10.0, 10.0)), torpedo((10.0, 14.0)), torpedo((200.0, 200.0))];
    track.frames[1] = vec![torpedo((12.0, 14.0)), torpedo((12.0, 10.0))];
    let positions = |commands: Vec<DrawCommand>| -> Vec<(f32, f32)> {
        commands
            .iter()
            .filter_map(|command| match command {
                DrawCommand::Torpedo { pos, .. } => Some((pos.x, pos.y)),
                _ => None,
            })
            .collect()
    };

    assert_eq!(positions(moved_to(&track, 0.25)), [(10.5, 10.0), (10.5, 14.0), (200.0, 200.0)]);
    assert_eq!(positions(moved_to(&track, 0.5)), [(11.0, 10.0), (11.0, 14.0)], "the one that hit is gone");
}

/// A squadron and the circle its fighters patrol fly between frames by the squadron they belong to.
#[test]
fn planes_fly_between_frames() {
    let squadron = PlaneId::from(7u64);
    let plane = |x: f32| DrawCommand::Plane {
        plane_id: squadron,
        owner_entity_id: EntityId::from(1u32),
        pos: MinimapPos { x, y: 0.0 },
        icon_key: Default::default(),
        player_name: None,
        ship_name: None,
    };
    let patrol = |x: f32| DrawCommand::PatrolRadius {
        plane_id: squadron,
        pos: MinimapPos { x, y: 0.0 },
        radius_px: 5,
        color: [0, 0, 0],
        alpha: 1.0,
    };
    let mut track = track(vec![0.0, 2.0]);
    track.frames[0] = vec![patrol(0.0), plane(0.0)];
    track.frames[1] = vec![patrol(40.0), plane(80.0)];

    let xs: Vec<f32> = moved_to(&track, 0.5)
        .iter()
        .filter_map(|command| match command {
            DrawCommand::Plane { pos, .. } | DrawCommand::PatrolRadius { pos, .. } => Some(pos.x),
            _ => None,
        })
        .collect();
    assert_eq!(xs, [10.0, 20.0]);
}

/// Two shells flying opposite ways along one line are not taken for one shell turning round.
#[test]
fn shells_flying_opposite_ways_on_one_line_are_not_paired() {
    let mut track = track(vec![0.0, 1.0]);
    track.frames[0] = vec![tracer((0.0, 0.0), (10.0, 0.0))];
    track.frames[1] = vec![tracer((20.0, 0.0), (10.0, 0.0))];

    assert_eq!(tracer_ends(&moved_to(&track, 0.25)), [(0.0, 0.0, 10.0, 0.0)], "the first stays as it was");
    assert_eq!(tracer_ends(&moved_to(&track, 0.75)), [(20.0, 0.0, 10.0, 0.0)], "and the second is out by then");
}

/// Smoke spreads where it lies, and a capture fills while the same team keeps taking it.
#[test]
fn smoke_spreads_and_a_capture_fills_between_frames() {
    let puff = |radius: i32, alpha: f32| DrawCommand::Smoke {
        pos: MinimapPos { x: 50.0, y: 50.0 },
        radius,
        color: [200, 200, 200],
        alpha,
    };
    let point = |progress: f32| DrawCommand::CapturePoint {
        pos: MinimapPos { x: 300.0, y: 300.0 },
        radius: 30,
        color: [255, 255, 255],
        alpha: 0.3,
        label: "A".into(),
        progress,
        invader_color: Some([0, 255, 0]),
        flag_icon: None,
    };
    let mut track = track(vec![0.0, 1.0]);
    track.frames[0] = vec![point(0.2), puff(10, 0.4)];
    track.frames[1] = vec![point(0.4), puff(20, 0.8)];

    let between = moved_to(&track, 0.5);
    let progress = between.iter().find_map(|command| match command {
        DrawCommand::CapturePoint { progress, .. } => Some(*progress),
        _ => None,
    });
    let smoke = between.iter().find_map(|command| match command {
        DrawCommand::Smoke { radius, alpha, .. } => Some((*radius, *alpha)),
        _ => None,
    });
    assert!(progress.is_some_and(|progress| (progress - 0.3).abs() < 1e-6), "half filled: {progress:?}");
    assert!(smoke.is_some_and(|(radius, alpha)| radius == 15 && (alpha - 0.6).abs() < 1e-6), "half spread: {smoke:?}");
}

/// A written video frame between two baked ones has its shells part of the way along, as playback
/// draws them.
#[test]
fn an_export_flies_shells_between_the_frames_the_bake_kept() {
    let mut track = track(vec![0.0, 10.0]);
    track.frames[0] = vec![tracer((0.0, 0.0), (10.0, 0.0))];
    track.frames[1] = vec![tracer((100.0, 0.0), (110.0, 0.0))];
    let layers = ExportLayers {
        options: playback_options_hidden(),
        show_dead_ships: true,
        choices: ShipChoices::new(),
        drawn_on: Vec::new(),
    };

    let timing = ExportTiming::default();
    let frames: Vec<_> = ExportFrames::new(Arc::new(track), true, timing, layers).expect("there are frames").collect();
    let heads: Vec<f32> = frames.iter().flat_map(|frame| tracer_ends(frame)).map(|(_, _, head, _)| head).collect();

    assert_eq!(heads.len(), timing.frame_count(10.0), "the shell is in every written frame");
    assert!(heads.windows(2).all(|pair| pair[1] > pair[0]), "and flies on in each");
}

/// The game timer counts on between frames, and what happened by the next frame shows only once
/// that frame is reached.
#[test]
fn the_timer_counts_on_and_events_wait_for_their_frame() {
    let timer = |left: f32, elapsed: f32| DrawCommand::Timer {
        time_remaining: Some(TimeRemaining(left).shown_seconds()),
        elapsed: ElapsedClock(elapsed),
        remaining: Some(TimeRemaining(left)),
    };
    let mut track = track(vec![0.0, 2.0]);
    track.frames[0] = vec![timer(599.5, 10.5)];
    track.frames[1] = vec![timer(597.5, 12.5), DrawCommand::KillFeed { entries: Vec::new(), arrival: None }];

    let between = moved_to(&track, 1.75);
    let [DrawCommand::Timer { time_remaining, elapsed, remaining }] = &between[..] else {
        panic!("the timer alone, with no kill yet: {between:?}");
    };
    assert_eq!(*remaining, Some(TimeRemaining(597.75)), "counted on at game rate");
    assert_eq!(*time_remaining, Some(598), "two seconds off the countdown");
    assert_eq!(*elapsed, ElapsedClock(12.25));
}

/// A track baked as `build_frame_track` bakes one, with `budget` frames kept: a frame each
/// [`BAKE_INTERVAL`] labelled with the last packet clock before it and drawn at that clock, so a
/// gap between packets is caught up on in a burst of frames that share one clock. The battle timer
/// counts down from `left_at_start` at clock 0.
fn baked_countdown(packets: &[f32], budget: usize, left_at_start: f32) -> Track {
    let timer = |clock: f32| {
        let left = TimeRemaining(left_at_start - clock);
        DrawCommand::Timer {
            time_remaining: Some(left.shown_seconds()),
            elapsed: ElapsedClock(clock),
            remaining: Some(left),
        }
    };
    let mut sink = TrackSink::with_budget(budget);
    let mut drawn: i64 = -1;
    let mut prev = 0.0;
    for &step in packets {
        if step <= prev {
            continue;
        }
        let target = (prev / BAKE_INTERVAL) as i64;
        while drawn < target {
            drawn += 1;
            sink.push(drawn as usize, GameClock(prev), vec![timer(prev)]);
        }
        prev = step;
    }

    let clocks: Vec<f32> = sink.kept_clocks().iter().map(|clock| clock.seconds()).collect();
    let mut track = track(clocks);
    track.frames = sink.finish();
    // The replay ends at its last packet, which the kept frames can fall short of.
    track.replay_end = GameClock(packets.last().copied().unwrap_or(0.0));

    track
}

/// The large number of the battle timer in each frame `frames` writes.
fn shown_countdown(frames: ExportFrames) -> Vec<i64> {
    frames
        .map(|frame| {
            frame
                .iter()
                .find_map(|command| match command {
                    DrawCommand::Timer { time_remaining, .. } => *time_remaining,
                    _ => None,
                })
                .expect("every frame shows the timer")
        })
        .collect()
}

/// The battle timer in an export loses one second per game second, with no second shown twice or
/// left out: through the bursts of frames a bake draws at one clock after a gap in the packets,
/// and however far apart the budget left the kept frames.
#[test]
fn an_exported_countdown_loses_one_second_per_game_second() {
    // Off the whole second, so a sample on a whole game second is never on a tick.
    const LEFT_AT_START: f32 = 1200.5;

    // A packet every 0.3 s, with a 3.1 s gap every 150 of them.
    let packets: Vec<f32> = (0..2000).map(|packet| packet as f32 * 0.3 + (packet / 150) as f32 * 3.1).collect();
    let layers = || ExportLayers {
        options: playback_options_hidden(),
        show_dead_ships: true,
        choices: ShipChoices::new(),
        drawn_on: Vec::new(),
    };
    // A game second per video frame, so every frame is one second on from the last.
    let second_a_frame = ExportTiming::Speed(ExportSpeed::new(FPS as f32).expect("an export speed"));
    let twenty = ExportTiming::Speed(ExportSpeed::new(20.0).expect("an export speed"));

    // Kept frames half a second apart, then 1, 2, 4 and 8 seconds as the budget halves the track.
    for (budget, apart) in [(2000, 0.5), (1000, 1.0), (500, 2.0), (250, 4.0), (125, 8.0)] {
        let track = Arc::new(baked_countdown(&packets, budget, LEFT_AT_START));
        let mut gaps: Vec<f32> = track.clocks.windows(2).map(|pair| pair[1] - pair[0]).collect();
        gaps.sort_by(f32::total_cmp);
        let typical = gaps[gaps.len() / 2];
        assert!((typical - apart).abs() <= 0.5, "budget {budget}: kept frames are about {apart} s apart: {typical}");

        let frames = ExportFrames::new(Arc::clone(&track), true, second_a_frame, layers()).expect("there are frames");
        let shown = shown_countdown(frames);
        assert_eq!(shown.first(), Some(&1201), "budget {budget}");
        let off = shown.windows(2).position(|pair| pair[0] - pair[1] != 1);
        assert_eq!(off, None, "budget {budget}: one second lost per game second: {shown:?}");

        // Between whole seconds the number is the one the game showed at that clock.
        let frames = ExportFrames::new(Arc::clone(&track), true, twenty, layers()).expect("there are frames");
        let step = twenty.frame_step(track.export_window(true).expect("a window").seconds());
        for (index, left) in shown_countdown(frames).into_iter().enumerate() {
            let at = step * index as f32;
            assert_eq!(left, (LEFT_AT_START - at).ceil() as i64, "budget {budget}: at {at} s");
        }
    }
}

/// A row of the activity feed eases in over the video's own time: the bake drew it at real time,
/// where it settles within a few game seconds, which at an export's speed is gone in a frame.
#[test]
fn an_export_eases_feed_rows_in_at_its_own_speed() {
    let row = ActivityFeedEntry {
        clock: GameClock(5.0),
        kind: ActivityFeedKind::Chat(ChatEntry {
            clan_tag: Default::default(),
            clan_color: None,
            player_name: "me".into(),
            team_color: [0, 255, 0],
            ship_species: None,
            ship_name: None,
            message: "o7".into(),
            message_color: [255, 255, 255],
            opacity: 1.0,
            font_hint: FontHint::Primary,
        }),
        // Settled, as a real-time bake has it a game second later.
        reveal: 1.0,
        shade: RowShade::Plain,
    };
    let feed = DrawCommand::StatsActivityFeed { x: 0, y: 0, width: 100, height: 100, entries: vec![row] };
    let mut track = track(vec![0.0, 6.0, 12.0]);
    track.frames[1] = vec![feed.clone()];
    track.frames[2] = vec![feed];
    let layers = ExportLayers {
        options: RenderOptions { show_stats_panel: true, ..playback_options_hidden() },
        show_dead_ships: true,
        choices: ShipChoices::new(),
        drawn_on: Vec::new(),
    };
    let speed = ExportSpeed::new(20.0).expect("an export speed");

    let frames: Vec<_> = ExportFrames::new(Arc::new(track), true, ExportTiming::Speed(speed), layers)
        .expect("there are frames")
        .collect();
    // Twenty game seconds a second at thirty frames a second: frame 9 is game second 6.
    let reveal = frames[9].iter().find_map(|command| match command {
        DrawCommand::StatsActivityFeed { entries, .. } => entries.first().map(|entry| entry.reveal),
        _ => None,
    });
    let expected = activity_feed::reveal(1.0, speed.rate());
    assert!(expected < 1.0, "a game second on is still easing in at twenty times");
    assert!(reveal.is_some_and(|reveal| (reveal - expected).abs() < 1e-4), "{reveal:?} against {expected}");
}

/// Every baked frame's timer is read at the clock the track labels the frame with, so playback
/// and an export count it on from one base.
///
/// The bake reads a real replay against a real game install. Run with:
///
/// ```text
/// WOWS_RENDERER_TEST_REPLAY="E:\WoWs\World_of_Warships\replays\some.wowsreplay" \
/// WOWS_RENDERER_TEST_GAME_DIR="E:\WoWs\World_of_Warships" \
/// cargo test -p wows-toolkit-replay-data -- --ignored every_baked_timer_is_read_at_its_frames_clock
/// ```
#[test]
#[ignore = "needs a local game install and a replay; see the doc comment for the run command"]
fn every_baked_timer_is_read_at_its_frames_clock() {
    let replay = std::env::var("WOWS_RENDERER_TEST_REPLAY").expect("set WOWS_RENDERER_TEST_REPLAY to a replay");
    let game_dir =
        std::env::var("WOWS_RENDERER_TEST_GAME_DIR").expect("set WOWS_RENDERER_TEST_GAME_DIR to a WoWs install");

    let cache = GameDataCache::new(PathBuf::from(game_dir));
    let cancel = std::sync::atomic::AtomicBool::new(false);
    let baked = crate::minimap_preview::bake_track(
        std::path::Path::new(&replay),
        &[],
        &cache,
        &cancel,
        track_budget(wows_toolkit_services::memory::MemoryMode::Normal),
        BAKE_INTERVAL,
        playback_options(),
    )
    .expect("the replay bakes");

    let mut timers = 0;
    // Before the battle starts the world has no start to measure from, so only the battle's own
    // frames are held to it.
    let battle = baked.frames.iter().zip(&baked.clocks).filter(|(_, clock)| **clock >= baked.battle_start);
    for (commands, clock) in battle {
        for command in commands {
            let DrawCommand::Timer { elapsed, .. } = command else { continue };
            assert_eq!(*elapsed, clock.to_elapsed(baked.battle_start), "the frame labelled {clock:?}");
            timers += 1;
        }
    }
    assert!(timers > 0, "the battle timer is baked");
}

/// What is on screen is what is written: the trails asked for, and what was drawn over the
/// battle.
#[test]
fn an_export_writes_the_trails_and_what_was_drawn_over_the_battle() {
    let mut track = track(vec![0.0, 1.0, 2.0]);
    for (frame, x) in [0.0, 10.0, 20.0].into_iter().enumerate() {
        track.frames[frame] = vec![drawn_ship(1, "me", x, true)];
    }
    track.trails = recorded_trail(&[(0.0, 0.0), (1.0, 10.0), (2.0, 20.0)]);
    let track = Arc::new(track);
    let annotation = DrawCommand::Annotation {
        shape: AnnotationShape::Circle { center: MinimapPos { x: 5.0, y: 5.0 }, radius: 3.0, filled: false },
        color: [255, 0, 0, 255],
        width: 2.0,
    };
    let layers = |show_trails: bool| ExportLayers {
        options: RenderOptions { show_trails, ..playback_options_hidden() },
        show_dead_ships: true,
        choices: ShipChoices::new(),
        drawn_on: vec![annotation.clone()],
    };
    let last = |show_trails: bool| {
        ExportFrames::new(Arc::clone(&track), true, ExportTiming::default(), layers(show_trails))
            .and_then(Iterator::last)
            .expect("a last frame")
    };
    let has_trail =
        |frame: &[DrawCommand]| frame.iter().any(|command| matches!(command, DrawCommand::PositionTrail { .. }));

    let with_trails = last(true);
    assert!(has_trail(&with_trails), "the trail is written");
    assert!(with_trails.iter().any(|command| matches!(command, DrawCommand::Annotation { .. })), "and the drawing");
    assert!(!has_trail(&last(false)), "no trail while trails are off");
}

/// A codec the GPU cannot encode falls back to software rather than failing
/// the export.
#[test]
fn a_codec_the_gpu_cannot_encode_falls_back_to_software() {
    let mut status = EncoderStatus {
        gpu_adapter_name: Some("test".into()),
        gpu_error: None,
        gpu_codecs: Default::default(),
        cpu_codecs: Default::default(),
    };
    status.gpu_codecs.insert(VideoCodec::H264, CodecSupport::Supported);
    status.cpu_codecs.insert(VideoCodec::Av1, CodecSupport::Supported);
    assert!(status.supports(EncoderKind::Gpu, VideoCodec::H264));

    let settings = ExportSettings::default();
    assert!(!must_use_cpu(&settings, &status), "the GPU handles the codec it would pick");

    let asked_for_av1 = ExportSettings { codec: Some(VideoCodec::Av1), ..settings };
    assert!(must_use_cpu(&asked_for_av1, &status), "AV1 has no GPU encoder here, so it falls back");

    let asked_for_cpu = ExportSettings { prefer_cpu: true, ..settings };
    assert!(must_use_cpu(&asked_for_cpu, &status));

    // Availability is read off the codec table, not the adapter name.
    let no_gpu = EncoderStatus { gpu_codecs: Default::default(), ..status };
    assert!(!no_gpu.gpu_available());
    assert!(must_use_cpu(&settings, &no_gpu), "with no GPU there is nothing to fall back from");
}

/// The timeline shows the events the filter admits, and says which of
/// "nothing happened" and "nothing matches" it means.
#[test]
fn the_timeline_filter_decides_what_the_list_shows() {
    assert!(!BattleEvents::new().is_read(), "the second walk has not landed yet");

    let mut events = BattleEvents::from_read(seeded_events(&[10.0, 30.0, 60.0]), None, HashMap::new());
    assert!(events.is_read());
    assert_eq!(events.visible().len(), 3);

    // Every seeded event is an advantage change, so switching that kind off
    // empties the list without emptying the battle.
    let advantage = kind_index(&events.events()[0].kind);
    events.set_filter(|filter| filter.kinds[advantage] = false);
    assert!(events.visible().is_empty());
    assert!(!events.events().is_empty(), "which is 'nothing matches', not 'nothing happened'");

    events.set_filter(|filter| {
        filter.kinds = [true; KIND_COUNT];
        filter.search = "at 30".into();
    });
    assert_eq!(events.visible().len(), 1, "the search looks through what a row says");
    assert_eq!(events.rows().len(), 1, "and the list has a row for it");

    // Letters that each start a word, which a plain substring search does not find, marked
    // where they matched.
    events.set_filter(|filter| filter.search = "a30".into());
    let rows = events.rows();
    let kept: Vec<f32> = rows.iter().map(|row| row.at).collect();
    assert_eq!(kept, [30.0]);
    assert_eq!(rows[0].marks, [0..1, 3..5]);

    events.set_filter(|filter| filter.search = "t".into());
    let kept: Vec<f32> = events.visible().iter().map(|event| event.clock.seconds()).collect();
    assert_eq!(kept, [10.0, 30.0, 60.0], "a timeline keeps the order things happened in");
}

/// A support consumable's row is found by the ability it sent and by who received it.
#[test]
fn a_support_drop_is_found_by_its_ability_and_its_recipient() {
    let support = TimelineEvent {
        clock: ElapsedClock(220.0),
        kind: TimelineEventKind::SupportConsumableUsed {
            ship_name: "New Jersey".to_owned(),
            player_name: "caster".to_owned(),
            team: wowsunpack::game_types::TeamId::new(0),
            consumable_name: "Main Battery Support".to_owned(),
            target_ship_name: "Des Moines".to_owned(),
            target_player_name: "receiver".to_owned(),
        },
    };
    let mut events = BattleEvents::from_read(vec![support], None, HashMap::new());

    for search in ["Main Battery Support", "receiver", "Des Moines"] {
        events.set_filter(|filter| filter.search = search.into());
        assert_eq!(events.visible().len(), 1, "{search:?} finds the drop");
    }
}

/// Clicking a row moves playback to when it happened.
#[test]
fn clicking_a_timeline_row_seeks_to_it() {
    let mut track = track((0..200).map(|frame| frame as f32 * 0.5).collect());
    set_battle_window(&mut track, 40.0, Some(95.0));
    let mut playback = Playback::new();

    playback.go_to_elapsed(&track, 30.0);
    assert_eq!(playback.clock_label(&track), "00:30");
}

/// A playback bake carries every ship's range circles, so the viewport can
/// offer them without walking the battle again.
///
/// The bake reads a real replay against a real game install. Run with:
///
/// ```text
/// WOWS_RENDERER_TEST_REPLAY="E:\WoWs\World_of_Warships\replays\some.wowsreplay" \
/// WOWS_RENDERER_TEST_GAME_DIR="E:\WoWs\World_of_Warships" \
/// cargo test -p wows-toolkit-replay-data -- --ignored a_playback_bake_carries_every_ships_ranges
/// ```
#[test]
#[ignore = "needs a local game install and a replay; see the doc comment for the run command"]
fn a_playback_bake_carries_every_ships_ranges() {
    let replay = std::env::var("WOWS_RENDERER_TEST_REPLAY").expect("set WOWS_RENDERER_TEST_REPLAY to a replay");
    let game_dir =
        std::env::var("WOWS_RENDERER_TEST_GAME_DIR").expect("set WOWS_RENDERER_TEST_GAME_DIR to a WoWs install");

    let cache = GameDataCache::new(PathBuf::from(game_dir));
    let cancel = std::sync::atomic::AtomicBool::new(false);
    let baked = crate::minimap_preview::bake_track(
        std::path::Path::new(&replay),
        &[],
        &cache,
        &cancel,
        track_budget(wows_toolkit_services::memory::MemoryMode::Normal),
        BAKE_INTERVAL,
        playback_options(),
    )
    .expect("the replay bakes");

    let mut ships: HashSet<String> = HashSet::new();
    let mut kinds: HashSet<String> = HashSet::new();
    for commands in &baked.frames {
        for command in commands {
            if let DrawCommand::ShipConfigCircle { player_name, kind, .. } = command {
                ships.insert(player_name.to_string());
                kinds.insert(format!("{kind:?}"));
            }
        }
    }

    assert!(ships.len() > 1, "every ship's ranges are baked, not just the replay owner's: got {ships:?}");
    assert!(kinds.len() > 1, "and more than one kind of range: got {kinds:?}");
}

/// Turning one ship's ranges on draws ranges; turning the last one off stops
/// drawing them.
///
/// The global switch is what decides whether the layer is drawn at all, so
/// leaving it on with nothing selected would be a layer that shows nothing,
/// and leaving it off would ignore the ship that was asked for.
#[test]
fn asking_for_one_ships_ranges_turns_the_layer_on_and_off_with_it() {
    let mut choices = ShipChoices::new();
    let mut options = playback_options_hidden();

    assert!(!options.show_ship_config, "nothing is asked for yet");
    assert_eq!(choices.ranges_for("gapedd"), NO_RANGES);

    choices.set_ranges_for("gapedd", |filter| filter.detection = true, &mut options);
    assert!(options.show_ship_config);
    assert!(choices.ranges_for("gapedd").detection);
    assert!(!choices.ranges_for("someone_else").detection, "only the ship that was asked for");

    choices.set_ranges_for("gapedd", |filter| filter.detection = false, &mut options);
    assert!(!options.show_ship_config, "the last one off puts the layer away");
}

/// Hiding a trail is per ship, and the layer follows the last one.
#[test]
fn hiding_the_last_trail_puts_the_layer_away() {
    let mut choices = ShipChoices::new();
    let mut options = playback_options_hidden();
    // The frame carries no ship commands, so every drawn ship is hidden the
    // moment this one is.
    let drawn: Vec<String> = Vec::new();

    assert!(choices.trail_shown("gapedd"), "a ship shows its trail until it is hidden");

    choices.set_trail_shown("gapedd", true, &drawn, &mut options);
    assert!(options.show_trails, "asking for one turns trails on");

    choices.set_trail_shown("gapedd", false, &drawn, &mut options);
    assert!(!choices.trail_shown("gapedd"));
    assert!(!options.show_trails);
}

/// The per-ship filters decide whose trail and whose ranges are drawn.
#[test]
fn the_per_ship_filters_decide_whose_layers_are_drawn() {
    let mut hidden = HashSet::new();
    hidden.insert("hidden_player".to_string());
    let mut ranges = HashMap::new();
    ranges.insert("ranged_player".to_string(), ALL_RANGES);

    let trail = |name: &str| DrawCommand::PositionTrail {
        entity_id: EntityId::from(1u32),
        player_name: Some(name.into()),
        points: Vec::new(),
    };
    let circle = |name: &str| DrawCommand::ShipConfigCircle {
        entity_id: EntityId::from(1u32),
        pos: MinimapPos { x: 0.0, y: 0.0 },
        radius_px: 10.0,
        color: [0, 0, 0],
        alpha: 1.0,
        dashed: false,
        label: None,
        kind: ShipConfigCircleKind::Detection,
        player_name: name.into(),
        is_self: false,
    };

    assert!(per_ship_allows(&trail("shown_player"), &hidden, &ranges));
    assert!(!per_ship_allows(&trail("hidden_player"), &hidden, &ranges));
    assert!(per_ship_allows(&circle("ranged_player"), &hidden, &ranges));
    assert!(!per_ship_allows(&circle("unranged_player"), &hidden, &ranges), "a ship nobody asked for");
}

/// The advantage hover reads the breakdown out of the frame on screen.
///
/// The label is drawn into the frame by the renderer, so there is nothing to
/// hover that knows what it says; this reads the command behind it.
#[test]
fn the_advantage_hover_reads_the_frames_own_breakdown() {
    assert!(advantage_hover(&[]).is_none(), "a frame with no advantage has nothing to say");

    let breakdown = AdvantageBreakdown {
        score_projection: (6.0, 2.0),
        total: (6.0, 2.0),
        hp_data_reliable: false,
        ..Default::default()
    };
    let commands =
        vec![DrawCommand::TeamAdvantage { level: Some(AdvantageLevel::Weak), color: [255, 255, 255], breakdown }];

    let lines = advantage_hover(&commands).expect("the frame carries an advantage");
    assert!(lines.iter().any(|line| line.contains("+4.0")), "the difference is shown: {lines:?}");
    assert!(lines.iter().any(|line| line.contains("incomplete")), "and that the HP data was not reliable: {lines:?}");
}

/// A map point projects to where the pointer that named it was, so a peer's
/// cursor lands where they are pointing.
///
/// This is the inverse of the picking projection; the two have to agree or a
/// shared pointer drifts from what it is over.
#[test]
fn a_map_point_and_a_pointer_position_agree_both_ways() {
    let mut view = painted();

    for zoom in [1.0_f32, 3.5] {
        view.set_view(MapViewport::new(zoom, (40.0, 90.0)));

        let at = WindowPoint { x: 300.0, y: 200.0 + DEFAULT_MAP_ORIGIN.1 };
        let on_map = view.map_point(at, DEFAULT_MAP_ORIGIN).expect("the pointer is over the map");
        let back = view.element_point(on_map, DEFAULT_MAP_ORIGIN).expect("and the map point is on screen");

        assert!((back.x - at.x).abs() < 0.5, "x at zoom {zoom}");
        assert!((back.y - at.y).abs() < 0.5, "y at zoom {zoom}");
    }
}

/// A map point the viewport is not showing has nowhere to be drawn.
#[test]
fn a_point_outside_the_view_is_not_placed() {
    let mut view = painted();
    assert!(view.element_point((10.0, 10.0), DEFAULT_MAP_ORIGIN).is_some(), "the whole map shows its corner");

    // Zoomed into the far corner, the near one is off screen.
    view.set_view(MapViewport::new(4.0, (2304.0, 2304.0)));
    assert!(view.element_point((10.0, 10.0), DEFAULT_MAP_ORIGIN).is_none());
}

/// A frame is drawn at the screen pixels its element covers, and a pointer
/// still names the same map point however many pixels that is.
#[test]
fn a_frame_is_drawn_at_the_pixels_its_element_covers() {
    let mut view = painted();
    view.set_view(MapViewport::new(2.0, (40.0, 90.0)));
    let at = WindowPoint { x: 300.0, y: 200.0 + DEFAULT_MAP_ORIGIN.1 };
    let on_map = view.map_point(at, DEFAULT_MAP_ORIGIN);
    assert_eq!(view.render_scale(), RenderScale::ONE, "the canvas's own size fills its own size");

    // The element twice the canvas's size, on a screen of one and a quarter
    // pixels to the logical pixel, and the pointer at the same place in it.
    let (width, height) = (MINIMAP_SIZE as f32 * 2.0, CANVAS_HEIGHT as f32 * 2.0);
    view.set_placement(Some(Placement {
        bounds: ElementBounds { origin: WindowPoint { x: 0.0, y: 0.0 }, width, height, density: PixelDensity(1.25) },
        frame: FrameSize { width: MINIMAP_SIZE, height: CANVAS_HEIGHT },
    }));

    assert_eq!(view.render_scale(), RenderScale::new(2.5).expect("a drawable scale"), "the screen pixels it covers");
    assert_eq!(view.map_point(WindowPoint { x: at.x * 2.0, y: at.y * 2.0 }, DEFAULT_MAP_ORIGIN), on_map);
}

/// Right-clicking a ship picks it at any zoom.
///
/// A pointer position and a ship's position have to be compared in the same
/// space. Picking used to compare a drawn-layer point against a map-space
/// one, so it only agreed at zoom 1 and picked the wrong ship, or none, as
/// soon as the reader zoomed in.
#[test]
fn a_ship_is_picked_at_any_zoom() {
    let mut view = painted();
    let on_map = MinimapPos { x: 300.0, y: 400.0 };
    let commands = vec![DrawCommand::Ship {
        entity_id: EntityId::from(7u32),
        pos: on_map,
        yaw: 0.0,
        species: None,
        color: None,
        visibility: ShipVisibility::Visible,
        opacity: 1.0,
        is_self: false,
        player_name: Some("gapedd".into()),
        ship_name: None,
        is_detected_teammate: false,
        is_disconnected: false,
        name_color: None,
    }];

    for zoom in [1.0_f32, 2.0, 5.0] {
        view.set_view(MapViewport::new(zoom, (200.0, 300.0)));
        let Some(at) = window_point(&view, (on_map.x, on_map.y)) else { continue };
        let picked = view
            .map_point(at, DEFAULT_MAP_ORIGIN)
            .and_then(|map| ship_at(&commands, map))
            .map(|ship| ShipMenu::open(ship, at));

        assert_eq!(picked.map(|menu| menu.player_name).as_deref(), Some("gapedd"), "at zoom {zoom}");
    }
}

/// Playing advances through the track and stops at the end rather than
/// running past it, and the clock reads the game time of where it got to.
#[test]
fn playing_walks_the_track_and_stops_at_its_end() {
    let track = track(vec![0.0, 30.0, 61.0]);
    let mut playback = Playback::new();

    assert_eq!(playback.clock_label(&track), "00:00", "it opens at the start of the battle");
    playback.toggle_playing(&track);
    assert!(playback.is_playing());

    // Three seconds of game time a tick at 30x: the second frame after ten ticks, and the end of
    // the track eleven after that, with the transport stopped there rather than run past it.
    playback.set_speed(30.0);
    let ticks = |playback: &mut Playback, count: usize| -> Vec<Tick> {
        (0..count).map(|_| playback.advance(&track, Duration::from_millis(100))).collect()
    };
    assert!(ticks(&mut playback, 9).iter().all(|tick| *tick == Tick::Moved), "between the first two frames");
    assert_eq!(ticks(&mut playback, 1), [Tick::Advanced], "the second frame is reached at 30s");
    let rest = ticks(&mut playback, 11);
    assert_eq!(rest.last(), Some(&Tick::Finished), "the last frame is reached at 61s: {rest:?}");
    assert!(rest[..10].iter().all(|tick| *tick == Tick::Moved), "and nothing before it: {rest:?}");

    assert_eq!(playback.at(), FrameIndex::new(2), "playback reached the last frame");
    assert!(!playback.is_playing(), "and stopped there rather than running past it");
    assert_eq!(playback.clock_label(&track), "01:01");
    assert_eq!(playback.advance(&track, Duration::from_millis(100)), Tick::Idle, "a stopped transport does not move");
}

/// A viewport with nothing baked yet has no frames to walk, and the transport
/// must not divide by their count.
#[test]
fn an_empty_track_has_nowhere_to_play_to() {
    let track = track(Vec::new());
    let mut playback = Playback::new();

    assert_eq!(playback.clock_label(&track), "00:00");
    playback.toggle_playing(&track);
    playback.go_to(&track, FrameIndex::new(5));
    assert_eq!(playback.at(), FrameIndex::FIRST, "there is nowhere to seek to");
}

/// A roster icon reads what the frame drew, looked up through the region the
/// target recorded as it drew it.
#[test]
fn a_roster_icon_reads_what_the_frame_drew() {
    let view = painted();
    let entity_id = EntityId::from(7u32);
    let consumable = |name: &str| RosterConsumable {
        icon_key: format!("PCY_{name}").into(),
        display_name: name.into(),
        description: Default::default(),
        total_charges: ChargeCount::Finite(3),
        charges_used: 0,
        work_time_secs: 0.0,
        reload_time_secs: 0.0,
        active_remaining_secs: None,
        availability: ConsumableAvailability::Ready,
        activated_at: None,
    };
    let commands = vec![DrawCommand::TeamRoster {
        side: RosterSide::Friendly,
        x: 0,
        y: 0,
        width: 200,
        height: 400,
        rows: vec![RosterRow {
            entity_id,
            team_id: 0,
            player_name: "gapedd".into(),
            clan_tag: None,
            clan_color: None,
            ship_name: "Smaland".into(),
            ship_param_id: None,
            class_icon_key: None,
            species: None,
            hp: Some(HitPoints { current: 100.0, max: 100.0, healable: 0.0, healable_per_charge: 0.0 }),
            heal_availability: ConsumableAvailability::Unavailable,
            is_dead: false,
            is_self: false,
            is_spotted: false,
            is_disconnected: false,
            kills: 0,
            damage_dealt: 0.0,
            seconds_since_damage: None,
            consumables: vec![consumable("Damage Control"), consumable("Repair Party")],
            badges: Vec::new(),
            health: None,
            place: None,
            sunk_at: None,
            badge_fades: Vec::new(),
            ending_badges: Vec::new(),
        }],
    }];
    // The frame is laid out at its own size, so a canvas pixel is a window
    // pixel. The row's own region comes first, as the renderer records it,
    // and covers both icons.
    let regions = vec![
        DrawnRegion { rect: [0.0, 0.0, 200.0, 40.0], kind: RegionKind::RosterRow { entity_id } },
        DrawnRegion { rect: [10.0, 10.0, 20.0, 20.0], kind: RegionKind::RosterConsumable { entity_id, index: 0 } },
        DrawnRegion { rect: [40.0, 10.0, 20.0, 20.0], kind: RegionKind::RosterConsumable { entity_id, index: 1 } },
    ];
    let reading = |x: f32, y: f32| {
        let at = view.canvas_point(WindowPoint { x, y }).expect("the frame was painted");
        consumable_at(&regions, &commands, at)
    };

    let first = reading(15.0, 15.0).expect("the pointer is on the first icon");
    assert_eq!(first.lines.name, "Damage Control");
    assert_eq!(first.player, "gapedd", "and it says whose it is");

    let second = reading(45.0, 15.0).expect("and on the second");
    assert_eq!(second.lines.name, "Repair Party", "the index picks the icon, not the row");

    assert!(reading(32.0, 15.0).is_none(), "between two icons is neither");
    assert!(reading(400.0, 400.0).is_none(), "and the map is not a roster");
}

#[test]
fn submarine_layers_have_independent_display_switches() {
    let entity_id = EntityId::from(7u32);
    let pos = MinimapPos { x: 100.0, y: 100.0 };
    let surveillance =
        DrawCommand::SubmarineSurveillanceRadius { entity_id, pos, radius_px: 30, color: [80, 210, 255], alpha: 0.15 };
    let status =
        DrawCommand::SubmarineStatus { entity_id, pos, battery: None, depth: Meters::new(30.0), has_hp_bar: true };
    let consumable = DrawCommand::ConsumableRadius { entity_id, pos, radius_px: 20, color: [0, 255, 0], alpha: 0.15 };
    let mut options = playback_options();
    let mut dead = true;

    (toggle("renderer-opt-submarine-surveillance").write)(&mut options, &mut dead, false);
    assert!(!should_draw_command(&surveillance, &options, dead));
    assert!(should_draw_command(&status, &options, dead));
    assert!(should_draw_command(&consumable, &options, dead));

    (toggle("renderer-opt-submarine-status").write)(&mut options, &mut dead, false);
    assert!(!should_draw_command(&status, &options, dead));
    assert!(should_draw_command(&consumable, &options, dead));
}

/// A sonar mark counts down on the game clock between baked frames, even on
/// a ship that stays put, and is gone once it runs out.
#[test]
fn a_ping_mark_counts_down_between_frames() {
    let mut track = track(vec![10.0, 12.0]);
    let mark = DrawCommand::PingedShip {
        entity_id: EntityId::from(1u32),
        owner_id: EntityId::from(2u32),
        pos: MinimapPos { x: 100.0, y: 100.0 },
        yaw: 0.0,
        source_bearing: 0.0,
        ring: 0,
        hits: 1,
        remaining: Seconds::new(1.5),
        lifetime: Seconds::new(25.0),
        age: Seconds::new(0.0),
        color: [255, 0, 0],
        fade: wows_minimap_renderer::transition::Fade::SETTLED,
    };
    track.frames[0] = vec![mark];
    let remaining_at = |clock: f32| {
        moved_to(&track, clock).iter().find_map(|command| match command {
            DrawCommand::PingedShip { remaining, .. } => Some(remaining.value()),
            _ => None,
        })
    };

    assert_eq!(remaining_at(10.0), Some(1.5));
    assert!(remaining_at(11.0).is_some_and(|left| (left - 0.5).abs() < 1e-4));
    assert_eq!(remaining_at(11.6), None, "the mark ran out before the next frame");
}

fn roster_row(entity_id: EntityId) -> RosterRow {
    RosterRow {
        entity_id,
        team_id: 0,
        player_name: "gapedd".into(),
        clan_tag: None,
        clan_color: None,
        ship_name: "Des Moines".into(),
        ship_param_id: None,
        class_icon_key: None,
        species: None,
        hp: None,
        heal_availability: ConsumableAvailability::Unavailable,
        is_dead: false,
        is_self: false,
        is_spotted: false,
        is_disconnected: false,
        kills: 0,
        damage_dealt: 0.0,
        seconds_since_damage: None,
        consumables: Vec::new(),
        badges: Vec::new(),
        health: None,
        place: None,
        sunk_at: None,
        badge_fades: Vec::new(),
        ending_badges: Vec::new(),
    }
}

fn support_buff(caster: u32, remaining: Option<f32>) -> SupportBuff {
    SupportBuff {
        caster_id: EntityId::from(caster),
        icon_key: format!("PCY08{caster}").into(),
        name: format!("Support {caster}").into(),
        description: format!("Description {caster}").into(),
        caster_ship: format!("Ship {caster}").into(),
        caster_player: format!("player{caster}").into(),
        color: [255, 255, 255],
        remaining: remaining.map(Seconds::new),
    }
}

/// A support badge on a roster row wins over the row it sits in, and the
/// hover lists every support on the ship, soonest-ending first, whatever
/// order the row shows them in.
#[test]
fn a_support_badge_hover_lists_the_ships_supports() {
    let entity_id = EntityId::from(7u32);
    let mut row = roster_row(entity_id);
    row.badges = vec![
        RosterBadge::Support(support_buff(1, None)),
        RosterBadge::Support(support_buff(2, Some(40.0))),
        RosterBadge::Support(support_buff(3, Some(12.4))),
    ];
    let commands = vec![DrawCommand::TeamRoster {
        side: RosterSide::Friendly,
        x: 0,
        y: 0,
        width: 200,
        height: 400,
        rows: vec![row],
    }];
    let regions = vec![
        DrawnRegion { rect: [0.0, 0.0, 200.0, 40.0], kind: RegionKind::RosterRow { entity_id } },
        DrawnRegion { rect: [60.0, 20.0, 30.0, 12.0], kind: RegionKind::RosterSupport { entity_id } },
    ];

    assert_eq!(support_badge_at(&regions, (65.0, 25.0)), Some(entity_id), "the badge, not the row");
    assert_eq!(roster_row_at(&regions, (65.0, 25.0)).map(|row| row.entity_id), Some(entity_id), "the row still has it");
    assert_eq!(support_badge_at(&regions, (10.0, 10.0)), None, "the rest of the row is no badge");

    let readings = ship_supports(&commands, entity_id);
    let names: Vec<&str> = readings.iter().map(|reading| reading.name.as_str()).collect();
    assert_eq!(names, ["Support 3", "Support 2", "Support 1"]);
    assert_eq!(readings[0].description, "Description 3");
    assert!(readings[0].from.contains("Ship 3") && readings[0].from.contains("player3"), "{}", readings[0].from);
    assert!(readings[0].remaining.contains("12"), "{}", readings[0].remaining);
}

/// With the rosters off, a map badge's hover reads the supports the badge
/// itself carries.
#[test]
fn a_map_badge_hover_reads_the_badge_without_rosters() {
    let entity_id = EntityId::from(7u32);
    let commands = vec![DrawCommand::SupportBadge {
        entity_id,
        pos: MinimapPos { x: 100.0, y: 100.0 },
        support: Arc::new(support_buff(2, Some(5.0))),
        phase: SupportPhase::Timed { remaining: Seconds::new(5.0), duration: Seconds::new(50.0) },
        active: vec![support_buff(2, Some(5.0)), support_buff(1, Some(30.0))],
        fade: wows_minimap_renderer::transition::Fade::SETTLED,
    }];

    let names: Vec<String> = ship_supports(&commands, entity_id).into_iter().map(|reading| reading.name).collect();

    assert_eq!(names, ["Support 2", "Support 1"]);
    assert!(ship_supports(&commands, EntityId::from(8u32)).is_empty(), "another ship has none");
}

/// A support badge follows its ship between baked frames and counts its
/// buff down on the game clock, held at zero while the baked frame still has
/// the badge.
#[test]
fn a_support_badge_follows_its_ship_and_counts_down() {
    let mut track = track(vec![10.0, 12.0]);
    let badge = |x: f32| DrawCommand::SupportBadge {
        entity_id: EntityId::from(7u32),
        pos: MinimapPos { x, y: 0.0 },
        support: Arc::new(support_buff(9, Some(1.5))),
        phase: SupportPhase::Timed { remaining: Seconds::new(1.5), duration: Seconds::new(50.0) },
        active: vec![support_buff(9, Some(1.5))],
        fade: wows_minimap_renderer::transition::Fade::SETTLED,
    };
    track.frames[0] = vec![drawn_ship(7, "seven", 10.0, false), badge(10.0)];
    track.frames[1] = vec![drawn_ship(7, "seven", 30.0, false), badge(30.0)];
    let badge_at = |clock: f32| {
        moved_to(&track, clock).iter().find_map(|command| match command {
            DrawCommand::SupportBadge { pos, phase: SupportPhase::Timed { remaining, .. }, .. } => {
                Some((pos.x, remaining.value()))
            }
            _ => None,
        })
    };

    let (x, remaining) = badge_at(11.0).expect("the buff has half a second left");
    assert!((x - 20.0).abs() < 1e-4, "halfway along with its ship: {x}");
    assert!((remaining - 0.5).abs() < 1e-4);
    assert_eq!(badge_at(11.6).map(|(_, remaining)| remaining), Some(0.0), "the server has not taken the buff off");
}

/// What a hover over a support reads, on the map badge and on the roster
/// row, counts down between baked frames with the badge's arc.
#[test]
fn support_times_count_down_between_frames() {
    let entity_id = EntityId::from(7u32);
    let mut track = track(vec![10.0, 12.0]);
    let mut row = roster_row(entity_id);
    row.badges = vec![RosterBadge::Support(support_buff(1, Some(20.0))), RosterBadge::Support(support_buff(2, None))];
    let roster =
        DrawCommand::TeamRoster { side: RosterSide::Friendly, x: 0, y: 0, width: 200, height: 400, rows: vec![row] };
    let badge = DrawCommand::SupportBadge {
        entity_id,
        pos: MinimapPos { x: 10.0, y: 0.0 },
        support: Arc::new(support_buff(1, Some(20.0))),
        phase: SupportPhase::Timed { remaining: Seconds::new(20.0), duration: Seconds::new(50.0) },
        active: vec![support_buff(1, Some(20.0)), support_buff(2, None)],
        fade: wows_minimap_renderer::transition::Fade::SETTLED,
    };
    track.frames[0] = vec![drawn_ship(7, "seven", 10.0, false), badge, roster];
    let moved = moved_to(&track, 11.5);

    let left = |supports: Vec<&SupportBuff>| -> Vec<Option<f32>> {
        supports.into_iter().map(|support| support.remaining.map(|left| left.value())).collect()
    };
    let on_map = moved.iter().find_map(|command| match command {
        DrawCommand::SupportBadge { support, active, .. } => {
            Some(left(std::iter::once(&**support).chain(active).collect()))
        }
        _ => None,
    });
    let on_roster = moved.iter().find_map(|command| match command {
        DrawCommand::TeamRoster { rows, .. } => Some(left(
            rows[0]
                .badges
                .iter()
                .filter_map(|badge| match badge {
                    RosterBadge::Support(support) => Some(support),
                    RosterBadge::PingMark { .. } => None,
                })
                .collect(),
        )),
        _ => None,
    });

    assert_eq!(on_map, Some(vec![Some(18.5), Some(18.5), None]), "the shown one and the list, no limit left alone");
    assert_eq!(on_roster, Some(vec![Some(18.5), None]));
    let names: Vec<String> = ship_supports(&moved, entity_id).into_iter().map(|reading| reading.remaining).collect();
    assert!(names[0].contains("18"), "the hover reads the moved time: {names:?}");
}

/// A running consumable's time left counts down between baked frames, and one that runs out goes
/// on to its reload, or is ready again when none follows, as the next baked frame would read it.
#[test]
fn running_consumables_count_down_between_frames() {
    let entity_id = EntityId::from(7u32);
    let mut track = track(vec![10.0, 12.0]);
    let consumable = |active: Option<f32>, reload: f32| RosterConsumable {
        icon_key: "PCY_heal".into(),
        display_name: "Repair Party".into(),
        description: Default::default(),
        total_charges: ChargeCount::Finite(3),
        charges_used: 1,
        work_time_secs: 20.0,
        reload_time_secs: reload,
        active_remaining_secs: active,
        availability: if active.is_some() { ConsumableAvailability::Active } else { ConsumableAvailability::Ready },
        activated_at: None,
    };
    let mut row = roster_row(entity_id);
    row.consumables = vec![
        consumable(Some(5.0), 60.0),
        consumable(Some(0.5), 60.0),
        consumable(Some(0.5), 0.0),
        consumable(None, 60.0),
    ];
    track.frames[0] = vec![DrawCommand::TeamRoster {
        side: RosterSide::Friendly,
        x: 0,
        y: 0,
        width: 200,
        height: 400,
        rows: vec![row],
    }];

    let moved = moved_to(&track, 11.0);

    let slots: Vec<(Option<f32>, ConsumableAvailability)> = moved
        .iter()
        .find_map(|command| match command {
            DrawCommand::TeamRoster { rows, .. } => {
                Some(rows[0].consumables.iter().map(|slot| (slot.active_remaining_secs, slot.availability)).collect())
            }
            _ => None,
        })
        .expect("the roster is drawn");
    assert_eq!(
        slots,
        [
            (Some(4.0), ConsumableAvailability::Active),
            (None, ConsumableAvailability::Unavailable),
            (None, ConsumableAvailability::Ready),
            (None, ConsumableAvailability::Ready),
        ]
    );
    let labels: Vec<Option<String>> = ship_consumables(&moved, entity_id)
        .expect("the ship has a roster row")
        .into_iter()
        .map(|slot| slot.label)
        .collect();
    assert_eq!(labels[0].as_deref(), Some("4s"), "the card reads the moved time");
}

/// A support delivery's line keeps one end on the caster and the other on the
/// ship it goes to, each moving on its own between frames.
#[test]
fn a_support_delivery_line_follows_both_ends() {
    let mut track = track(vec![10.0, 12.0]);
    let delivery = |from: MinimapPos, to: MinimapPos| DrawCommand::SupportDelivery {
        caster_id: EntityId::from(9u32),
        target_id: EntityId::from(7u32),
        from,
        to,
        color: [255, 255, 255],
    };
    track.frames[0] = vec![delivery(MinimapPos { x: 0.0, y: 0.0 }, MinimapPos { x: 100.0, y: 0.0 })];
    track.frames[1] = vec![delivery(MinimapPos { x: 40.0, y: 10.0 }, MinimapPos { x: 100.0, y: 20.0 })];

    let ends = moved_to(&track, 11.0).iter().find_map(|command| match command {
        DrawCommand::SupportDelivery { from, to, .. } => Some((from.x, from.y, to.x, to.y)),
        _ => None,
    });

    assert_eq!(ends, Some((20.0, 5.0, 100.0, 10.0)));
}

/// Ship `entity` aiming from `from` at `to`, at ship `target` drawn at `target_at`.
fn ship_aim(entity: u32, from: (f32, f32), to: (f32, f32), target: Option<(u32, (f32, f32))>) -> DrawCommand {
    DrawCommand::ShipAim {
        entity_id: EntityId::from(entity),
        from: MinimapPos { x: from.0, y: from.1 },
        to: MinimapPos { x: to.0, y: to.1 },
        color: [255, 255, 255],
        weapon: AimWeapon::MainBattery,
        locked: false,
        distance: Meters::from(9000.0),
        target: target.map(|(target, at)| AimTarget {
            entity_id: EntityId::from(target),
            pos: MinimapPos { x: at.0, y: at.1 },
            certainty: TargetCertainty::Estimated,
        }),
    }
}

/// Where a moved aim line starts and ends, and where its target ring is.
#[derive(Debug, PartialEq)]
struct AimEnds {
    from: (f32, f32),
    to: (f32, f32),
    ring: Option<(f32, f32)>,
}

fn aim_ends(commands: &[DrawCommand]) -> Option<AimEnds> {
    commands.iter().find_map(|command| match command {
        DrawCommand::ShipAim { from, to, target, .. } => Some(AimEnds {
            from: (from.x, from.y),
            to: (to.x, to.y),
            ring: target.map(|target| (target.pos.x, target.pos.y)),
        }),
        _ => None,
    })
}

/// Between two frames an aim line starts at its ship, its aim point swings toward where the
/// next frame aims, and the ring stays on the target as that ship sails.
#[test]
fn an_aim_line_follows_its_ship_its_aim_and_its_target() {
    let mut track = track(vec![10.0, 12.0]);
    track.frames[0] = vec![
        drawn_ship(1, "shooter", 0.0, false),
        drawn_ship(2, "target", 200.0, false),
        ship_aim(1, (0.0, 0.0), (190.0, 40.0), Some((2, (200.0, 0.0)))),
    ];
    track.frames[1] = vec![
        drawn_ship(1, "shooter", 100.0, false),
        drawn_ship(2, "target", 300.0, false),
        ship_aim(1, (100.0, 0.0), (310.0, 60.0), Some((2, (300.0, 0.0)))),
    ];

    let ends = AimEnds { from: (50.0, 0.0), to: (250.0, 50.0), ring: Some((250.0, 0.0)) };
    assert_eq!(aim_ends(&moved_to(&track, 11.0)), Some(ends));
}

/// With no aim in the next frame the aim point keeps its place off the ship, and the ring
/// follows its ship all the same.
#[test]
fn an_aim_the_next_frame_drops_rides_with_its_ship() {
    let mut track = track(vec![10.0, 12.0]);
    track.frames[0] = vec![
        drawn_ship(1, "shooter", 0.0, false),
        drawn_ship(2, "target", 200.0, false),
        ship_aim(1, (0.0, 0.0), (190.0, 40.0), Some((2, (200.0, 0.0)))),
    ];
    track.frames[1] = vec![drawn_ship(1, "shooter", 100.0, false), drawn_ship(2, "target", 240.0, false)];

    let ends = AimEnds { from: (50.0, 0.0), to: (240.0, 40.0), ring: Some((220.0, 0.0)) };
    assert_eq!(aim_ends(&moved_to(&track, 11.0)), Some(ends));
}

/// A viewport's bake carries every ship's aim for a hover to show; the hover preview's track, like
/// a video or CLI render, carries none.
#[test]
fn a_viewport_bake_carries_ship_aims_and_a_preview_bake_does_not() {
    assert!(playback_options().bake_ship_aim);
    assert!(playback_options_hidden().bake_ship_aim, "the options a viewport opens with keep them");
    assert!(!wows_minimap_renderer::frame_track::bake_options().bake_ship_aim);
    assert!(!RenderOptions::default().bake_ship_aim);
}

/// Every ship's aim is baked, but no layer switch draws it: only a viewer pointing at a ship
/// adds its aim back.
#[test]
fn a_baked_aim_is_not_drawn_by_the_layers() {
    let mut track = track(vec![10.0, 12.0]);
    track.frames[0] = vec![drawn_ship(1, "shooter", 0.0, false), ship_aim(1, (0.0, 0.0), (190.0, 40.0), None)];
    let options = playback_options();

    let shown = drawn_at(&track, FrameIndex::FIRST, &options, true, &ShipChoices::new(), Vec::new())
        .expect("the first frame is drawn");

    assert!(aim_ends(&shown).is_none(), "no aim line without a focused ship");
    assert!(shown.iter().any(|command| matches!(command, DrawCommand::Ship { .. })));
}

/// The rosters and the stats panel compete for the same gutters, so turning
/// one on clears the other.
#[test]
fn the_rosters_and_the_stats_panel_do_not_share_the_gutters() {
    let rosters = toggle("renderer-opt-team-rosters");
    let stats = toggle("renderer-opt-stats-panel");
    let mut options = RenderOptions { show_stats_panel: true, ..playback_options() };
    let mut dead = true;

    (rosters.write)(&mut options, &mut dead, true);
    assert!(options.show_team_rosters);
    assert!(!options.show_stats_panel, "the stats panel gives the gutter up");

    (rosters.write)(&mut options, &mut dead, false);
    assert!(!options.show_team_rosters);
    assert!(!options.show_stats_panel, "and turning the rosters off does not bring it back");

    (rosters.write)(&mut options, &mut dead, true);
    (stats.write)(&mut options, &mut dead, true);
    assert!(options.show_stats_panel);
    assert!(!options.show_team_rosters, "the rosters give the gutter up to the stats panel");
}

/// Turning the rosters or the stats panel on is a wider canvas rather than
/// another layer, so the layout has to follow the switch.
#[test]
fn the_canvas_follows_the_gutter_layer_that_is_on() {
    let plain = playback_options_hidden();
    assert_eq!(crate::minimap_preview::layout_for(&plain), SidePanelLayout::None);

    let rosters = RenderOptions { show_team_rosters: true, ..plain.clone() };
    assert_eq!(crate::minimap_preview::layout_for(&rosters), SidePanelLayout::TeamRosters);

    let stats = RenderOptions { show_stats_panel: true, ..plain };
    assert_eq!(crate::minimap_preview::layout_for(&stats), SidePanelLayout::StatsPanel);
}

/// While a wider canvas is built, a frame is drawn on the canvas there is, with the gutter layers
/// it has no room for left off.
#[test]
fn the_options_drawn_fit_the_canvas_there_is() {
    use crate::replay_render::raster::fit_to_canvas;
    use std::borrow::Cow;

    let plain = playback_options_hidden();
    let rosters = RenderOptions { show_team_rosters: true, ..plain.clone() };

    assert!(matches!(fit_to_canvas(&rosters, SidePanelLayout::TeamRosters), Cow::Borrowed(_)), "it fits already");
    let on_bare_map = fit_to_canvas(&rosters, SidePanelLayout::None);
    assert_eq!(crate::minimap_preview::layout_for(&on_bare_map), SidePanelLayout::None);
    let stats = RenderOptions { show_stats_panel: true, ..rosters.clone() };
    assert_eq!(
        crate::minimap_preview::layout_for(&fit_to_canvas(&stats, SidePanelLayout::StatsPanel)),
        SidePanelLayout::StatsPanel
    );
    assert_eq!(
        crate::minimap_preview::layout_for(&fit_to_canvas(&plain, SidePanelLayout::TeamRosters)),
        SidePanelLayout::TeamRosters
    );

    let requested_stats = RenderOptions { show_team_rosters: false, ..stats };
    let on_rosters = fit_to_canvas(&requested_stats, SidePanelLayout::TeamRosters);
    assert!(!on_rosters.show_stats_panel, "only the available panel should be selected");
}

/// A playback bake carries the rosters and the stats panel, or their switches
/// would have nothing to show.
#[test]
fn a_playback_bake_carries_the_rosters_and_the_stats_panel() {
    assert!(playback_options().show_team_rosters);
    assert!(playback_options().show_stats_panel);
    assert!(!playback_options_hidden().show_team_rosters, "but a viewport opens without them");
    assert!(!playback_options_hidden().show_stats_panel);
}

/// Both panels are baked into every frame, and the switches decide which one
/// reaches it: the stats panel's commands, and the kill feed and chat it
/// replaces, follow whether the panel is drawn rather than whether it is baked.
#[test]
fn the_stats_panel_switch_decides_what_reaches_the_frame() {
    let mut track = track(vec![0.0]);
    track.frames[0] = vec![
        DrawCommand::StatsPanel { x: 768, width: 250 },
        DrawCommand::KillFeed { entries: Vec::new(), arrival: None },
        DrawCommand::TeamRoster { side: RosterSide::Friendly, x: 0, y: 0, width: 200, height: 400, rows: Vec::new() },
    ];
    let kinds = |options: &RenderOptions| -> Vec<&'static str> {
        drawn_at(&track, FrameIndex::FIRST, options, true, &ShipChoices::new(), Vec::new())
            .expect("the frame is in the track")
            .iter()
            .map(|command| match command {
                DrawCommand::StatsPanel { .. } => "stats",
                DrawCommand::KillFeed { .. } => "kills",
                DrawCommand::TeamRoster { .. } => "rosters",
                _ => "other",
            })
            .collect()
    };
    let mut options = playback_options_hidden();
    let mut dead = true;

    assert_eq!(kinds(&options), ["kills"], "neither panel is drawn when a viewport opens");

    (toggle("renderer-opt-stats-panel").write)(&mut options, &mut dead, true);
    assert_eq!(kinds(&options), ["stats"], "the panel replaces the kill feed");

    (toggle("renderer-opt-team-rosters").write)(&mut options, &mut dead, true);
    assert_eq!(kinds(&options), ["kills", "rosters"], "the rosters take the gutter and the kill feed returns");
}

/// What a session has drawn reaches the frame, over the battle rather than
/// filtered with it.
#[test]
fn what_a_session_has_drawn_is_put_on_the_frame() {
    let (state, link, _sent) = session();
    state.lock().current_annotation_sync = Some(AnnotationSyncState {
        annotations: vec![Annotation::Circle {
            center: [400.0, 300.0],
            radius: 40.0,
            color: [255, 0, 0, 255],
            width: 2.0,
            filled: false,
        }],
        ..Default::default()
    });
    let track = track(vec![0.0, 30.0]);
    let annotator = Annotator::new();

    let placed = resolve_placed_ships(&link.annotations(), &track, &GameDataCache::without_install());
    let drawn = annotator.overlay_commands(&link, Some(track.space_size), Some(&placed));
    assert_eq!(drawn.len(), 1, "the circle became one command");

    // No display option hides what a reader drew deliberately.
    let hidden = playback_options_hidden();
    assert!(should_draw_command(&drawn[0], &hidden, false), "and nothing filters it out");
    let shown = drawn_at(&track, FrameIndex::FIRST, &hidden, false, &ShipChoices::new(), drawn);
    assert_eq!(shown.map(|shown| shown.len()), Some(1), "so it reaches the frame");
}

/// A measurement reaches the frame with its distance read off in kilometres on the battle's own
/// map.
#[test]
fn a_measurement_reaches_the_frame_with_its_distance() {
    let link = CollabLink::default();
    let track = track(vec![0.0, 30.0]);
    let across = wt_collab_client::geometry::km_to_minimap_distance(2.5, track.space_size);
    link.add_annotation(Annotation::Measurement {
        start: [100.0, 300.0],
        end: [100.0 + across, 300.0],
        color: [255; 4],
        width: 2.0,
    });

    let placed = resolve_placed_ships(&link.annotations(), &track, &GameDataCache::without_install());
    let drawn = Annotator::new().overlay_commands(&link, Some(track.space_size), Some(&placed));
    let figures: Vec<&str> = drawn
        .iter()
        .filter_map(|command| match command {
            DrawCommand::Annotation { shape: AnnotationShape::Label { text, .. }, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(figures, ["2", "2.5 km"]);
}

/// A picked shape gets a wider, hollow halo in another ink to draw under it on screen. The halo
/// stays out of what an export draws, and goes with the pick.
#[test]
fn a_picked_shape_is_drawn_with_a_halo() {
    let link = CollabLink::default();
    let track = track(vec![0.0, 30.0]);
    let ink = [230, 50, 50, 255];
    link.add_annotation(Annotation::Circle {
        center: [300.0, 300.0],
        radius: 40.0,
        color: ink,
        width: 2.0,
        filled: true,
    });
    let mut annotator = Annotator::new();
    let placed = resolve_placed_ships(&link.annotations(), &track, &GameDataCache::without_install());
    let exported =
        |annotator: &Annotator| annotator.overlay_commands(&link, Some(track.space_size), Some(&placed)).len();
    let unpicked = exported(&annotator);
    assert!(annotator.picked_halos(&link).is_empty(), "nothing is picked");

    annotator.pick_at(&link, [340.0, 300.0], false);
    let [DrawCommand::Annotation { shape: AnnotationShape::Circle { filled, .. }, color, width }] =
        &annotator.picked_halos(&link)[..]
    else {
        panic!("one halo for the circle: {:?}", annotator.picked_halos(&link));
    };
    assert!(!filled && *color != ink && *width > 2.0, "hollow, in another ink and wider: {color:?} {width}");
    assert_eq!(exported(&annotator), unpicked, "an export draws the same picked or not");

    assert!(annotator.escape(), "the pick is put down");
    assert!(annotator.picked_halos(&link).is_empty(), "and its halo with it");
}

/// A picked ship marker has no halo: it is drawn from its species, so a halo would only draw the
/// same marker a second time.
#[test]
fn a_picked_ship_is_drawn_once() {
    let link = CollabLink::default();
    link.add_annotation(Annotation::Ship {
        pos: [500.0, 500.0],
        yaw: 0.0,
        species: "Destroyer".to_owned(),
        friendly: true,
        config: None,
    });
    let mut annotator = Annotator::new();
    annotator.pick_at(&link, [500.0, 500.0], false);

    assert!(annotator.picked_halos(&link).is_empty(), "the picked ship has no halo");
    assert!(annotator.edit_picked(&link, ShapeEdit::Friendly(false)), "while the ship is picked");
}

/// While the host has locked the drawing nothing changes from here: a tool in hand neither draws
/// nor keeps the map from panning, nothing is picked, and undo, erase, Clear All and the edit
/// popup are all refused.
#[test]
fn a_locked_drawing_refuses_every_change() {
    let (state, link, sent) = session();
    let rectangle = Annotation::Rectangle {
        center: [200.0, 200.0],
        half_size: [20.0, 10.0],
        rotation: 0.0,
        color: [255; 4],
        width: 2.0,
        filled: false,
    };
    state.lock().current_annotation_sync =
        Some(AnnotationSyncState { annotations: vec![rectangle], ids: vec![9], owners: vec![1] });
    let mut view = painted();
    let mut annotator = Annotator::new();
    let on = window_point(&view, (220.0, 200.0)).expect("a point the viewport is showing");
    assert_eq!(annotator.click(&link, &view, DEFAULT_MAP_ORIGIN, on, false, 1), Click::Picked);
    assert!(annotator.edit_picked(&link, ShapeEdit::Filled(true)), "unlocked, the edit lands");
    assert!(annotator.rotation_handle(&link, &view, DEFAULT_MAP_ORIGIN).is_some(), "and it can be turned");
    let _ = sent.try_iter().count();

    state.lock().permissions.annotations_locked = true;
    assert!(!annotator.undo(&link), "undo is refused");
    assert!(!annotator.edit_picked(&link, ShapeEdit::Filled(false)), "as is an edit");
    assert!(!annotator.erase_picked(&link), "an erasure");
    assert!(!annotator.clear_all(&link), "and Clear All");
    assert!(annotator.rotation_handle(&link, &view, DEFAULT_MAP_ORIGIN).is_none(), "nor can it be turned");

    annotator.take_up(Tool::Line);
    let to = window_point(&view, (300.0, 260.0)).expect("and another");
    assert_eq!(press(&mut annotator, &link, &mut view, on), PointerDown::Unclaimed, "the press pans the map");
    view.end_pan();
    assert_eq!(annotator.pointer_up(&link, &view, DEFAULT_MAP_ORIGIN, to), PointerUp::Nothing);
    assert_eq!(annotator.click(&link, &view, DEFAULT_MAP_ORIGIN, on, false, 1), Click::Empty);

    assert!(sent.try_iter().next().is_none(), "the session was told nothing");
    assert_eq!(link.annotation_count(), 1, "and the filled rectangle is all there is");
}

/// A click on bare map asks for a ping there. A drag that ends in a click does not, nor does the
/// second click of a double click, a press meant for something else, or a click that only puts down
/// what was picked.
#[test]
fn a_click_on_bare_map_is_told_from_the_presses_that_only_look_like_one() {
    let state = Arc::new(Default::default());
    let (link, _sent) = CollabLink::for_test(Arc::clone(&state));
    let view = painted();
    let mut annotator = Annotator::new();
    // Each place is used once, apart from the double click: two clicks in one place are one.
    let place = |x: f32| window_point(&view, (x, 500.0)).expect("a point the viewport is showing");
    let dragged = |annotator: &mut Annotator, from: WindowPoint, to: WindowPoint| {
        press(annotator, &link, &mut painted(), from);
        annotator.pointer_move(&link, &view, DEFAULT_MAP_ORIGIN, to, true, false);
        annotator.pointer_up(&link, &view, DEFAULT_MAP_ORIGIN, to);
        annotator.click(&link, &view, DEFAULT_MAP_ORIGIN, to, false, 1)
    };

    let first = place(300.0);
    assert_eq!(dragged(&mut annotator, first, WindowPoint { x: first.x + 1.0, y: first.y }), Click::Empty);
    assert_eq!(dragged(&mut annotator, first, first), Click::Ignored, "the second of a double click");
    assert_eq!(dragged(&mut annotator, place(340.0), place(400.0)), Click::Ignored, "a drag");

    press(&mut annotator, &link, &mut painted(), place(440.0));
    annotator.forget_ping();
    assert_eq!(annotator.click(&link, &view, DEFAULT_MAP_ORIGIN, place(440.0), false, 1), Click::Ignored);

    state.lock().permissions.annotations_locked = true;
    assert_eq!(dragged(&mut annotator, place(480.0), place(480.0)), Click::Empty, "a lock on drawing allows a ping");
    state.lock().permissions.annotations_locked = false;

    let circle = Annotation::Circle { center: [200.0, 200.0], radius: 20.0, color: [255; 4], width: 2.0, filled: true };
    state.lock().current_annotation_sync =
        Some(AnnotationSyncState { annotations: vec![circle], ids: vec![9], owners: vec![1] });
    let on = window_point(&view, (200.0, 200.0)).expect("a point the viewport is showing");
    assert_eq!(annotator.click(&link, &view, DEFAULT_MAP_ORIGIN, on, false, 1), Click::Picked);
    assert_eq!(dragged(&mut annotator, place(520.0), place(520.0)), Click::Ignored, "the click puts the circle down");
    assert_eq!(dragged(&mut annotator, place(560.0), place(560.0)), Click::Empty);
}

/// Drawing with a tool sends what it drew to the session, and the pointer
/// goes to the tool rather than to panning the map.
#[test]
fn a_tool_in_hand_draws_rather_than_pans() {
    let (_state, link, sent) = session();
    let mut view = painted();
    let mut annotator = Annotator::new();

    let zoomed = MapViewport::new(2.0, (100.0, 100.0));
    view.set_view(zoomed);
    annotator.take_up(Tool::Line);

    let from = window_point(&view, (200.0, 200.0)).expect("a point the viewport is showing");
    let to = window_point(&view, (300.0, 260.0)).expect("and another");
    assert_eq!(press(&mut annotator, &link, &mut view, from), PointerDown::Stroked);
    assert!(!view.is_panning(), "the drag went to the tool, not to a pan");
    assert_eq!(view.view(), zoomed, "so the map did not move");

    view.end_pan();
    assert_eq!(annotator.pointer_up(&link, &view, DEFAULT_MAP_ORIGIN, to), PointerUp::Stroked);

    let drawn: Vec<Annotation> = sent
        .try_iter()
        .filter_map(|event| match event {
            LocalEvent::Annotation(LocalAnnotationEvent::Set { annotation, .. }) => Some(annotation),
            _ => None,
        })
        .collect();
    let [Annotation::Line { start, end, .. }] = &drawn[..] else {
        panic!("the line tool sent one line, got {drawn:?}");
    };
    assert!((start[0] - 200.0).abs() < 1.0 && (start[1] - 200.0).abs() < 1.0, "drawn in map space: {start:?}");
    assert!((end[0] - 300.0).abs() < 1.0 && (end[1] - 260.0).abs() < 1.0, "{end:?}");
}

/// Without a tool in hand a drag still pans, so drawing does not cost the
/// reader the map.
#[test]
fn without_a_tool_a_drag_still_pans() {
    let link = CollabLink::default();
    let mut view = painted();
    let mut annotator = Annotator::new();

    view.set_view(MapViewport::new(2.0, (100.0, 100.0)));
    let at = window_point(&view, (200.0, 200.0)).expect("a point the viewport is showing");

    assert_eq!(press(&mut annotator, &link, &mut view, at), PointerDown::Unclaimed);
    assert!(view.is_panning());
}

/// A shape picked out and dragged moves, and the session hears about it once,
/// at the end, under the id it already knows.
#[test]
fn a_picked_shape_moves_with_the_drag() {
    let (state, link, sent) = session();
    state.lock().current_annotation_sync = Some(AnnotationSyncState {
        annotations: vec![Annotation::Circle {
            center: [200.0, 200.0],
            radius: 20.0,
            color: [255, 255, 255, 255],
            width: 2.0,
            filled: false,
        }],
        ids: vec![4242],
        owners: vec![7],
    });
    let mut view = painted();
    let mut annotator = Annotator::new();

    // On the circle's own edge, which is where a hit test finds it.
    let on = window_point(&view, (220.0, 200.0)).expect("a point the viewport is showing");
    assert_eq!(annotator.click(&link, &view, DEFAULT_MAP_ORIGIN, on, false, 1), Click::Picked);
    assert_eq!(annotator.picked().picked(), [0], "the click picked the circle out");

    assert_eq!(press(&mut annotator, &link, &mut view, on), PointerDown::Moving);
    assert!(!view.is_panning(), "the drag moves the shape rather than the map");

    let to = window_point(&view, (260.0, 230.0)).expect("and another");
    assert_eq!(annotator.pointer_up(&link, &view, DEFAULT_MAP_ORIGIN, to), PointerUp::Moved);

    let moved: Vec<(u64, Annotation)> = sent
        .try_iter()
        .filter_map(|event| match event {
            LocalEvent::Annotation(LocalAnnotationEvent::Set { id, annotation, .. }) => Some((id, annotation)),
            _ => None,
        })
        .collect();
    let [(id, Annotation::Circle { center, .. })] = &moved[..] else {
        panic!("one update for the one shape, got {moved:?}");
    };
    assert_eq!(*id, 4242, "under the id the session already knows");
    assert!((center[0] - 240.0).abs() < 1.0 && (center[1] - 230.0).abs() < 1.0, "moved by the drag: {center:?}");
}

/// Pressing outside the picked shapes does not start a move, so map panning stays available.
#[test]
fn pressing_outside_a_picked_shape_pans_instead_of_moving() {
    let (_state, link, _sent) = session();
    link.add_annotation(Annotation::Circle {
        center: [200.0, 200.0],
        radius: 20.0,
        color: [255, 255, 255, 255],
        width: 2.0,
        filled: false,
    });
    let mut view = painted();
    view.set_view(MapViewport::new(2.0, (100.0, 100.0)));
    let mut annotator = Annotator::new();

    let on = window_point(&view, (220.0, 200.0)).expect("a point on the circle edge");
    assert_eq!(annotator.click(&link, &view, DEFAULT_MAP_ORIGIN, on, false, 1), Click::Picked);

    let away = window_point(&view, (350.0, 350.0)).expect("empty map point away from the circle");
    assert_eq!(press(&mut annotator, &link, &mut view, away), PointerDown::Unclaimed);
    assert!(view.is_panning(), "pressing away from picked shapes pans the zoomed map");
}

/// Dragging a picked shape previews the moved position locally without sending per-pixel updates,
/// and sends one update when the drag ends.
#[test]
fn dragging_a_picked_shape_previews_locally_without_per_pixel_updates() {
    let (state, link, sent) = session();
    state.lock().current_annotation_sync = Some(AnnotationSyncState {
        annotations: vec![Annotation::Circle {
            center: [200.0, 200.0],
            radius: 20.0,
            color: [255, 255, 255, 255],
            width: 2.0,
            filled: false,
        }],
        ids: vec![4242],
        owners: vec![7],
    });
    let mut view = painted();
    let mut annotator = Annotator::new();
    let track = track(vec![0.0]);
    let placed = resolve_placed_ships(&link.annotations(), &track, &GameDataCache::without_install());

    let on = window_point(&view, (220.0, 200.0)).expect("circle edge");
    assert_eq!(annotator.click(&link, &view, DEFAULT_MAP_ORIGIN, on, false, 1), Click::Picked);
    assert_eq!(press(&mut annotator, &link, &mut view, on), PointerDown::Moving);

    let mid = window_point(&view, (260.0, 230.0)).expect("mid-drag point");
    assert_eq!(annotator.pointer_move(&link, &view, DEFAULT_MAP_ORIGIN, mid, true, false), PointerMove::Moved);
    assert!(sent.try_iter().next().is_none(), "no per-pixel updates reach the session during the drag");

    let commands = annotator.overlay_commands(&link, Some(track.space_size), Some(&placed));
    let moved_preview = commands.iter().any(|cmd| {
        matches!(cmd, DrawCommand::Annotation { shape: AnnotationShape::Circle { center, .. }, .. }
            if (center.x - 240.0).abs() < 1.0 && (center.y - 230.0).abs() < 1.0)
    });
    assert!(moved_preview, "the dragged shape previews at the moved position: {commands:?}");

    assert_eq!(annotator.pointer_up(&link, &view, DEFAULT_MAP_ORIGIN, mid), PointerUp::Moved);
    let sent_count = sent
        .try_iter()
        .filter(|event| matches!(event, LocalEvent::Annotation(LocalAnnotationEvent::Set { .. })))
        .count();
    assert_eq!(sent_count, 1, "one update is sent when the drag ends");
}

/// A peer erasing another shape during a drag shifts the list; the drag still moves its own shape.
#[test]
fn a_drag_follows_its_shape_when_a_peer_erases_an_earlier_one() {
    let circle = |x: f32| Annotation::Circle {
        center: [x, 200.0],
        radius: 20.0,
        color: [255, 255, 255, 255],
        width: 2.0,
        filled: false,
    };
    let (state, link, _sent) = session();
    state.lock().current_annotation_sync = Some(AnnotationSyncState {
        annotations: vec![circle(100.0), circle(200.0), circle(400.0)],
        ids: vec![1, 2, 3],
        owners: vec![7; 3],
    });
    let mut view = painted();
    let mut annotator = Annotator::new();

    let on = window_point(&view, (220.0, 200.0)).expect("circle edge");
    assert_eq!(annotator.click(&link, &view, DEFAULT_MAP_ORIGIN, on, false, 1), Click::Picked);
    assert_eq!(press(&mut annotator, &link, &mut view, on), PointerDown::Moving);
    if let Some(sync) = state.lock().current_annotation_sync.as_mut() {
        sync.annotations.remove(0);
        sync.ids.remove(0);
        sync.owners.remove(0);
    }
    let to = window_point(&view, (260.0, 200.0)).expect("a point on the map");
    assert_eq!(annotator.pointer_up(&link, &view, DEFAULT_MAP_ORIGIN, to), PointerUp::Moved);

    let centers: Vec<f32> = link
        .annotations()
        .iter()
        .filter_map(|shape| match shape {
            Annotation::Circle { center, .. } => Some(center[0].round()),
            _ => None,
        })
        .collect();
    assert_eq!(centers, [240.0, 400.0]);
}

/// Clicking a picked shape without moving it adds no undo step and sends no update.
#[test]
fn a_zero_distance_click_on_a_picked_shape_records_no_undo_or_update() {
    let (state, link, sent) = session();
    state.lock().current_annotation_sync = Some(AnnotationSyncState {
        annotations: vec![Annotation::Circle {
            center: [200.0, 200.0],
            radius: 20.0,
            color: [255, 255, 255, 255],
            width: 2.0,
            filled: false,
        }],
        ids: vec![4242],
        owners: vec![7],
    });
    let mut view = painted();
    let mut annotator = Annotator::new();

    let on = window_point(&view, (220.0, 200.0)).expect("circle edge");
    assert_eq!(annotator.click(&link, &view, DEFAULT_MAP_ORIGIN, on, false, 1), Click::Picked);
    assert_eq!(press(&mut annotator, &link, &mut view, on), PointerDown::Moving);
    assert_eq!(annotator.pointer_up(&link, &view, DEFAULT_MAP_ORIGIN, on), PointerUp::Nothing);
    assert_eq!(annotator.undo_depth(), 0, "no undo step is pushed for a zero-distance click");
    assert!(sent.try_iter().next().is_none(), "no update is sent for a zero-distance click");
}

/// Clipboard staging directories are removed when dropped without `keep`, and preserved when kept.
#[test]
fn temporary_export_dir_cleans_up_on_drop_and_persists_when_kept() {
    let (dropped_dir, dropped_file) = temporary_output("clip.mp4").expect("temp dir creates");
    let dropped_path = dropped_dir.path().to_path_buf();
    assert_eq!(dropped_file, dropped_path.join("clip.mp4"));
    assert!(dropped_path.exists());
    drop(dropped_dir);
    assert!(!dropped_path.exists(), "dropped staging dir is removed");

    let kept_dir = temporary_batch_dir().expect("temp batch dir creates");
    let kept_path = kept_dir.path().to_path_buf();
    kept_dir.keep();
    assert!(kept_path.exists(), "kept staging dir persists");
    let _ = std::fs::remove_dir_all(&kept_path);
}

/// A part-drawn shape reaches the frame, so a reader dragging sees what they
/// are about to get rather than nothing until they let go.
#[test]
fn a_part_drawn_shape_reaches_the_frame() {
    let (_state, link, _sent) = session();
    let mut view = painted();
    let mut annotator = Annotator::new();

    annotator.take_up(Tool::Circle { filled: false });
    let from = window_point(&view, (200.0, 200.0)).expect("a point the viewport is showing");
    let to = window_point(&view, (240.0, 200.0)).expect("and another");

    press(&mut annotator, &link, &mut view, from);
    annotator.pointer_move(&link, &view, DEFAULT_MAP_ORIGIN, to, true, false);

    assert_eq!(annotator.pointer_at().map(|at| at[0].round()), Some(240.0), "the pointer is followed");
    let part_drawn = annotator.drawing().in_progress(annotator.pointer_at().expect("the pointer is on the map"));
    let Some(Annotation::Circle { center, radius, .. }) = part_drawn else {
        panic!("a circle is part-drawn, got {part_drawn:?}");
    };
    assert!((center[0] - 200.0).abs() < 1.0 && (center[1] - 200.0).abs() < 1.0, "{center:?}");
    assert!((radius - 40.0).abs() < 1.0, "as wide as the drag has gone: {radius}");
}

/// Drawing with nobody connected still puts the shape on the map.
#[test]
fn drawing_without_a_session_still_puts_a_shape_on_the_map() {
    let link = CollabLink::default();
    let mut annotator = Annotator::new();

    annotator.take_up(Tool::Line);
    annotator.stroke(&link, Stroke::Began { at: [100.0, 100.0] });
    annotator.stroke(&link, Stroke::Ended { at: [200.0, 100.0] });
    assert_eq!(link.annotations().len(), 1, "the line a reader drew with nobody connected");
}

/// With nobody connected a drawing and an erasure are each taken back by an undo.
#[test]
fn drawing_alone_is_undone() {
    let link = CollabLink::default();
    let mut annotator = Annotator::new();

    annotator.take_up(Tool::Line);
    annotator.stroke(&link, Stroke::Began { at: [100.0, 100.0] });
    annotator.stroke(&link, Stroke::Ended { at: [200.0, 100.0] });
    annotator.take_up(Tool::None);
    assert_eq!(annotator.undo_depth(), 1, "the drawing can be taken back");

    annotator.pick_at(&link, [150.0, 100.0], false);
    assert!(annotator.erase_picked(&link));
    assert_eq!(link.annotation_count(), 0);

    assert!(annotator.undo(&link));
    assert_eq!(link.annotation_count(), 1, "the erasure is taken back");
    assert!(annotator.undo(&link));
    assert_eq!(link.annotation_count(), 0, "and then the drawing");
    assert!(!annotator.can_undo());
}

/// The button of the shape already in hand fills it, and the next press empties it again; what
/// is drawn then carries the fill.
#[test]
fn a_second_press_of_a_shape_button_toggles_its_fill() {
    let link = CollabLink::default();
    let mut annotator = Annotator::new();
    let in_hand = |annotator: &Annotator| annotator.drawing().tool().clone();

    annotator.choose(Tool::Circle { filled: false });
    assert_eq!(in_hand(&annotator), Tool::Circle { filled: false }, "the first press takes the circle up");
    annotator.choose(Tool::Circle { filled: false });
    assert_eq!(in_hand(&annotator), Tool::Circle { filled: true }, "the second fills it");

    annotator.stroke(&link, Stroke::Began { at: [100.0, 100.0] });
    annotator.stroke(&link, Stroke::Ended { at: [140.0, 100.0] });
    assert!(
        matches!(link.annotations()[..], [Annotation::Circle { filled: true, .. }]),
        "the circle is drawn filled: {:?}",
        link.annotations()
    );

    annotator.choose(Tool::Circle { filled: false });
    assert_eq!(in_hand(&annotator), Tool::Circle { filled: false }, "the third empties it");
    annotator.choose(Tool::Circle { filled: false });
    annotator.choose(Tool::Rectangle { filled: false });
    assert_eq!(in_hand(&annotator), Tool::Rectangle { filled: false }, "another shape starts empty");
    annotator.choose(Tool::Line);
    annotator.choose(Tool::Line);
    assert_eq!(in_hand(&annotator), Tool::Line, "a tool with nothing to fill stays as it is");
}

/// Clear All takes every shape off, in a session under the ids it knows them by, and one undo
/// puts them all back.
#[test]
fn clearing_everything_is_one_undo() {
    let line = |y: f32| Annotation::Line { start: [100.0, y], end: [200.0, y], color: [255; 4], width: 2.0 };

    let link = CollabLink::default();
    let mut annotator = Annotator::new();
    assert!(!annotator.clear_all(&link), "nothing to clear");
    link.add_annotation(line(100.0));
    link.add_annotation(line(200.0));
    assert!(annotator.clear_all(&link));
    assert_eq!(link.annotation_count(), 0, "alone, everything goes");
    assert!(annotator.undo(&link));
    assert_eq!(link.annotations(), [line(100.0), line(200.0)], "and comes back in order");

    let (state, link, sent) = session();
    state.lock().current_annotation_sync =
        Some(AnnotationSyncState { annotations: vec![line(100.0), line(200.0)], ids: vec![5, 6], owners: vec![1, 2] });
    let mut annotator = Annotator::new();
    assert!(annotator.clear_all(&link));
    let removed: Vec<u64> = sent
        .try_iter()
        .filter_map(|event| match event {
            LocalEvent::Annotation(LocalAnnotationEvent::Remove { id, .. }) => Some(id),
            _ => None,
        })
        .collect();
    assert_eq!(removed.len(), 2, "the session is told each shape went: {removed:?}");
    assert!(removed.contains(&5) && removed.contains(&6));

    assert!(annotator.undo(&link));
    assert_eq!(link.annotations(), [line(100.0), line(200.0)], "one undo puts them back");
}

/// The edit popup's changes reach the picked shape and each is kept for undo; one the shape does
/// not take, or one that changes nothing, is not.
#[test]
fn an_edit_changes_the_picked_shape() {
    let rectangle = |half_size: [f32; 2], color: [u8; 4], filled: bool| Annotation::Rectangle {
        center: [300.0, 300.0],
        half_size,
        rotation: 0.0,
        color,
        width: 2.0,
        filled,
    };
    let link = CollabLink::default();
    link.add_annotation(rectangle([20.0, 10.0], [255; 4], false));
    let mut annotator = Annotator::new();
    assert!(!annotator.edit_picked(&link, ShapeEdit::Filled(true)), "nothing is picked");

    annotator.pick_at(&link, [300.0, 300.0], false);
    assert!(annotator.edit_picked(&link, ShapeEdit::Size(30.0)), "the mean half side goes from 15 to 30");
    assert!(annotator.edit_picked(&link, ShapeEdit::Color([230, 50, 50, 255])));
    assert!(annotator.edit_picked(&link, ShapeEdit::Filled(true)));
    assert!(!annotator.edit_picked(&link, ShapeEdit::Friendly(false)), "a rectangle has no side");
    assert!(!annotator.edit_picked(&link, ShapeEdit::Filled(true)), "nor is filling it again a change");
    assert_eq!(link.annotation_at(0), Some(rectangle([40.0, 20.0], [230, 50, 50, 255], true)), "kept in proportion");
    assert_eq!(annotator.undo_depth(), 3, "one step per change");

    assert!(annotator.undo(&link));
    assert_eq!(link.annotation_at(0), Some(rectangle([40.0, 20.0], [230, 50, 50, 255], false)), "the fill is undone");

    link.add_annotation(Annotation::Ship {
        pos: [500.0, 500.0],
        yaw: 0.0,
        species: "Destroyer".to_owned(),
        friendly: true,
        config: None,
    });
    annotator.pick_at(&link, [500.0, 500.0], false);
    assert!(!annotator.edit_picked(&link, ShapeEdit::Color([0, 0, 0, 255])), "a ship is tinted by its side");
    assert!(annotator.edit_picked(&link, ShapeEdit::Friendly(false)));
    assert!(matches!(link.annotation_at(1), Some(Annotation::Ship { friendly: false, .. })), "it changed sides");
}

/// A click with the text tool opens words at the clicked point; placing them adds one text in the
/// ink and size in hand, kept for undo, and the tool stays in hand. Blank words place nothing.
#[test]
fn a_click_with_the_text_tool_opens_words_to_place() {
    let link = CollabLink::default();
    let mut view = painted();
    let mut annotator = Annotator::new();
    let ink = [230, 50, 50, 255];
    annotator.set_ink(ink);
    annotator.take_up(Tool::Text);
    let at = window_point(&view, (300.0, 300.0)).expect("a point the viewport is showing");
    let click = |annotator: &mut Annotator, view: &mut MapView| {
        assert_eq!(press(annotator, &link, view, at), PointerDown::Stroked, "the tool has the press");
        assert_eq!(annotator.pointer_up(&link, view, DEFAULT_MAP_ORIGIN, at), PointerUp::Nothing);
        assert_eq!(annotator.click(&link, view, DEFAULT_MAP_ORIGIN, at, false, 1), Click::Stroked);
    };

    click(&mut annotator, &mut view);
    let pending = annotator.pending_text().expect("the click opens words to type").clone();
    assert!((pending.at[0] - 300.0).abs() < 1.0 && (pending.at[1] - 300.0).abs() < 1.0, "{:?}", pending.at);
    assert_eq!(pending.words, "", "nothing typed yet");
    assert!(annotator.pending_text_point(&view, DEFAULT_MAP_ORIGIN).is_some(), "on screen");

    assert!(annotator.set_pending_words("   ".to_owned()));
    assert!(!annotator.place_text(&link), "blank words place nothing");
    assert_eq!(link.annotation_count(), 0);
    assert!(annotator.pending_text().is_none(), "and the words are closed");
    assert!(!annotator.can_undo(), "with nothing to undo");

    click(&mut annotator, &mut view);
    assert!(annotator.set_pending_words("Push A".to_owned()));
    assert!(annotator.place_text(&link));
    let [Annotation::Text { pos, text, color, size }] = &link.annotations()[..] else {
        panic!("one text is placed: {:?}", link.annotations());
    };
    assert_eq!((text.as_str(), *color, *size), ("Push A", ink, DEFAULT_TEXT_SIZE), "in the ink and size in hand");
    assert_eq!(*pos, pending.at, "where the click was");
    assert_eq!(annotator.drawing().tool(), &Tool::Text, "the tool stays in hand");
    assert_eq!(annotator.undo_depth(), 1, "one change");
    assert!(annotator.undo(&link));
    assert_eq!(link.annotation_count(), 0, "undone");
}

/// A press on the map while words are being typed places them and does nothing else: the click
/// that ends it opens no new words.
#[test]
fn a_press_while_typing_places_the_words() {
    let link = CollabLink::default();
    let mut view = painted();
    let mut annotator = Annotator::new();
    annotator.take_up(Tool::Text);
    let at = window_point(&view, (300.0, 300.0)).expect("a point the viewport is showing");
    let elsewhere = window_point(&view, (500.0, 400.0)).expect("and another");
    assert_eq!(annotator.click(&link, &view, DEFAULT_MAP_ORIGIN, at, false, 1), Click::Stroked);
    annotator.set_pending_words("Hold".to_owned());

    assert_eq!(press(&mut annotator, &link, &mut view, elsewhere), PointerDown::Wrote);
    assert!(!view.is_panning(), "the press does not pan");
    assert_eq!(annotator.pointer_up(&link, &view, DEFAULT_MAP_ORIGIN, elsewhere), PointerUp::Nothing);
    assert_eq!(annotator.click(&link, &view, DEFAULT_MAP_ORIGIN, elsewhere, false, 1), Click::Ignored);
    assert!(annotator.pending_text().is_none(), "no new words are opened");
    assert!(
        matches!(&link.annotations()[..], [Annotation::Text { text, pos, .. }] if text == "Hold" && (pos[0] - 300.0).abs() < 1.0),
        "the words are placed where they were typed: {:?}",
        link.annotations()
    );

    assert_eq!(annotator.click(&link, &view, DEFAULT_MAP_ORIGIN, elsewhere, false, 1), Click::Stroked);
    assert!(annotator.pending_text().is_some(), "the next click opens words again");
}

/// Escape abandons the words being typed and keeps the tool; taking up another tool abandons them
/// too.
#[test]
fn escape_abandons_the_words() {
    let link = CollabLink::default();
    let view = painted();
    let mut annotator = Annotator::new();
    annotator.take_up(Tool::Text);
    let at = window_point(&view, (300.0, 300.0)).expect("a point the viewport is showing");

    annotator.click(&link, &view, DEFAULT_MAP_ORIGIN, at, false, 1);
    annotator.set_pending_words("Hold".to_owned());
    assert!(annotator.escape());
    assert!(annotator.pending_text().is_none(), "the words are gone");
    assert_eq!(annotator.drawing().tool(), &Tool::Text, "the tool is still in hand");
    assert_eq!(link.annotation_count(), 0, "and nothing was placed");

    annotator.click(&link, &view, DEFAULT_MAP_ORIGIN, at, false, 1);
    annotator.take_up(Tool::Line);
    assert!(annotator.pending_text().is_none(), "another tool abandons them");
    assert!(!annotator.place_text(&link));
}

/// With the text tool in hand the size steps move the next text's size, within its range, and
/// leave the nib alone; with another tool they move the nib.
#[test]
fn the_size_steps_move_the_text_size_with_the_text_tool() {
    let mut annotator = Annotator::new();
    let nib = annotator.drawing().width();
    annotator.take_up(Tool::Text);

    assert!(annotator.step_size_in_hand(true));
    assert_eq!(annotator.drawing().text_size(), DEFAULT_TEXT_SIZE + 2.0);
    assert_eq!(annotator.drawing().width(), nib, "the nib is left alone");
    for _ in 0..40 {
        annotator.step_size_in_hand(true);
    }
    assert_eq!(annotator.drawing().text_size(), MAX_TEXT_SIZE);
    assert!(!annotator.step_size_in_hand(true), "no step past the largest");
    for _ in 0..40 {
        annotator.step_size_in_hand(false);
    }
    assert_eq!(annotator.drawing().text_size(), MIN_TEXT_SIZE);

    annotator.take_up(Tool::Line);
    assert!(annotator.step_size_in_hand(true));
    assert_eq!(annotator.drawing().width(), nib + 1.0, "another tool steps the nib");
    assert_eq!(annotator.drawing().text_size(), MIN_TEXT_SIZE);
}

/// A picked text takes a size within its range, which the next text is placed at too, an ink,
/// and new words; blank words are refused. Each change is one undo step.
#[test]
fn a_picked_text_is_resized_and_reworded() {
    let text = |words: &str, color: [u8; 4], size: f32| Annotation::Text {
        pos: [300.0, 300.0],
        text: words.to_owned(),
        color,
        size,
    };
    let link = CollabLink::default();
    link.add_annotation(text("Hold", [255; 4], 14.0));
    let mut annotator = Annotator::new();
    annotator.pick_at(&link, [300.0, 300.0], false);
    assert_eq!(SizeUnit::for_shape(&text("Hold", [255; 4], 14.0), Some(1400.0)), SizeUnit::TextHeight);

    assert!(annotator.edit_picked(&link, ShapeEdit::Size(100.0)));
    assert_eq!(link.annotation_at(0), Some(text("Hold", [255; 4], MAX_TEXT_SIZE)), "held to the largest");
    assert_eq!(annotator.drawing().text_size(), MAX_TEXT_SIZE, "and the next text is as large");
    assert!(annotator.edit_picked(&link, ShapeEdit::Color([230, 50, 50, 255])));
    assert!(!annotator.edit_picked(&link, ShapeEdit::Words("  ".to_owned())), "blank words are refused");
    assert!(annotator.edit_picked(&link, ShapeEdit::Words(" Go ".to_owned())));
    assert_eq!(link.annotation_at(0), Some(text("Go", [230, 50, 50, 255], MAX_TEXT_SIZE)));
    assert_eq!(annotator.undo_depth(), 3, "one step per change");
    assert!(annotator.undo(&link));
    assert_eq!(link.annotation_at(0), Some(text("Hold", [230, 50, 50, 255], MAX_TEXT_SIZE)), "the words are undone");

    let next = annotator.drawing().text([100.0, 100.0], "Next");
    assert!(matches!(next, Some(Annotation::Text { size, .. }) if size == MAX_TEXT_SIZE), "{next:?}");
}

/// A circle's size is read in kilometres on a map whose size is known:
/// the whole minimap across is the map's width, at 30 metres a world unit.
#[test]
fn a_circle_is_sized_in_kilometres() {
    let circle =
        Annotation::Circle { center: [300.0, 300.0], radius: 20.0, color: [255; 4], width: 2.0, filled: false };
    let unit = SizeUnit::for_shape(&circle, Some(1400.0));
    assert_eq!(unit, SizeUnit::Km { space_size: 1400.0 });
    assert!((unit.shown(MINIMAP_SIZE as f32) - 42.0).abs() < 0.001, "{}", unit.shown(MINIMAP_SIZE as f32));
    assert!((unit.size(42.0) - MINIMAP_SIZE as f32).abs() < 0.01);

    assert_eq!(SizeUnit::for_shape(&circle, None), SizeUnit::Minimap, "an unknown map is read in minimap units");
    let triangle = Annotation::Triangle {
        center: [300.0, 300.0],
        radius: 20.0,
        rotation: 0.0,
        color: [255; 4],
        width: 2.0,
        filled: false,
    };
    assert_eq!(SizeUnit::for_shape(&triangle, Some(1400.0)), SizeUnit::Minimap, "as is anything but a circle");
}

/// Undoing takes the shape off again under the id it was added with.
#[test]
fn undoing_takes_back_what_was_just_drawn() {
    let (state, link, sent) = session();
    let mut annotator = Annotator::new();

    assert_eq!(annotator.undo_depth(), 0, "nothing to undo before anything is drawn");
    annotator.take_up(Tool::Line);
    annotator.stroke(&link, Stroke::Began { at: [100.0, 100.0] });
    annotator.stroke(&link, Stroke::Ended { at: [200.0, 100.0] });
    assert_eq!(annotator.undo_depth(), 1, "the list as it was before the line");

    // The session now holds what was drawn, under the id it was sent with,
    // which is what an undo has to name.
    let drawn: Vec<(u64, Annotation)> = sent
        .try_iter()
        .filter_map(|event| match event {
            LocalEvent::Annotation(LocalAnnotationEvent::Set { id, annotation, .. }) => Some((id, annotation)),
            _ => None,
        })
        .collect();
    let [(id, annotation)] = &drawn[..] else { panic!("one line was drawn, got {drawn:?}") };
    state.lock().current_annotation_sync =
        Some(AnnotationSyncState { annotations: vec![annotation.clone()], ids: vec![*id], owners: vec![0] });

    assert!(annotator.undo(&link));
    assert_eq!(annotator.undo_depth(), 0, "and there is nothing left to undo");

    let removed: Vec<u64> = sent
        .try_iter()
        .filter_map(|event| match event {
            LocalEvent::Annotation(LocalAnnotationEvent::Remove { id, .. }) => Some(id),
            _ => None,
        })
        .collect();
    assert_eq!(removed, vec![*id], "the line goes, under the id it arrived with");
}

/// Placing a ship sends one, tinted by the side it was placed for and facing
/// the way the tool was holding it.
#[test]
fn placing_a_ship_sends_one_for_the_side_it_was_placed_for() {
    let (_state, link, sent) = session();
    let mut annotator = Annotator::new();

    annotator.take_up(Tool::Ship { species: "Destroyer".to_string(), friendly: false, yaw: 0.75 });
    annotator.stroke(&link, Stroke::Clicked { at: [150.0, 250.0] });

    let placed: Vec<Annotation> = sent
        .try_iter()
        .filter_map(|event| match event {
            LocalEvent::Annotation(LocalAnnotationEvent::Set { annotation, .. }) => Some(annotation),
            _ => None,
        })
        .collect();
    let [Annotation::Ship { pos, yaw, species, friendly, .. }] = &placed[..] else {
        panic!("one ship was placed, got {placed:?}");
    };
    assert_eq!(*pos, [150.0, 250.0]);
    assert_eq!(*yaw, 0.75);
    assert_eq!(species, "Destroyer");
    assert!(!friendly, "for the side the tool was holding");

    // And it draws as a ship rather than as nothing.
    let drawn = wt_collab_client::geometry::annotation_commands(&placed[0]);
    assert!(matches!(drawn.as_slice(), [DrawCommand::Ship { .. }]), "{drawn:?}");
}

/// Naming a placed ship gives it an identity, which is what its ranges are
/// read from, and leaves everything else about it alone.
#[test]
fn naming_a_placed_ship_gives_it_an_identity() {
    let (state, link, sent) = session();
    state.lock().current_annotation_sync = Some(AnnotationSyncState {
        annotations: vec![Annotation::Ship {
            pos: [300.0, 400.0],
            yaw: 0.5,
            species: "Cruiser".to_string(),
            friendly: false,
            config: None,
        }],
        ids: vec![11],
        owners: vec![3],
    });
    let mut annotator = Annotator::new();

    // Nothing to choose a ship for until one is picked out.
    assert!(annotator.picked_ship(&link).is_none());
    annotator.pick_at(&link, [300.0, 400.0], false);
    assert_eq!(annotator.picked_ship(&link), Some(None), "picked, and unnamed");

    // Nothing was sent by picking alone.
    assert!(sent.try_iter().next().is_none(), "picking a shape changes nothing");

    // Without game data loaded there is no param to resolve, so nothing is
    // sent rather than a ship with an id of nothing.
    let named = annotator.name_picked_ship(
        &link,
        &GameDataCache::without_install(),
        Species::Cruiser,
        "PRSC610",
        "Moskva".to_string(),
    );
    assert!(!named);

    let updates: Vec<Annotation> = sent
        .try_iter()
        .filter_map(|event| match event {
            LocalEvent::Annotation(LocalAnnotationEvent::Set { annotation, .. }) => Some(annotation),
            _ => None,
        })
        .collect();
    assert!(updates.is_empty(), "a ship with no game data behind it is not named: {updates:?}");
}

/// The armor item is offered only for a ship the battle recorded hits on,
/// since where those landed is the whole point of the viewer.
#[test]
fn the_armor_item_is_offered_only_for_a_ship_that_was_hit() {
    let game_data = GameDataCache::without_install();
    let hit_ship = EntityId::from(7u32);
    let untouched = EntityId::from(8u32);
    let mut shots = HashMap::new();

    assert!(!has_armor_to_show(&shots, &[], hit_ship, &game_data), "before the battle has been read");

    // A ship with a timeline but nothing in it was never hit.
    shots.insert(untouched, ShipShotTimeline { hits: Vec::new(), health_history: BTreeMap::new(), hull: None });
    assert!(!has_armor_to_show(&shots, &[], untouched, &game_data), "a timeline with no hits is not an offer");

    // Asking for one anyway is refused rather than opening an empty viewer:
    // without game data there is no ship to load.
    assert!(ArmorFollow::start(untouched, &[], &shots, GameClock(0.0), &game_data).is_none());
}

/// A viewer that is open follows playback: every move tells it the clock and the health, so the
/// health strip and readout move between hits, but the hits only when they change, since showing
/// them again rebuilds the hull.
#[test]
fn an_open_armor_viewer_follows_the_clock_and_only_gets_hits_that_changed() {
    let ship = EntityId::from(7u32);
    // Following starts without a viewer, which is what the menu's own guard
    // is for; seeded here directly.
    let mut seeded = feed();
    seeded.advance_to(GameClock(0.0));
    let mut follow = ArmorFollow::new(ship, seeded);
    let mut moved_to = |step: usize| follow.follow(GameClock(step as f32 * 5.0));

    // This battle recorded no hits, so walking it hands over no hits, while the clock and the
    // health still move.
    let told: Vec<ArmorFollowed> = (1..8).filter_map(&mut moved_to).collect();
    assert_eq!(told.len(), 7, "every move tells the clock");
    assert!(told.iter().all(|followed| followed.hits.is_none()), "nothing was hit, so no hits are handed over");
    assert_eq!(told.last().map(|followed| (followed.at, followed.health)), Some((GameClock(35.0), Some(12000.0))));
    assert_eq!(told.first().and_then(|followed| followed.health), Some(15400.0), "before the damage at 30 s");

    // Standing still says nothing.
    assert!(moved_to(7).is_none(), "playback did not move");

    // Scrubbing back is the other case: what was drawn can no longer be
    // right, and a hull cannot be un-hit one shell at a time, so the viewer
    // is handed the hits again.
    let rewound = moved_to(1).expect("a step backwards is told");
    assert_eq!(rewound.hits.map(|hits| hits.len()), Some(0), "a step backwards hands the hull over again");
}

/// The clock says where playback is and how long the battle runs, so the end
/// is visible without reading the bar.
#[test]
fn the_clock_says_where_playback_is_and_how_long_there_is() {
    // Half-second frames over a minute of recording.
    let mut track = track((0..120).map(|frame| frame as f32 * 0.5).collect());
    let mut playback = Playback::new();

    // The battle starts forty seconds into the recording, so the clock counts
    // from there and so does the length.
    set_battle_window(&mut track, 40.0, None);
    assert_eq!(playback.clock_label(&track), "00:00", "the loading screen is not minus forty");
    assert_eq!(track.length_label(), "00:19", "and the battle runs to the end of the track");
    assert_eq!(playback.clock_and_length(&track), "00:00 / 00:19");

    playback.go_to(&track, FrameIndex::new(100));
    assert_eq!(playback.clock_and_length(&track), "00:10 / 00:19", "the length does not move with playback");
}

/// An export says how far it has got, and says which part of the work is
/// running: muxing comes after the last frame and takes a noticeable while
/// with nothing else to show for it.
#[test]
fn an_export_reports_its_progress_over_the_video() {
    let starting = ExportProgress { done: 0, total: 0, stage: ExportStage::Encoding };
    assert_eq!(starting.fraction(), None, "nothing to measure against while the encoder starts");
    let partway = ExportProgress { done: 40, total: 100, stage: ExportStage::Encoding };
    assert_eq!(partway.fraction(), Some(0.4));

    assert_eq!(ExportStage::Encoding.label_key(), "ui-renderer-encoding");
    assert_eq!(ExportStage::Muxing.label_key(), "ui-renderer-muxing", "and the wait after the last frame is named");
}

/// A wide viewport fills its sides as the map is zoomed into, and stays square
/// while there is no map to put there.
#[test]
fn a_wide_viewport_fills_its_sides_as_the_map_is_zoomed() {
    let mut view = MapView::new();
    // A viewport twice as wide as the canvas is tall.
    let (w, h) = (MINIMAP_SIZE as f32, CANVAS_HEIGHT as f32);
    view.set_placement(Some(Placement {
        bounds: ElementBounds {
            origin: WindowPoint { x: 0.0, y: 0.0 },
            width: w * 2.0,
            height: h,
            density: PixelDensity(1.0),
        },
        frame: FrameSize { width: MINIMAP_SIZE, height: CANVAS_HEIGHT },
    }));

    assert_eq!(view.shaped_view().widen(), 1.0, "at rest there is no map to put beside it");

    view.set_view(MapViewport::new(1.2, (0.0, 0.0)));
    let creeping = view.shaped_view().widen();
    assert!(creeping > 1.0 && creeping <= 1.2, "it starts to fill, held to the zoom: {creeping}");

    view.set_view(MapViewport::new(6.0, (0.0, 0.0)));
    let filled = view.shaped_view().widen();
    assert!(filled > creeping, "and fills further in: {filled} against {creeping}");
    assert!(filled > 1.9 && filled < 2.1, "about the shape of the viewport: {filled}");
}

/// A zoomed map widened across a wide viewport answers the pointer, and places a peer's mark, on
/// both of its sides, not only over the square the map takes at rest.
#[test]
fn a_widened_map_answers_the_pointer_across_its_width() {
    let mut view = MapView::new();
    let (w, h) = (MINIMAP_SIZE as f32, CANVAS_HEIGHT as f32);
    let bounds =
        ElementBounds { origin: WindowPoint { x: 0.0, y: 0.0 }, width: w * 2.0, height: h, density: PixelDensity(1.0) };
    view.set_placement(Some(Placement { bounds, frame: FrameSize { width: MINIMAP_SIZE, height: CANVAS_HEIGHT } }));
    view.set_view(MapViewport::new(6.0, (0.0, 0.0)));
    // The canvas a widened window is drawn on is as wide as the map it draws.
    let width = view.shaped_view().drawn_width().round() as u32;
    view.set_placement(Some(Placement { bounds, frame: FrameSize { width, height: CANVAS_HEIGHT } }));
    let below_strip = DEFAULT_MAP_ORIGIN.1 + 100.0;

    for x in [20.0, width as f32 * 0.9] {
        let at = WindowPoint { x, y: below_strip };
        let map = view.map_point(at, DEFAULT_MAP_ORIGIN).unwrap_or_else(|| panic!("the map is under {x}"));
        let mark = view.element_point(map, DEFAULT_MAP_ORIGIN).unwrap_or_else(|| panic!("a mark at {x} is shown"));
        assert!((mark.x - x).abs() < 1.0 && (mark.y - below_strip).abs() < 1.0, "back where it was: {mark:?} for {x}");
    }
}

/// A ping is shed only once its ripple has run out.
#[test]
fn a_ping_outlives_its_own_frame() {
    let (state, link, _sent) = session();
    push_ping_aged(&state, [10.0, 10.0], Duration::from_millis(200));

    link.drop_stale_pings(Duration::from_secs_f32(PING_SECONDS));
    assert_eq!(state.lock().pings.len(), 1, "a fifth of a second into a one-second ripple");

    link.drop_stale_pings(Duration::from_millis(100));
    assert!(state.lock().pings.is_empty(), "and it goes once it has run out");
}

/// A peer's pointer is drawn whole for three seconds after it last moved, fades over the next two,
/// and is taken down after that.
#[test]
fn a_still_peer_pointer_fades_and_goes() {
    assert_eq!(cursor_opacity(Duration::from_secs(1)), Some(1.0), "a pointer that moved lately is drawn whole");
    assert_eq!(cursor_opacity(Duration::from_secs(3)), Some(1.0));
    assert_eq!(cursor_opacity(Duration::from_secs(4)), Some(0.5), "halfway through its fade");
    assert_eq!(cursor_opacity(Duration::from_secs(5)), Some(0.0));
    assert_eq!(cursor_opacity(Duration::from_millis(5001)), None, "and then it is gone");
}

/// The first move draws the hull from nothing, because a viewport can open
/// anywhere in the battle and there may already be hits behind it.
#[test]
fn the_first_move_starts_the_hull_again() {
    let mut feed = feed();
    assert!(feed.at().is_none());
    assert_eq!(feed.advance_to(GameClock(60.0)), Advance::Rewound);
    assert_eq!(feed.at(), Some(GameClock(60.0)));
}

/// Stepping forward reports what it gained rather than everything.
#[test]
fn a_step_forward_reports_only_what_it_gained() {
    let mut feed = feed();
    feed.advance_to(GameClock(10.0));
    assert_eq!(feed.advance_to(GameClock(40.0)), Advance::Gained(0..0), "no hits in this timeline");
}

/// Scrubbing backwards cannot be undrawn hit by hit.
#[test]
fn a_step_backwards_asks_for_the_hull_again() {
    let mut feed = feed();
    feed.advance_to(GameClock(60.0));
    assert_eq!(feed.advance_to(GameClock(20.0)), Advance::Rewound);
}

/// Health follows the clock, holding its last reading.
#[test]
fn health_follows_where_playback_reached() {
    let mut feed = feed();
    assert!(feed.health().is_none(), "before playback has been placed");

    feed.advance_to(GameClock(10.0));
    assert_eq!(feed.health(), Some(15400.0));

    feed.advance_to(GameClock(45.0));
    assert_eq!(feed.health(), Some(12000.0));

    feed.advance_to(GameClock(5.0));
    assert_eq!(feed.health(), Some(15400.0), "and it follows a scrub backwards too");
}

/// The session hears placed ship ranges only from the frame source, so ranges read while another
/// end is the source are held back and told once this end takes over, and told once only.
#[test]
fn placed_ranges_are_told_once_this_end_is_the_frame_source() {
    let (state, link, sent) = session();
    let replay_id = ReplayId::fresh();
    let told = |sent: &std::sync::mpsc::Receiver<LocalEvent>| {
        sent.try_iter().filter(|event| matches!(event, LocalEvent::PlacedShipRanges { .. })).count()
    };
    {
        let mut held = state.lock();
        held.my_user_id = 1;
        held.frame_source_id = 5;
    }
    let mut report = PlacedRangesReport::new();

    report.hold(&link, replay_id, PlacedShipRanges { space_size: 1400.0, hulls: Vec::new() });
    assert_eq!(told(&sent), 0, "another end is the frame source");

    state.lock().frame_source_id = 1;
    report.report(&link, replay_id);
    report.report(&link, replay_id);
    assert_eq!(told(&sent), 1, "told once on taking over");

    state.lock().frame_source_id = 5;
    report.report(&link, replay_id);
    state.lock().frame_source_id = 1;
    report.report(&link, replay_id);
    assert_eq!(told(&sent), 1, "and again on taking over once more");
}

/// A transition a baked frame carries is drawn between that frame and the next as evaluating it
/// at the drawn clock gives, so a hit eases, and a sonar mark that ended fades, at the playback
/// clock rather than the bake's.
#[test]
fn transitions_between_baked_frames_are_placed_at_the_drawn_clock() {
    let ship = EntityId::from(4u32);
    let health = wows_minimap_renderer::transition::Track {
        settled: 1.0,
        changes: vec![Change { at: GameClock(10.0), to: 0.4 }],
    };
    let bar = |x: f32| DrawCommand::HealthBar {
        entity_id: ship,
        pos: MinimapPos { x, y: 100.0 },
        fraction: 0.4,
        fill_color: [0, 255, 0],
        background_color: [50, 50, 50],
        background_alpha: 0.7,
        health: Some(health.clone()),
    };
    let ended_mark = DrawCommand::PingedShip {
        entity_id: ship,
        owner_id: EntityId::from(9u32),
        pos: MinimapPos { x: 100.0, y: 100.0 },
        yaw: 0.0,
        source_bearing: 0.0,
        ring: 0,
        hits: 1,
        remaining: Seconds::new(0.1),
        lifetime: Seconds::new(30.0),
        age: Seconds::new(29.9),
        color: [255, 0, 255],
        fade: Fade { appeared: None, ended: Some(GameClock(10.0)) },
    };
    let mut track = track(vec![10.0, 10.5]);
    track.frames = vec![vec![bar(100.0), ended_mark], vec![bar(110.0)]];
    let rate = PlaybackRate::new(2.0).expect("a positive rate");

    for clock in [10.0, 10.2, 10.45] {
        let drawn = moved_to(&track, clock);
        let at = Some(AnimationClock::new(GameClock(clock), rate));

        let carried = drawn
            .iter()
            .find_map(|command| match command {
                DrawCommand::HealthBar { health: Some(carried), .. } => Some(carried),
                _ => None,
            })
            .expect("the bar keeps its track between frames");
        assert_eq!(carried.fill(at), health.fill(at), "fill at {clock}");
        assert_eq!(carried.damage_chunk(at), health.damage_chunk(at), "chunk at {clock}");

        let fade = drawn
            .iter()
            .find_map(|command| match command {
                DrawCommand::PingedShip { fade, .. } => Some(*fade),
                _ => None,
            })
            .expect("an ended mark is drawn on while it fades");
        assert_eq!(fade.opacity(at), Fade { appeared: None, ended: Some(GameClock(10.0)) }.opacity(at));
    }
    let halfway = Some(AnimationClock::new(GameClock(10.2), rate));
    assert!(health.fill(halfway) < 1.0 && health.fill(halfway) > 0.4, "the hit is part way down at 10.2");
}

/// The saved ranges are the recording player's ship's, so a watched battle whose first frames do
/// not draw it yet opens no ranges rather than every ship's.
#[test]
fn a_watched_battles_saved_ranges_wait_for_the_recording_ship() {
    use crate::replay_render::collab::opening_ranges;

    let mut ranges = NO_RANGES;
    ranges.detection = true;
    let mut options = RenderOptions { show_ship_config: true, ..RenderOptions::default() };
    let other = drawn_ship(2, "Other", 10.0, false);

    assert_eq!(opening_ranges(Some(ranges), std::slice::from_ref(&other), &mut options), []);

    let own = drawn_ship(1, "Own", 20.0, true);
    assert_eq!(opening_ranges(Some(ranges), &[other, own], &mut options), [(EntityId::from(1_u32), ranges)]);
}

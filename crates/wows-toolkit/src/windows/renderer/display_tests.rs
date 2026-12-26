//! The replay settings drive the commands and the CPU frame of a paused viewport.

use std::collections::HashSet;
use std::io::Cursor;
use std::io::Write as _;
use std::path::PathBuf;
use std::time::Instant;

use image::ImageFormat;
use image::Rgb;
use image::RgbImage;
use wows_minimap_renderer::ICON_SIZE;
use wows_minimap_renderer::STATS_PANEL_WIDTH;
use wows_minimap_renderer::TEAM_ROSTER_WIDTH;
use wows_minimap_renderer::draw_command::ActivityFeedEntry;
use wows_minimap_renderer::draw_command::ActivityFeedKind;
use wows_minimap_renderer::draw_command::AimTarget;
use wows_minimap_renderer::draw_command::AimWeapon;
use wows_minimap_renderer::draw_command::BatteryFraction;
use wows_minimap_renderer::draw_command::BuildingRelation;
use wows_minimap_renderer::draw_command::ChargeCount;
use wows_minimap_renderer::draw_command::ChatEntry;
use wows_minimap_renderer::draw_command::ConsumableAvailability;
use wows_minimap_renderer::draw_command::HitPoints;
use wows_minimap_renderer::draw_command::KillFeedEntry;
use wows_minimap_renderer::draw_command::Meters;
use wows_minimap_renderer::draw_command::RosterBadge;
use wows_minimap_renderer::draw_command::RosterConsumable;
use wows_minimap_renderer::draw_command::RosterRow;
use wows_minimap_renderer::draw_command::RosterSide;
use wows_minimap_renderer::draw_command::RowShade;
use wows_minimap_renderer::draw_command::Seconds;
use wows_minimap_renderer::draw_command::ShipConfigCircleKind;
use wows_minimap_renderer::draw_command::ShipConfigFilter;
use wows_minimap_renderer::draw_command::SupportBuff;
use wows_minimap_renderer::draw_command::SupportPhase;
use wows_minimap_renderer::draw_command::TargetCertainty;
use wows_minimap_renderer::drawing::RegionKind;
use wows_minimap_renderer::drawing::SidePanelLayout;
use wows_minimap_renderer::toggles::TOGGLES;
use wows_minimap_renderer::trail::BakedTrails;
use wows_minimap_renderer::viewport::MapViewport;
use wows_replay_insights::player_events::OtherShip;
use wows_replay_insights::player_events::PlayerEvent;
use wows_replay_insights::player_events::PlayerEventKind;
use wows_replay_insights::player_events::PlayerEvents;
use wows_replay_insights::player_events::UsedConsumable;
use wows_replays::ReplayFile;
use wows_replays::types::PlaneId;
use wows_replays::types::ShotId;
use wows_toolkit_replay_data::frame::BgraFrame;
use wows_toolkit_replay_data::load::GameDataCache;
use wows_toolkit_replay_data::load::LoadedGameData;
use wows_toolkit_replay_data::replay_render::builds::BuildAccess;
use wows_toolkit_replay_data::replay_render::builds::PlayerBuild;
use wows_toolkit_replay_data::replay_render::motion::FrameMotion;
use wows_toolkit_replay_data::replay_render::raster::build_canvas;
use wows_toolkit_replay_data::replay_render::raster::raster_commands;
use wows_toolkit_replay_data::replay_render::roster_focus::roster_row_of;
use wows_toolkit_replay_data::replay_render::track::FrameIndex;
use wows_toolkit_replay_data::replay_render::view::ElementRect;
use wows_toolkit_replay_data::sample::sample_model;
use wowsunpack::game_types::BattleResult;
use wowsunpack::vfs::MemoryFS;
use wowsunpack::vfs::VfsPath;
use zgui::geom::Device;
use zgui::geom::DevicePx;
use zgui::geom::Point;
use zgui::reactive::prelude::Update;
use zgui::vocab::Toggled;

use super::*;

const GEAR: &str = "replay-renderer-settings-toggle";
const ADVANTAGE_HOVER: &str = "replay-renderer-advantage-hover";
const SUPPORT_READING: &str = "replay-renderer-support-reading";
const AIM_READING: &str = "replay-renderer-aim-reading";
const AGE_TRAILS: &str = "renderer-opt-trails";
const SPEED_TRAILS: &str = "renderer-opt-speed-trails";
const DEAD_TRAILS: &str = "renderer-opt-dead-trails";
const RANGES: &str = "renderer-opt-ship-ranges";
const ROSTERS: &str = "renderer-opt-team-rosters";
const STATS: &str = "renderer-opt-stats-panel";
/// Places transitions at the playback clock rather than drawing them finished; no command comes or goes.
const ANIMATIONS: &str = "renderer-opt-animations";
const CHAT: &str = "renderer-opt-chat";
const KILL_FEED: &str = "renderer-opt-kill-feed";
const SHIP_POSITION: MinimapPos = MinimapPos { x: 250.0, y: 200.0 };

struct DisplaySwitch {
    id: &'static str,
    visible: fn(&DrawCommand) -> bool,
}

const MAP_SWITCHES: &[DisplaySwitch] = &[
    DisplaySwitch { id: "renderer-opt-hp-bars", visible: |cmd| matches!(cmd, DrawCommand::HealthBar { .. }) },
    DisplaySwitch { id: "renderer-opt-tracers", visible: |cmd| matches!(cmd, DrawCommand::ShotTracer { .. }) },
    DisplaySwitch { id: "renderer-opt-torpedoes", visible: |cmd| matches!(cmd, DrawCommand::Torpedo { .. }) },
    DisplaySwitch { id: "renderer-opt-planes", visible: |cmd| matches!(cmd, DrawCommand::Plane { .. }) },
    DisplaySwitch { id: "renderer-opt-smoke", visible: |cmd| matches!(cmd, DrawCommand::Smoke { .. }) },
    DisplaySwitch {
        id: "renderer-opt-consumables",
        visible: |cmd| matches!(cmd, DrawCommand::ConsumableRadius { .. }),
    },
    DisplaySwitch {
        id: "renderer-opt-submarine-surveillance",
        visible: |cmd| matches!(cmd, DrawCommand::SubmarineSurveillanceRadius { .. }),
    },
    DisplaySwitch {
        id: "renderer-opt-submarine-status",
        visible: |cmd| matches!(cmd, DrawCommand::SubmarineStatus { .. }),
    },
    DisplaySwitch {
        id: "renderer-opt-pingers",
        visible: |cmd| {
            matches!(
                cmd,
                DrawCommand::PingerWave { .. } | DrawCommand::PingedShip { .. } | DrawCommand::SubmarineColor { .. }
            )
        },
    },
    DisplaySwitch { id: "renderer-opt-capture-points", visible: |cmd| matches!(cmd, DrawCommand::CapturePoint { .. }) },
    DisplaySwitch { id: "renderer-opt-buildings", visible: |cmd| matches!(cmd, DrawCommand::Building { .. }) },
    DisplaySwitch {
        id: "renderer-opt-player-names",
        visible: |cmd| matches!(cmd, DrawCommand::Ship { player_name: Some(_), .. }),
    },
    DisplaySwitch {
        id: "renderer-opt-ship-names",
        visible: |cmd| matches!(cmd, DrawCommand::Ship { ship_name: Some(_), .. }),
    },
    DisplaySwitch { id: "renderer-opt-dead-ships", visible: |cmd| matches!(cmd, DrawCommand::DeadShip { .. }) },
    DisplaySwitch {
        id: "renderer-opt-dead-ship-names",
        visible: |cmd| matches!(cmd, DrawCommand::DeadShip { player_name: Some(_), ship_name: Some(_), .. }),
    },
    DisplaySwitch {
        id: "renderer-opt-camera-direction",
        visible: |cmd| matches!(cmd, DrawCommand::CameraDirection { .. }),
    },
    DisplaySwitch {
        id: "renderer-opt-armament",
        visible: |cmd| matches!(cmd, DrawCommand::Ship { name_color: Some(_), .. }),
    },
    DisplaySwitch { id: "renderer-opt-score", visible: |cmd| matches!(cmd, DrawCommand::ScoreBar { .. }) },
    DisplaySwitch { id: "renderer-opt-timer", visible: |cmd| matches!(cmd, DrawCommand::Timer { .. }) },
    DisplaySwitch { id: KILL_FEED, visible: |cmd| matches!(cmd, DrawCommand::KillFeed { .. }) },
    DisplaySwitch { id: CHAT, visible: |cmd| matches!(cmd, DrawCommand::ChatOverlay { .. }) },
    DisplaySwitch {
        id: "renderer-opt-battle-result",
        visible: |cmd| matches!(cmd, DrawCommand::BattleResultOverlay { .. }),
    },
    DisplaySwitch { id: "renderer-opt-buffs", visible: |cmd| matches!(cmd, DrawCommand::TeamBuffs { .. }) },
    DisplaySwitch {
        id: "renderer-opt-advantage",
        visible: |cmd| matches!(cmd, DrawCommand::ScoreBar { advantage: Some(_), .. }),
    },
    DisplaySwitch {
        id: "renderer-opt-score-timers",
        visible: |cmd| matches!(cmd, DrawCommand::ScoreBar { team0_timer: Some(_), team1_timer: Some(_), .. }),
    },
];

#[test]
fn map_switches_redraw_the_paused_frame_in_both_directions() {
    let mut covered: Vec<_> = MAP_SWITCHES.iter().map(|case| case.id).collect();
    covered.extend([AGE_TRAILS, SPEED_TRAILS, DEAD_TRAILS, RANGES, ROSTERS, STATS, ANIMATIONS]);
    covered.sort_unstable();
    let mut offered: Vec<_> = TOGGLES.iter().map(|toggle| toggle.id).collect();
    offered.sort_unstable();
    assert_eq!(covered, offered);

    let (mut window, session) = open_battle(map_commands());
    click(&mut window, GEAR);
    for DisplaySwitch { id, visible } in MAP_SWITCHES {
        check_switch(&mut window, session, id, |window, commands, on| {
            assert_eq!(commands.iter().any(visible), on, "{id}: draw command");
            assert!(commands.iter().any(|cmd| matches!(cmd, DrawCommand::Ship { .. })), "{id}: the ship remains");
            match *id {
                "renderer-opt-hp-bars" => {
                    for command in commands {
                        if let DrawCommand::ConsumableIcons { has_hp_bar, .. }
                        | DrawCommand::SubmarineStatus { has_hp_bar, .. } = command
                        {
                            assert_eq!(*has_hp_bar, on, "leave room only for a visible HP bar");
                        }
                    }
                }
                "renderer-opt-armament" => {
                    let tips = commands.iter().filter(|cmd| matches!(cmd, DrawCommand::ShotTracerTip { .. })).count();
                    assert_eq!(tips, usize::from(on), "shell tip tint follows the armament switch");
                    assert!(commands.iter().any(|cmd| matches!(cmd, DrawCommand::ShotTracer { .. })));
                }
                "renderer-opt-score" | "renderer-opt-advantage" => {
                    assert_eq!(shown(window, ADVANTAGE_HOVER), on);
                    assert_eq!(commands.iter().any(|cmd| matches!(cmd, DrawCommand::TeamAdvantage { .. })), on);
                }
                _ => {}
            }
        });
    }
}

#[test]
fn trail_and_range_switches_keep_per_ship_choices() {
    let live = EntityId::from(1u32);
    let dead = EntityId::from(2u32);
    let (mut window, session) = open_battle(vec![
        ship(),
        range_circle(live, "Captain", ShipConfigCircleKind::Detection, SHIP_POSITION),
        range_circle(live, "Captain", ShipConfigCircleKind::MainBattery, SHIP_POSITION),
        range_circle(EntityId::from(3u32), "Other", ShipConfigCircleKind::Detection, pos(450.0, 500.0)),
    ]);
    session.choices.update(|choices| {
        choices.replace_ranges(HashMap::from([(
            "Captain".to_owned(),
            ShipConfigFilter { detection: true, ..Default::default() },
        )]));
    });
    click(&mut window, GEAR);

    check_switch(&mut window, session, AGE_TRAILS, |_, commands, on| {
        assert_eq!(trails(commands).count(), if on { 2 } else { 0 });
    });
    check_switch(&mut window, session, SPEED_TRAILS, |_, commands, on| {
        assert_eq!(trails(commands).count(), if on { 2 } else { 0 });
    });

    press(&mut window, AGE_TRAILS);
    check_switch(&mut window, session, SPEED_TRAILS, |_, commands, on| {
        let (_, colors) = trails(commands).find(|(entity, _)| *entity == live).expect("the live ship has a trail");
        let hottest = colors.iter().position(|(_, color)| *color == [255, 0, 0]);
        assert_eq!(hottest, Some(if on { 1 } else { 2 }), "fastest sample vs. newest sample");
    });
    check_switch(&mut window, session, DEAD_TRAILS, |_, commands, on| {
        assert!(trails(commands).any(|(entity, _)| entity == live));
        assert_eq!(trails(commands).any(|(entity, _)| entity == dead), on);
    });

    session.choices.update(|choices| choices.replace_trail_hidden(HashSet::from(["Lost".to_owned()])));
    session.draw();
    check_switch(&mut window, session, AGE_TRAILS, |_, commands, on| {
        let ids: Vec<_> = trails(commands).map(|(entity, _)| entity).collect();
        if on {
            assert_eq!(ids, [live]);
        } else {
            assert!(ids.is_empty());
        }
    });

    check_switch(&mut window, session, RANGES, |_, commands, on| {
        let circles: Vec<_> = commands
            .iter()
            .filter_map(|command| match command {
                DrawCommand::ShipConfigCircle { entity_id, kind, .. } => Some((*entity_id, *kind)),
                _ => None,
            })
            .collect();
        if on {
            assert_eq!(circles, [(live, ShipConfigCircleKind::Detection)]);
        } else {
            assert!(circles.is_empty());
        }
    });
}

/// The recording player's own range switches draw that ship's circles alone and carry the range
/// layer with them, and the layer turned on with no ship showing any draws every ship's.
#[test]
fn the_ranges_switch_and_the_own_ship_ranges_draw_circles() {
    const OWN_DETECTION: &str = "replay-renderer-own-range-detection";
    let (own, other) = (EntityId::from(1u32), EntityId::from(3u32));
    let mut own_ship = ship();
    if let DrawCommand::Ship { is_self, .. } = &mut own_ship {
        *is_self = true;
    }
    let mut other_ship = ship();
    if let DrawCommand::Ship { entity_id, player_name, pos: at, .. } = &mut other_ship {
        (*entity_id, *player_name, *at) = (other, Some("Other".into()), pos(450.0, 500.0));
    }
    let (mut window, session) = open_battle(vec![
        own_ship,
        other_ship,
        range_circle(own, "Captain", ShipConfigCircleKind::Detection, SHIP_POSITION),
        range_circle(own, "Captain", ShipConfigCircleKind::MainBattery, SHIP_POSITION),
        range_circle(other, "Other", ShipConfigCircleKind::Detection, pos(450.0, 500.0)),
    ]);
    let circles = || -> Vec<(EntityId, ShipConfigCircleKind)> {
        visible_commands(session)
            .iter()
            .filter_map(|command| match command {
                DrawCommand::ShipConfigCircle { entity_id, kind, .. } => Some((*entity_id, *kind)),
                _ => None,
            })
            .collect()
    };
    click(&mut window, GEAR);
    assert!(circles().is_empty(), "no ranges are drawn at first");

    press(&mut window, OWN_DETECTION);
    assert_eq!(circles(), [(own, ShipConfigCircleKind::Detection)], "the range asked for");
    assert!(checked(&mut window, RANGES), "and the layer is on with it");
    press(&mut window, RANGES);
    assert!(circles().is_empty());
    press(&mut window, RANGES);
    assert_eq!(circles(), [(own, ShipConfigCircleKind::Detection)], "the layer keeps whose ranges it draws");

    press(&mut window, OWN_DETECTION);
    assert!(!checked(&mut window, RANGES), "the last range off puts the layer away");
    press(&mut window, RANGES);
    assert_eq!(circles().len(), 3, "with none chosen, the layer draws every ship's");
    assert!(checked(&mut window, OWN_DETECTION), "the own ship's among them");
}

#[test]
fn panel_switches_replace_each_other_and_filter_the_activity_feed() {
    let mut commands = map_commands();
    let x = MINIMAP_SIZE as i32;
    let width = STATS_PANEL_WIDTH as i32;
    let clock = GameClock(2.0);
    commands.extend([
        DrawCommand::StatsPanel { x, width },
        DrawCommand::StatsActivityFeed {
            x,
            y: 120,
            width,
            height: 240,
            entries: vec![
                ActivityFeedEntry { clock, kind: ActivityFeedKind::Kill(kill()), reveal: 1.0, shade: RowShade::Plain },
                ActivityFeedEntry { clock, kind: ActivityFeedKind::Chat(chat()), reveal: 1.0, shade: RowShade::Banded },
            ],
        },
        DrawCommand::TeamRoster {
            side: RosterSide::Friendly,
            x: 0,
            y: 0,
            width: TEAM_ROSTER_WIDTH as i32,
            height: CANVAS_HEIGHT as i32,
            rows: Vec::new(),
        },
    ]);
    let (mut window, session) = open_battle(commands);
    click(&mut window, GEAR);
    check_panel(&mut window, session, SidePanelLayout::None);

    press(&mut window, STATS);
    check_panel(&mut window, session, SidePanelLayout::StatsPanel);
    for id in [KILL_FEED, CHAT] {
        check_switch(&mut window, session, id, |_, commands, on| {
            let entries = commands
                .iter()
                .find_map(|command| match command {
                    DrawCommand::StatsActivityFeed { entries, .. } => Some(entries),
                    _ => None,
                })
                .expect("stats activity feed");
            let has_kill = entries.iter().any(|entry| matches!(&entry.kind, ActivityFeedKind::Kill(_)));
            let has_chat = entries.iter().any(|entry| matches!(&entry.kind, ActivityFeedKind::Chat(_)));
            assert_eq!((has_kill, has_chat), (id != KILL_FEED || on, id != CHAT || on));
        });
    }

    press(&mut window, ROSTERS);
    check_panel(&mut window, session, SidePanelLayout::TeamRosters);
    press(&mut window, STATS);
    check_panel(&mut window, session, SidePanelLayout::StatsPanel);
    press(&mut window, STATS);
    check_panel(&mut window, session, SidePanelLayout::None);
    press(&mut window, ROSTERS);
    check_panel(&mut window, session, SidePanelLayout::TeamRosters);
    press(&mut window, ROSTERS);
    check_panel(&mut window, session, SidePanelLayout::None);
}

fn check_panel(window: &mut HeadlessWindow, session: RendererSession, layout: SidePanelLayout) {
    let frame = settled_frame(window, session);
    let stats = layout == SidePanelLayout::StatsPanel;
    let rosters = layout == SidePanelLayout::TeamRosters;
    let gutters = match layout {
        SidePanelLayout::None => 0,
        SidePanelLayout::StatsPanel => STATS_PANEL_WIDTH,
        SidePanelLayout::TeamRosters => 2 * TEAM_ROSTER_WIDTH,
    };
    assert_eq!(checked(window, STATS), stats);
    assert_eq!(checked(window, ROSTERS), rosters);
    assert_eq!(
        session.frame_size.get_untracked(),
        Some(FrameSize { width: MINIMAP_SIZE + gutters, height: CANVAS_HEIGHT })
    );
    assert!(frame.width() > 0 && frame.height() > 0);
    assert_eq!(session.map_origin.get_untracked().0, if rosters { TEAM_ROSTER_WIDTH as f32 } else { 0.0 });
    let commands = visible_commands(session);
    assert_eq!(commands.iter().any(|cmd| matches!(cmd, DrawCommand::StatsPanel { .. })), stats);
    assert_eq!(commands.iter().any(|cmd| matches!(cmd, DrawCommand::TeamRoster { .. })), rosters);
    assert_eq!(commands.iter().any(|cmd| matches!(cmd, DrawCommand::KillFeed { .. })), !stats);
    assert_eq!(commands.iter().any(|cmd| matches!(cmd, DrawCommand::ChatOverlay { .. })), !stats);
}

fn check_switch(
    window: &mut HeadlessWindow,
    session: RendererSession,
    id: &str,
    check: impl Fn(&HeadlessWindow, &[DrawCommand], bool),
) {
    let at = session.playback.with_untracked(Playback::at);
    let track = session.track_untracked().expect("the fixture is loaded");
    let initial = checked(window, id);
    let before = settled_frame(window, session);
    check(window, &visible_commands(session), initial);

    let asked = session.frames_asked();
    let previously_shown = session.shown_draw_for_test();
    press(window, id);
    assert!(session.frames_asked() > asked, "{id}: a paused redraw was requested");
    assert_eq!(checked(window, id), !initial, "{id}: the checkbox changed");
    let changed = wait_for_frame(window, session, id, || session.shown_draw_for_test() > previously_shown);
    check(window, &visible_commands(session), !initial);
    assert!(changed.bytes() != before.bytes(), "{id}: the displayed pixels changed");

    let asked = session.frames_asked();
    let previously_shown = session.shown_draw_for_test();
    press(window, id);
    assert!(session.frames_asked() > asked, "{id}: restoring also redraws the paused frame");
    assert_eq!(checked(window, id), initial, "{id}: the checkbox was restored");
    let restored = wait_for_frame(window, session, id, || session.shown_draw_for_test() > previously_shown);
    check(window, &visible_commands(session), initial);
    assert!(restored.bytes() == before.bytes(), "{id}: the displayed pixels were restored");
    assert_eq!(session.playback.with_untracked(Playback::at), at, "{id}: playback did not advance");
    assert!(!session.playback.with_untracked(Playback::is_playing));
    assert!(Arc::ptr_eq(&track, &session.track_untracked().expect("the track is still loaded")), "{id}: no rebake");
}

fn press(window: &mut HeadlessWindow, id: &str) {
    tab_to(window, id);
    click(window, id);
}

fn checked(window: &mut HeadlessWindow, id: &str) -> bool {
    let element = window.by_test_id(id).unwrap_or_else(|| panic!("{id} is shown"));
    match window.a11y(element).and_then(|state| state.checked) {
        Some(Toggled::True) => true,
        Some(Toggled::False) => false,
        other => panic!("{id}: expected a checkbox, got {other:?}"),
    }
}

fn settled_frame(window: &mut HeadlessWindow, session: RendererSession) -> BgraFrame {
    wait_for_frame(window, session, "the canvas", || session.draws_settled_for_test())
}

#[track_caller]
fn wait_for_frame(
    window: &mut HeadlessWindow,
    session: RendererSession,
    expected: &str,
    ready: impl Fn() -> bool,
) -> BgraFrame {
    let started = Instant::now();
    loop {
        settle(window);
        if ready()
            && let Some(frame) = session.sink().latest_frame()
        {
            return frame;
        }
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "{expected}: the requested CPU frame did not finish ({})",
            session.draw_status_for_test()
        );
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn visible_commands(session: RendererSession) -> Vec<DrawCommand> {
    let track = session.track_untracked().expect("the fixture is loaded");
    let (at, clock) = session.playback.with_untracked(|playback| (playback.at(), playback.clock(&track)));
    let motion = FrameMotion::between(&track, at).expect("the paused frame exists");
    session.layers.with_untracked(|layers| {
        session.choices.with_untracked(|choices| {
            raster_commands(&track, &motion, clock, &layers.options, layers.show_dead_ships, choices, Vec::new())
        })
    })
}

fn open_battle(commands: Vec<DrawCommand>) -> (HeadlessWindow, RendererSession) {
    open_battle_frames(vec![commands])
}

/// A battle whose first frames are `frames`, drawn through the fixture's canvas.
fn open_battle_frames(frames: Vec<Vec<DrawCommand>>) -> (HeadlessWindow, RendererSession) {
    open_battle_frames_in(frames, WindowSize { width: 1200.0, height: 800.0 })
}

/// [`open_battle_frames`] in a window of `size`.
fn open_battle_frames_in(frames: Vec<Vec<DrawCommand>>, size: WindowSize) -> (HeadlessWindow, RendererSession) {
    open_battle_with_builds(frames, size, HashMap::new())
}

/// [`open_battle_frames_in`] with `builds` read for its players.
fn open_battle_with_builds(
    frames: Vec<Vec<DrawCommand>>,
    size: WindowSize,
    builds: HashMap<EntityId, PlayerBuild>,
) -> (HeadlessWindow, RendererSession) {
    // Only the replay header identifies the canvas assets. Commands come from the fixture track.
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/replays/20260213_143518_PASB110-Vermont_22_tierra_del_fuego.wowsreplay");
    let replay = ReplayFile::from_file(&path).expect("the replay fixture reads");
    let version = Version::try_from_client_exe(&replay.meta.clientVersionFromExe).expect("the replay has a version");
    let provider = wowsunpack::game_params::provider::GameMetadataProvider::from_params_no_specs(Vec::new())
        .expect("the fixture provider builds");
    let vfs: VfsPath = MemoryFS::new().into();
    let map = replay.meta.mapName.strip_prefix("spaces/").unwrap_or(&replay.meta.mapName);
    let png = |size, color| {
        let mut bytes = Cursor::new(Vec::new());
        RgbImage::from_pixel(size, size, Rgb(color)).write_to(&mut bytes, ImageFormat::Png).expect("the PNG encodes");
        bytes.into_inner()
    };
    write_asset(&vfs, &format!("spaces/{map}/minimap.png"), &png(MINIMAP_SIZE, [5, 13, 19]));
    let icon = png(24, [243, 197, 123]);
    for path in [
        "gui/battle_hud/markers_minimap/plane/controllable/fighter_he_ally.png",
        "gui/consumables/consumable_PCY001.png",
        "gui/powerups/drops/icon_marker_damage.png",
    ] {
        write_asset(&vfs, path, &icon);
    }
    for path in
        ["gui/fla/minimap/ship_icons/minimap_submarine.svg", "gui/fla/minimap/ship_icons/minimap_auxiliary_dead.svg"]
    {
        write_asset(&vfs, path, br#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24"><path fill="white" d="M2 2H22L12 22Z"/></svg>"#);
    }
    let data = GameDataCache::holding_for_test(Arc::new(LoadedGameData::for_test_with_version(provider, vfs, version)));
    let canvas = build_canvas(&path, &data, SidePanelLayout::None).expect("the replay canvas builds");
    let mut fixture = track(&[6.0, 6.5], 6.0);
    fixture.builds = builds;
    for (kept, commands) in fixture.frames.iter_mut().zip(frames) {
        *kept = commands;
    }
    let live = EntityId::from(1u32);
    let dead = EntityId::from(2u32);
    fixture.trails = BakedTrails::from_history(
        HashMap::from([
            (
                live,
                vec![
                    (pos(160.0, 210.0), GameClock(1.0), 0),
                    (pos(220.0, 220.0), GameClock(2.0), 300),
                    (SHIP_POSITION, GameClock(3.0), 50),
                ],
            ),
            (dead, vec![(pos(400.0, 520.0), GameClock(1.0), 0), (pos(450.0, 500.0), GameClock(2.0), 200)]),
        ]),
        |id| Some(if id == live { "Captain" } else { "Lost" }.into()),
        |id| (id == dead).then_some(GameClock(4.0)),
    );
    let mut setup = Some((path, data, canvas));
    let (mut window, session) = open_sized_with_setup(fixture, size, move |session| {
        let (path, data, canvas) = setup.take().expect("one fixture session");
        session.hold_canvas_for_test(path, data, canvas);
    });
    session.draw();
    settled_frame(&mut window, session);
    (window, session)
}

fn write_asset(vfs: &VfsPath, path: &str, bytes: &[u8]) {
    let asset = vfs.join(path).expect("valid asset path");
    asset.parent().create_dir_all().expect("asset directory");
    asset.create_file().expect("fixture asset").write_all(bytes).expect("written asset");
}

fn pos(x: f32, y: f32) -> MinimapPos {
    MinimapPos { x, y }
}

fn ship() -> DrawCommand {
    DrawCommand::Ship {
        entity_id: EntityId::from(1u32),
        pos: SHIP_POSITION,
        yaw: 0.0,
        species: Some("Submarine".into()),
        color: Some([140, 160, 180]),
        visibility: ShipVisibility::Visible,
        opacity: 1.0,
        is_self: false,
        player_name: Some("Captain".into()),
        ship_name: Some("Submarine".into()),
        is_detected_teammate: false,
        is_disconnected: false,
        name_color: Some([243, 151, 44]),
    }
}

fn range_circle(entity_id: EntityId, player_name: &str, kind: ShipConfigCircleKind, pos: MinimapPos) -> DrawCommand {
    DrawCommand::ShipConfigCircle {
        entity_id,
        pos,
        radius_px: 45.0,
        color: [250, 160, 50],
        alpha: 0.8,
        dashed: kind == ShipConfigCircleKind::Detection,
        label: Some("6.0 km".into()),
        kind,
        player_name: player_name.into(),
        is_self: false,
    }
}

fn trails(commands: &[DrawCommand]) -> impl Iterator<Item = (EntityId, &[(MinimapPos, [u8; 3])])> {
    commands.iter().filter_map(|command| match command {
        DrawCommand::PositionTrail { entity_id, points, .. } => Some((*entity_id, points.as_slice())),
        _ => None,
    })
}

fn map_commands() -> Vec<DrawCommand> {
    let entity_id = EntityId::from(1u32);
    let color = [180, 140, 80];
    vec![
        DrawCommand::ScoreBar {
            team0: 600,
            team1: 400,
            team0_color: [0, 255, 0],
            team1_color: [255, 0, 0],
            max_score: 1000,
            team0_timer: Some("3:15".into()),
            team1_timer: Some("5:32".into()),
            advantage: Some((AdvantageLevel::Weak, 0)),
            team0_track: None,
            team1_track: None,
        },
        DrawCommand::TeamAdvantage {
            level: Some(AdvantageLevel::Weak),
            color,
            breakdown: AdvantageBreakdown::default(),
        },
        DrawCommand::TeamBuffs { friendly_buffs: vec![("damage".into(), 2)], enemy_buffs: Vec::new() },
        DrawCommand::CapturePoint {
            pos: pos(570.0, 540.0),
            radius: 28,
            color,
            alpha: 0.25,
            label: "A".into(),
            progress: 0.0,
            invader_color: None,
            flag_icon: None,
        },
        DrawCommand::ShotTracer { from: pos(300.0, 470.0), to: pos(350.0, 480.0), color },
        DrawCommand::ShotTracerTip { at: pos(350.0, 480.0), color: [255, 100, 60] },
        DrawCommand::Torpedo { pos: pos(450.0, 430.0), color },
        DrawCommand::PingerWave {
            owner_id: EntityId::from(3u32),
            shot_id: ShotId::from(11u32),
            origin: pos(420.0, 600.0),
            front: pos(440.0, 560.0),
            color,
        },
        DrawCommand::Smoke { pos: pos(580.0, 255.0), radius: 28, color, alpha: 0.5 },
        DrawCommand::CameraDirection {
            entity_id,
            pos: SHIP_POSITION,
            yaw: std::f32::consts::PI,
            color: [255, 0, 0],
            length: wows_minimap_renderer::ICON_SIZE as i32,
        },
        DrawCommand::DeadShip {
            entity_id: EntityId::from(2u32),
            pos: pos(450.0, 550.0),
            yaw: 0.0,
            species: None,
            color: None,
            is_self: false,
            player_name: Some("Lost".into()),
            ship_name: Some("Cruiser".into()),
            sinking: None,
        },
        ship(),
        DrawCommand::HealthBar {
            entity_id,
            pos: SHIP_POSITION,
            fraction: 0.5,
            fill_color: color,
            background_color: [0; 3],
            background_alpha: 0.7,
            health: None,
        },
        DrawCommand::SubmarineStatus {
            entity_id,
            pos: SHIP_POSITION,
            battery: BatteryFraction::from_charge(60.0, 100.0),
            depth: Meters::new(30.0),
            has_hp_bar: true,
        },
        DrawCommand::PingedShip {
            entity_id,
            owner_id: EntityId::from(3u32),
            pos: SHIP_POSITION,
            yaw: std::f32::consts::FRAC_PI_2,
            source_bearing: std::f32::consts::FRAC_PI_2,
            ring: 0,
            hits: 2,
            remaining: Seconds::new(40.0),
            lifetime: Seconds::new(65.0),
            age: Seconds::new(5.0),
            color: [255, 0, 0],
            fade: wows_minimap_renderer::transition::Fade::SETTLED,
        },
        DrawCommand::SubmarineColor { entity_id, pos: SHIP_POSITION, color: [0, 200, 255] },
        DrawCommand::SubmarineSurveillanceRadius {
            entity_id,
            pos: SHIP_POSITION,
            radius_px: 59,
            color: [100, 85, 190],
            alpha: 0.3,
        },
        DrawCommand::ConsumableRadius {
            entity_id,
            pos: SHIP_POSITION,
            radius_px: 83,
            color: [50, 190, 100],
            alpha: 0.3,
        },
        DrawCommand::ConsumableIcons {
            entity_id,
            pos: SHIP_POSITION,
            icon_keys: vec!["PCY001".into()],
            is_friendly: true,
            has_hp_bar: true,
        },
        DrawCommand::Building {
            pos: pos(690.0, 270.0),
            color,
            is_alive: true,
            icon_type: None,
            relation: BuildingRelation::Neutral,
        },
        DrawCommand::Plane {
            plane_id: PlaneId::from(1u64),
            owner_entity_id: entity_id,
            pos: pos(100.0, 500.0),
            icon_key: "controllable/fighter_he_ally".into(),
            player_name: None,
            ship_name: None,
        },
        DrawCommand::KillFeed { entries: vec![kill()], arrival: None },
        DrawCommand::ChatOverlay { entries: vec![chat()] },
        DrawCommand::Timer { time_remaining: Some(590), elapsed: ElapsedClock(10.0), remaining: None },
        DrawCommand::BattleResultOverlay {
            result: BattleResult::Victory,
            finish_type: None,
            color,
            subtitle_above: false,
        },
    ]
}

fn kill() -> KillFeedEntry {
    KillFeedEntry {
        killer_name: Some("Captain".into()),
        killer_species: None,
        killer_ship_name: None,
        killer_color: [20, 210, 110],
        killer_is_friendly: true,
        victim_name: "Lost".into(),
        victim_species: None,
        victim_ship_name: None,
        victim_color: [250, 100, 50],
        victim_is_friendly: false,
        cause: None,
    }
}

fn chat() -> ChatEntry {
    ChatEntry {
        clan_tag: Default::default(),
        clan_color: None,
        player_name: "Captain".into(),
        team_color: [20, 210, 110],
        ship_species: None,
        ship_name: None,
        message: "Capture point A".into(),
        message_color: [255; 3],
        opacity: 1.0,
        font_hint: Default::default(),
    }
}

/// A roster row with the names and health a card reads.
fn roster_row(entity_id: EntityId, player_name: &str, ship_name: &str) -> RosterRow {
    RosterRow {
        entity_id,
        team_id: 0,
        player_name: player_name.into(),
        clan_tag: None,
        clan_color: None,
        ship_name: ship_name.into(),
        ship_param_id: None,
        class_icon_key: None,
        species: None,
        hp: Some(HitPoints { current: 50.0, max: 100.0, healable: 0.0, healable_per_charge: 0.0 }),
        heal_availability: ConsumableAvailability::Unavailable,
        is_dead: false,
        is_self: false,
        is_spotted: false,
        is_disconnected: false,
        kills: 1,
        damage_dealt: 1000.0,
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

/// Where the frame drew `entity_id`'s roster row, as the middle of it in the window.
fn row_middle(session: RendererSession, entity_id: EntityId) -> Point<DevicePx, Device> {
    let row = roster_row_of(&session.regions_for_test(), entity_id).expect("the row was drawn");
    canvas_middle(session, row.rect)
}

/// The middle of `rect`, in canvas pixels, in the window.
fn canvas_middle(session: RendererSession, rect: [f32; 4]) -> Point<DevicePx, Device> {
    let [left, top, width, height] = rect;
    let (x, y, density) = session.map.with_untracked(|map| {
        let rect = map.element_rect([left, top, width, height]).expect("the frame was placed");
        let placement = map.placement().expect("the frame was placed");
        let window = map
            .to_window(ElementPoint { x: rect.left + rect.width / 2.0, y: rect.top + rect.height / 2.0 })
            .expect("the frame was placed");
        (window.x, window.y, placement.bounds.density.0)
    });

    Point::new(DevicePx(x * density), DevicePx(y * density))
}

#[test]
fn a_roster_row_focuses_its_ship_and_opens_a_card_that_seeks() {
    let captain = EntityId::from(1u32);
    let mut commands = map_commands();
    commands.push(DrawCommand::TeamRoster {
        side: RosterSide::Friendly,
        x: 0,
        y: 0,
        width: TEAM_ROSTER_WIDTH as i32,
        height: CANVAS_HEIGHT as i32,
        rows: vec![roster_row(captain, "Captain", "Submarine")],
    });
    let (mut window, session) = open_battle(commands);
    let rosters = TOGGLES.iter().find(|toggle| toggle.id == ROSTERS).expect("the roster switch");
    session.toggle_layer(rosters, true);
    let wide = Some(FrameSize { width: MINIMAP_SIZE + 2 * TEAM_ROSTER_WIDTH, height: CANVAS_HEIGHT });
    wait_for_frame(&mut window, session, "the rosters", || {
        session.draws_settled_for_test() && session.frame_size.get_untracked() == wide
    });
    let resting = settled_frame(&mut window, session);
    let kill = PlayerEvent {
        clock: ElapsedClock(0.5),
        kind: PlayerEventKind::Kill {
            victim: OtherShip {
                entity_id: EntityId::from(2u32),
                ship_name: "Cruiser".into(),
                player_name: "Lost".into(),
            },
        },
    };
    let consumable = PlayerEvent {
        clock: ElapsedClock(0.1),
        kind: PlayerEventKind::ConsumableUsed {
            consumable: UsedConsumable { name: "Damage Control Party".into(), icon_key: Some("PCY001".into()) },
        },
    };
    session.events.set(
        BattleEvents::from_read(Vec::new(), None, HashMap::new())
            .with_players(PlayerEvents::from_players([(captain, vec![kill, consumable])])),
    );

    // Resting on the row focuses the map on its ship, paused, without a click.
    let drawn_before = session.shown_draw_for_test();
    window.hover_at(row_middle(session, captain));
    let focused =
        wait_for_frame(&mut window, session, "the focused frame", || session.shown_draw_for_test() > drawn_before);
    assert_eq!(session.roster_focus().hovered, Some(captain));
    assert!(focused.bytes() != resting.bytes(), "the rest of the map is dimmed");
    assert!(!session.playback.with_untracked(Playback::is_playing));

    // A click opens the row's card, oldest event first.
    window.click_at(row_middle(session, captain));
    settle(&mut window);
    assert_eq!(session.roster_focus().expanded, Some(captain));
    assert!(shown(&window, "replay-renderer-player-card"), "the card opens beside its row");
    let labels = window.texts_by_class("wt-renderer-timeline__label");
    assert_eq!(labels.len(), 2);
    assert!(labels[0].contains("Damage Control Party") && labels[1].contains("Cruiser"), "{labels:?}");

    // An entry moves playback to it, and the card stays open.
    click(&mut window, "replay-renderer-player-card-row-1");
    let track = session.track_untracked().expect("the fixture is loaded");
    assert_eq!(session.playback.with_untracked(|playback| playback.elapsed(&track)), 0.5);
    assert!(shown(&window, "replay-renderer-player-card"));

    // Escape closes it, as does a click on the row again or on the map.
    window.press_key(NamedKey::Escape, Modifiers::NONE);
    settle(&mut window);
    assert!(!shown(&window, "replay-renderer-player-card"), "Escape closes the card");
    window.click_at(row_middle(session, captain));
    settle(&mut window);
    window.click_at(row_middle(session, captain));
    settle(&mut window);
    assert!(!shown(&window, "replay-renderer-player-card"), "the row closes its own card");
    window.click_at(row_middle(session, captain));
    settle(&mut window);
    window.click_at(map_point(session, (384.0, 384.0)));
    settle(&mut window);
    assert!(!shown(&window, "replay-renderer-player-card"), "a click on the map closes the card");
    assert_eq!(session.roster_focus().expanded, None);
}

fn support(caster: u32, name: &str, remaining: f32) -> SupportBuff {
    SupportBuff {
        caster_id: EntityId::from(caster),
        icon_key: "PCY001".into(),
        name: name.into(),
        description: format!("{name} does a thing").into(),
        caster_ship: "New Jersey".into(),
        caster_player: format!("caster{caster}").into(),
        color: [80, 200, 80],
        remaining: Some(Seconds::new(remaining)),
    }
}

/// The first region of `kind` the frame on screen drew.
fn drawn_region(session: RendererSession, kind: RegionKind) -> [f32; 4] {
    session.regions_for_test().into_iter().find(|region| region.kind == kind).expect("the region was drawn").rect
}

/// Resting on a support badge, on a roster row or beside the ship on the map, shows a card listing
/// every support on the ship, soonest-ending first, while the row under it still focuses the map.
#[test]
fn a_support_badge_shows_every_support_on_its_ship() {
    let captain = EntityId::from(1u32);
    let mut row = roster_row(captain, "Captain", "Submarine");
    row.badges = vec![
        RosterBadge::Support(support(5, "Main Battery Boost", 40.0)),
        RosterBadge::Support(support(6, "Fire Extinguishing", 12.0)),
    ];
    let mut commands = map_commands();
    commands.push(DrawCommand::SupportBadge {
        entity_id: captain,
        pos: SHIP_POSITION,
        support: std::sync::Arc::new(support(6, "Fire Extinguishing", 12.0)),
        phase: SupportPhase::Timed { remaining: Seconds::new(12.0), duration: Seconds::new(50.0) },
        active: vec![support(6, "Fire Extinguishing", 12.0), support(5, "Main Battery Boost", 40.0)],
        fade: wows_minimap_renderer::transition::Fade::SETTLED,
    });
    commands.push(DrawCommand::TeamRoster {
        side: RosterSide::Friendly,
        x: 0,
        y: 0,
        width: TEAM_ROSTER_WIDTH as i32,
        height: CANVAS_HEIGHT as i32,
        rows: vec![row],
    });
    let (mut window, session) = open_battle(commands);
    let rosters = TOGGLES.iter().find(|toggle| toggle.id == ROSTERS).expect("the roster switch");
    session.toggle_layer(rosters, true);
    let wide = Some(FrameSize { width: MINIMAP_SIZE + 2 * TEAM_ROSTER_WIDTH, height: CANVAS_HEIGHT });
    wait_for_frame(&mut window, session, "the rosters", || {
        session.draws_settled_for_test() && session.frame_size.get_untracked() == wide
    });
    assert!(!shown(&window, SUPPORT_READING), "no card before the pointer comes");

    let badge = drawn_region(session, RegionKind::RosterSupport { entity_id: captain });
    window.hover_at(canvas_middle(session, badge));
    settle(&mut window);
    assert!(shown(&window, SUPPORT_READING), "the card opens on the roster badge");
    assert_eq!(session.roster_focus().hovered, Some(captain), "and the row under it still focuses the map");
    let names = window.texts_by_class("wt-renderer-hover__name");
    assert_eq!(names, ["Fire Extinguishing", "Main Battery Boost"], "every support, soonest-ending first");
    let lines = window.texts_by_class("wt-renderer-hover__dim");
    assert!(lines.iter().any(|line| line.contains("New Jersey") && line.contains("caster6")), "{lines:?}");
    assert!(lines.iter().any(|line| line == "Fire Extinguishing does a thing"), "{lines:?}");
    assert!(!session.playback.with_untracked(Playback::is_playing), "read while paused");

    // The row's top corner, by its ship name, is no badge: the card goes, the focus stays.
    let row = roster_row_of(&session.regions_for_test(), captain).expect("the row was drawn");
    window.hover_at(canvas_middle(session, [row.rect[0], row.rect[1], 6.0, 6.0]));
    settle(&mut window);
    assert!(!shown(&window, SUPPORT_READING), "the rest of the row is no badge");
    assert_eq!(session.roster_focus().hovered, Some(captain));

    let badge = drawn_region(session, RegionKind::MapSupport { entity_id: captain });
    window.hover_at(canvas_middle(session, badge));
    settle(&mut window);
    assert!(shown(&window, SUPPORT_READING), "the map badge opens the same card");
    assert_eq!(window.texts_by_class("wt-renderer-hover__name"), ["Fire Extinguishing", "Main Battery Boost"]);
}

/// Resting on a roster's support badge between two baked frames reads the time left as the frame
/// drawn there shows it, moved on from the baked one.
#[test]
fn a_support_card_reads_the_time_between_baked_frames() {
    let captain = EntityId::from(1u32);
    let frame = |remaining: f32| {
        let mut row = roster_row(captain, "Captain", "Submarine");
        row.badges = vec![RosterBadge::Support(support(5, "Main Battery Boost", remaining))];
        vec![DrawCommand::TeamRoster {
            side: RosterSide::Friendly,
            x: 0,
            y: 0,
            width: TEAM_ROSTER_WIDTH as i32,
            height: CANVAS_HEIGHT as i32,
            rows: vec![row],
        }]
    };
    let (mut window, session) = open_battle_frames(vec![frame(12.6), frame(12.1)]);
    let rosters = TOGGLES.iter().find(|toggle| toggle.id == ROSTERS).expect("the roster switch");
    session.toggle_layer(rosters, true);
    let wide = Some(FrameSize { width: MINIMAP_SIZE + 2 * TEAM_ROSTER_WIDTH, height: CANVAS_HEIGHT });
    wait_for_frame(&mut window, session, "the rosters", || {
        session.draws_settled_for_test() && session.frame_size.get_untracked() == wide
    });
    let badge = drawn_region(session, RegionKind::RosterSupport { entity_id: captain });
    window.hover_at(canvas_middle(session, badge));
    settle(&mut window);
    assert_eq!(
        window.texts_by_class("wt-renderer-hover__remaining"),
        [t!("ui-renderer-support-remaining", seconds = "13")]
    );

    session.go_to_clock(GameClock(6.25));
    settled_frame(&mut window, session);
    assert_eq!(
        window.texts_by_class("wt-renderer-hover__remaining"),
        [t!("ui-renderer-support-remaining", seconds = "12")],
        "a quarter second on from the baked 12.6"
    );
}

/// Where a map point lands in the window, in device pixels.
fn map_point(session: RendererSession, at: (f32, f32)) -> Point<DevicePx, Device> {
    let origin = session.map_origin.get_untracked();
    let (x, y, density) = session.map.with_untracked(|map| {
        let element = map.element_point(at, origin).expect("the point is on the map");
        let window = map.to_window(element).expect("the map was placed");
        (window.x, window.y, map.placement().expect("the map was placed").bounds.density.0)
    });

    Point::new(DevicePx(x * density), DevicePx(y * density))
}

/// A pointer at rest over a roster keeps the map focused on whichever row is under it as frames
/// move the rows, and on none once the rosters are gone.
#[test]
fn a_resting_pointer_follows_the_row_under_it() {
    let captain = EntityId::from(1u32);
    let lost = EntityId::from(2u32);
    let roster = |rows: Vec<RosterRow>| DrawCommand::TeamRoster {
        side: RosterSide::Friendly,
        x: 0,
        y: 0,
        width: TEAM_ROSTER_WIDTH as i32,
        height: CANVAS_HEIGHT as i32,
        rows,
    };
    let first = vec![roster(vec![roster_row(captain, "Captain", "Submarine"), roster_row(lost, "Lost", "Cruiser")])];
    let second = vec![roster(vec![roster_row(lost, "Lost", "Cruiser"), roster_row(captain, "Captain", "Submarine")])];
    let (mut window, session) = open_battle_frames(vec![first, second]);
    let rosters = TOGGLES.iter().find(|toggle| toggle.id == ROSTERS).expect("the roster switch");
    session.toggle_layer(rosters, true);
    let wide = Some(FrameSize { width: MINIMAP_SIZE + 2 * TEAM_ROSTER_WIDTH, height: CANVAS_HEIGHT });
    wait_for_frame(&mut window, session, "the rosters", || {
        session.draws_settled_for_test() && session.frame_size.get_untracked() == wide
    });

    window.hover_at(row_middle(session, captain));
    settle(&mut window);
    assert_eq!(session.roster_focus().hovered, Some(captain));

    // The next frame puts the other ship's row under the pointer, which has not moved.
    session.go_to(FrameIndex::new(1));
    wait_for_frame(&mut window, session, "the reordered roster", || {
        session.draws_settled_for_test() && session.roster_focus().hovered == Some(lost)
    });

    session.toggle_layer(rosters, false);
    wait_for_frame(&mut window, session, "the map without rosters", || {
        session.draws_settled_for_test() && session.roster_focus().hovered.is_none()
    });
}

/// The frame's color at map point `at`.
fn map_pixel(frame: &BgraFrame, session: RendererSession, at: (f32, f32)) -> [u8; 3] {
    let (left, top) = session.map_origin.get_untracked();
    let canvas = session.frame_size.get_untracked().expect("a frame landed");
    let scale = frame.width() as f32 / canvas.width as f32;
    let x = ((left + at.0) * scale) as usize;
    let y = ((top + at.1) * scale) as usize;
    let start = y * frame.bytes_per_row() as usize + x * 4;
    let [blue, green, red, _] = frame.bytes()[start..start + 4] else { unreachable!("four bytes a pixel") };

    [red, green, blue]
}

fn other_ship(entity: u32, player: &str, ship_name: &str, at: MinimapPos) -> DrawCommand {
    let DrawCommand::Ship { species, color, visibility, name_color, .. } = ship() else { unreachable!("a ship") };
    DrawCommand::Ship {
        entity_id: EntityId::from(entity),
        pos: at,
        yaw: 0.0,
        species,
        color,
        visibility,
        opacity: 1.0,
        is_self: false,
        player_name: Some(player.into()),
        ship_name: Some(ship_name.into()),
        is_detected_teammate: false,
        is_disconnected: false,
        name_color,
    }
}

const TARGET_AT: MinimapPos = MinimapPos { x: 450.0, y: 200.0 };
const BYSTANDER_AT: MinimapPos = MinimapPos { x: 250.0, y: 500.0 };
const EMPTY_MAP: [u8; 3] = [5, 13, 19];

/// Ship 1 aiming at ship 2, ship 3 standing by, and ship 1's roster row with `consumables`, the
/// rosters left hidden.
fn aiming_commands(consumables: Vec<RosterConsumable>) -> Vec<DrawCommand> {
    let shooter = EntityId::from(1u32);
    let mut row = roster_row(shooter, "Captain", "Submarine");
    row.consumables = consumables;
    let mut commands = map_commands();
    commands.extend([
        other_ship(2, "Lost", "Cruiser", TARGET_AT),
        other_ship(3, "Bystander", "Destroyer", BYSTANDER_AT),
        DrawCommand::ShipAim {
            entity_id: shooter,
            from: SHIP_POSITION,
            to: pos(440.0, 215.0),
            color: [255, 255, 255],
            weapon: AimWeapon::MainBattery,
            locked: false,
            distance: Meters::from(9200.0),
            target: Some(AimTarget {
                entity_id: EntityId::from(2u32),
                pos: TARGET_AT,
                certainty: TargetCertainty::Estimated,
            }),
        },
        DrawCommand::TeamRoster {
            side: RosterSide::Friendly,
            x: 0,
            y: 0,
            width: TEAM_ROSTER_WIDTH as i32,
            height: CANVAS_HEIGHT as i32,
            rows: vec![row],
        },
    ]);

    commands
}

fn roster_consumable(
    icon_key: &str,
    total: u32,
    used: u32,
    active: Option<f32>,
    availability: ConsumableAvailability,
) -> RosterConsumable {
    RosterConsumable {
        icon_key: icon_key.into(),
        display_name: icon_key.into(),
        description: Default::default(),
        total_charges: ChargeCount::Finite(total),
        charges_used: used,
        work_time_secs: 20.0,
        reload_time_secs: 60.0,
        active_remaining_secs: active,
        availability,
        activated_at: None,
    }
}

/// How far `color` is from the empty map's, which a dimmed element comes closer to.
fn distance_from_map(color: [u8; 3]) -> i32 {
    color.iter().zip(EMPTY_MAP).map(|(c, m)| (i32::from(*c) - i32::from(m)).abs()).sum()
}

/// The labels and spent marks of the consumable strip in the ship card.
fn card_slots(window: &HeadlessWindow) -> Vec<(String, bool)> {
    let labels = window.texts_by_class("wt-renderer-hover__slot-label");
    labels
        .into_iter()
        .enumerate()
        .map(|(index, label)| {
            let slot = window
                .by_test_id(&format!("replay-renderer-aim-consumable-{index}"))
                .unwrap_or_else(|| panic!("slot {index} is shown"));
            (label, window.attribute(slot, "data-spent").is_some())
        })
        .collect()
}

/// Resting the pointer on a ship's icon, paused, draws where it aims and rings its target, reads
/// the aim and the ship's consumables in a card, and dims the rest of the map while the ship and
/// its target stay bright. The consumables follow playback. Pinned and no longer under the
/// pointer, the ship keeps its aim line but has no card.
#[test]
fn hovering_a_ship_shows_where_it_aims() {
    let shooter = EntityId::from(1u32);
    let first = vec![
        roster_consumable("PCY001", 3, 1, None, ConsumableAvailability::Ready),
        roster_consumable("PCY002", 2, 1, Some(12.0), ConsumableAvailability::Active),
        roster_consumable("PCY003", 2, 2, None, ConsumableAvailability::Unavailable),
    ];
    let second = vec![
        roster_consumable("PCY001", 3, 2, None, ConsumableAvailability::Ready),
        roster_consumable("PCY002", 2, 1, None, ConsumableAvailability::Unavailable),
        roster_consumable("PCY003", 2, 2, None, ConsumableAvailability::Unavailable),
    ];
    let (mut window, session) = open_battle_frames(vec![aiming_commands(first), aiming_commands(second)]);
    let resting = settled_frame(&mut window, session);
    assert!(!shown(&window, AIM_READING), "no card before the pointer comes");

    let drawn_before = session.shown_draw_for_test();
    window.hover_at(map_point(session, (SHIP_POSITION.x, SHIP_POSITION.y)));
    let hovered = wait_for_frame(&mut window, session, "the focused frame", || {
        session.draws_settled_for_test() && session.shown_draw_for_test() > drawn_before
    });
    assert_eq!(session.hovered_ship(), Some(shooter));
    assert!(!session.playback.with_untracked(Playback::is_playing), "read while paused");

    assert!(shown(&window, AIM_READING), "the aim card opens at the pointer");
    let title = window.texts_by_class("wt-renderer-hover__name");
    assert_eq!(title, [t!("ui-renderer-aim-target", ship = "Cruiser", player = "Lost")]);
    let dim = window.texts_by_class("wt-renderer-hover__dim");
    assert_eq!(dim, [t!("ui-renderer-aim-estimated")], "an inferred target says so");
    let card = window.texts_by_class("wt-renderer-hover__reading").join(" ");
    assert!(card.contains(&*t!("ui-renderer-aim-distance", km = "9.2")), "{card}");
    assert!(!card.contains(&*t!("ui-renderer-aim-locked")), "nothing was locked: {card}");

    // Charges left, the time left of the one running, and the spent one dimmed.
    assert!(shown(&window, "replay-renderer-aim-consumables"), "the card lists the consumables");
    let slots = card_slots(&window);
    assert_eq!(slots, [("2/3".to_owned(), false), ("12s".to_owned(), false), ("0/2".to_owned(), true)]);

    // The aim line runs from the ship toward the aim point, between the two ships.
    let on_line = (SHIP_POSITION.x + 53.0 * 0.9969, SHIP_POSITION.y + 53.0 * 0.0787);
    let near = |frame: &BgraFrame| {
        [(-1.0, -1.0), (0.0, 0.0), (1.0, 1.0), (0.0, 1.0), (1.0, 0.0)]
            .map(|(dx, dy)| map_pixel(frame, session, (on_line.0 + dx, on_line.1 + dy)))
    };
    assert_ne!(near(&hovered), near(&resting), "the aim line is drawn");

    for (what, at) in [("the hovered ship", (250.0, 196.0)), ("its target", (TARGET_AT.x, TARGET_AT.y))] {
        let before = map_pixel(&resting, session, at);
        assert_ne!(before, EMPTY_MAP, "{what} is drawn there");
        assert_eq!(map_pixel(&hovered, session, at), before, "{what} stays at full strength");
    }
    let before = map_pixel(&resting, session, (BYSTANDER_AT.x, BYSTANDER_AT.y));
    let after = map_pixel(&hovered, session, (BYSTANDER_AT.x, BYSTANDER_AT.y));
    assert_ne!(before, EMPTY_MAP, "the other ship is drawn");
    assert!(
        distance_from_map(after) < distance_from_map(before),
        "an unrelated ship is dimmed: {before:?} -> {after:?}"
    );

    // A seek under the resting pointer reads the consumables where playback moved to: the
    // running one has ended and reloads.
    session.go_to(FrameIndex::new(1));
    wait_for_frame(&mut window, session, "the moved-on frame", || session.draws_settled_for_test());
    settle(&mut window);
    let slots = card_slots(&window);
    assert_eq!(slots, [("1/3".to_owned(), false), ("1/2".to_owned(), true), ("0/2".to_owned(), true)]);

    // Off the ship, the card and the focus go.
    window.hover_at(map_point(session, (600.0, 650.0)));
    settle(&mut window);
    wait_for_frame(&mut window, session, "the unfocused frame", || {
        session.draws_settled_for_test() && session.hovered_ship().is_none()
    });
    assert!(!shown(&window, AIM_READING));

    double_click_map(&mut window, session, (SHIP_POSITION.x, SHIP_POSITION.y));
    assert_eq!(session.pinned.get_untracked(), Some(shooter));
    window.hover_at(map_point(session, (600.0, 650.0)));
    let pinned = wait_for_frame(&mut window, session, "the pinned frame", || {
        session.draws_settled_for_test() && session.hovered_ship().is_none()
    });
    assert_ne!(near(&pinned), near(&resting), "the pinned ship's aim line is drawn");
    assert!(!shown(&window, AIM_READING), "a pinned ship has no card");
}

/// Double clicks the map at map point `at`.
fn double_click_map(window: &mut HeadlessWindow, session: RendererSession, at: (f32, f32)) {
    let point = map_point(session, at);
    window.click_at(point);
    window.click_at(point);
    settle(window);
}

/// A double click on a ship pins it without resetting the view, a double click on empty map
/// still resets the view and keeps the pin, and a double click on the pinned ship lets it go.
/// Hovering another ship while one is pinned brings that ship and its target forward too, with
/// its card, until the pointer leaves it.
#[test]
fn a_double_click_pins_a_ship_and_a_hovered_one_joins_it() {
    let shooter = EntityId::from(1u32);
    let bystander = EntityId::from(3u32);
    let (mut window, session) = open_battle(aiming_commands(Vec::new()));
    let resting = settled_frame(&mut window, session);
    let resting_bystander = map_pixel(&resting, session, (BYSTANDER_AT.x, BYSTANDER_AT.y));
    let resting_shooter = map_pixel(&resting, session, (250.0, 196.0));
    session.zoom_to(1.5);
    settled_frame(&mut window, session);
    let zoomed = session.map.with_untracked(|map| map.view());

    double_click_map(&mut window, session, (BYSTANDER_AT.x, BYSTANDER_AT.y));
    assert_eq!(session.pinned.get_untracked(), Some(bystander));
    assert_eq!(session.map.with_untracked(|map| map.view()), zoomed, "pinning keeps the view");
    // The whole map again, where the frame's pixels are compared.
    session.set_view(MapViewport::default());

    // Away from every ship, only the pinned one is in focus.
    window.hover_at(map_point(session, (600.0, 650.0)));
    let pinned_only = wait_for_frame(&mut window, session, "the pinned frame", || {
        session.draws_settled_for_test() && session.hovered_ship().is_none()
    });
    assert_eq!(map_pixel(&pinned_only, session, (BYSTANDER_AT.x, BYSTANDER_AT.y)), resting_bystander);
    let shooter_dimmed = map_pixel(&pinned_only, session, (250.0, 196.0));
    assert!(distance_from_map(shooter_dimmed) < distance_from_map(resting_shooter), "an unpinned ship is dimmed");

    // Hovering the shooter adds it and its target, and reads its aim.
    window.hover_at(map_point(session, (SHIP_POSITION.x, SHIP_POSITION.y)));
    let both = wait_for_frame(&mut window, session, "the frame with both", || {
        session.draws_settled_for_test() && session.hovered_ship() == Some(shooter)
    });
    for (what, at) in [
        ("the pinned ship", (BYSTANDER_AT.x, BYSTANDER_AT.y)),
        ("the hovered ship", (250.0, 196.0)),
        ("its target", (TARGET_AT.x, TARGET_AT.y)),
    ] {
        assert_eq!(map_pixel(&both, session, at), map_pixel(&resting, session, at), "{what} stays at full strength");
    }
    assert_eq!(
        window.texts_by_class("wt-renderer-hover__name"),
        [t!("ui-renderer-aim-target", ship = "Cruiser", player = "Lost")],
        "the card is the hovered ship's"
    );

    // Leaving it takes it and its target back out of focus.
    window.hover_at(map_point(session, (600.0, 650.0)));
    let left = wait_for_frame(&mut window, session, "the pinned frame again", || {
        session.draws_settled_for_test() && session.hovered_ship().is_none()
    });
    assert_eq!(map_pixel(&left, session, (250.0, 196.0)), shooter_dimmed);
    assert_eq!(session.pinned.get_untracked(), Some(bystander));

    session.zoom_to(1.5);
    settled_frame(&mut window, session);
    double_click_map(&mut window, session, (384.0, 384.0));
    assert!(session.map.with_untracked(|map| map.view().is_whole_map()), "empty map still resets the view");
    assert_eq!(session.pinned.get_untracked(), Some(bystander), "and keeps the pin");

    double_click_map(&mut window, session, (BYSTANDER_AT.x, BYSTANDER_AT.y));
    assert_eq!(session.pinned.get_untracked(), None, "the pinned ship lets go");
}

/// The pin control on a roster row keeps its ship in focus after the pointer leaves and across a
/// seek, without opening the row's card, and lets it go again. Escape closes an open card first,
/// then lets the pin go.
#[test]
fn a_row_pin_keeps_the_focus_until_it_is_let_go() {
    let captain = EntityId::from(1u32);
    let commands = |kills: u32| {
        let mut row = roster_row(captain, "Captain", "Submarine");
        row.kills = kills;
        let mut commands = map_commands();
        commands.push(DrawCommand::TeamRoster {
            side: RosterSide::Friendly,
            x: 0,
            y: 0,
            width: TEAM_ROSTER_WIDTH as i32,
            height: CANVAS_HEIGHT as i32,
            rows: vec![row],
        });
        commands
    };
    let (mut window, session) = open_battle_frames(vec![commands(1), commands(2)]);
    let rosters = TOGGLES.iter().find(|toggle| toggle.id == ROSTERS).expect("the roster switch");
    session.toggle_layer(rosters, true);
    let wide = Some(FrameSize { width: MINIMAP_SIZE + 2 * TEAM_ROSTER_WIDTH, height: CANVAS_HEIGHT });
    wait_for_frame(&mut window, session, "the rosters", || {
        session.draws_settled_for_test() && session.frame_size.get_untracked() == wide
    });
    let pin_control = "replay-renderer-pin-1";
    let has_pin = move || session.roster_pins.with_untracked(|pins| pins.iter().any(|pin| pin.entity_id == captain));
    assert!(!has_pin(), "no pin control before the pointer comes");

    window.hover_at(row_middle(session, captain));
    wait_for_frame(&mut window, session, "the hovered row", || session.draws_settled_for_test() && has_pin());
    settle(&mut window);
    click(&mut window, pin_control);
    settle(&mut window);
    assert_eq!(session.pinned.get_untracked(), Some(captain));
    assert!(!shown(&window, "replay-renderer-player-card"), "the pin does not open the card");

    window.hover_at(map_point(session, (600.0, 650.0)));
    wait_for_frame(&mut window, session, "the frame off the row", || {
        session.draws_settled_for_test() && session.roster_focus().hovered.is_none()
    });
    let focus = session.roster_focus();
    assert_eq!(focus.pinned, Some(captain));
    assert!(focus.map.contains(captain), "the pinned ship stays in focus");
    settle(&mut window);
    let control = window.by_test_id(pin_control).expect("the pinned row keeps its control");
    let label = window.a11y(control).and_then(|state| state.label);
    assert_eq!(label.as_deref(), Some(&*t!("ui-renderer-pin-unpin")));

    session.go_to(FrameIndex::new(1));
    wait_for_frame(&mut window, session, "the frame after the seek", || session.draws_settled_for_test());
    assert_eq!(session.pinned.get_untracked(), Some(captain), "a seek keeps the pin");
    assert!(session.roster_focus().map.contains(captain));

    settle(&mut window);
    click(&mut window, pin_control);
    settle(&mut window);
    assert_eq!(session.pinned.get_untracked(), None, "the control lets the pin go");

    click(&mut window, pin_control);
    settle(&mut window);
    assert_eq!(session.pinned.get_untracked(), Some(captain));
    window.click_at(row_middle(session, captain));
    settle(&mut window);
    assert!(shown(&window, "replay-renderer-player-card"));
    window.press_key(NamedKey::Escape, Modifiers::NONE);
    settle(&mut window);
    assert!(!shown(&window, "replay-renderer-player-card"), "Escape closes the card first");
    assert_eq!(session.pinned.get_untracked(), Some(captain), "and keeps the pin");
    window.press_key(NamedKey::Escape, Modifiers::NONE);
    settle(&mut window);
    assert_eq!(session.pinned.get_untracked(), None, "a second Escape lets the pin go");
}

/// Where the shooter sails to in the second frame of [`ship_menu_frames`], in the lower half of
/// the map.
const SAILED_TO: MinimapPos = MinimapPos { x: 300.0, y: 560.0 };

/// The aiming battle, its shooter moved to [`SAILED_TO`] in the second frame.
fn ship_menu_frames() -> Vec<Vec<DrawCommand>> {
    let first = aiming_commands(Vec::new());
    let mut second = first.clone();
    for command in &mut second {
        if let DrawCommand::Ship { entity_id, pos, .. } = command
            && *entity_id == EntityId::from(1u32)
        {
            *pos = SAILED_TO;
        }
    }

    vec![first, second]
}

/// Right-clicks the map at map point `at`, which opens the menu of the ship there.
fn ship_menu_at(window: &mut HeadlessWindow, session: RendererSession, at: MinimapPos) {
    window.right_click_at(map_point(session, (at.x, at.y)));
    settle(window);
    assert!(shown(window, "replay-renderer-ship-menu"), "the menu opens on the ship");
}

/// Asserts the events card is beside the ship at map point `at`: to its right, toward the middle of
/// the map, and level with it.
#[track_caller]
fn assert_card_beside(window: &HeadlessWindow, session: RendererSession, at: MinimapPos) {
    let card = window.by_test_id("replay-renderer-player-card").expect("the card is open");
    let bounds = window.bounds(card).expect("the card has a box");
    let ship = map_point(session, (at.x, at.y));
    let density = session.map.with_untracked(|map| map.placement().expect("the map was placed").bounds.density.0);
    let (left, top) = (bounds.origin.x.0 / density, bounds.origin.y.0 / density);
    let bottom = top + bounds.size.height.0 / density;
    let (x, y) = (ship.x.0 / density, ship.y.0 / density);
    assert!(left > x && left - x < 40.0, "the card starts just right of the ship: {left} for a ship at {x}");
    assert!(top - 40.0 < y && y < bottom + 40.0, "the card is level with the ship: {top}..{bottom} for a ship at {y}");
}

/// A card's Build part shows what the player's ship was fitted with, says so when only the other
/// team's recording has it, and is what the ship menu's build item opens the card on.
#[test]
fn a_card_shows_the_players_build() {
    let (captain, lost) = (EntityId::from(1u32), EntityId::from(2u32));
    let build = sample_model().rows.iter().find_map(|row| row.translated_build.clone()).expect("a sample row's build");
    let with_access = |access| PlayerBuild { build: build.clone(), captain: Some("Frank Friday".to_owned()), access };
    let builds =
        HashMap::from([(captain, with_access(BuildAccess::RecordedTeam)), (lost, with_access(BuildAccess::OtherTeam))]);
    let mut commands = aiming_commands(Vec::new());
    commands.push(DrawCommand::TeamRoster {
        side: RosterSide::Friendly,
        x: 0,
        y: 0,
        width: TEAM_ROSTER_WIDTH as i32,
        height: CANVAS_HEIGHT as i32,
        rows: vec![roster_row(captain, "Captain", "Submarine"), roster_row(lost, "Lost", "Cruiser")],
    });
    let (mut window, session) =
        open_battle_with_builds(vec![commands], WindowSize { width: 1200.0, height: 800.0 }, builds);
    let rosters = TOGGLES.iter().find(|toggle| toggle.id == ROSTERS).expect("the roster switch");
    session.toggle_layer(rosters, true);
    let wide = Some(FrameSize { width: MINIMAP_SIZE + 2 * TEAM_ROSTER_WIDTH, height: CANVAS_HEIGHT });
    wait_for_frame(&mut window, session, "the rosters", || {
        session.draws_settled_for_test() && session.frame_size.get_untracked() == wide
    });

    window.click_at(row_middle(session, captain));
    settle(&mut window);
    assert!(!shown(&window, "replay-renderer-player-card-build-parts"), "the card opens on the events");
    click(&mut window, "replay-renderer-player-card-build");
    assert!(shown(&window, "replay-renderer-player-card-build-parts"));
    assert!(window.by_attribute("data-name", "Main Battery Mod 1").is_some(), "an upgrade is listed");
    assert!(window.by_attribute("data-name", "Priority Target").is_some(), "and a captain skill");
    assert_eq!(window.texts_by_class("wt-renderer-card__captain"), ["Captain: Frank Friday"]);

    // The part shown is kept for the next player's card, whose build is not the reader's to see.
    window.click_at(row_middle(session, lost));
    settle(&mut window);
    assert!(!shown(&window, "replay-renderer-player-card-build-parts"), "the other team's build is withheld");
    assert_eq!(
        window.texts_by_class("wt-renderer-timeline__said"),
        [t!("ui-renderer-player_card-build_hidden").into_owned()]
    );
    session.close_card();
    click_ship_card_item(&mut window, session, "replay-renderer-ship-events");
    assert!(!shown(&window, "replay-renderer-player-card-build-parts"), "the events item opens the events");
    click_ship_card_item(&mut window, session, "replay-renderer-ship-build");
    assert!(shown(&window, "replay-renderer-player-card-build-parts"), "the build item turns the same card over");
    click_ship_card_item(&mut window, session, "replay-renderer-ship-build");
    assert!(!shown(&window, "replay-renderer-player-card"), "and closes it once it is on the build");
}

/// A click that only closes the ship's menu does not ping the map under it; the next one does.
#[test]
fn a_click_that_closes_a_menu_does_not_ping() {
    let (mut window, session) = open_battle(aiming_commands(Vec::new()));
    let pinged = || session.collab.with_untracked(|link| link.has_pings());

    ship_menu_at(&mut window, session, SHIP_POSITION);
    window.click_at(map_point(session, (600.0, 200.0)));
    settle(&mut window);
    assert!(!shown(&window, "replay-renderer-ship-menu"), "the click closes the menu");
    assert!(!pinged());

    window.click_at(map_point(session, (600.0, 300.0)));
    window.advance(Duration::from_millis(20));
    assert!(pinged(), "a click on bare map pings it");
}

/// Presses `item` in the menu of ship 1.
fn click_ship_card_item(window: &mut HeadlessWindow, session: RendererSession, item: &str) {
    ship_menu_at(window, session, SHIP_POSITION);
    click(window, item);
}

/// The ship menu pins its ship, with the rosters hidden or shown: the pinned ship and its target
/// stay bright with its aim drawn while the rest dims, and the item then offers to let it go. It
/// opens the ship's events beside the ship, following it as playback moves it, and its entries
/// seek. A click on the map closes the card, as does the item again.
#[test]
fn the_ship_menu_pins_its_ship_and_opens_its_events_beside_it() {
    let shooter = EntityId::from(1u32);
    for rosters_shown in [false, true] {
        let (mut window, session) = open_battle_frames(ship_menu_frames());
        if rosters_shown {
            let rosters = TOGGLES.iter().find(|toggle| toggle.id == ROSTERS).expect("the roster switch");
            session.toggle_layer(rosters, true);
            let wide = Some(FrameSize { width: MINIMAP_SIZE + 2 * TEAM_ROSTER_WIDTH, height: CANVAS_HEIGHT });
            wait_for_frame(&mut window, session, "the rosters", || {
                session.draws_settled_for_test() && session.frame_size.get_untracked() == wide
            });
        }
        let resting = settled_frame(&mut window, session);
        let kill = PlayerEvent {
            clock: ElapsedClock(0.5),
            kind: PlayerEventKind::Kill {
                victim: OtherShip {
                    entity_id: EntityId::from(2u32),
                    ship_name: "Cruiser".into(),
                    player_name: "Lost".into(),
                },
            },
        };
        let consumable = PlayerEvent {
            clock: ElapsedClock(0.1),
            kind: PlayerEventKind::ConsumableUsed {
                consumable: UsedConsumable { name: "Damage Control Party".into(), icon_key: Some("PCY001".into()) },
            },
        };
        session.events.set(
            BattleEvents::from_read(Vec::new(), None, HashMap::new())
                .with_players(PlayerEvents::from_players([(shooter, vec![kill, consumable])])),
        );

        ship_menu_at(&mut window, session, SHIP_POSITION);
        assert_eq!(window.texts_by_class("wt-renderer-ship-menu__pin"), [t!("ui-renderer-pin-pin")]);
        click(&mut window, "replay-renderer-ship-pin");
        assert_eq!(session.pinned.get_untracked(), Some(shooter), "rosters shown: {rosters_shown}");
        assert_eq!(window.texts_by_class("wt-renderer-ship-menu__pin"), [t!("ui-renderer-pin-unpin")]);
        click(&mut window, "replay-renderer-ship-menu-close");

        window.hover_at(map_point(session, (600.0, 650.0)));
        let pinned = wait_for_frame(&mut window, session, "the pinned frame", || {
            session.draws_settled_for_test() && session.hovered_ship().is_none()
        });
        let on_line = (SHIP_POSITION.x + 53.0 * 0.9969, SHIP_POSITION.y + 53.0 * 0.0787);
        assert_ne!(map_pixel(&pinned, session, on_line), map_pixel(&resting, session, on_line), "the aim is drawn");
        let at = (BYSTANDER_AT.x, BYSTANDER_AT.y);
        let (before, after) = (map_pixel(&resting, session, at), map_pixel(&pinned, session, at));
        assert!(distance_from_map(after) < distance_from_map(before), "the rest of the map is dimmed");

        ship_menu_at(&mut window, session, SHIP_POSITION);
        assert_eq!(window.texts_by_class("wt-renderer-ship-menu__pin"), [t!("ui-renderer-pin-unpin")]);
        click(&mut window, "replay-renderer-ship-events");
        assert!(!shown(&window, "replay-renderer-ship-menu"), "the menu gives way to the card");
        assert_card_beside(&window, session, SHIP_POSITION);
        let labels = window.texts_by_class("wt-renderer-timeline__label");
        assert!(labels.len() == 2 && labels[1].contains("Cruiser"), "{labels:?}");

        // The kill is in the next frame, where the ship has sailed on; the card goes with it.
        click(&mut window, "replay-renderer-player-card-row-1");
        let track = session.track_untracked().expect("the fixture is loaded");
        assert_eq!(session.playback.with_untracked(|playback| playback.elapsed(&track)), 0.5);
        wait_for_frame(&mut window, session, "the frame after the seek", || session.draws_settled_for_test());
        settle(&mut window);
        assert_card_beside(&window, session, SAILED_TO);

        window.click_at(map_point(session, (600.0, 650.0)));
        settle(&mut window);
        assert!(!shown(&window, "replay-renderer-player-card"), "a click on the map closes the card");

        ship_menu_at(&mut window, session, SAILED_TO);
        click(&mut window, "replay-renderer-ship-events");
        assert!(shown(&window, "replay-renderer-player-card"));
        ship_menu_at(&mut window, session, SAILED_TO);
        click(&mut window, "replay-renderer-ship-events");
        assert!(!shown(&window, "replay-renderer-player-card"), "the item closes the card it opened");

        ship_menu_at(&mut window, session, SAILED_TO);
        click(&mut window, "replay-renderer-ship-pin");
        assert_eq!(session.pinned.get_untracked(), None, "the item lets the pin go");
    }
}

/// The open card, its ship's middle, half its ship's drawn icon, and the drawn map, in the
/// viewport element's logical pixels.
fn card_and_ship(
    window: &HeadlessWindow,
    session: RendererSession,
    at: MinimapPos,
) -> (ElementRect, ElementPoint, f32, ElementRect) {
    let card = window.by_test_id("replay-renderer-player-card").expect("the card is open");
    let bounds = window.bounds(card).expect("the card has a box");
    let origin = session.map_origin.get_untracked();
    session.map.with_untracked(|map| {
        let placement = map.placement().expect("the map was placed");
        let density = placement.bounds.density.0;
        let card = ElementRect {
            left: bounds.origin.x.0 / density - placement.bounds.origin.x,
            top: bounds.origin.y.0 / density - placement.bounds.origin.y,
            width: bounds.size.width.0 / density,
            height: bounds.size.height.0 / density,
        };
        let ship = map.element_point_unclipped((at.x, at.y), origin).expect("the map was placed");
        let icon_half = map.element_length(ICON_SIZE as f32 / 2.0).expect("the map was placed");
        (card, ship, icon_half, map.map_area(origin).expect("the map was placed"))
    })
}

/// Opens the events card of the ship at map point `at` from its menu.
fn open_ship_events(window: &mut HeadlessWindow, session: RendererSession, at: MinimapPos) {
    ship_menu_at(window, session, at);
    click(window, "replay-renderer-ship-events");
    assert!(shown(window, "replay-renderer-player-card"));
}

/// A card opened from the map stays clear of its ship's icon however far the map is zoomed in.
#[test]
fn a_ship_card_clears_its_icon_when_zoomed_in() {
    let (mut window, session) = open_battle(aiming_commands(Vec::new()));
    session.set_view(MapViewport::default().zoomed_about(3.0, (SHIP_POSITION.x, SHIP_POSITION.y)));
    settled_frame(&mut window, session);
    open_ship_events(&mut window, session, SHIP_POSITION);

    let (card, ship, icon_half, _) = card_and_ship(&window, session, SHIP_POSITION);
    // Layout snaps the card to whole pixels, which can land it up to a pixel off its anchor.
    let snap = 1.0;
    assert!(icon_half > 16.0, "the icon is drawn large at 3x: {icon_half}");
    assert!(card.left + snap >= ship.x + icon_half, "the card clears the icon: {card:?} for a ship at {ship:?}");
    assert!(card.top <= ship.y - icon_half + snap, "level with the icon's top: {card:?} for a ship at {ship:?}");
}

/// A card opened from the map narrows to fit a map too narrow for its full width.
#[test]
fn a_ship_card_fits_a_narrow_map() {
    let (mut window, session) =
        open_battle_frames_in(vec![aiming_commands(Vec::new())], WindowSize { width: 300.0, height: 800.0 });
    open_ship_events(&mut window, session, SHIP_POSITION);

    let (card, _, _, area) = card_and_ship(&window, session, SHIP_POSITION);
    assert!(area.width < 320.0, "the map is narrower than a full card: {area:?}");
    assert!(
        card.left >= area.left && card.left + card.width <= area.left + area.width,
        "the card fits the map: {card:?} in {area:?}"
    );
}

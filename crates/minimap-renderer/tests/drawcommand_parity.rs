//! Captures DrawCommands from `MinimapRenderer::draw_frame` driven by
//! `BattleWorld + view()` at the replay midpoint, compares against an insta
//! snapshot to detect regressions in the renderer output.
//!
//! Run with INSTA_UPDATE=always to regenerate snapshots:
//!   cargo test -p wows_minimap_renderer --features vfs,rendering \
//!     --no-default-features -- drawcommand_parity
#![cfg(feature = "vfs")]

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::OnceLock;

use wows_replays::ReplayFile;
use wows_replays::analyzer::Analyzer;
use wows_replays::game_constants::GameConstants;
use wowsunpack::data::ResourceLoader;
use wowsunpack::data::Version;
use wowsunpack::game_params::provider::GameMetadataProvider;
use wowsunpack::rpc::entitydefs::EntitySpec;

use wows_minimap_renderer::DrawCommand;
use wows_minimap_renderer::MapInfo;
use wows_minimap_renderer::RenderOptions;
use wows_minimap_renderer::map_data::MinimapPos;
use wows_minimap_renderer::renderer::MinimapRenderer;

// ---------------------------------------------------------------------------
// Fixture loading
// ---------------------------------------------------------------------------

fn fixtures_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("tests")
        .join("fixtures")
        .join("replays")
}

#[derive(Clone, Copy)]
struct BuildResources {
    provider: &'static GameMetadataProvider,
    constants: &'static GameConstants,
}

fn build_cache() -> &'static Mutex<HashMap<u32, BuildResources>> {
    static CACHE: OnceLock<Mutex<HashMap<u32, BuildResources>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn resources_for_build(version: &Version) -> BuildResources {
    let build = version.build_number().expect("replay version carries a build");
    if let Some(res) = build_cache().lock().unwrap().get(&build) {
        return *res;
    }

    let dump =
        wows_data_mgr::dump_for_build(build).unwrap_or_else(|| panic!("game data for build {} not available", build));
    assert!(dump.has_game_files(), "no game files for build {build}");
    let vfs = dump.vfs();

    let cached = dump.derived_path("game_params.rkyv").and_then(|path| wowsunpack::game_params::cache::load(&path));
    let provider = match cached {
        Some(params) => GameMetadataProvider::from_params_with_vfs(params, &vfs)
            .unwrap_or_else(|e| panic!("failed to build game metadata for build {build}: {e:?}")),
        None => GameMetadataProvider::from_vfs(&vfs)
            .unwrap_or_else(|e| panic!("failed to load GameParams for build {build}: {e:?}")),
    };
    let constants = GameConstants::from_vfs(&vfs);

    let res = BuildResources { provider: Box::leak(Box::new(provider)), constants: Box::leak(Box::new(constants)) };
    build_cache().lock().unwrap().insert(build, res);
    res
}

// ---------------------------------------------------------------------------
// DrawCommand normalization
// ---------------------------------------------------------------------------

fn round2(v: f32) -> f32 {
    (v * 100.0).round() / 100.0
}

fn fmt_pos(p: MinimapPos) -> String {
    format!("({:.2},{:.2})", p.x, p.y)
}

fn fmt_support(support: &wows_minimap_renderer::draw_command::SupportBuff) -> String {
    let remaining = support.remaining.map(|left| format!("{:.1}", left.value()));
    format!(
        "{{caster={:?} icon={} name={} ship={} player={} color={:?} remaining={remaining:?}}}",
        support.caster_id, support.icon_key, support.name, support.caster_ship, support.caster_player, support.color
    )
}

/// Convert a DrawCommand to a stable string for snapshot comparison.
///
/// Asset fields (images) are omitted; floats are rounded to 2 decimal places.
fn normalize(cmd: &DrawCommand) -> String {
    match cmd {
        DrawCommand::ShotTracer { from, to, color } => {
            format!("ShotTracer from={} to={} color={color:?}", fmt_pos(*from), fmt_pos(*to))
        }
        DrawCommand::ShotTracerTip { at, color } => {
            format!("ShotTracerTip at={} color={color:?}", fmt_pos(*at))
        }
        DrawCommand::SecondaryShotTracer { from, to, color } => {
            format!("SecondaryShotTracer from={} to={} color={color:?}", fmt_pos(*from), fmt_pos(*to))
        }
        DrawCommand::SecondaryShotTracerTip { at, color } => {
            format!("SecondaryShotTracerTip at={} color={color:?}", fmt_pos(*at))
        }
        DrawCommand::Torpedo { pos, color } => {
            format!("Torpedo pos={} color={color:?}", fmt_pos(*pos))
        }
        DrawCommand::Smoke { pos, radius, color, alpha } => {
            format!("Smoke pos={} r={radius} color={color:?} alpha={:.2}", fmt_pos(*pos), alpha)
        }
        DrawCommand::Ship {
            entity_id,
            pos,
            yaw,
            species,
            color,
            visibility,
            opacity,
            is_self,
            player_name,
            ship_name,
            is_detected_teammate,
            is_disconnected,
            name_color,
        } => {
            format!(
                "Ship eid={entity_id:?} pos={} yaw={:.3} sp={species:?} color={color:?} vis={visibility:?} op={:.2} self={is_self} dn={is_detected_teammate} dc={is_disconnected} nc={name_color:?} pn={player_name:?} sn={ship_name:?}",
                fmt_pos(*pos),
                round2(*yaw),
                round2(*opacity)
            )
        }
        DrawCommand::HealthBar {
            entity_id,
            pos,
            fraction,
            fill_color,
            background_color,
            background_alpha,
            health: _,
        } => {
            format!(
                "HealthBar eid={entity_id:?} pos={} frac={:.3} fc={fill_color:?} bg={background_color:?} bga={:.2}",
                fmt_pos(*pos),
                round2(*fraction),
                round2(*background_alpha)
            )
        }
        DrawCommand::DeadShip { entity_id, pos, yaw, species, color, is_self, player_name, ship_name, sinking: _ } => {
            format!(
                "DeadShip eid={entity_id:?} pos={} yaw={:.3} sp={species:?} color={color:?} self={is_self} pn={player_name:?} sn={ship_name:?}",
                fmt_pos(*pos),
                round2(*yaw)
            )
        }
        DrawCommand::BuffZone { pos, radius, color, alpha, marker_name } => {
            format!(
                "BuffZone pos={} r={radius} color={color:?} alpha={:.2} mn={marker_name:?}",
                fmt_pos(*pos),
                round2(*alpha)
            )
        }
        DrawCommand::CapturePoint { pos, radius, color, alpha, label, progress, invader_color, .. } => {
            format!(
                "CapturePoint pos={} r={radius} color={color:?} alpha={:.2} label={label:?} prog={:.3} ic={invader_color:?}",
                fmt_pos(*pos),
                round2(*alpha),
                round2(*progress)
            )
        }
        DrawCommand::CameraDirection { entity_id, pos, yaw, color, length } => {
            format!(
                "CameraDirection eid={entity_id:?} pos={} yaw={:.3} color={color:?} len={length}",
                fmt_pos(*pos),
                round2(*yaw)
            )
        }
        DrawCommand::Building { pos, color, is_alive, icon_type, relation } => {
            format!(
                "Building pos={} color={color:?} alive={is_alive} icon={icon_type:?} rel={relation:?}",
                fmt_pos(*pos)
            )
        }
        DrawCommand::WeatherZone { pos, radius } => {
            format!("WeatherZone pos={} r={radius}", fmt_pos(*pos))
        }
        DrawCommand::Plane { plane_id, owner_entity_id, pos, icon_key, player_name, ship_name } => {
            format!(
                "Plane pid={plane_id:?} eid={owner_entity_id:?} pos={} icon={icon_key:?} pn={player_name:?} sn={ship_name:?}",
                fmt_pos(*pos)
            )
        }
        DrawCommand::ConsumableRadius { entity_id, pos, radius_px, color, alpha } => {
            format!(
                "ConsumableRadius eid={entity_id:?} pos={} r={radius_px} color={color:?} alpha={:.2}",
                fmt_pos(*pos),
                round2(*alpha)
            )
        }
        DrawCommand::PatrolRadius { plane_id, pos, radius_px, color, alpha } => {
            format!(
                "PatrolRadius pid={plane_id:?} pos={} r={radius_px} color={color:?} alpha={:.2}",
                fmt_pos(*pos),
                round2(*alpha)
            )
        }
        DrawCommand::ConsumableIcons { entity_id, pos, icon_keys, is_friendly, has_hp_bar } => {
            format!(
                "ConsumableIcons eid={entity_id:?} pos={} keys={icon_keys:?} friendly={is_friendly} hp={has_hp_bar}",
                fmt_pos(*pos)
            )
        }
        DrawCommand::ShipConfigCircle {
            entity_id,
            pos,
            radius_px,
            color,
            alpha,
            dashed,
            label,
            kind,
            player_name,
            is_self,
        } => {
            format!(
                "ShipConfigCircle eid={entity_id:?} pos={} r={:.2} color={color:?} alpha={:.2} dashed={dashed} label={label:?} kind={kind:?} pn={player_name:?} self={is_self}",
                fmt_pos(*pos),
                round2(*radius_px),
                round2(*alpha)
            )
        }
        DrawCommand::PositionTrail { entity_id, player_name, points } => {
            let pts: Vec<String> = points.iter().map(|(p, c)| format!("({:.2},{:.2},{c:?})", p.x, p.y)).collect();
            format!("PositionTrail eid={entity_id:?} pn={player_name:?} pts=[{}]", pts.join(","))
        }
        DrawCommand::TeamBuffs { friendly_buffs, enemy_buffs } => {
            format!("TeamBuffs friendly={friendly_buffs:?} enemy={enemy_buffs:?}")
        }
        DrawCommand::ScoreBar {
            team0,
            team1,
            team0_color,
            team1_color,
            max_score,
            team0_timer,
            team1_timer,
            advantage,
            team0_track: _,
            team1_track: _,
        } => {
            format!(
                "ScoreBar t0={team0} t1={team1} c0={team0_color:?} c1={team1_color:?} max={max_score} t0t={team0_timer:?} t1t={team1_timer:?} adv={advantage:?}"
            )
        }
        DrawCommand::TeamAdvantage { level, color, breakdown: _ } => {
            format!("TeamAdvantage level={level:?} color={color:?}")
        }
        DrawCommand::Timer { time_remaining, elapsed, remaining } => {
            format!("Timer tr={time_remaining:?} el={elapsed:?} rem={remaining:?}")
        }
        DrawCommand::PreBattleCountdown { seconds } => {
            format!("PreBattleCountdown s={seconds}")
        }
        DrawCommand::KillFeed { entries, arrival: _ } => {
            let names: Vec<String> = entries
                .iter()
                .map(|e| {
                    let killer = e.killer_name.as_deref().map_or_else(|| "None".to_owned(), |name| format!("{name:?}"));
                    let cause = e.cause.as_ref().map_or_else(|| "None".to_owned(), |cause| format!("{cause:?}"));
                    format!("({killer}, {:?}, {cause})", e.victim_name)
                })
                .collect();
            format!("KillFeed [{}]", names.join(", "))
        }
        DrawCommand::ChatOverlay { entries } => {
            let msgs: Vec<_> = entries.iter().map(|e| (&e.player_name, &e.message)).collect();
            format!("ChatOverlay {msgs:?}")
        }
        DrawCommand::BattleResultOverlay { result, finish_type, color, subtitle_above } => {
            format!("BattleResultOverlay result={result:?} ft={finish_type:?} color={color:?} sa={subtitle_above}")
        }
        DrawCommand::StatsPanel { x, width } => {
            format!("StatsPanel x={x} w={width}")
        }
        DrawCommand::StatsSilhouette {
            x,
            y,
            width,
            height,
            ship_param_id,
            hp,
            player_name,
            clan_tag,
            clan_color,
            ship_name,
            ..
        } => {
            let hp = hp.as_ref().map_or_else(
                || "hp=None".to_owned(),
                |hp| format!("hpf={:.3} hpc={:.0} hpm={:.0}", round2(hp.fraction()), hp.current, hp.max),
            );
            format!(
                "StatsSilhouette x={x} y={y} w={width} h={height} sid={ship_param_id:?} {hp} pn={player_name:?} ct={clan_tag:?} cc={clan_color:?} sn={ship_name:?}"
            )
        }
        DrawCommand::StatsDamage {
            x,
            y,
            width,
            breakdowns,
            damage_spotting,
            spotting_breakdowns,
            damage_potential,
            potential_breakdowns,
        } => {
            let bd: Vec<_> = breakdowns.iter().map(|b| (&b.label, b.damage as i64)).collect();
            let sbd: Vec<_> = spotting_breakdowns.iter().map(|b| (&b.label, b.damage as i64)).collect();
            let pbd: Vec<_> = potential_breakdowns.iter().map(|b| (&b.label, b.damage as i64)).collect();
            format!(
                "StatsDamage x={x} y={y} w={width} dmg={:.0} spot={:.0} pot={:.0} bd={bd:?} sbd={sbd:?} pbd={pbd:?}",
                damage_spotting, damage_spotting, damage_potential
            )
        }
        DrawCommand::StatsRibbons { x, y, width, ribbons } => {
            let rs: Vec<_> = ribbons.iter().map(|r| (&r.ribbon, r.count)).collect();
            format!("StatsRibbons x={x} y={y} w={width} {rs:?}")
        }
        DrawCommand::StatsActivityFeed { x, y, width, height, entries } => {
            format!("StatsActivityFeed x={x} y={y} w={width} h={height} n={}", entries.len())
        }
        DrawCommand::TeamRoster { side, x, y, width, height, rows } => {
            let row_ids: Vec<_> = rows.iter().map(|r| r.entity_id).collect();
            format!("TeamRoster side={side:?} x={x} y={y} w={width} h={height} eids={row_ids:?}")
        }
        DrawCommand::SubmarineSurveillanceRadius { entity_id, pos, radius_px, color, alpha } => {
            format!(
                "SubmarineSurveillanceRadius eid={entity_id:?} pos={} r={radius_px} color={color:?} a={alpha:.3}",
                fmt_pos(*pos)
            )
        }
        DrawCommand::SubmarineStatus { entity_id, pos, battery, depth, has_hp_bar } => {
            format!(
                "SubmarineStatus eid={entity_id:?} pos={} battery={:?} depth={:.1} hp={has_hp_bar}",
                fmt_pos(*pos),
                battery.map(|fraction| fraction.value()),
                depth.value()
            )
        }
        DrawCommand::PingerWave { owner_id, shot_id, origin, front, color } => {
            format!(
                "PingerWave owner={owner_id:?} shot={shot_id} origin={} front={} color={color:?}",
                fmt_pos(*origin),
                fmt_pos(*front)
            )
        }
        DrawCommand::PingedShip {
            entity_id,
            owner_id,
            pos,
            yaw,
            source_bearing,
            ring,
            hits,
            remaining,
            lifetime,
            age,
            color,
            fade: _,
        } => {
            format!(
                "PingedShip eid={entity_id:?} owner={owner_id:?} pos={} yaw={yaw:.3} bearing={source_bearing:.3} ring={ring} hits={hits} remaining={:.1} lifetime={:.1} age={:.1} color={color:?}",
                fmt_pos(*pos),
                remaining.value(),
                lifetime.value(),
                age.value()
            )
        }
        DrawCommand::SubmarineColor { entity_id, pos, color } => {
            format!("SubmarineColor eid={entity_id:?} pos={} color={color:?}", fmt_pos(*pos))
        }
        DrawCommand::SupportDelivery { caster_id, target_id, from, to, color } => {
            format!(
                "SupportDelivery caster={caster_id:?} target={target_id:?} from={} to={} color={color:?}",
                fmt_pos(*from),
                fmt_pos(*to)
            )
        }
        DrawCommand::SupportBadge { entity_id, pos, support, phase, active, fade: _ } => {
            let phase = match phase {
                wows_minimap_renderer::draw_command::SupportPhase::Delivery => "delivery".to_owned(),
                wows_minimap_renderer::draw_command::SupportPhase::Timed { remaining, duration } => {
                    format!("timed remaining={:.1} duration={:.1}", remaining.value(), duration.value())
                }
                wows_minimap_renderer::draw_command::SupportPhase::Unlimited => "unlimited".to_owned(),
            };
            let active: Vec<String> = active.iter().map(fmt_support).collect();
            format!(
                "SupportBadge eid={entity_id:?} pos={} support={} phase={phase} active=[{}]",
                fmt_pos(*pos),
                fmt_support(support),
                active.join(", ")
            )
        }
        DrawCommand::ShipAim { entity_id, from, to, color, weapon, locked, distance, target } => {
            let target =
                target.map(|target| format!("{:?}@{} {:?}", target.entity_id, fmt_pos(target.pos), target.certainty));
            format!(
                "ShipAim eid={entity_id:?} from={} to={} color={color:?} weapon={weapon:?} locked={locked} dist={:.0} target={target:?}",
                fmt_pos(*from),
                fmt_pos(*to),
                distance.value()
            )
        }
        // Drawn by a reader, not by the battle, so a replay played back through
        // this driver never produces one. Described anyway, because the match is
        // exhaustive and a new command must not go unnoticed.
        DrawCommand::Annotation { shape, color, width } => {
            format!("Annotation shape={shape:?} color={color:?} w={width}")
        }
    }
}

// ---------------------------------------------------------------------------
// Test driver
// ---------------------------------------------------------------------------

/// The commands of two frames of one replay, in the order they are drawn.
struct CapturedFrames {
    packets: usize,
    mid_packet: usize,
    mid: Vec<DrawCommand>,
    last: Vec<DrawCommand>,
}

/// Drive BattleWorld over the replay, calling draw_frame at the middle packet,
/// then again at the last packet.
fn capture(filename: &str) -> CapturedFrames {
    let path = fixtures_dir().join(filename);

    // Count total packets (first pass)
    let replay_count = ReplayFile::from_file(&path).unwrap_or_else(|e| panic!("failed to parse {filename}: {e:?}"));
    let version = Version::from_client_exe(&replay_count.meta.clientVersionFromExe);
    let res = resources_for_build(&version);
    let specs: &'static [EntitySpec] = res.provider.entity_specs();

    let total_packets = {
        let mut parser = wows_replays::packet2::Parser::with_version(specs, version);
        let mut remaining = replay_count.packet_data();
        let mut n = 0usize;
        while !remaining.is_empty() {
            match parser.parse_packet(&mut remaining) {
                Ok(_) => n += 1,
                Err(_) => break,
            }
        }
        n
    };
    let mid = total_packets / 2;

    // Seed inventory facts (second pass through file)
    let replay_facts = ReplayFile::from_file(&path).unwrap_or_else(|e| panic!("failed to parse {filename}: {e:?}"));
    let facts = wows_replays::analyzer::battle_controller::merged::gather_replay_facts(
        res.constants,
        version,
        specs,
        &[&replay_facts],
    );

    // Main pass: drive BattleWorld and collect frames
    let replay_main = ReplayFile::from_file(&path).unwrap_or_else(|e| panic!("failed to parse {filename}: {e:?}"));
    let meta: &'static wows_replays::ReplayMeta = Box::leak(Box::new(replay_main.meta.clone()));

    let mut world = wows_battle_world::BattleWorld::new(meta, res.provider, Some(res.constants));
    for (entity_id, fact) in &facts {
        let inv = wows_replay_insights::build::build_inventory_from_facts(fact, res.provider, version);
        if !inv.is_empty() {
            world.set_consumable_inventory(*entity_id, inv);
        }
    }

    let map_info = Some(MapInfo { space_size: 30000 });
    // Two frames far apart would read as transitions; this pins what one frame draws.
    let options = RenderOptions { animations: false, ..RenderOptions::default() };
    let mut renderer = MinimapRenderer::new(map_info, res.provider, version, options);
    let salvo_flight_times = wows_battle_world::scan::scan_salvo_flight_times(
        &replay_count.meta,
        res.provider,
        res.constants,
        version,
        &replay_count,
    );
    renderer.set_salvo_flight_times(std::sync::Arc::new(salvo_flight_times));

    let mut parser = wows_replays::packet2::Parser::with_version(specs, version);
    let mut remaining = replay_main.packet_data();
    let mut count = 0usize;
    let mut mid_frame: Option<Vec<DrawCommand>> = None;

    while !remaining.is_empty() {
        let packet = match parser.parse_packet(&mut remaining) {
            Ok(p) => p,
            Err(_) => break,
        };
        world.process(&packet);
        count += 1;
        if count == mid {
            renderer.populate_players(&world.view());
            renderer.update_squadron_info(&world.view());
            renderer.update_ship_abilities(&world.view());
            mid_frame = Some(renderer.draw_frame(&world.view()));
        }
    }

    // Final frame
    renderer.populate_players(&world.view());
    renderer.update_squadron_info(&world.view());
    renderer.update_ship_abilities(&world.view());
    let last = renderer.draw_frame(&world.view());

    CapturedFrames { packets: count, mid_packet: mid, mid: mid_frame.unwrap_or_default(), last }
}

/// The normalized and sorted DrawCommands of both captured frames, joined
/// with a separator.
fn capture_frames(filename: &str) -> String {
    let CapturedFrames { packets, mid_packet, mid, last } = capture(filename);

    let fmt = |cmds: &[DrawCommand]| -> String {
        let mut lines: Vec<String> = cmds.iter().map(normalize).collect();
        lines.sort();
        lines.join("\n")
    };

    format!("=== mid ({packets} pkts, mid={mid_packet}) ===\n{}\n\n=== final ===\n{}", fmt(&mid), fmt(&last))
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

// v15.1, pvp, Domination (Vermont BB)
#[test]
#[cfg_attr(not(all(has_game_data, has_build_11965230)), ignore)]
fn drawcommand_parity_vermont_pvp() {
    insta::assert_snapshot!(capture_frames("20260213_143518_PASB110-Vermont_22_tierra_del_fuego.wowsreplay"));
}

// v13.3, pvp (V-170 DD)
#[test]
#[cfg_attr(not(all(has_game_data, has_build_8260685)), ignore)]
fn drawcommand_parity_v170_pvp() {
    insta::assert_snapshot!(capture_frames("20240422_161541_PGSD104-V-170_08_NE_passage.wowsreplay"));
}

// v0.11.9, pvp, ArmsRace (Cossack) -- buff_zones, captured_buffs
#[test]
#[cfg_attr(not(all(has_game_data, has_build_6359964)), ignore)]
fn drawcommand_parity_cossack_armsrace() {
    insta::assert_snapshot!(capture_frames("20221101_004346_PBSD517-Cossack_37_Ridge.wowsreplay"));
}

/// Every camera direction wedge is one icon length and is drawn before any
/// ship icon, so the icons cover them.
#[test]
#[cfg_attr(not(all(has_game_data, has_build_11965230)), ignore)]
fn camera_directions_precede_ship_icons() {
    let frames = capture("20260213_143518_PASB110-Vermont_22_tierra_del_fuego.wowsreplay");

    for (name, commands) in [("mid", &frames.mid), ("final", &frames.last)] {
        let last_wedge = commands
            .iter()
            .rposition(|cmd| matches!(cmd, DrawCommand::CameraDirection { .. }))
            .unwrap_or_else(|| panic!("the {name} frame has a camera direction"));
        let first_ship = commands
            .iter()
            .position(|cmd| matches!(cmd, DrawCommand::Ship { .. }))
            .unwrap_or_else(|| panic!("the {name} frame has a ship"));
        assert!(last_wedge < first_ship, "{name}: wedge at {last_wedge}, first ship at {first_ship}");

        for cmd in commands.iter() {
            if let DrawCommand::CameraDirection { length, .. } = cmd {
                assert_eq!(*length, wows_minimap_renderer::ICON_SIZE as i32, "{name}: {cmd:?}");
            }
        }
    }
}

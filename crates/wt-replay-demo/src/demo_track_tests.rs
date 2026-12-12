use std::collections::BTreeSet;
use std::path::PathBuf;

use wows_minimap_renderer::draw_command::DrawCommand;
use wows_minimap_renderer::toggles::TOGGLES;
use wows_minimap_renderer::track_file::TrackFile;

use crate::map_png::MapPixels;
use crate::map_png::decode_map_png;
use crate::playback::Playback;
use crate::tour::tour_toggle_ids;

const WITHHELD_TOGGLES: &[&str] = &["renderer-opt-team-rosters", "renderer-opt-stats-panel", "renderer-opt-chat"];

fn demo_track_path() -> PathBuf {
    if let Some(path) = std::env::var_os("REPLAY_DEMO_TRACK") {
        return PathBuf::from(path);
    }

    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../site/assets/replay-demo.bin")
}

/// The committed website clip decodes under the non-rendering TrackFile and
/// DrawCommand layout and satisfies every assumption the browser viewer makes.
#[test]
fn committed_demo_track_loads_and_matches_viewer() {
    let path = demo_track_path();
    let bytes = std::fs::read(&path).unwrap_or_else(|err| panic!("failed to read {}: {err}", path.display()));
    let track = TrackFile::decode(&bytes).unwrap_or_else(|err| {
        panic!(
            "site/assets/replay-demo.bin failed to decode ({err}); \
             regenerate it with export_demo_track (see DEVELOPING.md)"
        )
    });

    assert!(track.battle_start.seconds().is_finite(), "demo track battle_start is finite");
    let playback = Playback::new(track.clocks.clone()).expect("validated track has clocks");
    assert!(
        playback.end().seconds() - playback.start().seconds() >= 30.0,
        "demo track spans at least the tour's 30s seek-back window"
    );

    let map = decode_map_png(&track.map_png).expect("demo track map art decodes as 8-bit RGB or RGBA PNG");
    let (channels, byte_len) = match &map.pixels {
        MapPixels::Rgb(pixels) => (3, pixels.len()),
        MapPixels::Rgba(pixels) => (4, pixels.len()),
    };
    assert_eq!(byte_len, map.size[0] * map.size[1] * channels, "decoded map pixel length matches dimensions");

    let known_toggles: BTreeSet<&str> = TOGGLES.iter().map(|toggle| toggle.id).collect();
    let offered_toggles: BTreeSet<&str> = track.toggles.iter().map(|toggle| toggle.id.as_str()).collect();
    for id in &offered_toggles {
        assert!(known_toggles.contains(id), "demo track offers unknown toggle {id:?}");
        assert!(!WITHHELD_TOGGLES.contains(id), "demo track offers withheld toggle {id:?}");
    }
    for id in tour_toggle_ids() {
        assert!(offered_toggles.contains(id), "demo track is missing toggle {id:?} required by the tour");
    }

    let ship_icons: BTreeSet<&str> = track.icons.ships.iter().map(|(key, _)| key.as_str()).collect();
    let building_icons: BTreeSet<&str> = track.icons.buildings.iter().map(|(key, _)| key.as_str()).collect();
    let plane_icons: BTreeSet<&str> = track.icons.planes.iter().map(|(key, _)| key.as_str()).collect();
    let consumable_icons: BTreeSet<&str> = track.icons.consumables.iter().map(|(key, _)| key.as_str()).collect();
    let powerup_icons: BTreeSet<&str> = track.icons.powerups.iter().map(|(key, _)| key.as_str()).collect();
    assert!(!track.icons.death_causes.is_empty(), "demo track carries death-cause icons");

    for command in track.frames.iter().flatten() {
        match command {
            DrawCommand::Ship { species: Some(species), .. } | DrawCommand::DeadShip { species: Some(species), .. } => {
                assert!(ship_icons.contains(species.as_str()), "missing ship icon {species:?}");
            }
            DrawCommand::KillFeed { entries, .. } => {
                for entry in entries {
                    if let Some(species) = &entry.killer_species {
                        assert!(ship_icons.contains(species.as_str()), "missing killer ship icon {species:?}");
                    }
                    if let Some(species) = &entry.victim_species {
                        assert!(ship_icons.contains(species.as_str()), "missing victim ship icon {species:?}");
                    }
                }
            }
            DrawCommand::Building { icon_type: Some(icon_type), relation, .. } => {
                let key = format!("{}_{}", icon_type.icon_name(), relation.icon_suffix());
                assert!(building_icons.contains(key.as_str()), "missing building icon {key:?}");
            }
            DrawCommand::Plane { icon_key, .. } => {
                assert!(plane_icons.contains(icon_key.as_str()), "missing plane icon {icon_key:?}");
            }
            DrawCommand::ConsumableIcons { icon_keys, .. } => {
                for key in icon_keys {
                    assert!(consumable_icons.contains(key.as_str()), "missing consumable icon {key:?}");
                }
            }
            DrawCommand::BuffZone { marker_name: Some(marker), .. } => {
                assert!(powerup_icons.contains(marker.as_str()), "missing powerup icon {marker:?}");
            }
            DrawCommand::TeamBuffs { friendly_buffs, enemy_buffs } => {
                for (marker, _) in friendly_buffs.iter().chain(enemy_buffs) {
                    assert!(powerup_icons.contains(marker.as_str()), "missing powerup icon {marker:?}");
                }
            }
            DrawCommand::TeamRoster { .. }
            | DrawCommand::StatsPanel { .. }
            | DrawCommand::StatsSilhouette { .. }
            | DrawCommand::StatsDamage { .. }
            | DrawCommand::StatsRibbons { .. }
            | DrawCommand::StatsActivityFeed { .. }
            | DrawCommand::ChatOverlay { .. } => {
                panic!("demo track contains unsupported or un-anonymized command: {command:?}");
            }
            _ => {}
        }
    }
}

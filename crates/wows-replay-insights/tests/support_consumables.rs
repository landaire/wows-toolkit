//! Support consumables (carrier and New Jersey "support drops") are activated on
//! another ship. The timeline and the battle report both name who received them.
//!
//! Skipped when local game data for the replay's build isn't available.

use std::path::PathBuf;

use wows_replay_insights::timeline::TimelineEventKind;
use wows_replay_insights::timeline::extract_timeline_events;
use wows_replay_insights::timeline::format_timeline_event;
use wows_replays::ReplayFile;
use wows_replays::game_constants::GameConstants;
use wowsunpack::data::Version;
use wowsunpack::game_data;
use wowsunpack::game_params::provider::GameMetadataProvider;

/// A 15.11 battle in which a New Jersey on each team drops support consumables on allies.
const REPLAY: &str = "20261203_010624_PRSS110-K-type_35_NE_north_winter.wowsreplay";

struct Loaded {
    replay: ReplayFile,
    provider: GameMetadataProvider,
    constants: GameConstants,
    #[cfg_attr(not(feature = "battle-report"), allow(dead_code))]
    version: Version,
}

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

fn try_load() -> Option<Loaded> {
    let replay = ReplayFile::from_file(&fixtures_dir().join(REPLAY)).ok()?;
    let version = Version::from_client_exe(&replay.meta.clientVersionFromExe);

    let game_dir = wows_data_mgr::game_dir_for_build(version.build_number()?)?;
    let resources = game_data::load_game_resources(&game_dir, &version).ok()?;

    let provider = GameMetadataProvider::from_vfs(&resources.vfs).ok()?;
    let mut constants = GameConstants::from_vfs(&resources.vfs);
    wowsunpack::game_constants::apply_version_consumables(constants.common_mut(), version);

    Some(Loaded { replay, provider, constants, version })
}

#[test]
fn timeline_names_each_support_consumable_and_its_recipient() {
    let Some(loaded) = try_load() else {
        eprintln!("Skipping: game data for build 13699633 not available");
        return;
    };

    let timeline = extract_timeline_events(&loaded.replay, &loaded.provider, Some(&loaded.constants));
    let lines: Vec<String> = timeline
        .events
        .iter()
        .filter(|event| matches!(event.kind, TimelineEventKind::SupportConsumableUsed { .. }))
        .map(format_timeline_event)
        .collect();

    insta::assert_snapshot!(lines.join("\n"));
}

#[cfg(feature = "battle-report")]
#[test]
fn report_lists_the_ships_each_support_consumable_went_to() {
    use std::fmt::Write as _;

    use wows_battle_world::BattleWorld;
    use wows_battle_world::ids::ShotTracking;
    use wows_replay_insights::battle_report::NormalizedBattleReport;
    use wows_replays::analyzer::Analyzer;
    use wowsunpack::data::ResourceLoader;

    let Some(loaded) = try_load() else {
        eprintln!("Skipping: game data for build 13699633 not available");
        return;
    };

    let mut world = BattleWorld::new(&loaded.replay.meta, &loaded.provider, Some(&loaded.constants));
    world.set_shot_tracking(ShotTracking::Untracked);
    let mut parser = wows_replays::packet2::Parser::with_version(loaded.provider.entity_specs(), loaded.version);
    let mut remaining = loaded.replay.packet_data();
    while let Ok(packet) = parser.parse_packet(&mut remaining) {
        world.process(&packet);
    }
    world.finish();
    let report = world.into_report();

    // Recipients come from the packet stream alone; the results constants only
    // resolve the server's results block, which this test does not read.
    let normalized = NormalizedBattleReport::from_battle_report(
        &report,
        &loaded.replay.meta,
        &loaded.provider,
        &serde_json::Value::Null,
    );

    let mut text = String::new();
    for player in &normalized.players {
        for consumable in player.consumables.iter().filter(|consumable| !consumable.recipients.is_empty()) {
            for recipient in &consumable.recipients {
                writeln!(
                    text,
                    "{} ({}) {} -> {} ({}) x{}",
                    player.ship_display_name(),
                    player.display_name,
                    consumable.display_name,
                    recipient.ship_display_name(),
                    recipient.player_name,
                    recipient.count
                )
                .unwrap();
            }
        }
    }

    insta::assert_snapshot!(text);
}

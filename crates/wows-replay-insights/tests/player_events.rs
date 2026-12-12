//! Each player's own events, read on the renderer's walk of a replay.
//!
//! Skipped when local game data for the replay's build isn't available.

use std::fmt::Write as _;
use std::path::PathBuf;

use wows_replay_insights::player_events::OtherShip;
use wows_replay_insights::player_events::PlayerEventKind;
use wows_replay_insights::player_events::UsedConsumable;
use wows_replay_insights::timeline::extract_timeline_and_shots;
use wows_replays::ReplayFile;
use wows_replays::game_constants::GameConstants;
use wowsunpack::data::Version;
use wowsunpack::game_data;
use wowsunpack::game_params::provider::GameMetadataProvider;

/// A 15.11 battle in which a New Jersey on each team drops support consumables on allies.
const REPLAY: &str = "20261203_010624_PRSS110-K-type_35_NE_north_winter.wowsreplay";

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

fn ship(other: &OtherShip) -> String {
    format!("{} {} ({})", other.entity_id, other.ship_name, other.player_name)
}

fn consumable(used: &UsedConsumable) -> String {
    format!("{} [{}]", used.name, used.icon_key.as_deref().unwrap_or("-"))
}

fn describe(kind: &PlayerEventKind) -> String {
    match kind {
        PlayerEventKind::ConsumableUsed { consumable: used } => format!("used {}", consumable(used)),
        PlayerEventKind::SupportSent { consumable: used, to } => format!("sent {} to {}", consumable(used), ship(to)),
        PlayerEventKind::SupportReceived { consumable: used, from } => {
            format!("received {} from {}", consumable(used), ship(from))
        }
        PlayerEventKind::Kill { victim } => format!("destroyed {}", ship(victim)),
        PlayerEventKind::Death { killer: Some(killer) } => format!("destroyed by {}", ship(killer)),
        PlayerEventKind::Death { killer: None } => "destroyed".to_owned(),
        PlayerEventKind::HeavyDamage { lost, percent_lost, health_left, max_health } => {
            format!("lost {lost:.0} HP ({:.0}%), {health_left:.0}/{max_health:.0}", percent_lost * 100.0)
        }
        PlayerEventKind::CapEntered { cap_label, .. } => format!("entered {cap_label}"),
        PlayerEventKind::CapCaptured { cap_label, .. } => format!("captured {cap_label}"),
    }
}

#[test]
fn each_player_has_their_own_events_in_time_order() {
    let Ok(replay) = ReplayFile::from_file(&fixtures_dir().join(REPLAY)) else {
        eprintln!("Skipping: fixture replay not readable");
        return;
    };
    let version = Version::from_client_exe(&replay.meta.clientVersionFromExe);
    let Some(game_dir) = version.build_number().and_then(wows_data_mgr::game_dir_for_build) else {
        eprintln!("Skipping: game data for the replay's build not available");
        return;
    };
    let resources = game_data::load_game_resources(&game_dir, &version).expect("game resources load");
    let provider = GameMetadataProvider::from_vfs(&resources.vfs).expect("game params load");
    let mut constants = GameConstants::from_vfs(&resources.vfs);
    wowsunpack::game_constants::apply_version_consumables(constants.common_mut(), version);

    let scan = extract_timeline_and_shots(&replay, &provider, Some(&constants));

    let mut players: Vec<_> = scan.players.players().collect();
    players.sort();
    let mut text = String::new();
    for player in players {
        writeln!(text, "{player}").unwrap();
        for event in scan.players.of(player) {
            let seconds = event.clock.seconds();
            writeln!(text, "  {:02}:{:04.1} {}", seconds as u32 / 60, seconds % 60.0, describe(&event.kind)).unwrap();
        }
    }

    insta::assert_snapshot!(text);
}

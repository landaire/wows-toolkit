//! Reads a chosen set of replays into the battles a stats card shows.

use std::collections::HashMap;
use std::ops::ControlFlow;
use std::path::Path;
use std::path::PathBuf;
use std::time::Duration;

use wows_replay_insights::battle_report::NormalizedBattleReport;
use wows_replay_insights::battle_report::NormalizedPlayer;
use wows_replays::packet2::MODERN_PACKET_LAYOUT_MIN_VERSION;
use wows_replays::types::AccountId;
use wows_toolkit_viewmodel::stats::PerGameStat;
use wows_toolkit_viewmodel::stats::card::BattleSource;
use wows_toolkit_viewmodel::stats::card::CardBattle;
use wows_toolkit_viewmodel::stats::card::CardPlayer;
use wows_toolkit_viewmodel::stats::card::CardRead;
use wows_toolkit_viewmodel::stats::card::CardShip;
use wows_toolkit_viewmodel::stats::card::ClanTag;
use wows_toolkit_viewmodel::stats::card::FinalScore;
use wows_toolkit_viewmodel::stats::card::PlayerFigures;
use wows_toolkit_viewmodel::stats::card::ShipTier;
use wows_toolkit_viewmodel::stats::card::TargetDamage;
use wows_toolkit_viewmodel::stats::card::endings::Ending;
use wows_toolkit_viewmodel::stats::replay_set::ReplaySetProgress;
use wowsunpack::data::ResourceLoader;
use wowsunpack::data::TranslationKey;
use wowsunpack::data::Version;
use wowsunpack::game_params::provider::GameMetadataProvider;

use crate::directory_stats::GameRead;
use crate::directory_stats::for_each_path;
use crate::directory_stats::worker_count;
use crate::load::GameDataCache;
use crate::load::parse_replay;

/// Reads every one of `paths`, telling `on_progress` as each read lands. Reads land in the
/// order the workers finish them.
pub fn read_card_battles(
    paths: &[PathBuf],
    game_data: &GameDataCache,
    mut on_progress: impl FnMut(ReplaySetProgress),
) -> Vec<CardRead> {
    let total = paths.len();
    let mut reads = Vec::with_capacity(total);
    let flow = for_each_path(
        paths,
        worker_count(),
        |path| read_card_battle(path, game_data),
        |_index, read| {
            // `None` is a read that panicked, which is a replay that does not read.
            reads.push(read.unwrap_or(CardRead::Unreadable));
            on_progress(ReplaySetProgress { done: reads.len(), total });
            ControlFlow::Continue(())
        },
    );
    debug_assert!(flow.is_continue(), "nothing here abandons the read");

    reads
}

/// Parses one replay and reads the recording player's battle off it.
pub fn read_card_battle(path: &Path, game_data: &GameDataCache) -> CardRead {
    let parsed = match parse_replay(path, game_data, None) {
        Ok(parsed) => parsed,
        Err(err) => {
            tracing::warn!("stats card: skipping {}: {err}", path.display());
            return match GameRead::of_failure(&err) {
                GameRead::MissingBuild => CardRead::MissingBuild,
                GameRead::Game(_) | GameRead::NoResults | GameRead::Unreadable => CardRead::Unreadable,
            };
        }
    };

    let report = &parsed.indexable.normalized;
    let Some(recorder) = report.players.iter().find(|player| player.is_self) else {
        return CardRead::NoResults;
    };
    let provider: &GameMetadataProvider = parsed.game_data.provider().as_ref();
    let ship = CardShip {
        tier: recorder.ship_tier.map(ShipTier),
        class: recorder.ship_class,
        nation: recorder.ship_nation.clone(),
        nation_name: nation_name(provider, &recorder.ship_nation),
    };
    let metadata = &report.metadata;
    let ending = Ending::from_finish_type(metadata.finish_type.as_ref());
    let score = final_score(report, recorder);
    let duration = metadata.played_duration.map(Duration::from_secs_f32);
    // The replay header writes zero when it names no limit.
    let time_limit = (metadata.max_duration > 0).then(|| Duration::from_secs(u64::from(metadata.max_duration)));
    let opponent = shared_enemy_clan(report);
    let players = card_players(report, recorder);
    let carries_results = build_carries_results(&metadata.version);

    let Some(game) = parsed.session_stat else { return CardRead::NoResults };
    let Some(source) = battle_source(parsed.indexable.results_pending, carries_results, &game) else {
        return CardRead::NoResults;
    };

    CardRead::Battle(Box::new(CardBattle {
        arena_id: parsed.indexable.arena_id,
        game,
        source,
        map: parsed.model.map,
        battle_type: parsed.model.context.game_type,
        opponent,
        ship,
        duration,
        time_limit,
        ending,
        score,
        players,
    }))
}

/// Whether replays of `version` carry the server's battle results. Older builds' wire layout has
/// no `BattleResults` packet at all.
fn build_carries_results(version: &Version) -> bool {
    (version.major, version.minor, version.patch) >= MODERN_PACKET_LAYOUT_MIN_VERSION
}

/// Where a battle's figures come from. `None` for a battle the card cannot count: one whose
/// results have not arrived on a build that sends them, which is a battle left early or still
/// being written, and one on an older build whose packet stream never reached a result.
fn battle_source(results_pending: bool, carries_results: bool, game: &PerGameStat) -> Option<BattleSource> {
    if !results_pending {
        return Some(BattleSource::Results);
    }

    let decided = game.is_win || game.is_loss || game.is_draw;
    (!carries_results && decided).then_some(BattleSource::PacketsOnly)
}

/// The nation's name in the build's language. A nation the build does not name is shown by its
/// key, as the Model Viewer's ship list does.
fn nation_name(provider: &GameMetadataProvider, nation: &str) -> String {
    let key = TranslationKey::new(format!("IDS_{}", nation.to_uppercase()));

    provider.localized_name_from_id(&key).unwrap_or_else(|| nation.to_owned())
}

/// Both teams' points at the end, from the recorder's side. `None` when the stream lacks either.
fn final_score(report: &NormalizedBattleReport, recorder: &NormalizedPlayer) -> Option<FinalScore> {
    let own_team = recorder.team_id as usize;
    let scores = &report.metadata.team_scores;
    let own = scores.iter().find(|score| score.team_index == own_team)?.score;
    let enemy = scores.iter().find(|score| score.team_index != own_team)?.score;

    Some(FinalScore { own, enemy })
}

/// The clan tag every enemy player carries, as a clan battle's opposing team does. Bots carry
/// none and are left out.
fn shared_enemy_clan(report: &NormalizedBattleReport) -> Option<ClanTag> {
    let mut tags = report
        .players
        .iter()
        .filter(|player| player.relation.is_enemy() && !player.is_bot)
        .map(|player| ClanTag::new(&player.clan));
    let first = tags.next().flatten()?;

    tags.all(|tag| tag.as_ref() == Some(&first)).then_some(first)
}

/// The recorder, and the players on their team who share their clan tag.
fn card_players(report: &NormalizedBattleReport, recorder: &NormalizedPlayer) -> Vec<CardPlayer> {
    let clan = ClanTag::new(&recorder.clan);
    let roster: HashMap<AccountId, &NormalizedPlayer> =
        report.players.iter().map(|player| (player.db_id, player)).collect();

    report
        .players
        .iter()
        .filter(|player| {
            player.is_self
                || (!player.is_bot && player.relation.is_ally() && clan.is_some() && ClanTag::new(&player.clan) == clan)
        })
        .map(|player| card_player(player, &roster))
        .collect()
}

fn card_player(player: &NormalizedPlayer, roster: &HashMap<AccountId, &NormalizedPlayer>) -> CardPlayer {
    let results = player.server_results.as_ref();
    let figures = PlayerFigures {
        damage: results.and_then(|results| results.damage),
        spotting_damage: player.spotting_damage(),
        potential_damage: player.potential_damage(),
        received_damage: results.map(|results| results.received_damage),
        max_health: results.and_then(|results| results.max_health),
    };
    // The results carry per-target figures only with their `interactions` object, which is also
    // what the fire count is read from.
    let targets = results.filter(|results| results.fires_dealt.is_some()).map(|results| {
        let mut targets: Vec<TargetDamage> = results
            .damage_interactions
            .iter()
            .filter_map(|(victim, interaction)| {
                let victim_player = roster.get(victim)?;
                (victim_player.relation.is_enemy() && interaction.damage_dealt > 0).then_some(TargetDamage {
                    target: *victim,
                    class: victim_player.ship_class,
                    damage: interaction.damage_dealt,
                })
            })
            .collect();
        targets.sort_by_key(|target| target.target);
        targets
    });

    CardPlayer {
        account: player.db_id,
        name: player.display_name.clone(),
        recorded: player.is_self,
        ship_name: player.ship_display_name(),
        figures,
        targets,
    }
}

#[cfg(test)]
mod tests {
    use wows_toolkit_viewmodel::stats::BattleDetails;

    use super::*;

    fn game(outcome: Option<char>) -> PerGameStat {
        PerGameStat {
            ship_name: "Ship".to_owned(),
            ship_id: 1u64.into(),
            game_time: "29.10.2023 20:00:00".to_owned(),
            sort_key: wows_toolkit_viewmodel::stats::sortable_game_time("29.10.2023 20:00:00"),
            player_id: 7,
            damage: 0,
            spotting_damage: 0,
            frags: 0,
            raw_xp: 0,
            base_xp: 0,
            is_win: outcome == Some('W'),
            is_loss: outcome == Some('L'),
            is_draw: outcome == Some('D'),
            is_div: false,
            match_group: "clan".to_owned(),
            achievements: Vec::new(),
            match_contribution: None,
            details: BattleDetails::default(),
        }
    }

    /// A finished battle on a build before battle results existed is counted from its packets;
    /// the same missing results on a later build mean the battle was left or is still being
    /// written, and an older battle that never reached a result cannot be counted either.
    #[test]
    fn a_legacy_battle_without_results_is_counted_from_its_packets() {
        let legacy = Version { major: 12, minor: 5, patch: 0, build: None };
        let modern = Version { major: 12, minor: 6, patch: 0, build: None };
        assert!(!build_carries_results(&legacy));
        assert!(build_carries_results(&modern));

        assert_eq!(battle_source(true, false, &game(Some('W'))), Some(BattleSource::PacketsOnly));
        assert_eq!(battle_source(true, false, &game(None)), None);
        assert_eq!(battle_source(true, true, &game(Some('W'))), None);
        assert_eq!(battle_source(false, true, &game(Some('L'))), Some(BattleSource::Results));
    }
}

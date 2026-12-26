//! What each player's ship was fitted with, read as the battle is baked.

use std::collections::HashMap;

use wows_battle_world::merged::MergedReplays;
use wows_replay_insights::battle_report::TranslatedBuild;
use wows_replays::types::EntityId;
use wows_replays::types::TeamId;
use wowsunpack::data::ResourceLoader;
use wowsunpack::data::Version;
use wowsunpack::game_params::provider::GameMetadataProvider;
use wowsunpack::game_params::types::GameParamProvider;

/// Whose recordings a build was read from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuildAccess {
    /// Someone on the player's own team recorded the battle.
    RecordedTeam,
    /// Only the other team's recordings carry it.
    OtherTeam,
}

/// One player's build.
#[derive(Clone, Debug, PartialEq)]
pub struct PlayerBuild {
    pub build: TranslatedBuild,
    /// The captain's name. `None` when the build's translations do not name them.
    pub captain: Option<String>,
    pub access: BuildAccess,
}

impl PlayerBuild {
    /// Whether the build is for the reader to see. The other team's is not, unless `debug` is on:
    /// the game does not show it either.
    pub fn is_shown(&self, debug: bool) -> bool {
        debug || self.access == BuildAccess::RecordedTeam
    }
}

/// The build of every ship whose configuration any of `session`'s recordings carried.
pub fn player_builds(
    session: &mut MergedReplays<'_, '_, GameMetadataProvider>,
    provider: &GameMetadataProvider,
    version: &Version,
) -> HashMap<EntityId, PlayerBuild> {
    let teams: HashMap<EntityId, TeamId> = session
        .world_mut()
        .view()
        .player_entities()
        .iter()
        .map(|(entity_id, player)| (*entity_id, TeamId::new(player.initial_state().team_id())))
        .collect();
    let recorded = session.self_teams();

    session
        .vehicle_facts()
        .iter()
        .filter_map(|(entity_id, facts)| {
            let team = *teams.get(entity_id)?;
            let captain = facts
                .crew
                .params_id()
                .and_then(|id| GameParamProvider::game_param_by_id(provider, id))
                .and_then(|captain| provider.localized_name_from_param(&captain));
            let access =
                if recorded.contains(&Some(team)) { BuildAccess::RecordedTeam } else { BuildAccess::OtherTeam };
            let build = TranslatedBuild::from_facts(facts, provider, version)?;

            Some((*entity_id, PlayerBuild { build, captain, access }))
        })
        .collect()
}

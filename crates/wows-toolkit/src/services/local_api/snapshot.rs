//! The current match as the local API reports it, built from what the Current Match view shows.

use std::collections::HashMap;

use wows_local_api::current_match::Build;
use wows_local_api::current_match::Clan;
use wows_local_api::current_match::CurrentMatch;
use wows_local_api::current_match::MatchId;
use wows_local_api::current_match::Player;
use wows_local_api::current_match::PlayerStats;
use wows_local_api::current_match::Relation;
use wows_local_api::current_match::SelfPlayer;
use wows_local_api::current_match::SelfShip;
use wows_local_api::current_match::ShipRef;
use wows_local_api::current_match::StatsStatus;
use wows_local_api::current_match::Team;
use wows_local_api::current_match::TwitchCandidate;
use wows_local_api::current_match::TwitchHistory;
use wows_local_api::ship::ShipImages;
use wows_local_api::ship::ShipIndex;
use wows_replays::analyzer::arena_scan::ArenaState;
use wows_replays::analyzer::decoder::PlayerStateData;
use wows_replays::types::AccountId;
use wows_toolkit_config::index::rows::TwitchHistory as IndexedTwitchHistory;
use wows_toolkit_replay_data::load::LoadedGameData;
use wows_toolkit_viewmodel::match_stats::PlayerStatsOut;
use wows_toolkit_viewmodel::match_stats::PlayerStatsStatus;
use wows_toolkit_viewmodel::player_tracker::live::LiveMatch;
use wows_toolkit_viewmodel::player_tracker::live::LiveMatchPlayer;
use wows_toolkit_viewmodel::player_tracker::live::LiveRosterRow;
use wows_toolkit_viewmodel::player_tracker::live::ResolvedRoster;
use wows_toolkit_viewmodel::player_tracker::live::StatsState;
use wows_toolkit_viewmodel::player_tracker::live::WinRateMode;
use wows_toolkit_viewmodel::player_tracker::live::team_average_personal_rating;
use wows_toolkit_viewmodel::player_tracker::live::team_average_win_rate;
use wows_toolkit_viewmodel::twitch::SniperCandidate;
use wowsunpack::data::ResourceLoader;
use wowsunpack::data::TranslationKey;
use wowsunpack::game_params::types::GameParamProvider;

/// Everything one match's report is built from.
pub struct MatchSources<'a> {
    pub live: &'a LiveMatch,
    /// Whether the game is in this battle now.
    pub in_progress: bool,
    pub roster: &'a ResolvedRoster,
    /// The roster the replay file holds. `None` until the game has written it.
    pub arena: Option<&'a ArenaState>,
    /// The battle's build. `None` until it is loaded.
    pub metadata: Option<&'a LoadedGameData>,
    pub stats: &'a StatsState,
    pub twitch: &'a HashMap<String, Vec<SniperCandidate>>,
    /// The earlier battles' Twitch chat matches, by account.
    pub twitch_history: &'a HashMap<AccountId, IndexedTwitchHistory>,
}

/// What the Twitch chat says of one roster row: this battle's candidates and the earlier battles'
/// matches.
struct RowTwitch {
    candidates: Vec<TwitchCandidate>,
    history: Option<TwitchHistory>,
}

/// The game translation key of a map, from its resource name.
pub fn map_key(map_name: &str) -> String {
    format!("IDS_{}", map_name.to_uppercase())
}

/// The game translation key of a scenario, from its name.
pub fn scenario_key(scenario: &str) -> String {
    format!("IDS_SCENARIO_{}", scenario.to_uppercase())
}

pub fn current_match(sources: MatchSources<'_>) -> CurrentMatch {
    let MatchSources { live, in_progress, roster, arena, metadata, stats, twitch, twitch_history } = sources;
    let translate = |key: &str| metadata?.provider().localized_name_from_id(&TranslationKey::new(key));
    let map_key = map_key(&live.map_name);
    let scenario_key = scenario_key(&live.scenario);

    let players_by_name: HashMap<&str, &LiveMatchPlayer> =
        live.players.iter().map(|player| (player.name.as_str(), player)).collect();
    let states_by_name: HashMap<String, &PlayerStateData> = arena
        .map(|arena| arena.players.iter().map(|state| (state.username().to_ascii_lowercase(), state)).collect())
        .unwrap_or_default();
    let figures = stats.players();
    let rated = live.rating_scope.is_rated();
    let player = |row: &LiveRosterRow| {
        let state = states_by_name.get(&row.name.to_ascii_lowercase()).copied();
        let figures = figures.zip(row.account_id).and_then(|(figures, account)| figures.get(&account));
        // Every row is made from one live player, under that player's name.
        let live = players_by_name.get(row.name.as_str()).copied().expect("every roster row is a live player");
        roster_player(row, live, state, metadata, figures, rated, row_twitch(row, twitch, twitch_history))
    };
    let team = |rows: &[LiveRosterRow]| Team {
        average_win_rate: figures.and_then(|figures| team_average_win_rate(rows, figures, WinRateMode::Overall)),
        average_personal_rating: figures
            .and_then(|figures| team_average_personal_rating(rows, figures, WinRateMode::Overall, live.rating_scope)),
        players: rows.iter().map(player).collect(),
    };
    let friendly = team(&roster.friendly);
    let self_player = friendly.players.iter().find(|player| player.is_self).map(|player| SelfPlayer {
        name: Some(player.name.clone()),
        account_id: player.account_id,
        entity_id: player.entity_id,
        team_id: player.team_id,
        ship: Some(SelfShip {
            id: player.ship.id,
            index: player.ship.index.clone(),
            images: player.ship.images.clone(),
        }),
    });

    CurrentMatch {
        match_id: MatchId::new(live.started_at.as_second()),
        self_player,
        started_at: live.started_at,
        in_progress,
        arena_id: arena.map(|arena| arena.arena_id),
        build: live.build.map(Build::new),
        language: metadata.and_then(LoadedGameData::catalog_language).map(|catalog| catalog.language),
        map_id: live.map_name.clone(),
        map: translate(&map_key),
        map_key,
        scenario_id: live.scenario.clone(),
        scenario: translate(&scenario_key),
        scenario_key,
        battle_type: live.game_type.clone(),
        match_group: live.match_group.clone(),
        rated,
        game_data_loaded: roster.ships_resolved,
        stats: stats_status(stats),
        friendly,
        enemy: team(&roster.enemy),
    }
}

fn row_twitch(
    row: &LiveRosterRow,
    candidates: &HashMap<String, Vec<SniperCandidate>>,
    history: &HashMap<AccountId, IndexedTwitchHistory>,
) -> RowTwitch {
    RowTwitch {
        candidates: candidates
            .get(&row.name)
            .into_iter()
            .flatten()
            .map(|candidate| TwitchCandidate { login: candidate.login.clone(), minutes: candidate.minutes.clone() })
            .collect(),
        history: row.twitch_account().and_then(|account| history.get(&account)).map(|history| TwitchHistory {
            logins: history.logins.iter().map(|login| login.0.clone()).collect(),
            battles: history.battles,
            last_seen: history.last_seen,
        }),
    }
}

fn roster_player(
    row: &LiveRosterRow,
    live: &LiveMatchPlayer,
    state: Option<&PlayerStateData>,
    metadata: Option<&LoadedGameData>,
    figures: Option<&PlayerStatsOut>,
    rated: bool,
    twitch: RowTwitch,
) -> Player {
    let relation = if live.relation.is_self() {
        Relation::SelfPlayer
    } else if live.relation.is_enemy() {
        Relation::Enemy
    } else {
        Relation::Ally
    };
    let param =
        metadata.and_then(|metadata| GameParamProvider::game_param_by_id(metadata.provider().as_ref(), live.ship_id));
    let index = param.as_ref().map(|param| ShipIndex::new(param.index()));
    let ship = ShipRef {
        id: live.ship_id,
        name: row.ship_name.clone(),
        name_key: index.as_ref().map(|index| format!("IDS_{index}")),
        tier: param.as_ref().and_then(|param| param.vehicle()).map(|vehicle| vehicle.level()),
        class: row.species.map(|species| species.name().to_owned()),
        class_name: row.species_text.clone(),
        class_name_key: row.species.map(|species| species.translation_id()),
        nation: param.as_ref().map(|param| param.nation().to_owned()),
        images: ShipImages::of(index.as_ref()),
        index,
    };
    let clan = row.clan.as_ref().map(|tag| Clan {
        id: state.and_then(PlayerStateData::clan_id),
        tag: tag.clone(),
        color: row.clan_color.map(|color| color.0),
    });
    let division = state.map(PlayerStateData::division_id).filter(|division| *division > 0);

    Player {
        name: row.name.clone(),
        relation,
        is_self: relation == Relation::SelfPlayer,
        ship,
        account_id: row.account_id,
        entity_id: state.map(PlayerStateData::entity_id),
        team_id: state.map(|state| state.team_id().into()),
        division_id: division,
        realm: state.and_then(PlayerStateData::realm).map(str::to_owned),
        clan,
        is_bot: state.map(PlayerStateData::is_bot),
        met_before: row.tracked,
        twitch_candidates: twitch.candidates,
        twitch_history: twitch.history,
        stats: figures.map(|figures| player_stats(figures, rated)),
    }
}

fn player_stats(figures: &PlayerStatsOut, rated: bool) -> PlayerStats {
    let status = match figures.status {
        PlayerStatsStatus::Ok => "ok",
        PlayerStatsStatus::Hidden => "hidden",
        PlayerStatsStatus::Unavailable => "unavailable",
        PlayerStatsStatus::Unknown => "unknown",
    };
    // Ratings are career figures, shown only where this battle type is rated.
    let rating = |rating: Option<f64>| rating.filter(|_| rated);

    PlayerStats {
        status: status.to_owned(),
        battles: figures.battles,
        win_rate: figures.overall_win_rate,
        average_damage: figures.overall_avg_damage,
        personal_rating: rating(figures.pr),
        ship_battles: figures.ship_battles,
        ship_win_rate: figures.ship_win_rate,
        ship_average_damage: figures.ship_avg_damage,
        ship_personal_rating: rating(figures.ship_pr),
    }
}

fn stats_status(stats: &StatsState) -> StatsStatus {
    match stats {
        StatsState::Idle => StatsStatus::Idle,
        StatsState::Scanning => StatsStatus::Scanning,
        StatsState::Held => StatsStatus::Held,
        StatsState::Fetching => StatsStatus::Fetching,
        StatsState::Ready(_) => StatsStatus::Ready,
        StatsState::Failed(reason) => StatsStatus::Failed { reason: reason.clone() },
    }
}

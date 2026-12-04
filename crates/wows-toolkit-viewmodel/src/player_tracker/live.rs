//! The roster of the match currently in progress.
//!
//! Read from the game's own `tempArenaInfo.json` and joined to game data,
//! tracked history, and the identities a packet scan recovers. The UI only
//! draws it.

use std::cmp::Ordering;
use std::collections::HashMap;
use std::path::Path;
use std::path::PathBuf;

use jiff::Timestamp;
use jiff::civil::DateTime;
use wows_replay_insights::battle_report::try_replay_timestamp;
use wows_replays::ReplayMeta;
use wows_replays::analyzer::decoder::PlayerStateData;
use wows_replays::types::AccountId;
use wows_replays::types::GameParamId;
use wows_replays::types::Relation;
use wowsunpack::data::ResourceLoader;
use wowsunpack::data::TranslationKey;
use wowsunpack::data::Version;
use wowsunpack::game_params::types::Species;
use wowsunpack::game_types::BattleType;
use wowsunpack::rating_scope::RatingScope;

use wowsunpack::game_params::provider::GameMetadataProvider;
use wowsunpack::game_params::types::GameParamProvider;

use serde::Deserialize;
use serde::Serialize;
use wows_toolkit_config::index::rows::TwitchDetection;
use wows_toolkit_config::index::rows::TwitchLogin;

use crate::listing_row::ListedReplay;
use crate::match_stats::LOOKUP_MODE;
use crate::match_stats::PlayerStatsOut;
use crate::match_stats::Region;
use crate::match_stats::StatsMode;
use crate::personal_rating::PersonalRatingCategory;
use crate::twitch::SniperCandidate;

/// The roster of the match currently in progress, captured from the game's
/// `tempArenaInfo.json`.
#[derive(Debug, Clone)]
pub struct LiveMatch {
    pub started_at: Timestamp,
    /// Build the roster was captured from, used to look up ship params. `None`
    /// when the client version string carries no build number, in which case
    /// ships stay unresolved rather than being guessed from another build.
    pub build: Option<u32>,
    pub players: Vec<LiveMatchPlayer>,
    /// Whether a rating applies to this match. The roster's ratings are the
    /// players' career figures, shown only where this match's type is rated.
    pub rating_scope: RatingScope,
    /// The map's resource name as the header gives it, such as
    /// `spaces/16_OC_bees_to_honey`.
    pub map_name: String,
    /// The scenario's name as the header gives it, such as `Domination`.
    pub scenario: String,
    /// The battle type and match group as the header gives them. `None` where
    /// an older client wrote no such field.
    pub game_type: Option<String>,
    pub match_group: Option<String>,
}

#[derive(Debug, Clone)]
pub struct LiveMatchPlayer {
    pub name: String,
    pub ship_id: GameParamId,
    pub relation: Relation,
}

/// How a roster entry is coloured: by relation, with the two stronger
/// classifications layered over it by the caller. The colours themselves
/// belong to the UI theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayerTint {
    SelfPlayer,
    Ally,
    Enemy,
    DivisionMate,
    Abuser,
}

impl PlayerTint {
    /// Classifies by relation alone (self/ally/enemy). Division-mate and
    /// abuser overrides are layered on top by the caller, since those are
    /// stronger classifications than plain relation.
    pub fn from_relation(relation: Relation) -> Self {
        if relation.is_self() {
            Self::SelfPlayer
        } else if relation.is_ally() {
            Self::Ally
        } else {
            Self::Enemy
        }
    }

    /// Applies the abuser override on top of this (row) tint: abuser beats
    /// everything else, including DivisionMate. This is the role the player's
    /// name renders with; the row's other colours (stats, icon) use the tint
    /// as-is, without this override.
    pub fn with_abuser_override(self, is_abuser: bool) -> Self {
        if is_abuser { Self::Abuser } else { self }
    }
}

/// One rendered roster entry: the live player joined to game data and to
/// tracked history.
#[derive(Debug, Clone)]
pub struct LiveRosterRow {
    pub name: String,
    pub tint: PlayerTint,
    pub species: Option<Species>,
    /// Localized ship name. `None` until the roster's build is loaded.
    pub ship_name: Option<String>,
    /// Localized ship class name, shown when hovering the class icon.
    pub species_text: Option<String>,
    /// Tracked account this entry joined to. `tempArenaInfo` carries no account
    /// id, so the join is by name and misses across a rename.
    pub tracked: Option<AccountId>,
    /// Account id joined from the live-match identity scan, by name. `None`
    /// until a scan lands, or if the scan never named this player.
    pub account_id: Option<AccountId>,
    pub region: Option<Region>,
    /// Clan tag joined from the identity scan. `tempArenaInfo` carries no clan
    /// info at all, so this is `None` until the scan lands, same as
    /// `account_id`, and stays `None` for a player with no clan.
    pub clan: Option<String>,
    /// The clan's colour, `None` when the scan carried none or has not
    /// landed. Resolved against the row's relation tint at render time.
    pub clan_color: Option<ClanColor>,
}

impl LiveRosterRow {
    /// The account this row's earlier Twitch chat matches are read under: the
    /// scan's, else the tracker's join by name. `None` for the recording
    /// player, whom their own chat names, and for a row with no real account.
    /// A bot never has one: the scan skips bots and the name join skips
    /// account 0.
    pub fn twitch_account(&self) -> Option<AccountId> {
        if self.tint == PlayerTint::SelfPlayer {
            return None;
        }

        self.account_id.or(self.tracked).filter(|account| account.raw() != 0)
    }

    /// The account this battle's Twitch chat matches are written under: the
    /// scan's alone. The name join can name another account that once used
    /// the name, and a write under it would stay wrong.
    pub fn twitch_record_account(&self) -> Option<AccountId> {
        if self.tint == PlayerTint::SelfPlayer {
            return None;
        }

        self.account_id.filter(|account| account.raw() != 0)
    }
}

impl LiveMatch {
    /// The roster `meta` describes.
    ///
    /// `None` when the header carries no date the game's format reads, which
    /// a file the game is still flushing can be; the caller retries rather
    /// than showing a battle that started at an invented time.
    pub fn from_meta(meta: &ReplayMeta) -> Option<Self> {
        let version = Version::from_client_exe(&meta.clientVersionFromExe);
        let build = Version::try_from_client_exe(&meta.clientVersionFromExe).and_then(|v| v.build_number());
        let players = meta
            .vehicles
            .iter()
            .map(|vehicle| LiveMatchPlayer {
                name: vehicle.name.clone(),
                ship_id: vehicle.shipId,
                relation: Relation::new(vehicle.relation),
            })
            .collect();

        // An absent field reads as an unknown one, as the battle report reads it.
        let battle_type = BattleType::from_value(meta.gameType.as_deref().unwrap_or(""), version);
        let rating_scope = RatingScope::of_battle(&battle_type, meta.matchGroup.as_deref().unwrap_or(""));

        Some(Self {
            started_at: try_replay_timestamp(meta)?,
            build,
            players,
            rating_scope,
            map_name: meta.mapName.clone(),
            scenario: meta.scenario.clone(),
            game_type: meta.gameType.clone(),
            match_group: meta.matchGroup.clone(),
        })
    }
}

/// The identity of one live-match player, read off `onArenaStateReceived`.
/// `tempArenaInfo` carries neither field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiveIdentity {
    pub account_id: AccountId,
    /// `None` where the replay's realm is one the stats service does not
    /// cover, which is distinct from a realm that was never recorded.
    pub region: Option<Region>,
    /// `None` for a player with no clan. `tempArenaInfo` carries no clan
    /// field at all, so this only ever comes from the packet scan.
    pub clan: Option<String>,
    /// The clan colour the server sent, packed `0xRRGGBB`. `None` for a
    /// player with no clan and for a replay predating clan colours; the
    /// wire carries both as zero, which is not a colour.
    pub clan_color: Option<ClanColor>,
}

/// A clan's server-sent colour, packed `0xRRGGBB`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClanColor(pub u32);

impl ClanColor {
    /// The colour a raw server value names, if it names one. Zero is how the
    /// wire spells "none", not black.
    pub fn from_raw(raw: i64) -> Option<Self> {
        (raw != 0).then_some(Self((raw & 0xFF_FF_FF) as u32))
    }

    pub fn red(self) -> u8 {
        (self.0 >> 16) as u8
    }

    pub fn green(self) -> u8 {
        (self.0 >> 8) as u8
    }

    pub fn blue(self) -> u8 {
        self.0 as u8
    }
}

/// Every identity one `onArenaStateReceived` packet carried, keyed by
/// lower-cased name. Names are unique within a match, so the join onto the
/// `tempArenaInfo` roster is exact.
#[derive(Debug, Clone)]
pub struct LiveIdentities {
    pub by_name: HashMap<String, LiveIdentity>,
}

impl LiveIdentities {
    pub fn from_player_states(players: &[PlayerStateData]) -> Self {
        let by_name = players
            .iter()
            .filter(|player| !player.is_bot())
            .map(|player| {
                let region = player.realm().and_then(Region::from_realm);
                let clan = (!player.clan().is_empty()).then(|| player.clan().to_string());
                let identity = LiveIdentity {
                    account_id: player.db_id(),
                    region,
                    clan,
                    clan_color: ClanColor::from_raw(player.clan_color()),
                };
                (player.username().to_ascii_lowercase(), identity)
            })
            .collect();

        Self { by_name }
    }
}

/// The tracked-player lookup a roster is joined against.
///
/// `players` is how many accounts went into it, which is not `by_name.len()`:
/// an account known under several names contributes several entries, and the
/// consumers check staleness against their own player count.
pub struct TrackedIndex {
    pub by_name: HashMap<String, AccountId>,
    pub players: usize,
}

/// Tracked players keyed by lower-cased name.
///
/// `aliases` are every name an account has been seen under and `current` the
/// name it goes by now; a current name beats another account's stale alias,
/// which is why the two arrive separately rather than as one list.
pub fn build_name_index<'a>(
    players: usize,
    aliases: impl Iterator<Item = (AccountId, &'a str)>,
    current: impl Iterator<Item = (AccountId, &'a str)>,
) -> TrackedIndex {
    let mut by_name = HashMap::new();

    for (id, alias) in aliases.filter(|(_, alias)| !alias.is_empty()) {
        by_name.entry(alias.to_ascii_lowercase()).or_insert(id);
    }
    for (id, name) in current.filter(|(_, name)| !name.is_empty()) {
        by_name.insert(name.to_ascii_lowercase(), id);
    }

    TrackedIndex { by_name, players }
}

/// Which scope a roster row's figures come from.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum WinRateMode {
    /// The player's whole account.
    #[default]
    Overall,
    /// Only the ship they are in this battle.
    Ship,
}

impl WinRateMode {
    pub const ALL: [WinRateMode; 2] = [Self::Overall, Self::Ship];

    /// The translation key the scope selector reads from.
    pub fn label_key(self) -> &'static str {
        match self {
            Self::Overall => "ui-player_tracker-win_rate_overall",
            Self::Ship => "ui-player_tracker-win_rate_ship",
        }
    }
}

/// How much of each player a roster row shows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum CurrentMatchViewMode {
    /// One scope's figures, the one the mode selector names.
    Compact,
    /// Both scopes at once.
    #[default]
    Detailed,
}

impl CurrentMatchViewMode {
    pub const ALL: [CurrentMatchViewMode; 2] = [Self::Compact, Self::Detailed];

    /// The translation key the density selector reads from.
    pub fn label_key(self) -> &'static str {
        match self {
            Self::Compact => "ui-player_tracker-view_compact",
            Self::Detailed => "ui-player_tracker-view_detailed",
        }
    }
}

/// Which scopes a row draws, given the view mode and the selected scope.
pub fn visible_stat_modes(view_mode: CurrentMatchViewMode, selected: WinRateMode) -> Vec<WinRateMode> {
    match view_mode {
        CurrentMatchViewMode::Compact => vec![selected],
        CurrentMatchViewMode::Detailed => vec![WinRateMode::Overall, WinRateMode::Ship],
    }
}

/// What one row shows, once the mode has chosen between the account and ship
/// scopes. Every figure here belongs to the chosen scope, so a row can never
/// pair one scope's number with another's. The band follows the rate that is
/// actually shown, so the row colour and the number cannot disagree either.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct RowStats {
    pub win_rate: Option<f64>,
    pub battles: Option<i64>,
    pub avg_damage: Option<i64>,
    /// The player's career rating. `None` when the service has none, and in
    /// a match no rating applies to.
    pub pr: Option<f64>,
    pub band: Option<PersonalRatingCategory>,
}

/// One player's figures in `mode`'s scope, in a match of `rating_scope`.
pub fn row_stats(stats: Option<&PlayerStatsOut>, mode: WinRateMode, rating_scope: RatingScope) -> RowStats {
    let stats = scope_figures(stats, mode);

    RowStats { pr: stats.pr.filter(|_| rating_scope.is_rated()), ..stats }
}

/// The statistics a roster in a match of `rating_scope` shows that are not the
/// match's own, for the view to name. `None` where they are its own.
///
/// Every lookup asks for the same statistics whatever the match, so outside
/// the battle type they belong to they are another type's figures.
pub fn borrowed_stats(rating_scope: RatingScope) -> Option<StatsMode> {
    (!LOOKUP_MODE.is_of(rating_scope)).then_some(LOOKUP_MODE)
}

/// One player's figures in `mode`'s scope, whatever the match.
fn scope_figures(stats: Option<&PlayerStatsOut>, mode: WinRateMode) -> RowStats {
    let Some(stats) = stats else {
        return RowStats::default();
    };
    let (win_rate, battles, avg_damage, pr) = match mode {
        WinRateMode::Overall => (stats.overall_win_rate, stats.battles, stats.overall_avg_damage, stats.pr),
        WinRateMode::Ship => (stats.ship_win_rate, stats.ship_battles, stats.ship_avg_damage, stats.ship_pr),
    };

    RowStats { win_rate, battles, avg_damage, pr, band: win_rate.map(PersonalRatingCategory::from_win_rate) }
}

/// What a win-rate cell says when the pointer rests on it: both scopes, with
/// the battles each rate is over and the damage that goes with it.
///
/// One cell shows one scope, so without this a reader comparing a player's
/// overall rate against their rate in the ship they are in has to switch the
/// whole roster between scopes to see the other number.
///
/// `None` when the service gave neither scope, which is the case a cell already
/// says nothing in.
pub fn win_rate_hover(stats: Option<&PlayerStatsOut>, locale: Option<&str>) -> Option<String> {
    let stats = stats?;
    let scopes = [
        (WinRateMode::Overall, stats.overall_win_rate, stats.battles, stats.overall_avg_damage),
        (WinRateMode::Ship, stats.ship_win_rate, stats.ship_battles, stats.ship_avg_damage),
    ];

    let lines: Vec<String> = scopes
        .into_iter()
        .filter_map(|(mode, rate, battles, damage)| {
            let (rate, battles) = (rate?, battles?);
            let label = wt_translations::t!(mode.label_key()).into_owned();
            let rate = format!("{rate:.1}%");
            // `count` picks the plural form; `battles` is the same figure with digit grouping.
            let shown = crate::formatting::separate_number(battles, locale);
            let line = match damage {
                Some(damage) => wt_translations::t!(
                    "ui-player_tracker-win_rate_hover_line_damage",
                    label = label,
                    rate = rate,
                    count = battles,
                    battles = shown,
                    damage = crate::formatting::separate_number(damage, locale)
                ),
                None => wt_translations::t!(
                    "ui-player_tracker-win_rate_hover_line",
                    label = label,
                    rate = rate,
                    count = battles,
                    battles = shown
                ),
            };
            Some(line.into_owned())
        })
        .collect();

    (!lines.is_empty()).then(|| lines.join("\n"))
}

/// One team's average win rate, over the rows that have one.
///
/// A row with no rate is skipped rather than counted as zero, and the answer
/// is `None` when nobody on the team has one: the same "absent, not zero"
/// rule the row cells follow.
pub fn team_average_win_rate(
    rows: &[LiveRosterRow],
    stats: &HashMap<AccountId, PlayerStatsOut>,
    mode: WinRateMode,
) -> Option<f64> {
    average(
        rows.iter()
            .filter_map(|row| row.account_id.and_then(|id| stats.get(&id)))
            .filter_map(|entry| scope_figures(Some(entry), mode).win_rate),
    )
}

/// One team's average personal rating, on the same rule. `None` in a match
/// no rating applies to.
pub fn team_average_personal_rating(
    rows: &[LiveRosterRow],
    stats: &HashMap<AccountId, PlayerStatsOut>,
    mode: WinRateMode,
    rating_scope: RatingScope,
) -> Option<f64> {
    average(
        rows.iter()
            .filter_map(|row| row.account_id.and_then(|id| stats.get(&id)))
            .filter_map(|entry| row_stats(Some(entry), mode, rating_scope).pr),
    )
}

fn average(values: impl Iterator<Item = f64>) -> Option<f64> {
    let values: Vec<f64> = values.collect();
    if values.is_empty() {
        return None;
    }
    Some(values.iter().sum::<f64>() / values.len() as f64)
}

/// Orders one team the way the replay inspector orders players: ship class
/// ascending. The inspector tie-breaks on account id, which the live roster
/// does not carry, so ship name then player name stand in. Entries whose ship
/// could not be resolved sort last so an unloaded build does not scatter them
/// through the list.
pub fn order_roster(rows: &mut [LiveRosterRow]) {
    rows.sort_by(|a, b| {
        a.species
            .is_none()
            .cmp(&b.species.is_none())
            .then_with(|| a.species.cmp(&b.species))
            .then_with(|| a.ship_name.cmp(&b.ship_name))
            .then_with(|| a.name.cmp(&b.name))
    });
}

/// A `LiveMatch` resolved against game data and tracked history, split by team.
#[derive(Debug, Clone)]
pub struct ResolvedRoster {
    pub started_at: Timestamp,
    /// Whether game data for the roster's build was loaded when this was built.
    /// Drives a retry, so the roster fills in once a lazy build load completes.
    pub ships_resolved: bool,
    /// Tracked-player count the name join was built against, so the join is
    /// rebuilt after new replays are indexed. Counts players, not names: one
    /// account can be known under several, and the consumers compare this
    /// against how many players they hold.
    pub tracked_count: usize,
    /// Identity count the name join was built against, so the join is rebuilt
    /// once the scan lands.
    pub identity_count: usize,
    pub friendly: Vec<LiveRosterRow>,
    pub enemy: Vec<LiveRosterRow>,
    /// Whether a rating applies to the match, which decides whether the
    /// roster's ratings are shown.
    pub rating_scope: RatingScope,
}

impl ResolvedRoster {
    /// The accounts whose earlier Twitch chat matches the roster shows, sorted
    /// and distinct.
    pub fn twitch_accounts(&self) -> Vec<AccountId> {
        let mut accounts: Vec<AccountId> =
            self.friendly.iter().chain(&self.enemy).filter_map(LiveRosterRow::twitch_account).collect();
        accounts.sort_unstable_by_key(|account| account.raw());
        accounts.dedup();
        accounts
    }

    /// This battle's chat matches, `candidates` keyed by name, by scanned
    /// account. A row the scan has not named is left out.
    pub fn twitch_detections(&self, candidates: &HashMap<String, Vec<SniperCandidate>>) -> Vec<TwitchDetection> {
        self.friendly
            .iter()
            .chain(&self.enemy)
            .filter_map(|row| Some((row.twitch_record_account()?, candidates.get(&row.name)?)))
            .flat_map(|(account_id, found)| {
                found.iter().map(move |candidate| TwitchDetection {
                    account_id,
                    login: TwitchLogin(candidate.login.clone()),
                    battle_at: self.started_at,
                })
            })
            .collect()
    }
}

/// Joins the live roster to game data, tracked history and the identity scan.
///
/// `name_index` is the tracked-player lookup [`build_name_index`] produces;
/// taking the index rather than the tracker keeps this free of whatever shape
/// the UI stores its tracked players in.
pub fn resolve_roster(
    live: &LiveMatch,
    tracked: &TrackedIndex,
    identities: Option<&LiveIdentities>,
    metadata: Option<&GameMetadataProvider>,
) -> ResolvedRoster {
    let name_index = &tracked.by_name;
    let mut friendly = Vec::new();
    let mut enemy = Vec::new();

    for player in &live.players {
        let param = metadata.and_then(|provider| GameParamProvider::game_param_by_id(provider, player.ship_id));
        let species = param.as_ref().and_then(|p| p.species()).and_then(|r| r.known().cloned());
        let ship_name = match (metadata, param.as_ref()) {
            (Some(provider), Some(param)) => provider.localized_name_from_param(param),
            _ => None,
        };
        let species_text = match (metadata, species.as_ref()) {
            // A missing class translation degrades to the raw class name, which
            // is the true species rather than a stand-in for an unknown one.
            (Some(provider), Some(species)) => provider
                .localized_name_from_id(&TranslationKey::new(species.translation_id()))
                .or_else(|| Some(species.name().to_string())),
            _ => None,
        };

        let identity = identities.and_then(|ids| ids.by_name.get(&player.name.to_ascii_lowercase()));

        let row = LiveRosterRow {
            tint: PlayerTint::from_relation(player.relation),
            species,
            ship_name,
            species_text,
            tracked: name_index.get(&player.name.to_ascii_lowercase()).copied(),
            account_id: identity.map(|identity| identity.account_id),
            region: identity.and_then(|identity| identity.region),
            clan: identity.and_then(|identity| identity.clan.clone()),
            clan_color: identity.and_then(|identity| identity.clan_color),
            name: player.name.clone(),
        };

        if player.relation.is_enemy() { enemy.push(row) } else { friendly.push(row) }
    }

    order_roster(&mut friendly);
    order_roster(&mut enemy);

    ResolvedRoster {
        started_at: live.started_at,
        ships_resolved: metadata.is_some(),
        tracked_count: tracked.players,
        identity_count: identities.map_or(0, |ids| ids.by_name.len()),
        friendly,
        enemy,
        rating_scope: live.rating_scope,
    }
}

/// Holds the current match's stats lookup until the Current Match view is on
/// screen.
///
/// The lookup is a request to an outside service, so it is sent only while
/// the view that shows its answer is displayed. A lookup readied while the
/// view is hidden waits here, and a newer one replaces it: showing the view
/// sends at most one lookup, for the latest match.
#[derive(Debug)]
pub struct StatsLookupGate<L> {
    shown: bool,
    held: Option<L>,
}

impl<L> Default for StatsLookupGate<L> {
    fn default() -> Self {
        Self { shown: false, held: None }
    }
}

impl<L> StatsLookupGate<L> {
    /// Records whether the view is displayed. Returns the held lookup, for
    /// the caller to send, when the view is displayed and one is waiting.
    pub fn set_shown(&mut self, shown: bool) -> Option<L> {
        self.shown = shown;
        if shown { self.held.take() } else { None }
    }

    /// Offers the current match's lookup. Returned, for the caller to send
    /// now, while the view is displayed; held otherwise.
    pub fn offer(&mut self, lookup: L) -> Option<L> {
        if self.shown {
            self.held = None;
            Some(lookup)
        } else {
            self.held = Some(lookup);
            None
        }
    }

    /// Drops the held lookup, whose match has ended or been replaced.
    pub fn clear(&mut self) {
        self.held = None;
    }

    pub fn is_holding(&self) -> bool {
        self.held.is_some()
    }
}

/// Where the stats lookup for the battle in progress has got to.
///
/// The service's budget is small, so each battle is asked about once and the
/// answer held for its duration; a failure is reported rather than retried.
#[derive(Debug, Clone, Default)]
pub enum StatsState {
    /// No battle, or one whose roster has not been read yet.
    #[default]
    Idle,
    /// Waiting for the game to flush the packet that names the roster.
    Scanning,
    /// The roster is read; the lookup waits for the Current Match section to
    /// be shown.
    Held,
    Fetching,
    Ready(HashMap<AccountId, PlayerStatsOut>),
    /// Why there are no figures, in the words the roster shows.
    Failed(String),
}

impl StatsState {
    /// The service's answer keyed by account, which is how a row looks its
    /// own statistics up.
    pub fn ready(players: Vec<PlayerStatsOut>) -> Self {
        Self::Ready(players.into_iter().map(|player| (player.account_id, player)).collect())
    }

    pub fn players(&self) -> Option<&HashMap<AccountId, PlayerStatsOut>> {
        match self {
            Self::Ready(players) => Some(players),
            Self::Idle | Self::Scanning | Self::Held | Self::Fetching | Self::Failed(_) => None,
        }
    }
}

/// One finished replay the debug picker offers to treat as the current match.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DebugReplayChoice {
    pub path: PathBuf,
    /// The recorded time, map and scenario, as the picker lists them.
    pub label: String,
}

/// `replays` as the debug picker lists them: newest first by the time each header records, then
/// by label. The header time is `dd.mm.yyyy HH:MM:SS`, which does not order as text. A replay
/// whose time does not parse is listed last rather than dropped, since it can still be loaded.
pub fn debug_replay_choices<'a>(
    replays: impl IntoIterator<Item = (&'a Path, &'a ListedReplay)>,
) -> Vec<DebugReplayChoice> {
    const REPLAY_DATE_FORMAT: &str = "%d.%m.%Y %H:%M:%S";

    let mut dated: Vec<(Option<DateTime>, DebugReplayChoice)> = replays
        .into_iter()
        .map(|(path, listed)| {
            let recorded = DateTime::strptime(REPLAY_DATE_FORMAT, &listed.date_time).ok();
            let label = format!("{} - {} - {}", listed.date_time, listed.map_name, listed.scenario);
            (recorded, DebugReplayChoice { path: path.to_path_buf(), label })
        })
        .collect();
    dated.sort_by(|(a_recorded, a), (b_recorded, b)| {
        let by_time = match (a_recorded, b_recorded) {
            (Some(a_recorded), Some(b_recorded)) => b_recorded.cmp(a_recorded),
            (Some(_), None) => Ordering::Less,
            (None, Some(_)) => Ordering::Greater,
            (None, None) => Ordering::Equal,
        };
        by_time.then_with(|| a.label.cmp(&b.label))
    });

    dated.into_iter().map(|(_, choice)| choice).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    /// Minimal `tempArenaInfo` payload. Every key without `#[serde(default)]`
    /// on `ReplayMeta` must be present, which is why `gameLogic` and `logic`
    /// appear as explicit nulls.
    fn meta_json(client_version: &str, vehicles: &str) -> String {
        format!(
            r#"{{
                "gameMode": 7,
                "clientVersionFromExe": "{client_version}",
                "mapDisplayName": "ocean",
                "mapId": 1,
                "clientVersionFromXml": "{client_version}",
                "duration": 1200,
                "gameLogic": null,
                "name": "12x12",
                "scenario": "Domination",
                "playerID": 0,
                "vehicles": [{vehicles}],
                "playersPerTeam": 12,
                "dateTime": "28.12.2023 00:52:26",
                "mapName": "spaces/00_CO_ocean",
                "playerName": "Me",
                "scenarioConfigId": 1,
                "teamsCount": 2,
                "logic": null,
                "playerVehicle": "PFSD110-Kleber"
            }}"#
        )
    }

    fn vehicle(name: &str, ship_id: u64, relation: u32) -> String {
        format!(r#"{{"shipId": {ship_id}, "relation": {relation}, "id": 1, "name": "{name}"}}"#)
    }

    fn row(name: &str, species: Option<Species>, ship_name: Option<&str>) -> LiveRosterRow {
        LiveRosterRow {
            name: name.to_string(),
            tint: PlayerTint::Enemy,
            species,
            ship_name: ship_name.map(str::to_string),
            species_text: None,
            tracked: None,
            account_id: None,
            region: None,
            clan: None,
            clan_color: None,
        }
    }

    /// One tracked player's names, in the shape the index takes.
    struct Names {
        id: AccountId,
        current: String,
        aliases: HashSet<String>,
    }

    fn tracked(id: i64, last_name: &str, aliases: &[&str]) -> Names {
        Names {
            id: AccountId(id),
            current: last_name.to_string(),
            aliases: aliases.iter().map(|alias| alias.to_string()).collect(),
        }
    }

    fn index(players: &[Names]) -> TrackedIndex {
        build_name_index(
            players.len(),
            players.iter().flat_map(|player| player.aliases.iter().map(|alias| (player.id, alias.as_str()))),
            players.iter().map(|player| (player.id, player.current.as_str())),
        )
    }

    #[test]
    fn from_meta_captures_ships_relations_and_build() {
        let json = meta_json("13, 11, 0, 12668706", &format!("{},{}", vehicle("Ally", 100, 1), vehicle("Foe", 200, 2)));
        let meta: ReplayMeta = serde_json::from_str(&json).expect("meta parses");

        let live = LiveMatch::from_meta(&meta).expect("the fixture carries a date");

        assert_eq!(live.build, Some(12668706));
        assert_eq!(live.players.len(), 2);
        assert_eq!(live.players[0].name, "Ally");
        assert_eq!(live.players[0].ship_id, GameParamId::from(100u64));
        assert!(live.players[0].relation.is_ally());
        assert!(live.players[1].relation.is_enemy());
    }

    #[test]
    fn from_meta_without_a_build_number_reports_none() {
        let json = meta_json("0, 0, 0, 0", &vehicle("Ally", 100, 1));
        let meta: ReplayMeta = serde_json::from_str(&json).expect("meta parses");

        assert_eq!(LiveMatch::from_meta(&meta).expect("the fixture carries a date").build, None);
    }

    /// A match's type decides whether the roster shows ratings: the players'
    /// career figures, gated by the match they are in now.
    #[test]
    fn only_a_random_or_ranked_match_shows_the_rosters_ratings() {
        let json = meta_json("13, 11, 0, 12668706", &vehicle("Ally", 100, 1));
        let stats = PlayerStatsOut {
            account_id: AccountId(7),
            region: "eu".to_string(),
            ship_id: GameParamId::from(100u64),
            status: crate::match_stats::PlayerStatsStatus::Ok,
            battles: Some(9000),
            overall_win_rate: Some(55.0),
            overall_avg_damage: Some(96_047),
            ship_win_rate: Some(60.0),
            ship_battles: Some(120),
            ship_avg_damage: Some(83_266),
            ship_pr: Some(2834.0),
            pr: Some(1800.0),
        };
        let shown = |game_type: Option<&str>, match_group: Option<&str>| {
            let mut meta: ReplayMeta = serde_json::from_str(&json).expect("meta parses");
            meta.gameType = game_type.map(str::to_string);
            meta.matchGroup = match_group.map(str::to_string);
            let live = LiveMatch::from_meta(&meta).expect("the fixture carries a date");
            let mut resolved = resolve_roster(&live, &TrackedIndex { by_name: HashMap::new(), players: 0 }, None, None);
            resolved.friendly[0].account_id = Some(stats.account_id);
            let by_account = HashMap::from([(stats.account_id, stats.clone())]);
            let row = row_stats(Some(&stats), WinRateMode::Overall, resolved.rating_scope);
            let average = team_average_personal_rating(
                &resolved.friendly,
                &by_account,
                WinRateMode::Overall,
                resolved.rating_scope,
            );
            (resolved.rating_scope, row.pr, average, row.win_rate)
        };

        let random = RatingScope::Rated(wowsunpack::rating_scope::RatedBattle::Random);
        let ranked = RatingScope::Rated(wowsunpack::rating_scope::RatedBattle::Ranked);
        assert_eq!(shown(Some("RandomBattle"), Some("pvp")), (random, Some(1800.0), Some(1800.0), Some(55.0)));
        assert_eq!(shown(Some("RankedBattle"), Some("ranked")), (ranked, Some(1800.0), Some(1800.0), Some(55.0)));
        assert_eq!(shown(None, Some("pvp")), (random, Some(1800.0), Some(1800.0), Some(55.0)));
        assert_eq!(
            shown(Some("CooperativeBattle"), Some("cooperative")),
            (RatingScope::Unrated, None, None, Some(55.0)),
            "a co-op match hides the ratings and keeps the rest"
        );
        assert_eq!(shown(None, None), (RatingScope::Unrated, None, None, Some(55.0)));
    }

    /// Every battle is shown its players' Random statistics, and any battle
    /// but a Random one names them as such: co-op, operations, clan battles
    /// and events have none of their own, and Ranked keeps the figures it has
    /// always shown.
    #[test]
    fn a_battle_other_than_random_shows_random_statistics_by_name() {
        let json = meta_json("13, 11, 0, 12668706", &vehicle("Ally", 100, 1));
        let borrowed = |game_type: &str, match_group: &str| {
            let mut meta: ReplayMeta = serde_json::from_str(&json).expect("meta parses");
            meta.gameType = Some(game_type.to_string());
            meta.matchGroup = Some(match_group.to_string());
            borrowed_stats(LiveMatch::from_meta(&meta).expect("the fixture carries a date").rating_scope)
        };

        assert_eq!(LOOKUP_MODE, StatsMode::Random, "every lookup asks for Random statistics");
        assert_eq!(borrowed("RandomBattle", "pvp"), None, "a Random battle's figures are its own");
        for (game_type, match_group) in [
            ("CooperativeBattle", "cooperative"),
            ("PVEBattle", "pve"),
            ("ClanBattle", "clan"),
            ("EventBattle", "event"),
            ("BrawlBattle", "brawl"),
            ("TrainingBattle", "training"),
            ("RankedBattle", "ranked"),
        ] {
            assert_eq!(borrowed(game_type, match_group), Some(StatsMode::Random), "{game_type} names them");
        }
    }

    #[test]
    fn name_index_matches_current_name_and_aliases_case_insensitively() {
        let index = index(&[tracked(1, "Harvey635", &["fordy890"])]);

        assert_eq!(index.by_name.get("harvey635"), Some(&AccountId(1)));
        assert_eq!(index.by_name.get("fordy890"), Some(&AccountId(1)));
        assert_eq!(index.by_name.get("nobody"), None);
    }

    #[test]
    fn name_index_prefers_a_current_name_over_another_accounts_alias() {
        let index = index(&[tracked(1, "Shared", &[]), tracked(2, "Other", &["Shared"])]);

        assert_eq!(index.by_name.get("shared"), Some(&AccountId(1)));
    }

    #[test]
    fn name_index_skips_empty_names() {
        assert!(index(&[tracked(1, "", &[""])]).by_name.is_empty());
    }

    /// A header the game has not finished writing can carry a date that is
    /// not yet the game's format; that is a retry, not a battle at an
    /// invented time.
    #[test]
    fn a_header_with_an_unreadable_date_is_not_a_roster() {
        let json = meta_json("13, 11, 0, 12668706", &vehicle("Ally", 100, 1)).replace("28.12.2023 00:52:26", "");
        let meta: ReplayMeta = serde_json::from_str(&json).expect("meta parses");

        assert!(LiveMatch::from_meta(&meta).is_none());
    }

    #[test]
    fn order_roster_sorts_by_species_then_ship_then_player() {
        let mut rows = vec![
            row("Zoe", Some(Species::Destroyer), Some("Shimakaze")),
            row("Amy", Some(Species::AirCarrier), Some("Hakuryu")),
            row("Bob", Some(Species::Destroyer), Some("Halland")),
            row("Al", Some(Species::Destroyer), Some("Halland")),
        ];

        order_roster(&mut rows);

        let order: Vec<&str> = rows.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(order, ["Amy", "Al", "Bob", "Zoe"]);
    }

    #[test]
    fn order_roster_puts_unresolved_ships_last() {
        let mut rows = vec![row("Unknown", None, None), row("Known", Some(Species::Battleship), Some("Yamato"))];

        order_roster(&mut rows);

        assert_eq!(rows[0].name, "Known");
        assert_eq!(rows[1].name, "Unknown");
    }

    #[test]
    fn resolve_roster_splits_teams_and_keeps_self_with_allies() {
        let json = meta_json(
            "13, 11, 0, 12668706",
            &format!("{},{},{}", vehicle("Me", 100, 0), vehicle("Ally", 101, 1), vehicle("Foe", 200, 2)),
        );
        let meta: ReplayMeta = serde_json::from_str(&json).expect("meta parses");
        let live = LiveMatch::from_meta(&meta).expect("the fixture carries a date");

        let resolved = resolve_roster(&live, &TrackedIndex { by_name: HashMap::new(), players: 0 }, None, None);

        let friendly: Vec<&str> = resolved.friendly.iter().map(|r| r.name.as_str()).collect();
        let enemy: Vec<&str> = resolved.enemy.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(friendly.len(), 2);
        assert!(friendly.contains(&"Me"));
        assert!(friendly.contains(&"Ally"));
        assert_eq!(enemy, ["Foe"]);
    }

    #[test]
    fn resolve_roster_marks_ships_unresolved_without_game_data() {
        let json = meta_json("13, 11, 0, 12668706", &vehicle("Ally", 100, 1));
        let meta: ReplayMeta = serde_json::from_str(&json).expect("meta parses");
        let live = LiveMatch::from_meta(&meta).expect("the fixture carries a date");

        let resolved = resolve_roster(&live, &TrackedIndex { by_name: HashMap::new(), players: 0 }, None, None);

        assert!(!resolved.ships_resolved);
        assert_eq!(resolved.friendly[0].ship_name, None);
        assert_eq!(resolved.friendly[0].species, None);
    }

    #[test]
    fn resolve_roster_joins_tracked_players_by_name() {
        let json = meta_json(
            "13, 11, 0, 12668706",
            &format!("{},{}", vehicle("Harvey635", 100, 2), vehicle("Stranger", 101, 2)),
        );
        let meta: ReplayMeta = serde_json::from_str(&json).expect("meta parses");
        let live = LiveMatch::from_meta(&meta).expect("the fixture carries a date");

        let index = index(&[tracked(42, "Harvey635", &[])]);

        let resolved = resolve_roster(&live, &index, None, None);

        let harvey = resolved.enemy.iter().find(|r| r.name == "Harvey635").expect("roster keeps the tracked player");
        let stranger = resolved.enemy.iter().find(|r| r.name == "Stranger").expect("roster keeps the unknown player");
        assert_eq!(harvey.tracked, Some(AccountId(42)));
        assert_eq!(stranger.tracked, None);
        assert_eq!(resolved.tracked_count, 1);
    }

    /// A minimal `PlayerStateData` fixture. Its fields are crate-private to the
    /// parser, so it is built the same way `player_tracker::tests` does: through
    /// `Deserialize`, with every key `PlayerStateData` requires present.
    fn player_state(username: &str, db_id: i64, clan: &str, clan_color: i64, is_bot: bool) -> PlayerStateData {
        serde_json::from_value(serde_json::json!({
            "username": username,
            "clan": clan,
            "clan_id": if clan.is_empty() { None } else { Some(7) },
            "clan_color": clan_color,
            "db_id": db_id,
            "realm": "na",
            "player_id": 0,
            "entity_id": 0,
            "team_id": 0,
            "max_health": 40_000,
            "is_abuser": false,
            "is_hidden": false,
            "is_bot": is_bot,
            "human_properties": {
                "avatar_id": 0,
                "prebattle_id": 0,
                "is_client_loaded": true,
                "is_connected": true,
            },
        }))
        .expect("the fixture matches PlayerStateData's shape")
    }

    #[test]
    fn from_player_states_carries_the_clan_tag_and_colour() {
        let identities =
            LiveIdentities::from_player_states(&[player_state("Harvey635", 42, "RAIN", 0x00_ff_00, false)]);

        let identity = identities.by_name.get("harvey635").expect("the player is indexed by lower-cased name");
        assert_eq!(identity.account_id, AccountId(42));
        assert_eq!(identity.clan, Some("RAIN".to_string()));
        assert_eq!(identity.clan_color, Some(ClanColor(0x00_ff_00)));
    }

    #[test]
    fn from_player_states_leaves_a_clanless_player_with_no_tag() {
        let identities = LiveIdentities::from_player_states(&[player_state("Stranger", 43, "", 0, false)]);

        let identity = identities.by_name.get("stranger").expect("the player is indexed");
        assert_eq!(identity.clan, None);
    }

    #[test]
    fn from_player_states_skips_bots() {
        let identities = LiveIdentities::from_player_states(&[player_state("Bot", 0, "", 0, true)]);

        assert!(identities.by_name.is_empty());
    }

    #[test]
    fn identities_key_on_a_lower_cased_name() {
        let identities = LiveIdentities {
            by_name: HashMap::from([(
                "harvey635".to_string(),
                LiveIdentity {
                    account_id: AccountId(42),
                    region: Some(Region::Na),
                    clan: Some("RAIN".to_string()),
                    clan_color: Some(ClanColor(0x00_ff_00)),
                },
            )]),
        };
        let json = meta_json("13, 11, 0, 12668706", &vehicle("Harvey635", 100, 2));
        let meta: ReplayMeta = serde_json::from_str(&json).expect("meta parses");
        let live = LiveMatch::from_meta(&meta).expect("the fixture carries a date");

        let resolved =
            resolve_roster(&live, &TrackedIndex { by_name: HashMap::new(), players: 0 }, Some(&identities), None);

        assert_eq!(resolved.enemy[0].account_id, Some(AccountId(42)));
        assert_eq!(resolved.enemy[0].region, Some(Region::Na));
        assert_eq!(resolved.enemy[0].clan, Some("RAIN".to_string()));
        assert_eq!(resolved.enemy[0].clan_color, Some(ClanColor(0x00_ff_00)));
        assert_eq!(resolved.identity_count, 1);
    }

    #[test]
    fn a_roster_without_identities_keeps_todays_behaviour() {
        let json = meta_json("13, 11, 0, 12668706", &vehicle("Harvey635", 100, 2));
        let meta: ReplayMeta = serde_json::from_str(&json).expect("meta parses");
        let live = LiveMatch::from_meta(&meta).expect("the fixture carries a date");

        let resolved = resolve_roster(&live, &TrackedIndex { by_name: HashMap::new(), players: 0 }, None, None);

        assert_eq!(resolved.enemy[0].account_id, None);
        assert_eq!(resolved.enemy[0].region, None);
        assert_eq!(resolved.enemy[0].clan, None, "a roster without identities carries no clan tags either");
        assert_eq!(resolved.identity_count, 0);
    }

    #[test]
    fn a_player_the_scan_missed_gets_no_identity() {
        let identities = LiveIdentities {
            by_name: HashMap::from([(
                "someone_else".to_string(),
                LiveIdentity { account_id: AccountId(42), region: Some(Region::Eu), clan: None, clan_color: None },
            )]),
        };
        let json = meta_json("13, 11, 0, 12668706", &vehicle("Harvey635", 100, 2));
        let meta: ReplayMeta = serde_json::from_str(&json).expect("meta parses");
        let live = LiveMatch::from_meta(&meta).expect("the fixture carries a date");

        let resolved =
            resolve_roster(&live, &TrackedIndex { by_name: HashMap::new(), players: 0 }, Some(&identities), None);

        assert_eq!(resolved.enemy[0].account_id, None);
    }

    fn twitch_roster(rows: Vec<LiveRosterRow>) -> ResolvedRoster {
        ResolvedRoster {
            started_at: Timestamp::from_second(1_700_000_000).expect("a valid timestamp"),
            ships_resolved: false,
            tracked_count: 0,
            identity_count: 0,
            friendly: rows,
            enemy: Vec::new(),
            rating_scope: RatingScope::Unrated,
        }
    }

    /// Earlier matches are read under the scan's account, else the name
    /// join's; this battle's are written under the scan's alone, since the
    /// name join can name another account that once used the name. The
    /// recording player, a bot and a player neither join named have none.
    #[test]
    fn twitch_matches_are_written_under_the_scanned_account_and_never_the_recorder() {
        let scanned = LiveRosterRow {
            account_id: Some(AccountId(11)),
            tracked: Some(AccountId(12)),
            ..row("Scanned", None, None)
        };
        let joined = LiveRosterRow { tracked: Some(AccountId(21)), ..row("Joined", None, None) };
        let alias = LiveRosterRow { tracked: Some(AccountId(21)), ..row("Alias", None, None) };
        let recorder = LiveRosterRow {
            tint: PlayerTint::SelfPlayer,
            account_id: Some(AccountId(31)),
            ..row("Recorder", None, None)
        };
        let bot = LiveRosterRow { account_id: Some(AccountId(0)), ..row("Bot", None, None) };
        let unknown = row("Unknown", None, None);
        let roster = twitch_roster(vec![joined, scanned, alias, recorder, bot, unknown]);

        assert_eq!(roster.twitch_accounts(), [AccountId(11), AccountId(21)], "read: sorted, once each");

        let found = |login: &str| vec![SniperCandidate { login: login.to_owned(), minutes: vec![1] }];
        let candidates: HashMap<String, Vec<SniperCandidate>> = ["Joined", "Recorder", "Bot", "Unknown"]
            .into_iter()
            .map(|name| (name.to_owned(), found(&name.to_lowercase())))
            .chain([("Scanned".to_owned(), [found("scanned_a"), found("scanned_b")].concat())])
            .collect();
        let detections: Vec<(AccountId, String)> = roster
            .twitch_detections(&candidates)
            .into_iter()
            .inspect(|detection| assert_eq!(detection.battle_at, roster.started_at))
            .map(|detection| (detection.account_id, detection.login.0))
            .collect();

        assert_eq!(
            detections,
            [(AccountId(11), "scanned_a".to_owned()), (AccountId(11), "scanned_b".to_owned())],
            "only the scanned account is written to"
        );
    }
}

#[cfg(test)]
mod stats_lookup_gate_tests {
    use super::StatsLookupGate;

    #[test]
    fn a_lookup_readied_while_hidden_is_sent_once_when_shown() {
        let mut gate = StatsLookupGate::default();

        assert_eq!(gate.offer(1), None, "nothing is sent while the view is hidden");
        assert_eq!(gate.set_shown(false), None);
        assert_eq!(gate.set_shown(true), Some(1), "showing the view sends the held lookup");
        assert_eq!(gate.set_shown(true), None, "and only once");
    }

    #[test]
    fn a_view_never_shown_sends_nothing() {
        let mut gate = StatsLookupGate::default();

        assert_eq!(gate.offer(1), None);
        assert_eq!(gate.offer(2), None);
        assert!(gate.is_holding());
    }

    #[test]
    fn only_the_latest_match_is_sent() {
        let mut gate = StatsLookupGate::default();

        gate.offer(1);
        gate.offer(2);

        assert_eq!(gate.set_shown(true), Some(2));
        assert_eq!(gate.set_shown(true), None);
    }

    #[test]
    fn a_lookup_readied_while_shown_is_sent_at_once() {
        let mut gate = StatsLookupGate::default();
        gate.set_shown(true);

        assert_eq!(gate.offer(1), Some(1));
        assert!(!gate.is_holding());
    }

    #[test]
    fn hiding_the_view_again_holds_the_next_match() {
        let mut gate = StatsLookupGate::default();
        gate.set_shown(true);
        assert_eq!(gate.offer(1), Some(1));

        gate.set_shown(false);
        assert_eq!(gate.offer(2), None, "a later match waits for the view again");
        assert_eq!(gate.set_shown(true), Some(2));
    }

    #[test]
    fn a_cleared_lookup_is_never_sent() {
        let mut gate = StatsLookupGate::default();
        gate.offer(1);
        gate.clear();

        assert_eq!(gate.set_shown(true), None);
    }
}

#[cfg(test)]
mod debug_replay_choice_tests {
    use super::*;

    fn listed(date_time: &str, map_name: &str) -> ListedReplay {
        ListedReplay {
            ship_id: None,
            map_name: map_name.to_owned(),
            game_type: String::new(),
            scenario: "Domination".to_owned(),
            date_time: date_time.to_owned(),
            build: None,
            rating_scope: RatingScope::Unrated,
        }
    }

    /// A later day sorts first even where its text sorts lower, ties go by label, and a replay
    /// whose time does not parse is listed last.
    #[test]
    fn choices_list_the_newest_first_and_the_undated_last() {
        let replays = [
            (Path::new("a"), listed("31.12.2023 23:00:00", "ocean")),
            (Path::new("b"), listed("garbled", "ocean")),
            (Path::new("c"), listed("01.01.2024 08:00:00", "north")),
            (Path::new("d"), listed("01.01.2024 08:00:00", "fault_line")),
        ];

        let labels: Vec<String> = debug_replay_choices(replays.iter().map(|(path, listed)| (*path, listed)))
            .into_iter()
            .map(|choice| choice.label)
            .collect();

        assert_eq!(
            labels,
            [
                "01.01.2024 08:00:00 - fault_line - Domination",
                "01.01.2024 08:00:00 - north - Domination",
                "31.12.2023 23:00:00 - ocean - Domination",
                "garbled - ocean - Domination",
            ]
        );
    }
}

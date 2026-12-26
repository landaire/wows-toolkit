//! Egui-free normalized battle report and the raw->named results resolution
//! that feeds it.

mod build;
mod economics;
mod kills;
mod resolve;
mod results;

pub use build::*;
pub use economics::*;
pub use kills::*;
pub use resolve::resolve_battle_results;
pub use results::*;

use std::collections::BTreeMap;
use std::collections::HashMap;
use std::time::Duration;

use serde_json::Value;
use wows_battle_world::report::BattleReport;
use wows_replays::Rc;
use wows_replays::ReplayMeta;
use wows_replays::analyzer::battle_controller::BattleResult;
use wows_replays::analyzer::battle_controller::ConnectionChangeInfo;
use wows_replays::analyzer::battle_controller::ConnectionChangeKind;
use wows_replays::analyzer::battle_controller::Player;
use wows_replays::analyzer::battle_controller::state::ActiveConsumable;
use wows_replays::analyzer::battle_controller::state::TeamScore;
use wows_replays::analyzer::decoder::DamageStatEntry;
use wows_replays::types::AccountId;
use wows_replays::types::EntityId;
use wows_replays::types::GameParamId;
use wows_replays::types::Relation;
use wowsunpack::data::ResourceLoader;
use wowsunpack::data::TranslationKey;
use wowsunpack::data::Version;
use wowsunpack::game_params::provider::GameMetadataProvider;
use wowsunpack::game_params::translations::translate_consumable;
use wowsunpack::game_params::translations::translate_consumable_description;
use wowsunpack::game_params::types::GameParamProvider;
use wowsunpack::game_params::types::ParamData;
use wowsunpack::game_params::types::Species;
use wowsunpack::game_types::BattleType;
use wowsunpack::game_types::ConsumableUsageParams;
use wowsunpack::game_types::DamageStatCategory;
use wowsunpack::game_types::FinishType;
use wowsunpack::rating_scope::RatingScope;
use wowsunpack::recognized::Recognized;

use crate::consumable_label::consumable_display_name;
use crate::match_contribution::CriticalBursts;
use crate::match_contribution::MatchContributionResult;
use crate::match_contribution::MatchContributionVersion;
use crate::match_contribution::TorpedoDetections;
use crate::match_contribution::rate_battle;
use crate::personal_rating::PersonalRatingResult;

/// Match-level metadata, mirroring the fields the replay export emits.
#[derive(Clone, Debug, serde::Serialize)]
pub struct MatchMetadata {
    pub map: String,
    pub game_mode: String,
    pub game_type: String,
    pub match_group: String,
    pub version: Version,
    pub max_duration: u32,
    pub played_duration: Option<f32>,
    pub extra_duration: Option<f32>,
    pub timestamp: jiff::Timestamp,
    /// The packet stream's own verdict, from the `BattleEnd` packet. `None`
    /// when the recording player left before the battle finished, and on a
    /// build whose `BattleEnd` this parser does not decode.
    pub battle_result: Option<BattleResult>,
    /// The verdict the server's results object declares. Resolved
    /// independently of `battle_result`: a replay can carry one without the
    /// other.
    pub results_battle_result: Option<BattleResult>,
    /// Why the battle ended, from the `BattleEnd` packet. `None` when the stream carries no end
    /// reason.
    #[serde(skip)]
    pub finish_type: Option<Recognized<FinishType>>,
    /// Each team's points when the stream ended.
    #[serde(skip)]
    pub team_scores: Vec<TeamScore>,
}

impl MatchMetadata {
    /// The verdict to display and rate against: the packet stream's where it
    /// resolved, else the results object's. The two agree whenever both are
    /// present, since each compares the same winning team against the same
    /// self team.
    pub fn resolved_battle_result(&self) -> Option<BattleResult> {
        self.battle_result.or(self.results_battle_result)
    }

    /// Whether a performance rating applies to this battle.
    pub fn rating_scope(&self) -> RatingScope {
        RatingScope::of_battle(&BattleType::from_value(&self.game_type, self.version), &self.match_group)
    }
}

/// One player's normalized identity, ship, and results. Presentation (colors,
/// hover text, locale-formatted labels) is rebuilt by consumers from these
/// values.
#[derive(Clone, Debug, serde::Serialize)]
pub struct NormalizedPlayer {
    /// Stable roster identity used to join this normalized row back to packet
    /// data after consumers reorder the report. Not part of serialized output.
    #[serde(skip)]
    pub entity_id: EntityId,
    pub db_id: AccountId,
    pub name: String,
    /// Display name: the raw `name` for humans, or the translated bot name when
    /// the username is an `IDS_` key. Export keeps the raw `name`.
    pub display_name: String,
    pub clan: String,
    /// `None` for a player outside any clan. Kept for the player tracker, which
    /// stores it; not part of serialized output.
    #[serde(skip)]
    pub clan_id: Option<i64>,
    /// Clan-league color as the game sent it, packed `0xRRGGBB`. The game
    /// sends `0` for a clanless player. `None` when the replay carries no
    /// `clanColor`, which older builds omit.
    pub clan_color_rgb: Option<u32>,
    pub realm: Option<String>,
    pub division_id: Option<u32>,
    pub division_label: Option<String>,
    pub team_id: u32,
    pub relation: Relation,
    pub is_self: bool,
    pub is_bot: bool,
    pub is_abuser: bool,
    pub ship_index: String,
    /// The ship's `GameParams` id, which the personal rating is looked up by.
    pub ship_id: GameParamId,
    /// Localized ship name. `None` when the build's translations do not name
    /// the ship. See [`Self::ship_display_name`].
    pub ship_name: Option<String>,
    pub ship_nation: String,
    pub ship_class: Species,
    /// Ship tier from the vehicle ref. `None` when the entity carries no vehicle
    /// ref (spectator or malformed), matching the original's non-panicking read.
    pub ship_tier: Option<u32>,
    pub is_test_ship: bool,
    /// Server-provided results. `Some` whenever the resolved player object
    /// exists; individual fields carry their own `Option`-ness (e.g. `damage`
    /// is `None` on old-format results that omit the key).
    pub server_results: Option<ServerResults>,
    /// Self-player controller spotting (`Spot` category), the fallback the UI
    /// uses when the server omits `scouting_damage`, and the only per-type
    /// split of spotting there is. `None` for non-self.
    pub controller_spotting_damage: Option<ControllerDamage>,
    /// Self-player controller potential (`Agro` category), the fallback the
    /// UI uses when there is no resolved results object. `None` for non-self.
    pub controller_potential_damage: Option<ControllerDamage>,
    pub observed_results: ObservedResults,
    pub skill_info: SkillInfo,
    pub build: Option<TranslatedBuild>,
    pub achievements: Vec<AchievementResult>,
    pub ribbons: Vec<RibbonResult>,
    pub consumables: Vec<ConsumableResult>,
    /// The support consumables other ships sent this one.
    #[serde(skip_serializing_if = "ReceivedSupports::is_empty")]
    pub supports_received: ReceivedSupports,
    pub heal_count: Option<u32>,
    pub personal_rating: Option<PersonalRatingResult>,
    pub match_contribution: Option<MatchContributionResult>,
    pub time_lived_secs: Option<u64>,
    /// Whether this player's ship was still afloat at the end. `None` when
    /// the player had no ship at all, which is not the same as surviving:
    /// a spectator neither lived nor died.
    pub survived: Option<bool>,
    /// The account hides its own statistics, which the client reports on the
    /// arena state.
    pub is_hidden_profile: bool,
    /// What this player's connection did during the battle, when that is
    /// worth reporting. `None` when nothing was out of the ordinary.
    pub connection: Option<ConnectionNote>,
}

/// A connection history worth showing beside a name.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub enum ConnectionNote {
    /// In the roster but never in the battle. Only said of a player who
    /// never spawned a ship: a client that does not broadcast usable
    /// connection state reports everyone as not-connected and never updates
    /// it, and a player who spawned was plainly connected.
    NeverConnected,
    /// Dropped at least once while still alive.
    Interrupted {
        events: Vec<ConnectionEvent>,
        /// `None` when a drop was never recovered and the replay says
        /// neither when the player died nor when the battle ended.
        time_offline: Option<TimeOffline>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConnectionEvent {
    pub at: Duration,
    pub kind: ConnectionChangeKind,
}

impl serde::Serialize for ConnectionEvent {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        // The normalized CLI report lists events as strings.
        let action = match self.kind {
            ConnectionChangeKind::Connected => "connected",
            ConnectionChangeKind::Disconnected => "disconnected",
        };
        let seconds = self.at.as_secs();

        serializer.collect_str(&format_args!("{action} @ {}:{:02}", seconds / 60, seconds % 60))
    }
}

/// One interval between losing and regaining the connection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConnectionDrop {
    pub disconnected_at: Duration,
    pub reconnected_at: Option<Duration>,
}

impl ConnectionDrop {
    pub fn duration(&self) -> Option<Duration> {
        self.reconnected_at?.checked_sub(self.disconnected_at)
    }

    pub fn from_events(events: &[ConnectionEvent]) -> impl Iterator<Item = Self> + '_ {
        let mut events = events.iter();
        std::iter::from_fn(move || {
            let disconnected_at = events.find(|event| event.kind == ConnectionChangeKind::Disconnected)?.at;
            let reconnected_at =
                events.find(|event| event.kind == ConnectionChangeKind::Connected).map(|event| event.at);

            Some(Self { disconnected_at, reconnected_at })
        })
    }
}

/// How long a player was disconnected while alive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub struct TimeOffline(Duration);

impl TimeOffline {
    pub fn new(duration: Duration) -> Self {
        Self(duration)
    }

    pub fn duration(self) -> Duration {
        self.0
    }

    /// Each drop while alive until the reconnect that follows it, but never
    /// past `until`, the player's death or the battle's end; a drop never
    /// recovered runs to `until`. `None` for an unrecovered drop when
    /// `until` is unknown.
    pub fn of(changes: &[ConnectionChangeInfo], until: Option<Duration>) -> Option<Self> {
        let mut total = Duration::ZERO;
        let mut dropped_at: Option<Duration> = None;
        for change in changes {
            match change.event_kind() {
                ConnectionChangeKind::Disconnected if !change.had_death_event() => {
                    dropped_at.get_or_insert(change.at_game_duration());
                }
                // A drop after death costs the team nothing.
                ConnectionChangeKind::Disconnected => {}
                ConnectionChangeKind::Connected => {
                    if let Some(at) = dropped_at.take() {
                        let back =
                            until.map_or(change.at_game_duration(), |until| change.at_game_duration().min(until));
                        total += back.saturating_sub(at);
                    }
                }
            }
        }

        if let Some(at) = dropped_at {
            total += until?.saturating_sub(at);
        }

        Some(Self(total))
    }
}

impl NormalizedPlayer {
    /// Re-derives every field the metadata provider names, for a locale
    /// change.
    ///
    /// `player` is the same entity this was built from, and `roster` is every
    /// player of its battle; the provider names the ship, the bot, the build,
    /// the earned awards, the ships a match contribution burst landed on, the
    /// ships and players its support consumables went to, the support
    /// consumables it received and the ships and players that sent them, and
    /// all of those change with the active language. What is left alone is
    /// what the provider never named: the raw username, the results figures,
    /// and the rating's figures.
    pub fn refresh_translations(
        &mut self,
        player: &Player,
        roster: &[Rc<Player>],
        provider: &GameMetadataProvider,
        version: &Version,
    ) {
        let vehicle_param = player.vehicle();

        self.ship_name = provider.localized_name_from_param(vehicle_param);

        self.display_name = player_display_name(player, provider);

        self.build = TranslatedBuild::new(player, provider, version);

        for achievement in &mut self.achievements {
            if let Some(name) =
                wowsunpack::game_params::translations::translate_achievement_name(&achievement.icon_key, provider)
            {
                achievement.display_name = name;
            }
            if let Some(description) = wowsunpack::game_params::translations::translate_achievement_description(
                &achievement.icon_key,
                provider,
            ) {
                achievement.description = description;
            }
        }

        for ribbon in &mut self.ribbons {
            let Some(translation) = wowsunpack::game_params::translations::translate_ribbon(&ribbon.name, provider)
            else {
                continue;
            };
            ribbon.display_name = translation.display_name;
            ribbon.description = translation.description;
        }

        let bursts = self.match_contribution.iter_mut().flat_map(|rating| rating.critical_bursts.iter_mut().flatten());
        for burst in bursts {
            burst.victim_ship_name = GameParamProvider::game_param_by_id(provider, burst.victim_ship)
                .and_then(|param| provider.localized_name_from_param(&param));
        }

        let in_roster = |entity: EntityId| roster.iter().find(|player| player.initial_state().entity_id() == entity);

        let recipients = self.consumables.iter_mut().flat_map(|consumable| consumable.recipients.iter_mut());
        for recipient in recipients {
            recipient.ship_name = GameParamProvider::game_param_by_id(provider, recipient.ship_id)
                .and_then(|param| provider.localized_name_from_param(&param));
            if let Some(receiver) = in_roster(recipient.entity_id) {
                recipient.player_name = player_display_name(receiver, provider);
            }
        }

        for support in self.supports_received.iter_mut() {
            if let Some(name) = translate_consumable(&support.icon_key, provider) {
                support.display_name = name;
            }
            if let Some(description) = translate_consumable_description(&support.icon_key, provider) {
                support.description = description;
            }
            support.caster_ship_name = GameParamProvider::game_param_by_id(provider, support.caster_ship_id)
                .and_then(|param| provider.localized_name_from_param(&param));
            if let Some(caster) = in_roster(support.caster_entity_id) {
                support.caster_player_name = player_display_name(caster, provider);
            }
        }
    }

    /// The ship's name for display: the localized name, else the ship's
    /// `GameParams` id so an untranslated ship still has a label.
    pub fn ship_display_name(&self) -> String {
        match &self.ship_name {
            Some(name) => name.clone(),
            None => self.ship_id.to_string(),
        }
    }
}

impl NormalizedBattleReport {
    /// Rates every player against `table`, from this battle alone. An
    /// unrated battle is left without ratings.
    ///
    /// Written into the report itself rather than into a view's rows,
    /// so the table, the badge and the export all read one value. A player
    /// already rated, or one whose damage the results never carried, is left
    /// alone: a rating computed from an unknown damage would be a real number
    /// standing for nothing.
    pub fn populate_personal_ratings(&mut self, table: &crate::personal_rating::PersonalRatingData) {
        if !self.metadata.rating_scope().is_rated() {
            return;
        }

        let is_win = matches!(self.metadata.resolved_battle_result(), Some(BattleResult::Win(_)));

        for player in &mut self.players {
            if player.personal_rating.is_some() {
                continue;
            }
            let Some(damage) = player.server_results.as_ref().and_then(|results| results.damage) else {
                continue;
            };
            let frags = player.server_results.as_ref().and_then(|results| results.kills).unwrap_or(0);

            player.personal_rating =
                crate::personal_rating::rate_single_battle(table, player.ship_id, damage, frags, is_win);
        }
    }

    /// Rates every player's match contribution against `table`, replacing any
    /// rating already present. Unlike PR, MC is recomputed whenever asked:
    /// a stored MC from an older formula is meant to be replaced.
    ///
    /// Only Random and Ranked battles are rated: the expected values come from
    /// Random battles, and other battle types change the opponents, the ships
    /// or the objective.
    ///
    /// A recording that did not reach the battle's end rates nobody. Its
    /// player left early and was sent nothing after that, so two recordings
    /// of one battle would rate the same player differently. The version is
    /// still stamped: the replay was rated, and no later pass can do better.
    pub fn populate_match_contribution(&mut self, table: &crate::personal_rating::PersonalRatingData) {
        let saw_battle_end = self.metadata.battle_result.is_some();
        let ratings = if saw_battle_end && self.metadata.rating_scope().is_rated() {
            rate_battle(&self.players, table, &self.torpedo_detections, self.critical_bursts.as_ref())
        } else {
            vec![None; self.players.len()]
        };
        for (player, rating) in self.players.iter_mut().zip(ratings) {
            player.match_contribution = rating;
        }
        self.match_contribution_version = Some(MatchContributionVersion::CURRENT);
    }
}

impl NormalizedPlayer {
    /// Spotting damage as every surface reports it: the server's own figure,
    /// falling back to the recording player's controller total where the
    /// server omitted it. `None` when neither is recorded.
    pub fn spotting_damage(&self) -> Option<u64> {
        self.server_results
            .as_ref()
            .and_then(|results| results.spotting_damage)
            .or_else(|| self.self_controller_spotting().map(|controller| controller.total))
    }

    /// Per-type split of spotting damage. The results carry none, so only the
    /// recording player has one, from the controller. Its lines need not sum
    /// to [`Self::spotting_damage`]: that total is the server figure when
    /// present, and the controller's float totals are truncated per group, so
    /// the two can differ by a few points.
    pub fn spotting_damage_breakdown(&self) -> Option<DamageBreakdown<'_>> {
        self.self_controller_spotting().map(ControllerDamage::breakdown)
    }

    /// Potential damage on the same rule as [`Self::spotting_damage`]: the
    /// results object's total, else the recording player's controller total.
    pub fn potential_damage(&self) -> Option<u64> {
        match self.server_results.as_ref() {
            Some(results) => Some(results.potential_damage),
            None => self.self_controller_potential().map(|controller| controller.total),
        }
    }

    /// Per-type split of [`Self::potential_damage`], from the same source as
    /// the total.
    pub fn potential_damage_breakdown(&self) -> Option<DamageBreakdown<'_>> {
        match self.server_results.as_ref() {
            Some(results) => Some(DamageBreakdown::Results {
                descriptions: &POTENTIAL_DAMAGE_DESCRIPTIONS,
                by_type: &results.potential_damage_by_type,
            }),
            None => self.self_controller_potential().map(ControllerDamage::breakdown),
        }
    }

    fn self_controller_spotting(&self) -> Option<&ControllerDamage> {
        self.controller_spotting_damage.as_ref().filter(|_| self.is_self)
    }

    fn self_controller_potential(&self) -> Option<&ControllerDamage> {
        self.controller_potential_damage.as_ref().filter(|_| self.is_self)
    }
}

/// A fully normalized, egui-free battle report.
#[derive(Clone, Debug, serde::Serialize)]
pub struct NormalizedBattleReport {
    pub metadata: MatchMetadata,
    pub players: Vec<NormalizedPlayer>,
    /// The recording player's credits and experience. `None` when the replay
    /// carries no private results, the build's constants do not name them, or
    /// the constants carry a malformed economics layout.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub economics: Option<Economics>,
    /// Kept from the packet stream so match contribution can be rated once the
    /// expected values are loaded, after the `BattleReport` is gone.
    #[serde(skip)]
    pub torpedo_detections: TorpedoDetections,
    /// As `torpedo_detections`. `None` for a replay with no damage events.
    #[serde(skip)]
    pub critical_bursts: Option<CriticalBursts>,
    /// The formula `populate_match_contribution` rated this report with. `None`
    /// until it runs; once it has, a player's `match_contribution` being `None`
    /// means that player could not be rated, not that nobody tried.
    #[serde(skip)]
    pub match_contribution_version: Option<MatchContributionVersion>,
    /// Every kill in packet order. Not part of serialized output.
    #[serde(skip)]
    pub kills: Vec<Kill>,
}

impl NormalizedBattleReport {
    pub fn from_battle_report(
        report: &BattleReport,
        meta: &ReplayMeta,
        provider: &GameMetadataProvider,
        constants: &Value,
    ) -> NormalizedBattleReport {
        let resolved_results: Option<Value> = report
            .battle_results()
            .and_then(|s| serde_json::from_str(s).ok())
            .map(|raw| resolve_battle_results(raw, constants));

        let roster: HashMap<EntityId, &Player> =
            report.players().iter().map(|player| (player.initial_state().entity_id(), &**player)).collect();

        let mut players: Vec<NormalizedPlayer> = report
            .players()
            .iter()
            .map(|player| {
                let player_results = resolved_results
                    .as_ref()
                    .and_then(|r| r.pointer(&format!("/playersPublicInfo/{}", player.initial_state().db_id())));
                build_player(player, report, provider, player_results, &roster)
            })
            .collect();

        attribute_received_damage(&mut players);
        attribute_received_supports(&mut players);
        compute_inverse_percentages(&mut players);

        let economics = resolved_results.as_ref().and_then(|r| r.get("privateDataList")).and_then(|private| {
            let layout = EconomicsLayout::from_constants(constants)
                .inspect_err(|e| tracing::warn!("battle results economics not read: {e}"))
                .ok()?;
            Economics::from_private_results(private, &layout)
        });

        let metadata = MatchMetadata {
            map: report.map_name().to_string(),
            game_mode: report.game_mode().to_string(),
            game_type: report.game_type().to_string(),
            match_group: report.match_group().to_string(),
            version: report.version(),
            max_duration: report.max_duration(),
            played_duration: report.played_duration(),
            extra_duration: report.extra_duration(),
            timestamp: replay_timestamp(meta),
            battle_result: report.battle_result().cloned(),
            results_battle_result: results_battle_result(&resolved_results, report),
            finish_type: report.finish_type().cloned(),
            team_scores: report.team_scores().to_vec(),
        };

        let torpedo_detections = TorpedoDetections::from_report(report, &players, provider);
        let critical_bursts = CriticalBursts::from_report(report, &players);

        NormalizedBattleReport {
            metadata,
            players,
            economics,
            torpedo_detections,
            critical_bursts,
            match_contribution_version: None,
            kills: Kill::list(report),
        }
    }
}

/// The results object's own verdict: its `winner_team_id` against the
/// recording player's team. `None` when the replay carries no results, or
/// when they name no winning team.
fn results_battle_result(resolved_results: &Option<Value>, report: &BattleReport) -> Option<BattleResult> {
    let winning_team_id = resolved_results.as_ref()?.pointer("/commonList/winner_team_id")?.as_i64()?;
    let self_team_id = report.self_player().initial_state().team_id();

    if winning_team_id == self_team_id {
        Some(BattleResult::Win(self_team_id as i8))
    } else if winning_team_id >= 0 {
        Some(BattleResult::Loss(winning_team_id as i8))
    } else {
        Some(BattleResult::Draw)
    }
}

/// The replay's `dateTime` field as a timestamp.
///
/// `None` for a header whose date does not read as the game's format, which
/// a file the game is still writing can be. Callers with a fully written
/// replay in hand use [`replay_timestamp`].
pub fn try_replay_timestamp(meta: &ReplayMeta) -> Option<jiff::Timestamp> {
    const REPLAY_DATE_FORMAT: &str = "%d.%m.%Y %H:%M:%S";

    jiff::civil::DateTime::strptime(REPLAY_DATE_FORMAT, &meta.dateTime)
        .ok()?
        .to_zoned_datetime(jiff::tz::TimeZone::system())
        .ok()
        .map(Into::into)
}

/// Parse the replay's `dateTime` field into a timestamp.
///
/// Panics on a header whose date is not the game's format; every replay the
/// game finished writing carries one.
pub fn replay_timestamp(meta: &ReplayMeta) -> jiff::Timestamp {
    try_replay_timestamp(meta).expect("failed to parse replay timestamp")
}

/// The clan-league color the game sent, packed `0xRRGGBB`. `None` when the
/// replay carries no `clanColor`.
fn clan_color_rgb(player: &Player) -> Option<u32> {
    let state = player.initial_state();
    let raw = state.raw_with_names().get("clanColor")?;

    let color = raw.as_u64().and_then(|value| u32::try_from(value).ok());
    if color.is_none() {
        tracing::warn!("player '{}' has a clanColor that is not an RGB value: {raw}", state.username());
    }
    color
}

/// Self-player controller damage for a category, used as the controller
/// fallback (spotting for `Spot`, potential for `Agro`) when the server results
/// omit or lack the value. `None` when the category recorded no damage.
fn controller_damage(stats: &[DamageStatEntry], category: DamageStatCategory) -> Option<ControllerDamage> {
    let mut total = 0.0f64;
    let mut grouped: BTreeMap<ControllerWeaponGroup, f64> = BTreeMap::new();
    for entry in stats {
        if entry.category != Recognized::Known(category) {
            continue;
        }
        total += entry.total;
        *grouped.entry(ControllerWeaponGroup::of(&entry.weapon)).or_default() += entry.total;
    }
    if total <= 0.0 {
        return None;
    }

    // The stats are float totals; truncate each group the same way as the
    // total, which may leave the groups a few points short of it.
    let by_type =
        grouped.into_iter().map(|(group, damage)| (group, damage as u64)).filter(|(_, damage)| *damage > 0).collect();

    Some(ControllerDamage { total: total as u64, by_type })
}

/// Build the 9-field per-type damage breakdown from a key lookup. A key mapping
/// to a zero or missing value yields `None`, matching the original `>0` filter.
fn damage_breakdown<F: Fn(&str) -> Option<u64>>(get: F) -> Damage {
    let pick = |key: &str| get(key).filter(|n| *n > 0);
    Damage {
        ap: pick(DAMAGE_MAIN_AP),
        sap: pick(DAMAGE_MAIN_CS),
        he: pick(DAMAGE_MAIN_HE),
        he_secondaries: pick(DAMAGE_ATBA_HE),
        sap_secondaries: pick(DAMAGE_ATBA_CS),
        torps: pick(DAMAGE_TPD_NORMAL),
        deep_water_torps: pick(DAMAGE_TPD_DEEP),
        fire: pick(DAMAGE_FIRE),
        flooding: pick(DAMAGE_FLOOD),
    }
}

/// Read an integer field that may be encoded as an integer or a float (potential
/// damage keys are floats in some result formats).
fn get_u64_or_f64(v: &Value, key: &str) -> Option<u64> {
    let field = v.get(key)?;
    field.as_u64().or_else(|| field.as_f64().map(|f| f as u64))
}

/// Sum the victory-point keys present in `pr`. `None` when none of them is.
fn sum_present_f64(pr: &Value, keys: &[&str]) -> Option<f64> {
    keys.iter().filter_map(|key| pr.get(*key)?.as_f64()).reduce(|a, b| a + b)
}

/// Capture victory points. `None` when the results carry none of the keys,
/// which is what a build predating them sends.
fn extract_objective_points(pr: &Value) -> Option<ObjectivePoints> {
    let capture = sum_present_f64(
        pr,
        &["victory_points_cp_base_capture", "victory_points_cp_neutral_capture", "victory_points_cp_team_capture"],
    );
    let hold = sum_present_f64(pr, &["victory_points_cp_hold"]);
    let block = sum_present_f64(
        pr,
        &[
            "victory_points_cp_base_block",
            "victory_points_cp_neutral_block",
            "victory_points_cp_team_block",
            "victory_points_cp_earning_block",
        ],
    );
    let drop = sum_present_f64(
        pr,
        &["victory_points_cp_base_drop", "victory_points_cp_neutral_drop", "victory_points_cp_team_drop"],
    );
    let battle_end = sum_present_f64(
        pr,
        &[
            "victory_points_cp_battle_end_base",
            "victory_points_cp_battle_end_neutral",
            "victory_points_cp_battle_end_team",
        ],
    );

    if [capture, hold, block, drop, battle_end].iter().all(Option::is_none) {
        return None;
    }

    // A key a build carries for one group but not another is a point never
    // earned that way, so a missing group is zero.
    Some(ObjectivePoints {
        capture: capture.unwrap_or(0.0),
        hold: hold.unwrap_or(0.0),
        block: block.unwrap_or(0.0),
        drop: drop.unwrap_or(0.0),
        battle_end: battle_end.unwrap_or(0.0),
    })
}

/// Plane kills by kind. `None` when the results carry none of the keys.
fn extract_planes_killed(pr: &Value) -> Option<PlanesKilled> {
    let read = |key: &str| get_u64_or_f64(pr, key);
    let rocket_planes = read("planes_killed_fighters");
    let bombers = read("planes_killed_bombers");
    let torpedo_bombers = read("planes_killed_tbombers");
    let skip_bombers = read("planes_killed_skipbombers");
    let consumable_fighters = read("planes_killed_sfighters");
    let scouts = read("planes_killed_scouts");

    if [rocket_planes, bombers, torpedo_bombers, skip_bombers, consumable_fighters, scouts].iter().all(Option::is_none)
    {
        return None;
    }

    // As with the objective keys, a kind the build does not report was never
    // shot down.
    Some(PlanesKilled {
        rocket_planes: rocket_planes.unwrap_or(0),
        bombers: bombers.unwrap_or(0),
        torpedo_bombers: torpedo_bombers.unwrap_or(0),
        skip_bombers: skip_bombers.unwrap_or(0),
        consumable_fighters: consumable_fighters.unwrap_or(0),
        scouts: scouts.unwrap_or(0),
    })
}

/// Plane kills by what made them. `None` when the results carry neither key.
fn extract_plane_kill_sources(pr: &Value) -> Option<PlaneKillSources> {
    let anti_air = get_u64_or_f64(pr, "planes_killed_by_ship");
    let aircraft = get_u64_or_f64(pr, "planes_killed_by_plane");
    if anti_air.is_none() && aircraft.is_none() {
        return None;
    }

    // As above, a source the build does not report shot nothing down.
    Some(PlaneKillSources { anti_air: anti_air.unwrap_or(0), aircraft: aircraft.unwrap_or(0) })
}

/// Purely-JSON per-player numeric extraction. Built for any resolved player
/// object; individual fields carry their own `Option`-ness (e.g. `damage` is
/// `None` when the key is absent). `is_air_carrier` selects the relevant-hits
/// rule. Needs no game data, so it is unit-testable offline.
fn extract_server_results(pr: &Value, is_air_carrier: bool) -> ServerResults {
    let damage = pr.get("damage").and_then(|v| v.as_u64());

    // The per-type dealt breakdown is gated on the damage key, mirroring the
    // original hover block that only ran when `damage` was present.
    let (damage_details, damage_by_type) = if damage.is_some() {
        let details = damage_breakdown(|k| pr.get(k).and_then(|v| v.as_u64()));
        let mut by_type = BTreeMap::new();
        for (key, _) in DAMAGE_DESCRIPTIONS {
            if let Some(num) = pr.get(key).and_then(|v| v.as_u64())
                && num > 0
            {
                by_type.insert(key.to_string(), num);
            }
        }
        (details, by_type)
    } else {
        (Damage::default(), BTreeMap::new())
    };

    let hit = |key: &str| pr.get(key).and_then(|v| v.as_u64()).filter(|n| *n > 0);
    let hits_details = Hits {
        ap: hit(HITS_MAIN_AP),
        sap: hit(HITS_MAIN_CS),
        he: hit(HITS_MAIN_HE),
        he_secondaries: hit(HITS_ATBA_HE),
        sap_secondaries: hit(HITS_ATBA_CS),
        ap_secondaries_manual: hit(HITS_ATBA_AP_MANUAL),
        he_secondaries_manual: hit(HITS_ATBA_HE_MANUAL),
        sap_secondaries_manual: hit(HITS_ATBA_CS_MANUAL),
        torps: hit(HITS_TPD_NORMAL),
    };

    let mut hits_by_type = BTreeMap::new();
    for (key, _) in HITS_DESCRIPTIONS {
        if let Some(num) = pr.get(key).and_then(|v| v.as_u64())
            && num > 0
        {
            hits_by_type.insert(key.to_string(), num);
        }
    }

    // Relevant hits: carriers count rocket/skip strikes, everyone else counts
    // main-battery shell hits. Mirrors mod.rs relevant_hits_number.
    let main_hits = hits_by_type.get(HITS_MAIN_HE).copied().unwrap_or(0)
        + hits_by_type.get(HITS_MAIN_CS).copied().unwrap_or(0)
        + hits_by_type.get(HITS_MAIN_AP).copied().unwrap_or(0);
    let plane_hits = hits_by_type.get(HITS_ROCKET_AVIA).copied().unwrap_or(0)
        + hits_by_type.get(HITS_ROCKET_ALT).copied().unwrap_or(0)
        + hits_by_type.get(HITS_ROCKET_AIRSUPPORT).copied().unwrap_or(0)
        + hits_by_type.get(HITS_SKIP_AVIA).copied().unwrap_or(0)
        + hits_by_type.get(HITS_SKIP_ALT).copied().unwrap_or(0)
        + hits_by_type.get(HITS_SKIP_AIRSUPPORT).copied().unwrap_or(0);
    let hits = Some(if is_air_carrier { plane_hits } else { main_hits });

    let mut potential_damage = 0u64;
    let mut potential_damage_by_type = BTreeMap::new();
    for (key, _) in POTENTIAL_DAMAGE_DESCRIPTIONS {
        if let Some(num) = get_u64_or_f64(pr, key)
            && num > 0
        {
            potential_damage += num;
            potential_damage_by_type.insert(key.to_string(), num);
        }
    }
    let potential_damage_details = PotentialDamage {
        artillery: get_u64_or_f64(pr, "agro_art").filter(|n| *n > 0).unwrap_or_default(),
        torpedoes: get_u64_or_f64(pr, "agro_tpd").filter(|n| *n > 0).unwrap_or_default(),
        planes: get_u64_or_f64(pr, "agro_air").filter(|n| *n > 0).unwrap_or_default(),
    };

    let mut received_damage = 0u64;
    let mut received_damage_by_type = BTreeMap::new();
    for (key, _) in RECEIVED_DAMAGE_DESCRIPTIONS {
        if let Some(num) = pr.get(format!("received_{key}").as_str()).and_then(|v| v.as_u64())
            && num > 0
        {
            received_damage += num;
            received_damage_by_type.insert(key.to_string(), num);
        }
    }
    let received_damage_details =
        damage_breakdown(|k| pr.get(format!("received_{k}").as_str()).and_then(|v| v.as_u64()));

    let spotting_damage = get_u64_or_f64(pr, "scouting_damage");

    let anti_air_damage = get_u64_or_f64(pr, "damage_airdefense");
    let planes_killed = extract_planes_killed(pr);
    let mut anti_air_damage_by_type: BTreeMap<String, u64> = BTreeMap::new();

    let mut damage_interactions: HashMap<AccountId, DamageInteraction> = HashMap::new();
    let mut fires_dealt = None;
    let mut floods_dealt = None;
    let mut citadels_dealt = None;
    let mut crits_dealt = None;

    if let Some(interactions) = pr.get("interactions").and_then(|v| v.as_object()) {
        let (mut fires, mut floods, mut cits, mut crits) = (0u64, 0u64, 0u64, 0u64);
        for (victim, victim_data) in interactions {
            let victim_id = AccountId(victim.parse::<i64>().unwrap_or_default());

            fires += victim_data.get("fires").and_then(|v| v.as_u64()).unwrap_or(0);
            floods += victim_data.get("floods").and_then(|v| v.as_u64()).unwrap_or(0);
            cits += victim_data.get("citadels").and_then(|v| v.as_u64()).unwrap_or(0);
            crits += victim_data.get("crits").and_then(|v| v.as_u64()).unwrap_or(0);

            let mut interaction = DamageInteraction::default();
            let mut all_damage = 0u64;
            let mut full = BTreeMap::new();
            for (key, _) in DAMAGE_DESCRIPTIONS {
                let num = victim_data.get(key).and_then(|v| v.as_u64()).unwrap_or(0);
                all_damage += num;
                if num > 0 {
                    full.insert(key.to_string(), num);
                }
            }
            interaction.damage_dealt = all_damage;
            interaction.damage_dealt_by_type = damage_breakdown(|k| victim_data.get(k).and_then(|v| v.as_u64()));
            interaction.damage_dealt_by_type_full = full;
            if interaction.damage_dealt > 0
                && let Some(total_damage) = damage
            {
                interaction.damage_dealt_percentage = (all_damage as f64 / total_damage as f64) * 100.0;
            }

            // Read like the damage keys above: an absent key records nothing.
            interaction.spotting_damage = get_u64_or_f64(victim_data, "scouting_damage").unwrap_or(0);
            interaction.spotting_damage_percentage = spotting_damage
                .filter(|total| *total > 0 && interaction.spotting_damage > 0)
                .map(|total| (interaction.spotting_damage as f64 / total as f64) * 100.0);

            // An absent key is zero only on a build whose results report the figure at all.
            interaction.anti_air_damage =
                get_u64_or_f64(victim_data, "damage_airdefense").or(anti_air_damage.map(|_| 0));
            interaction.planes_killed = get_u64_or_f64(victim_data, "planes_killed").or(planes_killed.map(|_| 0));
            for (key, _) in ANTI_AIR_DAMAGE_DESCRIPTIONS {
                if let Some(num) = get_u64_or_f64(victim_data, key)
                    && num > 0
                {
                    *anti_air_damage_by_type.entry(key.to_string()).or_default() += num;
                }
            }

            damage_interactions.insert(victim_id, interaction);
        }

        let listed: u64 = anti_air_damage_by_type.values().sum();
        if let Some(rest) = anti_air_damage.and_then(|total| total.checked_sub(listed))
            && rest > 0
        {
            anti_air_damage_by_type.insert(ANTI_AIR_DAMAGE_OTHER.to_string(), rest);
        }

        fires_dealt = Some(fires);
        floods_dealt = Some(floods);
        citadels_dealt = Some(cits);
        crits_dealt = Some(crits);
    }

    ServerResults {
        xp: pr.get("exp").and_then(|v| v.as_i64()),
        raw_xp: pr.get("raw_exp").and_then(|v| v.as_i64()),
        damage,
        damage_details,
        damage_by_type,
        hits_details,
        hits,
        hits_by_type,
        spotting_damage,
        potential_damage,
        potential_damage_details,
        potential_damage_by_type,
        received_damage,
        received_damage_details,
        received_damage_by_type,
        fires_dealt,
        floods_dealt,
        citadels_dealt,
        crits_dealt,
        distance_traveled: pr.get("distance").and_then(|v| v.as_f64()),
        kills: pr.get("ships_killed").and_then(|v| v.as_i64()),
        damage_interactions,
        max_health: get_u64_or_f64(pr, "max_health"),
        torpedoes_spotted: get_u64_or_f64(pr, "tpds_spotted"),
        objective_points: extract_objective_points(pr),
        planes_killed,
        plane_kill_sources: extract_plane_kill_sources(pr),
        anti_air_damage,
        anti_air_damage_by_type,
    }
}

/// Resolve a player's equipped consumables and tally activations against each
/// slot. Ported from the toolkit's `resolve_player_consumables` (result-only).
/// `roster` names the ships a support consumable was sent to, keyed by vehicle entity.
fn resolve_player_consumables(
    player: &Player,
    provider: &GameMetadataProvider,
    version: Version,
    activations: &[ActiveConsumable],
    roster: &HashMap<EntityId, &Player>,
) -> (Vec<ConsumableResult>, Option<u32>) {
    let Some(build) = crate::build::ResolvedBuild::from_player(player, provider, version) else {
        return (Vec::new(), None);
    };

    let mut charges_used: Vec<u32> = vec![0; build.slots.len()];
    let mut targets: Vec<Vec<(EntityId, u32)>> = vec![Vec::new(); build.slots.len()];
    for activation in activations {
        let pick = build.slots.iter().enumerate().find(|(idx, slot)| {
            if slot.consumable_type.known() != activation.consumable.known() {
                return false;
            }
            match slot.total_charges {
                wowsunpack::game_types::ChargeCount::Unlimited => true,
                wowsunpack::game_types::ChargeCount::Finite(total) => charges_used[*idx] < total,
            }
        });
        let Some((idx, _)) = pick else {
            continue;
        };
        charges_used[idx] = charges_used[idx].saturating_add(1);

        let Some(ConsumableUsageParams::Entity { target_id, .. }) = activation.usage_params else {
            continue;
        };
        let Ok(target) = u32::try_from(target_id).map(EntityId::from) else {
            continue;
        };
        match targets[idx].iter_mut().find(|(id, _)| *id == target) {
            Some((_, count)) => *count = count.saturating_add(1),
            None => targets[idx].push((target, 1)),
        }
    }

    let mut heal_count: Option<u32> = None;
    for (slot, used) in build.slots.iter().zip(charges_used.iter()) {
        if slot.consumable_type.known() == Some(&wowsunpack::game_types::Consumable::RepairParty) {
            heal_count = Some(heal_count.unwrap_or(0).saturating_add(*used));
        }
    }

    let consumables = build
        .slots
        .iter()
        .zip(charges_used)
        .zip(targets)
        .map(|((slot, used), targets)| {
            let display_name = consumable_display_name(&slot.icon_key, &slot.consumable_type_raw, provider);
            let description =
                wowsunpack::game_params::translations::translate_consumable_description(&slot.icon_key, provider)
                    .unwrap_or_default();
            // A target that is not a player's ship has no name to show.
            let recipients = targets
                .into_iter()
                .filter_map(|(target, count)| {
                    let recipient = roster.get(&target)?;
                    Some(ConsumableRecipient {
                        entity_id: target,
                        ship_id: recipient.vehicle().id(),
                        ship_name: provider.localized_name_from_param(recipient.vehicle()),
                        player_name: player_display_name(recipient, provider),
                        count,
                    })
                })
                .collect();
            ConsumableResult {
                display_name,
                description,
                icon_key: slot.icon_key.clone(),
                charges_used: used,
                total_charges: slot.total_charges,
                recipients,
            }
        })
        .collect();

    (consumables, heal_count)
}

/// The name a player is shown under: bots whose username is an `IDS_` key
/// translate to a readable name; humans keep their raw username.
fn player_display_name(player: &Player, provider: &GameMetadataProvider) -> String {
    let state = player.initial_state();
    if state.is_bot() && state.username().starts_with("IDS_") {
        provider
            .localized_name_from_id(&TranslationKey::new(state.username()))
            .unwrap_or_else(|| state.username().to_string())
    } else {
        state.username().to_string()
    }
}

/// Extract one normalized player. Numeric derivations mirror the toolkit's
/// `UiReport::new` exactly; presentation (colors, labels, hover text) is dropped.
fn build_player(
    player: &Player,
    report: &BattleReport,
    provider: &GameMetadataProvider,
    player_results: Option<&Value>,
    roster: &HashMap<EntityId, &Player>,
) -> NormalizedPlayer {
    let vehicle = player.vehicle_entity();
    let state = player.initial_state();
    let vehicle_param = player.vehicle();
    let relation = player.relation();
    let is_self = relation.is_self();

    let species = vehicle_param.species().and_then(|r| r.known().cloned()).expect("ship has no species?");

    let ship_name = provider.localized_name_from_param(vehicle_param);

    let is_test_ship = vehicle_param.data().vehicle_ref().map(|vehicle| vehicle.is_test_ship()).unwrap_or_default();

    let observed_damage = vehicle.map(|v| v.damage().ceil() as u64).unwrap_or(0);
    let observed_kills = vehicle.map(|v| v.frags().len() as i64).unwrap_or(0);

    let (skill_points, num_skills, highest_tier, num_tier_1_skills) = vehicle
        .and_then(|v| v.commander_skills(species))
        .map(|skills| {
            // Skills without a tier have no known cost and add no points.
            let costs: Vec<usize> = skills
                .iter()
                .filter_map(|skill| skill.tier())
                .map(|tiers| tiers.get_for_species(species).get() as usize)
                .collect();
            let points: usize = costs.iter().sum();
            let highest_tier = costs.iter().copied().max();
            let num_tier_1_skills = costs.iter().filter(|cost| **cost == 1).count();

            (points, skills.len(), highest_tier.unwrap_or(0), num_tier_1_skills)
        })
        .unwrap_or((0, 0, 0, 0));
    let skill_info = SkillInfo { skill_points, num_skills, highest_tier, num_tier_1_skills };

    let is_air_carrier = species == Species::AirCarrier;
    let server_results = player_results.map(|pr| extract_server_results(pr, is_air_carrier));

    // Self-player controller fallbacks: the UI shows these when the server omits
    // scouting_damage (spotting) or when there is no resolved results object
    // (potential). Computed regardless of whether server_results is present.
    let (controller_spotting_damage, controller_potential_damage) = if is_self {
        (
            controller_damage(report.self_damage_stats(), DamageStatCategory::Spot),
            controller_damage(report.self_damage_stats(), DamageStatCategory::Agro),
        )
    } else {
        (None, None)
    };

    let achievements = player_results
        .and_then(|pr| pr.get("achievements")?.as_array())
        .map(|achievements_array| {
            achievements_array
                .iter()
                .filter_map(|achievement_info| {
                    // Index defensively: some result formats carry empty or
                    // short arrays, so a malformed entry is skipped, not panicked.
                    let achievement_info = achievement_info.as_array()?;
                    let achievement_id = achievement_info.first()?.as_u64()?;
                    let achievement_count = achievement_info.get(1)?.as_u64()?;

                    let game_param = <GameMetadataProvider as GameParamProvider>::game_param_by_id(
                        provider,
                        (achievement_id as u32).into(),
                    )?;

                    let ParamData::Achievement(achievement_data) = game_param.data() else {
                        return None;
                    };

                    let ui_name = achievement_data.ui_name()?.to_string();
                    let display_name =
                        wowsunpack::game_params::translations::translate_achievement_name(&ui_name, provider)?;
                    let description =
                        wowsunpack::game_params::translations::translate_achievement_description(&ui_name, provider)?;

                    Some(AchievementResult {
                        name: game_param.name().to_string(),
                        display_name,
                        description,
                        icon_key: ui_name,
                        count: achievement_count as usize,
                    })
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();

    // Ribbon keys start with RIBBON_ in the resolved object; iteration order
    // follows the resolved map (sorted by key), so the Vec is deterministic.
    let ribbons = player_results
        .and_then(|pr| pr.as_object())
        .map(|pr_obj| {
            let mut ribbons = Vec::new();
            for (key, value) in pr_obj {
                if !key.starts_with("RIBBON_") {
                    continue;
                }
                let count = value.as_u64().unwrap_or(0);
                if count == 0 {
                    continue;
                }
                let Some(ribbon_translation) = wowsunpack::game_params::translations::translate_ribbon(key, provider)
                else {
                    continue;
                };
                ribbons.push(RibbonResult {
                    name: key.to_string(),
                    display_name: ribbon_translation.display_name,
                    description: ribbon_translation.description,
                    icon_key: ribbon_translation.icon_key,
                    is_subribbon: ribbon_translation.is_subribbon,
                    count,
                });
            }
            ribbons
        })
        .unwrap_or_default();

    let (consumables, heal_count) = resolve_player_consumables(
        player,
        provider,
        report.version(),
        report.active_consumables().get(&state.entity_id()).map(Vec::as_slice).unwrap_or(&[]),
        roster,
    );

    let time_lived_secs = vehicle.and_then(|v| v.death_info()).map(|death_info| death_info.time_lived().as_secs());
    // Absent for a player who never had a ship; `time_lived_secs` cannot say
    // that on its own, since it is also absent for one who survived.
    let survived = vehicle.map(|v| v.death_info().is_none());

    let division_label = report.divisions().get(&state.entity_id()).copied().map(|div| format!("({div})"));
    let division_id = if state.division_id() > 0 { Some(state.division_id() as u32) } else { None };

    let display_name = player_display_name(player, provider);

    NormalizedPlayer {
        entity_id: state.entity_id(),
        db_id: state.db_id(),
        name: state.username().to_string(),
        display_name,
        clan: state.clan().to_string(),
        clan_id: state.clan_id(),
        clan_color_rgb: clan_color_rgb(player),
        realm: state.realm().map(str::to_owned),
        division_id,
        division_label,
        team_id: state.team_id() as u32,
        relation,
        is_self,
        is_bot: state.is_bot(),
        is_abuser: state.is_abuser(),
        ship_index: vehicle_param.index().to_string(),
        ship_id: vehicle_param.id(),
        ship_name,
        ship_nation: vehicle_param.nation().to_string(),
        ship_class: species,
        ship_tier: vehicle_param.data().vehicle_ref().map(|vehicle| vehicle.level()),
        is_test_ship,
        server_results,
        controller_spotting_damage,
        controller_potential_damage,
        observed_results: ObservedResults { damage: observed_damage, kills: observed_kills },
        skill_info,
        build: TranslatedBuild::new(player, provider, &report.version()),
        achievements,
        ribbons,
        consumables,
        supports_received: ReceivedSupports::default(),
        heal_count,
        personal_rating: None,
        match_contribution: None,
        time_lived_secs,
        survived,
        is_hidden_profile: state.is_hidden(),
        connection: connection_note(player, connection_end(report, state.entity_id())),
    }
}

/// When a drop that was never recovered stops counting against the player:
/// their death, else the end of the battle. Both on the clock connection
/// changes are stamped with. `None` for a clock that is not a time.
fn connection_end(report: &BattleReport, vehicle: EntityId) -> Option<Duration> {
    let clock = match report.deaths_by_victim().get(&vehicle) {
        Some(death) => *death,
        None => report.battle_start_clock()? + report.played_duration()?,
    };

    Duration::try_from_secs_f32(clock.seconds()).ok()
}

/// What to say about a player's connection, if anything. `until` is where
/// an unrecovered drop ends; see `connection_end`.
fn connection_note(player: &Player, until: Option<Duration>) -> Option<ConnectionNote> {
    let changes = player.connection_change_info();
    if changes.is_empty() {
        return player.vehicle_entity().is_none().then_some(ConnectionNote::NeverConnected);
    }

    let dropped_while_alive = changes
        .iter()
        .any(|change| change.event_kind() == ConnectionChangeKind::Disconnected && !change.had_death_event());
    if !dropped_while_alive {
        return None;
    }

    let events = changes
        .iter()
        .skip(1)
        .map(|change| ConnectionEvent { at: change.at_game_duration(), kind: change.event_kind() })
        .collect();
    let time_offline = TimeOffline::of(&changes, until);
    Some(ConnectionNote::Interrupted { events, time_offline })
}

/// Second pass: hands each player the support consumables the others sent it, from the
/// recipients each caster's consumables list.
fn attribute_received_supports(players: &mut [NormalizedPlayer]) {
    let mut received: HashMap<EntityId, ReceivedSupports> = HashMap::new();
    for caster in players.iter() {
        for consumable in &caster.consumables {
            for recipient in &consumable.recipients {
                received.entry(recipient.entity_id).or_default().add(ReceivedSupport {
                    display_name: consumable.display_name.clone(),
                    description: consumable.description.clone(),
                    icon_key: consumable.icon_key.clone(),
                    caster_entity_id: caster.entity_id,
                    caster_ship_id: caster.ship_id,
                    caster_ship_name: caster.ship_name.clone(),
                    caster_player_name: caster.display_name.clone(),
                    count: recipient.count,
                });
            }
        }
    }

    for player in players.iter_mut() {
        if let Some(supports) = received.remove(&player.entity_id) {
            player.supports_received = supports;
        }
    }
}

/// Second pass: attribute each player's received damage from the per-victim
/// interactions the attackers recorded, filling the received side and its
/// per-type breakdown. Mirrors the two received-damage passes in `UiReport::new`.
/// attacker db_id -> (damage dealt to victim, 9-field breakdown, full breakdown)
type ReceivedByAttacker = HashMap<AccountId, (u64, Damage, BTreeMap<String, u64>)>;

fn attribute_received_damage(players: &mut [NormalizedPlayer]) {
    // Attributes received damage to a victim from every attacker's dealt-interaction
    // data as long as the victim has server_results, regardless of whether the
    // victim's own resolved object carried an "interactions" key. This differs from
    // the old toolkit gate (which required that key) only for legacy/truncated-format
    // replays; the toolkit re-gates its own PlayerReport.damage_interactions, so the
    // byte-compat export/UI are unaffected. The divergence is confined to this
    // insights ServerResults surface, as consumed by the CLI `normalized` dump.
    // victim db_id -> received-by-attacker map
    let mut all_received: HashMap<AccountId, ReceivedByAttacker> = HashMap::new();

    for this in players.iter() {
        let this_id = this.db_id;
        for attacker in players.iter() {
            let attacker_id = attacker.db_id;
            if attacker_id == this_id {
                continue;
            }
            let Some(sr) = attacker.server_results.as_ref() else {
                continue;
            };
            let Some(interaction) = sr.damage_interactions.get(&this_id) else {
                continue;
            };
            if interaction.damage_dealt == 0 {
                continue;
            }
            all_received.entry(this_id).or_default().insert(
                attacker_id,
                (
                    interaction.damage_dealt,
                    interaction.damage_dealt_by_type.clone(),
                    interaction.damage_dealt_by_type_full.clone(),
                ),
            );
        }
    }

    for player in players.iter_mut() {
        let this_id = player.db_id;
        let Some(received_map) = all_received.remove(&this_id) else {
            continue;
        };
        let Some(sr) = player.server_results.as_mut() else {
            continue;
        };

        // Sum from per-interaction attacker data so all damage types are
        // counted consistently in both numerator and denominator.
        let total_received: u64 = received_map.values().map(|(dmg, _, _)| *dmg).sum();
        // An attacker this player did nothing to has no entry in the player's own results.
        let not_acted_on = DamageInteraction {
            anti_air_damage: sr.anti_air_damage.map(|_| 0),
            planes_killed: sr.planes_killed.map(|_| 0),
            ..DamageInteraction::default()
        };

        for (attacker_id, (received_damage, by_type, by_type_full)) in received_map {
            let interaction = sr.damage_interactions.entry(attacker_id).or_insert_with(|| not_acted_on.clone());
            interaction.damage_received = received_damage;
            interaction.damage_received_by_type = by_type;
            interaction.damage_received_by_type_full = by_type_full;
            if total_received > 0 {
                interaction.damage_received_percentage = (received_damage as f64 / total_received as f64) * 100.0;
            }
        }
    }
}

/// Third pass: compute inverse percentages against the other player's totals.
/// `dealt_inverse` = dealt / victim's total received; `received_inverse` =
/// received / attacker's total dealt.
fn compute_inverse_percentages(players: &mut [NormalizedPlayer]) {
    let totals: HashMap<AccountId, (u64, u64)> = players
        .iter()
        .map(|player| {
            let dealt = player.server_results.as_ref().and_then(|sr| sr.damage).unwrap_or_default();
            let received: u64 = player
                .server_results
                .as_ref()
                .map(|sr| sr.damage_interactions.values().map(|i| i.damage_received).sum())
                .unwrap_or_default();
            (player.db_id, (dealt, received))
        })
        .collect();

    for player in players.iter_mut() {
        let Some(sr) = player.server_results.as_mut() else {
            continue;
        };
        for (other_id, interaction) in sr.damage_interactions.iter_mut() {
            let Some(&(other_dealt, other_received)) = totals.get(other_id) else {
                continue;
            };

            if other_received > 0 && interaction.damage_dealt > 0 {
                interaction.damage_dealt_inverse_percentage =
                    (interaction.damage_dealt as f64 / other_received as f64) * 100.0;
            }

            if other_dealt > 0 && interaction.damage_received > 0 {
                interaction.damage_received_inverse_percentage =
                    (interaction.damage_received as f64 / other_dealt as f64) * 100.0;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn extract_server_results_reads_numbers_and_per_type_interactions() {
        let pr = json!({
            "damage": 50000u64,
            "exp": 1500,
            "raw_exp": 1200,
            "damage_main_ap": 30000u64,
            "damage_main_he": 20000u64,
            "hits_main_ap": 12u64,
            "hits_main_he": 34u64,
            "scouting_damage": 8000u64,
            "agro_art": 100000u64,
            "agro_tpd": 5000u64,
            "received_damage_main_he": 4000u64,
            "received_damage_fire": 1000u64,
            "distance": 42.5,
            "ships_killed": 2,
            "interactions": {
                "111": { "damage_main_ap": 30000u64, "damage_fire": 2000u64, "fires": 3, "citadels": 1, "scouting_damage": 6000u64 },
                "112": { "scouting_damage": 2000u64 }
            }
        });

        let sr = extract_server_results(&pr, false);

        assert_eq!(sr.damage, Some(50000));
        assert_eq!(sr.xp, Some(1500));
        assert_eq!(sr.raw_xp, Some(1200));
        assert_eq!(sr.damage_details.ap, Some(30000));
        assert_eq!(sr.damage_details.he, Some(20000));
        assert_eq!(sr.hits_details.ap, Some(12));
        assert_eq!(sr.hits_details.he, Some(34));
        // Non-carrier relevant hits: main-battery AP + SAP + HE.
        assert_eq!(sr.hits, Some(46));
        assert_eq!(sr.spotting_damage, Some(8000));
        assert_eq!(sr.potential_damage, 105000);
        assert_eq!(sr.potential_damage_details.artillery, 100000);
        assert_eq!(sr.potential_damage_details.torpedoes, 5000);
        assert_eq!(sr.potential_damage_details.planes, 0);
        assert_eq!(
            sr.potential_damage_by_type,
            BTreeMap::from([("agro_art".to_string(), 100000), ("agro_tpd".to_string(), 5000)])
        );
        assert_eq!(sr.received_damage, 5000);
        assert_eq!(sr.received_damage_details.he, Some(4000));
        assert_eq!(sr.received_damage_details.fire, Some(1000));
        assert_eq!(sr.distance_traveled, Some(42.5));
        assert_eq!(sr.kills, Some(2));
        assert_eq!(sr.fires_dealt, Some(3));
        assert_eq!(sr.floods_dealt, Some(0));
        assert_eq!(sr.citadels_dealt, Some(1));
        assert_eq!(sr.crits_dealt, Some(0));

        // Full per-type breakdown maps carry the DAMAGE_/HITS_ constant keys.
        assert_eq!(sr.damage_by_type.get(DAMAGE_MAIN_AP), Some(&30000));
        assert_eq!(sr.damage_by_type.get(DAMAGE_MAIN_HE), Some(&20000));
        assert_eq!(sr.hits_by_type.get(HITS_MAIN_AP), Some(&12));
        assert_eq!(sr.hits_by_type.get(HITS_MAIN_HE), Some(&34));
        assert_eq!(sr.received_damage_by_type.get(DAMAGE_MAIN_HE), Some(&4000));
        assert_eq!(sr.received_damage_by_type.get(DAMAGE_FIRE), Some(&1000));

        let interaction = sr.damage_interactions.get(&AccountId(111)).expect("victim 111 interaction present");
        assert_eq!(interaction.damage_dealt, 32000);
        assert_eq!(interaction.damage_dealt_by_type.ap, Some(30000));
        assert_eq!(interaction.damage_dealt_by_type.fire, Some(2000));
        assert_eq!(interaction.damage_dealt_by_type_full.get(DAMAGE_MAIN_AP), Some(&30000));
        assert_eq!(interaction.damage_dealt_by_type_full.get(DAMAGE_FIRE), Some(&2000));
        assert!((interaction.damage_dealt_percentage - 64.0).abs() < 1e-9);
        assert_eq!(interaction.spotting_damage, 6000);
        assert!((interaction.spotting_damage_percentage.expect("total present") - 75.0).abs() < 1e-9);

        // A victim this player only spotted still gets an interaction.
        let spotted_only = sr.damage_interactions.get(&AccountId(112)).expect("victim 112 interaction present");
        assert_eq!(spotted_only.damage_dealt, 0);
        assert_eq!(spotted_only.spotting_damage, 2000);
        assert!((spotted_only.spotting_damage_percentage.expect("total present") - 25.0).abs() < 1e-9);
    }

    /// The kinds add up over the enemies, damage no key accounts for is listed as other, and the
    /// `_alt_` keys, which repeat part of the others, are not counted again.
    #[test]
    fn anti_air_damage_and_plane_kills_are_split_up() {
        let pr = json!({
            "damage_airdefense": 16_000u64,
            "planes_killed_fighters": 3u64,
            "planes_killed_sfighters": 9u64,
            "planes_killed_by_ship": 10u64,
            "planes_killed_by_plane": 2u64,
            "interactions": {
                "111": {
                    "damage_airdefense": 12_000u64,
                    "damage_fighters_const": 6_000u64,
                    "damage_fighters_alt_const": 6_000u64,
                    "damage_bombers_bubble": 1_500u64,
                    "planes_killed": 12u64
                },
                "112": { "damage_airdefense": 4_000u64, "damage_fighters_const": 4_000u64 }
            }
        });

        let sr = extract_server_results(&pr, false);

        assert_eq!(sr.anti_air_damage, Some(16_000));
        assert_eq!(
            sr.anti_air_damage_by_type,
            BTreeMap::from([
                ("damage_fighters_const".to_string(), 10_000),
                ("damage_bombers_bubble".to_string(), 1_500),
                (ANTI_AIR_DAMAGE_OTHER.to_string(), 4_500),
            ])
        );
        assert_eq!(sr.planes_killed.map(|planes| planes.total()), Some(12));
        assert_eq!(sr.plane_kill_sources, Some(PlaneKillSources { anti_air: 10, aircraft: 2 }));
        let per_enemy = |id: i64| {
            let interaction = &sr.damage_interactions[&AccountId(id)];
            (interaction.anti_air_damage, interaction.planes_killed)
        };
        assert_eq!((per_enemy(111), per_enemy(112)), ((Some(12_000), Some(12)), (Some(4_000), Some(0))));

        let old = extract_server_results(&json!({ "interactions": { "111": { "fires": 1 } } }), false);
        assert_eq!((old.anti_air_damage, old.plane_kill_sources), (None, None), "an old build reports neither");
        assert!(old.anti_air_damage_by_type.is_empty());
        let interaction = &old.damage_interactions[&AccountId(111)];
        assert_eq!((interaction.anti_air_damage, interaction.planes_killed), (None, None));
    }

    #[test]
    fn extract_server_results_without_damage_key_still_populates() {
        // Old-format results can omit `damage` yet carry hits, received damage,
        // and interactions; these must survive the object-existence gate (I1).
        let pr = json!({
            "exp": 10,
            "hits_main_he": 5u64,
            "received_damage_fire": 700u64,
            "interactions": {
                "222": { "damage_main_he": 1200u64, "fires": 2, "scouting_damage": 900u64 }
            }
        });

        let sr = extract_server_results(&pr, false);

        assert_eq!(sr.damage, None);
        assert!(sr.damage_by_type.is_empty(), "no dealt breakdown without a damage key");
        assert_eq!(sr.hits, Some(5));
        assert_eq!(sr.hits_details.he, Some(5));
        assert_eq!(sr.received_damage, 700);
        assert_eq!(sr.received_damage_by_type.get(DAMAGE_FIRE), Some(&700));

        let interaction = sr.damage_interactions.get(&AccountId(222)).expect("victim 222 interaction present");
        assert_eq!(interaction.damage_dealt, 1200);
        assert_eq!(interaction.damage_dealt_by_type_full.get(DAMAGE_MAIN_HE), Some(&1200));
        // With no total `damage`, the dealt percentage stays 0 (matches original).
        assert_eq!(interaction.damage_dealt_percentage, 0.0);
        // With no total `scouting_damage`, the spotting share is unknown.
        assert_eq!(interaction.spotting_damage, 900);
        assert_eq!(interaction.spotting_damage_percentage, None);
        assert_eq!(sr.fires_dealt, Some(2));
        assert_eq!(sr.floods_dealt, Some(0));
        assert_eq!(sr.citadels_dealt, Some(0));
        assert_eq!(sr.crits_dealt, Some(0));
    }

    #[test]
    fn extract_server_results_carrier_relevant_hits_count_air_strikes() {
        // Carriers report relevant hits as rocket/skip strikes, not main battery.
        // `hits_rocket` and `hits_skip` are the server's sums of the parts.
        let pr = json!({
            "damage": 40000u64,
            "hits_main_he": 3u64,
            "hits_rocket": 7u64,
            "hits_rocket_avia": 7u64,
            "hits_skip": 3u64,
            "hits_skip_avia": 2u64,
            "hits_skip_airsupport": 1u64,
        });

        let carrier = extract_server_results(&pr, true);
        assert_eq!(carrier.hits, Some(10), "rocket_avia + skip_avia + skip_airsupport");
        // No `interactions` key on this fixture: all four dealt fields stay None.
        assert_eq!(carrier.fires_dealt, None);
        assert_eq!(carrier.floods_dealt, None);
        assert_eq!(carrier.citadels_dealt, None);
        assert_eq!(carrier.crits_dealt, None);

        let surface = extract_server_results(&pr, false);
        assert_eq!(surface.hits, Some(3), "main-battery HE only for non-carriers");
    }

    /// Weapon variants fold into one group, other categories are left out,
    /// and the total keeps its fractional part until the end.
    #[test]
    fn controller_damage_groups_weapon_variants_of_one_category() {
        use wowsunpack::game_types::DamageStatWeapon;

        let entry = |weapon: DamageStatWeapon, category: DamageStatCategory, total: f64| DamageStatEntry {
            weapon: Recognized::Known(weapon),
            category: Recognized::Known(category),
            count: 1,
            total,
        };
        let stats = [
            entry(DamageStatWeapon::MainAp, DamageStatCategory::Spot, 1000.5),
            entry(DamageStatWeapon::MainAiAp, DamageStatCategory::Spot, 500.25),
            entry(DamageStatWeapon::Torpedo, DamageStatCategory::Spot, 300.0),
            entry(DamageStatWeapon::TorpedoDeep, DamageStatCategory::Spot, 200.0),
            entry(DamageStatWeapon::MainHe, DamageStatCategory::Agro, 9999.0),
        ];

        let spot = controller_damage(&stats, DamageStatCategory::Spot).expect("spotting recorded");
        assert_eq!(spot.total, 2000);
        assert_eq!(
            spot.by_type,
            BTreeMap::from([(ControllerWeaponGroup::MainAp, 1500), (ControllerWeaponGroup::Torpedo, 500)])
        );
        assert_eq!(
            serde_json::to_value(&spot).expect("serializes"),
            json!({ "total": 2000, "by_type": { "main_ap": 1500, "torpedo": 500 } })
        );

        assert!(controller_damage(&stats, DamageStatCategory::Ally).is_none());
    }

    fn change(at_secs: u64, kind: ConnectionChangeKind, dead: bool) -> ConnectionChangeInfo {
        ConnectionChangeInfo::new(Duration::from_secs(at_secs), kind, dead)
    }

    #[test]
    fn connection_history_pairs_each_drop_with_its_recovery() {
        let event = |secs, kind| ConnectionEvent { at: Duration::from_secs(secs), kind };
        let events = vec![
            event(62, ConnectionChangeKind::Disconnected),
            event(70, ConnectionChangeKind::Disconnected),
            event(125, ConnectionChangeKind::Connected),
            event(148, ConnectionChangeKind::Disconnected),
        ];

        assert_eq!(
            ConnectionDrop::from_events(&events).collect::<Vec<_>>(),
            [
                ConnectionDrop {
                    disconnected_at: Duration::from_secs(62),
                    reconnected_at: Some(Duration::from_secs(125)),
                },
                ConnectionDrop { disconnected_at: Duration::from_secs(148), reconnected_at: None },
            ],
        );
        let note = ConnectionNote::Interrupted { events, time_offline: None };
        assert_eq!(
            serde_json::to_value(note).expect("the note serializes"),
            json!({
                "Interrupted": {
                    "events": ["disconnected @ 1:02", "disconnected @ 1:10", "connected @ 2:05", "disconnected @ 2:28"],
                    "time_offline": null,
                }
            })
        );
    }

    #[test]
    fn time_offline_adds_each_drop_while_alive() {
        let changes = [
            change(10, ConnectionChangeKind::Connected, false),
            change(100, ConnectionChangeKind::Disconnected, false),
            change(130, ConnectionChangeKind::Connected, false),
            change(400, ConnectionChangeKind::Disconnected, false),
            change(442, ConnectionChangeKind::Connected, false),
            change(600, ConnectionChangeKind::Disconnected, true),
        ];

        assert_eq!(TimeOffline::of(&changes, None), Some(TimeOffline::new(Duration::from_secs(72))));
    }

    #[test]
    fn an_unrecovered_drop_runs_to_its_end_when_known() {
        let changes = [
            change(10, ConnectionChangeKind::Connected, false),
            change(500, ConnectionChangeKind::Disconnected, false),
        ];

        assert_eq!(
            TimeOffline::of(&changes, Some(Duration::from_secs(590))),
            Some(TimeOffline::new(Duration::from_secs(90)))
        );
        assert_eq!(TimeOffline::of(&changes, None), None);
    }

    #[test]
    fn a_drop_stops_counting_at_death_even_when_recovered_later() {
        let changes = [
            change(10, ConnectionChangeKind::Connected, false),
            change(100, ConnectionChangeKind::Disconnected, false),
            change(200, ConnectionChangeKind::Connected, true),
        ];

        assert_eq!(
            TimeOffline::of(&changes, Some(Duration::from_secs(120))),
            Some(TimeOffline::new(Duration::from_secs(20)))
        );
    }
}

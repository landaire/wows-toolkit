//! Presentation row model built from `NormalizedBattleReport`. Pure: no
//! UI toolkit types anywhere. Colors are `ColorRole` (colors live in
//! `columns.rs`, resolved by cell, not stored per-row). The Dazzle/Incoming
//! Fire Alert skill markers (star/siren glyphs) are kept as plain
//! `has_dazzle`/`has_ifa` booleans rather than dropped, so the render layer
//! can rebuild the glyphs without string-matching hover text. Personal
//! Rating is left `None` here and filled in by a separate
//! `populate_personal_ratings` call once PR reference data is loaded,
//! mirroring `UiReport::populate_personal_ratings`.

use std::collections::HashMap;

use serde_json::Value;
use wows_core::pseudonym;
use wows_core::pseudonym::NameDisplay;
use wows_replay_insights::battle_report::ANTI_AIR_DAMAGE_DESCRIPTIONS;
use wows_replay_insights::battle_report::AchievementResult;
use wows_replay_insights::battle_report::ConnectionNote;
use wows_replay_insights::battle_report::ConsumableResult;
use wows_replay_insights::battle_report::DAMAGE_DESCRIPTIONS;
use wows_replay_insights::battle_report::Damage;
use wows_replay_insights::battle_report::DamageInteraction;
use wows_replay_insights::battle_report::Economics;
use wows_replay_insights::battle_report::HITS_DESCRIPTIONS;
use wows_replay_insights::battle_report::Hits;
use wows_replay_insights::battle_report::Kill;
use wows_replay_insights::battle_report::NormalizedBattleReport;
use wows_replay_insights::battle_report::NormalizedPlayer;
use wows_replay_insights::battle_report::PlaneKillSources;
use wows_replay_insights::battle_report::PotentialDamage;
use wows_replay_insights::battle_report::RECEIVED_DAMAGE_DESCRIPTIONS;
use wows_replay_insights::battle_report::ReceivedSupports;
use wows_replay_insights::battle_report::RibbonResult;
use wows_replay_insights::battle_report::TranslatedBuild;
use wows_replay_insights::match_contribution::MatchContributionResult;
use wows_replay_insights::personal_rating::PersonalRatingData;
use wows_replay_insights::personal_rating::PersonalRatingResult;
use wows_replay_insights::personal_rating::rate_single_battle;
use wows_replays::Rc as ReplayRc;
use wows_replays::ReplayMeta;
use wows_replays::analyzer::battle_controller::BattleResult;
use wows_replays::analyzer::battle_controller::ChatChannel;
use wows_replays::analyzer::battle_controller::GameMessage;
use wows_replays::analyzer::battle_controller::Player;
use wows_replays::types::AccountId;
use wows_replays::types::EntityId;
use wows_replays::types::GameClock;
use wows_replays::types::GameParamId;
use wows_replays::types::Relation;
use wows_replays::types::TeamId;
use wows_toolkit_config::index::rows::TwitchHistory;
use wows_toolkit_viewmodel::breakdown;
use wows_toolkit_viewmodel::breakdown::BreakdownRow;
use wows_toolkit_viewmodel::rating_breakdown::MatchContributionWithheld;
use wows_toolkit_viewmodel::twitch;
use wows_toolkit_viewmodel::twitch::SniperCandidate;
use wowsunpack::data::ResourceLoader;
use wowsunpack::data::TranslationKey;
use wowsunpack::game_params::provider::GameMetadataProvider;
use wowsunpack::game_params::types::GameParamProvider;
use wowsunpack::game_params::types::KnownCrewSkill;
use wowsunpack::game_params::types::Species;
use wowsunpack::rating_scope::RatingScope;

use crate::columns::ReplayColumn;
use crate::damage_mix::DamageLine;
use crate::fire_chance::FireChance;
use crate::links;

/// One player's presentation-ready row: scalars and formatted strings pulled
/// from `NormalizedPlayer`/`ServerResults`. Colors are not stored here; they
/// are derived per-cell in `columns::cell_value` from the plain fields below
/// (relation, division/abuser flags, skill tier, PR category), so this type
/// stays a pure data record.
#[derive(Clone, Debug, PartialEq)]
pub struct PlayerRow {
    pub db_id: AccountId,
    /// The ship's entity in the replay, which kills name it by. Unlike
    /// `db_id`, it tells bots apart.
    pub entity_id: EntityId,
    pub team_id: TeamId,
    pub relation: Relation,
    pub is_self: bool,
    pub is_bot: bool,
    pub is_abuser: bool,
    pub is_test_ship: bool,
    /// User-toggleable per-row NDA override. Always `false` fresh out of
    /// `from_normalized`; the "hide stats" UI action flips it.
    pub manual_stat_hide_toggle: bool,

    pub display_name: String,
    pub clan_tag: Option<String>,
    /// Packed `0xRRGGBB` clan-league color as the game sent it. `None` when
    /// the replay carries none.
    pub clan_color_rgb: Option<u32>,
    pub division_label: Option<String>,
    /// True when this row is in the self player's division, but is not the
    /// self player itself (the "gold name" case).
    pub is_self_division_mate: bool,

    pub ship_name: String,
    pub ship_species_text: String,
    pub ship_class: Species,
    /// The game's nation key for the ship (`"usa"`, `"japan"`), naming its
    /// flag. `None` when the ship's parameters name no nation.
    pub ship_nation: Option<String>,
    /// The ship's `GameParams` id, resolved from `ship_index` via the
    /// metadata provider (`GameParamProvider::game_param_by_index`). `None`
    /// only if the index cannot be resolved against the loaded provider;
    /// used to key `ShipBattleStats` in `populate_personal_ratings`.
    pub ship_id: Option<GameParamId>,
    /// Proxy for "the replay's client observed this ship's vehicle entity"
    /// (`translated_build.is_some()`, which `TranslatedBuild::new` returns
    /// `None` for exactly when `player.vehicle_entity()` is `None`).
    /// `NormalizedPlayer` does not carry the raw flag directly.
    /// `TranslatedBuild::new` also requires a known species, which makes this
    /// proxy narrower than `vehicle.is_some()` in theory; in practice they are
    /// equivalent, because
    /// `NormalizedBattleReport::from_battle_report` already resolves and
    /// `.expect()`s a known species while building `NormalizedPlayer` (see
    /// `battle_report/mod.rs`), so a row with an unrecognized species never
    /// reaches this type at all.
    pub has_vehicle_entity: bool,

    pub base_xp: Option<i64>,
    pub base_xp_text: Option<String>,
    pub raw_xp: Option<i64>,
    pub raw_xp_text: Option<String>,

    pub observed_damage: u64,
    pub observed_damage_text: String,
    pub observed_kills: i64,

    pub actual_damage: Option<u64>,
    pub actual_damage_report: Option<Damage>,
    pub actual_damage_text: Option<String>,
    pub actual_damage_by_type: Option<Vec<DamageLine>>,

    pub hits: Option<u64>,
    pub hits_report: Option<Hits>,
    pub hits_text: Option<String>,
    pub hits_breakdown: Option<Vec<BreakdownRow>>,

    pub spotting_damage: Option<u64>,
    pub spotting_damage_text: Option<String>,
    /// The recording player's per-type split only; the results carry none
    /// for anyone. The per-victim split is in `damage_interactions`.
    pub spotting_damage_breakdown: Option<Vec<BreakdownRow>>,

    pub potential_damage: Option<u64>,
    pub potential_damage_text: Option<String>,
    pub potential_damage_breakdown: Option<Vec<BreakdownRow>>,
    pub potential_damage_report: Option<PotentialDamage>,

    pub received_damage: Option<u64>,
    pub received_damage_text: Option<String>,
    pub received_damage_by_type: Option<Vec<DamageLine>>,
    pub received_damage_report: Option<Damage>,

    /// Damage the ship's own anti-air dealt to aircraft.
    pub anti_air_damage: Option<u64>,
    pub anti_air_damage_text: Option<String>,
    /// By aircraft kind. `None` when nothing was dealt or the results do not split it.
    pub anti_air_damage_breakdown: Option<Vec<BreakdownRow>>,

    /// Aircraft shot down by the ship or by the player's own aircraft.
    pub planes_killed: Option<u64>,
    /// `None` when none was shot down.
    pub planes_killed_by_kind: Option<Vec<BreakdownRow>>,
    /// What shot them down. `None` when the ship's anti-air shot down every one.
    pub planes_killed_by_source: Option<Vec<BreakdownRow>>,

    /// What passed between this player and each other one: damage dealt and
    /// taken, spotting, and aircraft hit and shot down.
    pub damage_interactions: Option<HashMap<AccountId, DamageInteraction>>,

    pub fires: Option<u64>,
    pub floods: Option<u64>,
    pub citadels: Option<u64>,
    pub crits: Option<u64>,

    pub time_lived_secs: Option<u64>,
    pub time_lived_text: Option<String>,

    pub distance_traveled: Option<f64>,

    pub kills: Option<i64>,
    /// Every ship this player destroyed, in kill order. Empty until
    /// `ReplayReportModel::build` joins the report's kills to the rows.
    pub frags: Vec<Kill>,
    /// How this player's ship was destroyed. `None` for a survivor, and for a
    /// death the recording did not see.
    pub death: Option<Kill>,

    pub heal_count: Option<u32>,

    pub skill_points: usize,
    pub num_skills: usize,
    pub highest_tier: usize,
    pub num_tier_1_skills: usize,
    /// "{points}pts ({skills} skills)"; the tower-defense/warning tier icon
    /// is rebuilt from `skill_warning` and `skill_points` by the render layer
    /// (Milestone 2). Dazzle/IFA star/siren markers are not encoded in this
    /// text; see `has_dazzle`/`has_ifa`.
    pub skill_label_text: String,
    pub skill_hover_text: Option<String>,
    /// What is wrong with this captain's skills, when something is. Either
    /// case forces the label to the "bad" colour regardless of point tier.
    /// Mirrors `util::colorize_captain_points`.
    pub skill_warning: Option<SkillWarning>,
    /// Learned captain skills include Dazzle. Mirrors the `has_dazzle` scan
    /// in `util::colorize_captain_points`; the render layer (Milestone 2)
    /// prepends a star glyph when true.
    pub has_dazzle: bool,
    /// Learned captain skills include Incoming Fire Alert. Mirrors the
    /// `has_ifa` scan in `util::colorize_captain_points`; the render layer
    /// (Milestone 2) prepends a siren glyph when true.
    pub has_ifa: bool,

    pub translated_build: Option<TranslatedBuild>,
    pub achievements: Vec<AchievementResult>,
    pub ribbons: Vec<RibbonResult>,
    pub consumables: Vec<ConsumableResult>,
    /// The support consumables other ships sent this player.
    pub supports_received: ReceivedSupports,

    /// Always `None` fresh out of `from_normalized`: PR reference data isn't
    /// loaded at report-construction time. Call
    /// `ReplayReportModel::populate_personal_ratings`
    /// after loading PR data to fill this in. Stays `None` in an unrated
    /// battle.
    pub personal_rating: Option<PersonalRatingResult>,
    /// Whether a rating applies to this row's battle. The same on every row;
    /// kept per row so a cell renders from the row alone.
    pub rating_scope: RatingScope,

    /// Match contribution, rated with the whole battle when the replay is parsed.
    /// `None` when no expected values were loaded then, when the battle is
    /// not Random or Ranked, or when the recording ended before the battle
    /// did. Unlike PR it cannot be filled in later from the row alone.
    pub match_contribution: Option<MatchContributionResult>,

    /// The Actions column's ship-config "Open in browser"/"Copy link" menu
    /// items' target URL, ported from `util::build_ship_config_url`. `None`
    /// fresh out of `from_normalized_player` (building it needs the raw
    /// `Player` + `GameMetadataProvider`, neither of which `NormalizedPlayer`
    /// carries); filled in by `ReplayReportModel::populate_action_links`,
    /// which `None`s it back out whenever the build can't be resolved (no
    /// observed vehicle entity, unrecognized ship, etc.) rather than leaving
    /// a stale value. The app hides the menu item entirely when this is
    /// `None`.
    pub ship_config_url: Option<String>,
    /// The Actions column's "Copy short link" menu item's target URL, ported
    /// from `util::build_short_ship_config_url`. Same `None`-until-populated
    /// lifecycle as `ship_config_url`.
    pub short_ship_config_url: Option<String>,
    /// The Actions column's ShipTool menu item's target URL. Same
    /// `None`-until-populated lifecycle as `ship_config_url`.
    pub shiptool_url: Option<String>,
    /// The Actions column's WoWS-numbers menu item's target URL, ported from
    /// `util::build_wows_numbers_url`. Same `None`-until-populated lifecycle
    /// as `ship_config_url`, though this one only needs a resolvable realm
    /// (no ship build), so it is `Some` far more often.
    pub wows_numbers_url: Option<String>,
    /// Pretty-printed JSON of this row's raw `Player`, for the debug-only
    /// "View Raw Player Metadata" menu item. `None` until
    /// `populate_action_links` runs, and also when serialization fails (never
    /// observed in practice; `Player`'s `Serialize` impl does not fail on any
    /// data it accepts). The app shows the debug menu item only when
    /// this is set and debug mode is on.
    pub raw_metadata_json: Option<String>,

    /// The account hides its own statistics.
    pub is_hidden_profile: bool,
    /// What this player's connection did, when that is worth reporting.
    pub connection: Option<ConnectionNote>,
    /// The recording player's effective fire chance. `None` on every other
    /// row, and on the self row until
    /// [`ReplayReportModel::set_fire_chance`] runs: the analysis needs
    /// the raw battle report and the build's own `assets.bin`, neither
    /// of which a `NormalizedPlayer` carries.
    pub fire_chance: Option<FireChance>,
    /// Twitch logins that were in the monitored channel's chat around this
    /// battle and plausibly name this player. Empty until
    /// [`ReplayReportModel::populate_twitch_candidates`] runs, which needs
    /// observations from the shared database that the report does not carry.
    pub twitch_candidates: Vec<SniperCandidate>,
    /// The earlier battles in which this player was matched to a Twitch chat
    /// login, all-time and without this one. `None` until
    /// [`ReplayReportModel::populate_twitch_history`] runs, for a player never
    /// matched, and always for bots and the self row.
    pub twitch_history: Option<TwitchHistory>,
}

impl PlayerRow {
    /// Mirrors `PlayerReport::should_hide_stats`: true when the user manually
    /// hid this row's stats, or the ship is a test/demo ship and this is not
    /// the self player.
    pub fn should_hide_stats(&self) -> bool {
        self.manual_stat_hide_toggle || (!self.relation.is_self() && self.is_test_ship)
    }

    /// Replaces the name, the clan tag, the earlier Twitch logins, the
    /// players its support consumables went to and the players that sent it
    /// support consumables with their pseudonyms.
    pub fn anonymize(&mut self) {
        self.display_name = pseudonym::player_name(&self.display_name);
        self.clan_tag = self.clan_tag.as_deref().map(bracketed_pseudonym_tag);
        self.twitch_history =
            self.twitch_history.as_ref().map(|history| twitch::shown_history(history, NameDisplay::Pseudonym));
        let recipients = self.consumables.iter_mut().flat_map(|consumable| consumable.recipients.iter_mut());
        for recipient in recipients {
            recipient.player_name = pseudonym::player_name(&recipient.player_name);
        }
        for support in self.supports_received.iter_mut() {
            support.caster_player_name = pseudonym::player_name(&support.caster_player_name);
        }
    }
}

/// One in-game chat message, presentation-ready: bot/no-relation sender name
/// and message text are already translated, the message body is already
/// HTML-decoded, and the clan tag/color are plain (no brackets, no
/// `Rc<Player>`). Carries the fields of
/// `wows_replays::analyzer::battle_controller::GameMessage` the chat view
/// reads, minus `entity_id` (never read) and the `Rc<Player>` handle itself (not
/// `Send`; every field the render layer needs is copied out of it here,
/// during the background parse, before the model crosses back to the UI
/// thread).
#[derive(Clone, Debug)]
pub struct ChatMessage {
    pub clock: GameClock,
    /// `None` for a message with no resolvable team relation to the self
    /// player (matches `GameMessage::sender_relation`); rendered gray.
    pub sender_relation: Option<Relation>,
    /// Already translated when the sender is a bot or has no relation
    /// (`metadata_provider.localized_name_from_id`); otherwise the raw
    /// in-game name, exactly as `build_replay_chat_content` resolves it.
    pub sender_name: String,
    /// The sender's account. `None` for a bot, a system source or a sender
    /// with no resolved `Player`.
    pub sender_account: Option<AccountId>,
    pub channel: ChatChannel,
    /// Already HTML-decoded, and already translated when the sender is a bot
    /// or has no relation, same gating as `sender_name`.
    pub message: String,
    /// The sender's clan tag with no surrounding brackets (`Player::clan()`);
    /// `None` when the sender is clanless or has no resolved `Player`.
    pub clan_tag: Option<String>,
    /// `Some` exactly when `clan_tag` is (mirrors `clan_color_for_player`).
    pub clan_color: Option<ClanColor>,
}

impl ChatMessage {
    /// Replaces a player sender's name and clan tag with their pseudonyms. A
    /// sender with no relation is a system source, whose label stays.
    pub fn anonymize(&mut self) {
        if self.sender_relation.is_none() {
            return;
        }

        self.sender_name = pseudonym::player_name(&self.sender_name);
        self.clan_tag = self.clan_tag.as_deref().map(pseudonym::clan_tag);
    }
}

/// The colour a chat clan tag is drawn in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClanColor {
    /// The clan league's colour, packed as `0xRRGGBB`.
    League(u32),
    /// Older replays omit the league colour; the tag takes the player's own
    /// team-relation colour (via `Player::relation`, not the message's
    /// `sender_relation`), which the app
    /// resolves from its palette.
    Relation(Relation),
}

/// Mirrors `clan_color_for_player`: the clan-league color read from the
/// player's raw `clanColor` property, or the player's relation for a replay
/// that omits it.
fn clan_color_for_player(player: &Player) -> ClanColor {
    match player.initial_state().raw_with_names().get("clanColor").and_then(|c| c.as_i64()) {
        Some(clan_color) => ClanColor::League((clan_color & 0xFF_FFFF) as u32),
        None => ClanColor::Relation(player.relation()),
    }
}

/// Builds the presentation-ready chat log from a battle report's raw
/// `&[GameMessage]` (`wows_battle_world::report::BattleReport::game_chat`).
/// Translates and decodes each message; rendering is left to the chat view.
pub fn build_chat_messages(messages: &[GameMessage], metadata_provider: &GameMetadataProvider) -> Vec<ChatMessage> {
    messages.iter().map(|message| chat_message_from_game_message(message, metadata_provider)).collect()
}

fn chat_message_from_game_message(message: &GameMessage, metadata_provider: &GameMetadataProvider) -> ChatMessage {
    let GameMessage { clock, sender_relation, sender_name, channel, message: text, entity_id: _, player } = message;

    // Bots and senders with no resolvable relation get their name and
    // message translated as localization keys; everyone else's text is used
    // verbatim (aside from the HTML decode below), exactly matching
    // `build_replay_chat_content`.
    let is_bot_or_unrelated = sender_relation.is_none() || player.as_ref().is_some_and(|p| p.is_bot());
    // Bots share account 0, and a sender with no relation is a system source.
    let sender_account = player.as_ref().filter(|_| !is_bot_or_unrelated).map(|player| player.initial_state().db_id());
    let translated_name = is_bot_or_unrelated
        .then(|| metadata_provider.localized_name_from_id(&TranslationKey::new(sender_name.as_str())))
        .flatten();
    let translated_text = is_bot_or_unrelated
        .then(|| metadata_provider.localized_name_from_id(&TranslationKey::new(text.as_str())))
        .flatten();

    let decoded_text = escaper::decode_html(text.as_str()).unwrap_or_else(|_| text.clone());

    let (clan_tag, clan_color) = match player {
        Some(player) if !player.initial_state().clan().is_empty() => {
            (Some(player.initial_state().clan().to_string()), Some(clan_color_for_player(player)))
        }
        _ => (None, None),
    };

    ChatMessage {
        clock: *clock,
        sender_relation: *sender_relation,
        sender_name: translated_name.unwrap_or_else(|| sender_name.clone()),
        sender_account,
        channel: channel.clone(),
        message: translated_text.unwrap_or(decoded_text),
        clan_tag,
        clan_color,
    }
}

/// What a battle is called where one name has to do: the replay tab's title,
/// and the messages about a battle that landed. The map alone when the ship
/// is not known.
pub fn battle_title(ship: &str, map: &str) -> String {
    if ship.is_empty() { map.to_owned() } else { format!("{ship} - {map}") }
}

/// `[TAG]` with the bare tag replaced by its pseudonym.
fn bracketed_pseudonym_tag(tag: &str) -> String {
    let bare = tag.strip_prefix('[').and_then(|inner| inner.strip_suffix(']')).unwrap_or(tag);

    format!("[{}]", pseudonym::clan_tag(bare))
}

/// Whether `row` can carry earlier Twitch chat matches: bots share account 0,
/// and the self row is named by their own chat.
fn shows_twitch_history(row: &PlayerRow) -> bool {
    !row.is_bot && !row.is_self && row.db_id.raw() != 0
}

/// A replay's player table: rows plus the outcome and the active column set.
/// `columns` starts as every `ReplayColumn` (mirroring `UiReport::new`'s
/// initial full list); callers apply `columns::default_columns(&settings)` to
/// filter the optional ones.
pub struct ReplayReportModel {
    pub self_team: TeamId,
    pub rows: Vec<PlayerRow>,
    pub battle_result: Option<BattleResult>,
    /// `None` when MC applies to the battle and either was rated or was never
    /// attempted.
    pub match_contribution_withheld: Option<MatchContributionWithheld>,
    pub columns: Vec<ReplayColumn>,
    /// Translated map name (`NormalizedBattleReport::metadata.map`), used by
    /// the per-replay dock panel's tab title ("{ship} - {map}").
    pub map: String,
    /// The replay's in-game chat log, presentation-ready. Empty for a replay
    /// with no chat activity.
    pub chat: Vec<ChatMessage>,
    /// When the battle was played, which is the middle of the window the
    /// Twitch chip looks for chat sightings in.
    pub timestamp: jiff::Timestamp,
    /// What match this was, for the line under the header.
    pub context: MatchContext,
    /// The recording player's credits and experience. `None` without private
    /// results, or when the results were read through another build's constants.
    pub economics: Option<Economics>,
}

/// The subdued line under the outcome: who was recording, and which match.
///
/// Read off the battle report.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MatchContext {
    /// The recording player's clan tag, already bracketed. `None` when
    /// clanless.
    pub clan_tag: Option<String>,
    pub player_name: String,
    /// The recording player's account. `None` when the report names no
    /// recording player.
    pub player_account: Option<AccountId>,
    /// The battle type, translated (Random Battle, Ranked, ...).
    pub game_type: String,
    /// The build the replay was recorded on, as the game writes it.
    pub version: String,
    pub game_mode: String,
    pub map: String,
}

impl MatchContext {
    /// Replaces the recording player's name and clan tag with their
    /// pseudonyms.
    pub fn anonymize(&mut self) {
        if !self.player_name.is_empty() {
            self.player_name = pseudonym::player_name(&self.player_name);
        }
        self.clan_tag = self.clan_tag.as_deref().map(bracketed_pseudonym_tag);
    }
}

impl ReplayReportModel {
    /// Builds the presentation model from a normalized battle report. `meta`
    /// and `constants` are accepted for parity with the background-load
    /// bundle the Milestone 5 loader already has on hand; both are fully
    /// folded into `normalized` by the time this runs, so neither is read
    /// here. `chat_messages` is the battle report's raw chat log
    /// (`BattleReport::game_chat`), translated into `ReplayReportModel::chat`
    /// via `build_chat_messages`. `players` is the same battle report's raw
    /// `Player` list (`BattleReport::players`); `NormalizedPlayer` does not
    /// carry the raw `Player` itself, so it is threaded straight through to
    /// `populate_action_links` to fill in the Actions column's URLs/raw
    /// metadata (see `PlayerRow::ship_config_url`'s field doc).
    pub fn from_normalized(
        normalized: &NormalizedBattleReport,
        _meta: &ReplayMeta,
        metadata_provider: &GameMetadataProvider,
        _constants: &Value,
        chat_messages: &[GameMessage],
        players: &[ReplayRc<Player>],
    ) -> Self {
        let mut model = Self::build(
            normalized,
            |species| {
                metadata_provider
                    .localized_name_from_id(&TranslationKey::new(species.translation_id()))
                    .unwrap_or_else(|| species.name().to_string())
            },
            |ship_index| metadata_provider.game_param_by_index(ship_index).map(|param| param.id()),
            |game_type| wowsunpack::game_params::translations::translate_game_mode(game_type, metadata_provider),
        );
        model.chat = build_chat_messages(chat_messages, metadata_provider);
        model.populate_action_links(players, metadata_provider);
        model
    }

    /// Fills in each row's Actions-column URLs and raw-metadata JSON from the
    /// battle report's raw `Player` list. Split out from `from_normalized`
    /// (rather than folded into `PlayerRow::from_normalized_player`) because
    /// building these needs the raw `Player` + `GameMetadataProvider`,
    /// neither of which `NormalizedPlayer` carries.
    ///
    /// Joined by position: `NormalizedBattleReport::from_battle_report` builds
    /// one row per `BattleReport::players()` entry in that order, and bots all
    /// share account id 0, so an id would land every bot's links on one row.
    pub fn populate_action_links(&mut self, players: &[ReplayRc<Player>], metadata_provider: &GameMetadataProvider) {
        for (row, player) in self.rows.iter_mut().zip(players) {
            row.ship_config_url = links::build_ship_config_url(player, metadata_provider);
            row.short_ship_config_url = links::build_short_ship_config_url(player, metadata_provider);
            row.shiptool_url = links::build_shiptool_url(player, metadata_provider);
            row.wows_numbers_url = links::build_wows_numbers_url(player);
            row.raw_metadata_json = serde_json::to_string_pretty(player.as_ref()).ok();
        }
    }

    /// Provider-free core of `from_normalized`. Split out so the row-mapping
    /// logic (self-row identification, damage/hit/xp scalars, NDA-relevant
    /// fields, breakdown gating) is unit-testable without a real
    /// `GameMetadataProvider`, which needs loaded game data and cannot be
    /// cheaply fabricated in a test.
    fn build(
        normalized: &NormalizedBattleReport,
        species_text: impl Fn(Species) -> String,
        ship_id: impl Fn(&str) -> Option<GameParamId>,
        game_type_text: impl Fn(&str) -> String,
    ) -> Self {
        let self_player = normalized.players.iter().find(|p| p.is_self);
        let self_team =
            self_player.map(|p| TeamId::from(p.team_id)).expect("normalized battle report carries no self player");
        let self_division_id = self_player.and_then(|p| p.division_id);
        let self_db_id = self_player.map(|p| p.db_id);

        let rating_scope = normalized.metadata.rating_scope();

        let mut rows: Vec<PlayerRow> = normalized
            .players
            .iter()
            .map(|np| {
                PlayerRow::from_normalized_player(
                    np,
                    self_division_id,
                    self_db_id,
                    species_text(np.ship_class),
                    ship_id(&np.ship_index),
                    rating_scope,
                )
            })
            .collect();
        attach_kills(&mut rows, &normalized.kills);

        ReplayReportModel {
            self_team,
            rows,
            battle_result: normalized.metadata.resolved_battle_result(),
            match_contribution_withheld: MatchContributionWithheld::of_report(normalized),
            columns: ReplayColumn::ALL.to_vec(),
            map: normalized.metadata.map.clone(),
            timestamp: normalized.metadata.timestamp,
            chat: Vec::new(),
            context: MatchContext {
                clan_tag: self_player.filter(|p| !p.clan.is_empty()).map(|p| format!("[{}]", p.clan)),
                player_name: self_player.map(|p| p.display_name.clone()).unwrap_or_default(),
                player_account: self_player.map(|p| p.db_id),
                game_type: game_type_text(&normalized.metadata.game_type),
                version: normalized.metadata.version.to_path(),
                game_mode: normalized.metadata.game_mode.clone(),
                map: normalized.metadata.map.clone(),
            },
            economics: normalized.economics,
        }
    }

    /// Rates any row the parse left unrated, unless the battle is unrated.
    ///
    /// The parse rates the report itself, which is where these rows and the
    /// export both take their ratings from; this covers only the case where
    /// the expected values arrived while a replay was already parsing. It
    /// reaches the rows, not the export, which was written during that parse
    /// -- so an export from such a tab carries no ratings until it is
    /// reopened. Startup loads the table before any replay can be opened, so
    /// that window is not one a user meets.
    pub fn populate_personal_ratings(&mut self, pr_data: &PersonalRatingData) {
        let is_win = matches!(self.battle_result, Some(BattleResult::Win(_)));

        for row in &mut self.rows {
            if row.personal_rating.is_some() || !row.rating_scope.is_rated() {
                continue;
            }
            let Some(ship_id) = row.ship_id else {
                continue;
            };
            let Some(actual_damage) = row.actual_damage else {
                continue;
            };

            row.personal_rating = rate_single_battle(pr_data, ship_id, actual_damage, row.kills.unwrap_or(0), is_win);
        }
    }

    /// Puts the recording player's effective fire chance on their own row.
    ///
    /// Only the self row carries one: the statistic is about the shells this
    /// client fired, and a replay observes nobody else's.
    pub fn set_fire_chance(&mut self, fire_chance: Option<FireChance>) {
        let Some(row) = self.rows.iter_mut().find(|row| row.is_self) else { return };
        row.fire_chance = fire_chance;
    }

    /// Flags the rows whose names plausibly appeared in the monitored
    /// channel's chat around this battle.
    ///
    /// `observations` is every login seen and when, which is what the shared
    /// database holds; the window and the name match are
    /// `wows_toolkit_viewmodel::twitch`.
    pub fn populate_twitch_candidates(&mut self, observations: &[(String, jiff::Timestamp)]) {
        for row in &mut self.rows {
            let seen = observations.iter().map(|(login, at)| (login.as_str(), *at));
            row.twitch_candidates =
                wows_toolkit_viewmodel::twitch::sniper_candidates(seen, &row.display_name, self.timestamp);
        }
    }

    /// The accounts whose earlier Twitch chat matches the table shows: every
    /// row but the bots, which share account 0, and the self row, whom their
    /// own chat names.
    pub fn twitch_history_accounts(&self) -> Vec<AccountId> {
        self.rows.iter().filter(|row| shows_twitch_history(row)).map(|row| row.db_id).collect()
    }

    /// Puts each row's earlier Twitch chat matches on it, from `history` keyed
    /// by account.
    pub fn populate_twitch_history(&mut self, history: &HashMap<AccountId, TwitchHistory>) {
        for row in &mut self.rows {
            row.twitch_history = shows_twitch_history(row).then(|| history.get(&row.db_id).cloned()).flatten();
        }
    }

    /// Replaces every player name and clan tag with its pseudonym. Twitch
    /// candidates keep the matches made against the real names.
    pub fn anonymize(&mut self) {
        for row in &mut self.rows {
            row.anonymize();
        }
        for message in &mut self.chat {
            message.anonymize();
        }
        self.context.anonymize();
    }
}

const NUM_SKILLS_IN_TIER: usize = 6;

/// What is wrong with a captain's skills, when something is.
///
/// Two separate cases in `util::colorize_captain_points`, each with its own
/// glyph: they are different mistakes and the table says which.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkillWarning {
    /// Every point spent in tier 1.
    TowerDefense,
    /// Points spent, but none above tier 2.
    NoHighTier,
}

struct SkillLabel {
    text: String,
    hover: Option<String>,
    warning: Option<SkillWarning>,
}

/// Ported from `util::colorize_captain_points`: text/hover/warning only, no
/// icon glyphs or color (those are Milestone 2 concerns, derived from
/// `warning`/`skill_points` by `columns::cell_value`).
fn build_skill_label(
    skill_points: usize,
    num_skills: usize,
    highest_tier: usize,
    num_tier_1_skills: usize,
    has_dazzle: bool,
    has_ifa: bool,
) -> SkillLabel {
    let mut extra_hover_text = Vec::new();
    if has_dazzle {
        extra_hover_text.push("Dazzle");
    }
    if has_ifa {
        extra_hover_text.push("IFA");
    }
    let text = format!("{skill_points}pts ({num_skills} skills)");

    if num_tier_1_skills == NUM_SKILLS_IN_TIER {
        let default_text = "Player is playing tower defense with their skills";
        let hover = if extra_hover_text.is_empty() {
            default_text.to_string()
        } else {
            format!("{default_text} and has {}", extra_hover_text.join(", "))
        };
        return SkillLabel { text, hover: Some(hover), warning: Some(SkillWarning::TowerDefense) };
    }

    if highest_tier <= 2 && skill_points >= 6 {
        let default_text = "Player has no skills above tier 2";
        let hover = if extra_hover_text.is_empty() {
            default_text.to_string()
        } else {
            format!("{default_text} and has {}", extra_hover_text.join(", "))
        };
        return SkillLabel { text, hover: Some(hover), warning: Some(SkillWarning::NoHighTier) };
    }

    let hover =
        if extra_hover_text.is_empty() { None } else { Some(format!("Player has {}", extra_hover_text.join(", "))) };
    SkillLabel { text, hover, warning: None }
}

/// Whether the learned captain skills include Dazzle / Incoming Fire Alert,
/// read from the skill grid (`TranslatedBuild::new` already flags `learned`
/// per skill), matching the raw-`commander_skills` scan in
/// `util::colorize_captain_points`.
fn captain_extras(build: Option<&TranslatedBuild>) -> (bool, bool) {
    let Some(rows) = build.and_then(|b| b.captain_skills.as_ref()) else {
        return (false, false);
    };

    let mut has_dazzle = false;
    let mut has_ifa = false;
    for row in rows {
        for skill in &row.skills {
            if !skill.learned {
                continue;
            }
            match KnownCrewSkill::recognize(&skill.internal_name, skill.skill_type).known() {
                Some(KnownCrewSkill::Dazzle) => has_dazzle = true,
                Some(KnownCrewSkill::IncomingFireAlert) => has_ifa = true,
                _ => {}
            }
        }
    }
    (has_dazzle, has_ifa)
}

/// Comma-groups an integer for display (English/default grouping only).
/// `1234567 -> "1,234,567"`.
pub fn separate_number<T: Into<i128>>(n: T) -> String {
    let n: i128 = n.into();
    let neg = n < 0;
    let digits = n.unsigned_abs().to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    if neg {
        out.insert(0, '-');
    }
    out
}

/// The lines a per-type breakdown lists, in the description table's own
/// order. Values group the way every other number in this app does, which
/// is why the shared helper is given no locale.
fn breakdown_rows<F: Fn(&str) -> u64>(descriptions: &[(&str, &str)], get: F) -> Vec<BreakdownRow> {
    breakdown::rows(descriptions, None, get)
}

impl PlayerRow {
    fn from_normalized_player(
        np: &NormalizedPlayer,
        self_division_id: Option<u32>,
        self_db_id: Option<AccountId>,
        ship_species_text: String,
        ship_id: Option<GameParamId>,
        rating_scope: RatingScope,
    ) -> Self {
        let is_self_division_mate = match (self_division_id, self_db_id) {
            (Some(self_div), Some(self_id)) => self_id != np.db_id && np.division_id == Some(self_div),
            _ => false,
        };

        let clan_tag = (!np.clan.is_empty()).then(|| format!("[{}]", np.clan));

        let server = np.server_results.as_ref();

        let (base_xp, base_xp_text) = match server.and_then(|sr| sr.xp) {
            Some(xp) => (Some(xp), Some(separate_number(xp))),
            None => (None, None),
        };
        let (raw_xp, raw_xp_text) = match server.and_then(|sr| sr.raw_xp) {
            Some(raw_xp) => (Some(raw_xp), Some(separate_number(raw_xp))),
            None => (None, None),
        };

        let observed_damage = np.observed_results.damage;
        let observed_damage_text = separate_number(observed_damage);

        let (actual_damage, actual_damage_report, actual_damage_text, actual_damage_by_type) = match server {
            Some(sr) if sr.damage.is_some() => {
                let damage_number = sr.damage.expect("damage present");
                let text = separate_number(damage_number);
                // The map holds only the types dealt; an absent key is none.
                let lines = DamageLine::from_results(&DAMAGE_DESCRIPTIONS, |key| {
                    sr.damage_by_type.get(key).copied().unwrap_or(0)
                });
                (Some(damage_number), Some(sr.damage_details.clone()), Some(text), Some(lines))
            }
            _ => (None, None, None, None),
        };

        let (hits, hits_report, hits_text, hits_breakdown) = match server {
            Some(sr) => {
                let hits_number = sr.hits.unwrap_or(0);
                let text = separate_number(hits_number);
                let lines = breakdown_rows(&HITS_DESCRIPTIONS, |key| sr.hits_by_type.get(key).copied().unwrap_or(0));
                (sr.hits, Some(sr.hits_details.clone()), Some(text), Some(lines))
            }
            None => (None, None, None, None),
        };

        let (received_damage, received_damage_text, received_damage_by_type, received_damage_report) = match server {
            Some(sr) => {
                let total = sr.received_damage;
                let text = separate_number(total);
                let lines = DamageLine::from_results(&RECEIVED_DAMAGE_DESCRIPTIONS, |key| {
                    sr.received_damage_by_type.get(key).copied().unwrap_or(0)
                });
                (Some(total), Some(text), Some(lines), Some(sr.received_damage_details.clone()))
            }
            None => (None, None, None, None),
        };

        let spotting_damage = np.spotting_damage();
        let spotting_damage_text = spotting_damage.map(separate_number);
        let spotting_damage_breakdown =
            np.spotting_damage_breakdown().map(|split| breakdown::damage_rows(&split, None));

        let potential_damage = np.potential_damage();
        let potential_damage_text = potential_damage.map(separate_number);
        let potential_damage_breakdown =
            np.potential_damage_breakdown().map(|split| breakdown::damage_rows(&split, None));
        let potential_damage_report = server.map(|sr| sr.potential_damage_details.clone());

        let anti_air_damage = server.and_then(|sr| sr.anti_air_damage);
        let anti_air_damage_text = anti_air_damage.map(separate_number);
        let anti_air_damage_breakdown = server
            .map(|sr| {
                breakdown_rows(&ANTI_AIR_DAMAGE_DESCRIPTIONS, |key| {
                    sr.anti_air_damage_by_type.get(key).copied().unwrap_or(0)
                })
            })
            .filter(|lines| !lines.is_empty());

        let planes = server.and_then(|sr| sr.planes_killed);
        let planes_killed = planes.map(|planes| planes.total());
        let planes_killed_by_kind =
            planes.map(|planes| breakdown::counted_rows(&planes.by_kind(), None)).filter(|lines| !lines.is_empty());
        let planes_killed_by_source =
            server.and_then(|sr| sr.plane_kill_sources).filter(|sources| sources.aircraft > 0).map(|sources| {
                let PlaneKillSources { anti_air, aircraft } = sources;
                breakdown::counted_rows(&[("Anti-Air", anti_air), ("Own Aircraft", aircraft)], None)
            });

        let time_lived_secs = np.time_lived_secs;
        let time_lived_text = time_lived_secs.map(|secs| format!("{}:{:02}", secs / 60, secs % 60));

        // `fires_dealt` is `Some` exactly when the resolved object carried an
        // interactions map, matching the old `interactions`-key gate.
        let (fires, floods, citadels, crits, damage_interactions) = match server {
            Some(sr) if sr.fires_dealt.is_some() => (
                sr.fires_dealt,
                sr.floods_dealt,
                sr.citadels_dealt,
                sr.crits_dealt,
                Some(sr.damage_interactions.clone()),
            ),
            _ => (None, None, None, None, None),
        };

        let distance_traveled = server.and_then(|sr| sr.distance_traveled);
        let kills = server.and_then(|sr| sr.kills);

        // TranslatedBuild::new returns None exactly when player.vehicle_entity()
        // is None (or the species is unrecognized), so its presence stands in
        // for "this replay observed the vehicle entity".
        let has_vehicle_entity = np.build.is_some();

        let (has_dazzle, has_ifa) = captain_extras(np.build.as_ref());
        let skill_label = build_skill_label(
            np.skill_info.skill_points,
            np.skill_info.num_skills,
            np.skill_info.highest_tier,
            np.skill_info.num_tier_1_skills,
            has_dazzle,
            has_ifa,
        );

        PlayerRow {
            db_id: np.db_id,
            entity_id: np.entity_id,
            team_id: TeamId::from(np.team_id),
            relation: np.relation,
            is_self: np.is_self,
            is_bot: np.is_bot,
            is_abuser: np.is_abuser,
            is_test_ship: np.is_test_ship,
            manual_stat_hide_toggle: false,
            display_name: np.display_name.clone(),
            clan_tag,
            clan_color_rgb: np.clan_color_rgb,
            division_label: np.division_label.clone(),
            is_self_division_mate,
            ship_name: np.ship_display_name(),
            ship_species_text,
            ship_class: np.ship_class,
            ship_nation: (!np.ship_nation.is_empty()).then(|| np.ship_nation.clone()),
            ship_id,
            has_vehicle_entity,
            base_xp,
            base_xp_text,
            raw_xp,
            raw_xp_text,
            observed_damage,
            observed_damage_text,
            observed_kills: np.observed_results.kills,
            actual_damage,
            actual_damage_report,
            actual_damage_text,
            actual_damage_by_type,
            hits,
            hits_report,
            hits_text,
            hits_breakdown,
            spotting_damage,
            spotting_damage_text,
            spotting_damage_breakdown,
            potential_damage,
            potential_damage_text,
            potential_damage_breakdown,
            potential_damage_report,
            received_damage,
            received_damage_text,
            received_damage_by_type,
            received_damage_report,
            anti_air_damage,
            anti_air_damage_text,
            anti_air_damage_breakdown,
            planes_killed,
            planes_killed_by_kind,
            planes_killed_by_source,
            damage_interactions,
            fires,
            floods,
            citadels,
            crits,
            time_lived_secs,
            time_lived_text,
            distance_traveled,
            kills,
            frags: Vec::new(),
            death: None,
            heal_count: np.heal_count,
            skill_points: np.skill_info.skill_points,
            num_skills: np.skill_info.num_skills,
            highest_tier: np.skill_info.highest_tier,
            num_tier_1_skills: np.skill_info.num_tier_1_skills,
            skill_label_text: skill_label.text,
            skill_hover_text: skill_label.hover,
            skill_warning: skill_label.warning,
            has_dazzle,
            has_ifa,
            translated_build: np.build.clone(),
            achievements: np.achievements.clone(),
            ribbons: np.ribbons.clone(),
            consumables: np.consumables.clone(),
            supports_received: np.supports_received.clone(),
            // PR data isn't loaded at report-construction time; see the
            // field doc and `ReplayReportModel::populate_personal_ratings`.
            personal_rating: np.personal_rating.clone(),
            rating_scope,
            match_contribution: np.match_contribution.clone(),
            // Needs the raw `Player`, which `NormalizedPlayer` does not
            // carry; see the field docs and `populate_action_links`.
            ship_config_url: None,
            short_ship_config_url: None,
            shiptool_url: None,
            wows_numbers_url: None,
            raw_metadata_json: None,
            fire_chance: None,
            is_hidden_profile: np.is_hidden_profile,
            connection: np.connection.clone(),
            twitch_candidates: Vec::new(),
            twitch_history: None,
        }
    }
}

/// Puts each kill on its killer's and its victim's rows, joined by entity
/// since bots share an account id. A victim keeps only its first death, as
/// `BattleReport::deaths_by_victim` does in a scenario with respawns.
fn attach_kills(rows: &mut [PlayerRow], kills: &[Kill]) {
    for kill in kills {
        if let Some(killer) = kill.killer
            && let Some(row) = rows.iter_mut().find(|row| row.entity_id == killer)
        {
            row.frags.push(kill.clone());
        }
        if let Some(row) = rows.iter_mut().find(|row| row.entity_id == kill.victim)
            && row.death.is_none()
        {
            row.death = Some(kill.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use wowsunpack::rating_scope::RatedBattle;

    use super::*;
    use crate::test_support;

    #[test]
    fn separate_number_groups_by_thousands() {
        assert_eq!(separate_number(1_234_567i64), "1,234,567");
        assert_eq!(separate_number(0i64), "0");
        assert_eq!(separate_number(999i64), "999");
        assert_eq!(separate_number(1_000i64), "1,000");
        assert_eq!(separate_number(-1_234_567i64), "-1,234,567");
        assert_eq!(separate_number(50_000u64), "50,000");
    }

    #[test]
    fn from_normalized_builds_one_row_per_player_and_identifies_self() {
        let normalized = test_support::fixture_normalized_battle_report();

        let model = ReplayReportModel::build(
            &normalized,
            |species| species.name().to_string(),
            |_ship_index| None,
            str::to_string,
        );

        assert_eq!(model.rows.len(), 2);
        assert_eq!(model.self_team, TeamId::from(0i64));
        assert_eq!(model.columns.len(), ReplayColumn::ALL.len());

        let self_row = model.rows.iter().find(|r| r.is_self).expect("self row present");
        assert_eq!(self_row.db_id, AccountId(1));
        assert_eq!(self_row.actual_damage, Some(50_000));
        assert_eq!(self_row.actual_damage_text.as_deref(), Some("50,000"));
    }

    /// Two bots share account 0, so only the entity tells which one made a
    /// kill. A victim keeps only its first death, since a scenario with
    /// respawns can destroy one ship twice.
    #[test]
    fn kills_join_the_rows_of_their_killer_and_victim_by_entity() {
        let mut normalized = test_support::fixture_normalized_battle_report();
        let bot = |entity: u32| NormalizedPlayer {
            entity_id: EntityId::from(entity),
            is_bot: true,
            ..test_support::base_normalized_player(0, Relation::new(2), false)
        };
        normalized.players.extend([bot(30), bot(31)]);
        let kill = |killer: Option<u32>, victim: u32, secs: u64| Kill {
            killer: killer.map(EntityId::from),
            victim: EntityId::from(victim),
            cause: None,
            at: Some(std::time::Duration::from_secs(secs)),
        };
        normalized.kills =
            vec![kill(Some(31), 1, 100), kill(Some(1), 30, 200), kill(None, 31, 300), kill(Some(2), 1, 400)];

        let model =
            ReplayReportModel::build(&normalized, |species| species.name().to_string(), |_| None, str::to_string);
        let row = |entity: u32| model.rows.iter().find(|row| row.entity_id == EntityId::from(entity)).expect("row");

        assert_eq!(row(31).frags, [kill(Some(31), 1, 100)], "the second bot made the first kill");
        assert!(row(30).frags.is_empty(), "the first bot made none");
        assert_eq!(row(30).death, Some(kill(Some(1), 30, 200)));
        assert_eq!(row(31).death, Some(kill(None, 31, 300)), "a death with no killer still counts");
        assert_eq!(row(1).frags, [kill(Some(1), 30, 200)]);
        assert_eq!(row(1).death, Some(kill(Some(31), 1, 100)), "only the first death");
        assert_eq!(row(2).frags, [kill(Some(2), 1, 400)]);
        assert_eq!(row(2).death, None, "a survivor");
    }

    #[test]
    fn from_normalized_populates_breakdowns_only_when_server_results_exist() {
        let normalized = test_support::fixture_normalized_battle_report();
        let model = ReplayReportModel::build(
            &normalized,
            |species| species.name().to_string(),
            |_ship_index| None,
            str::to_string,
        );

        let self_row = model.rows.iter().find(|r| r.is_self).expect("self row present");
        assert!(self_row.actual_damage_report.is_some());
        assert!(self_row.actual_damage_by_type.is_some());
        assert!(self_row.received_damage_report.is_some());
        assert_eq!(self_row.fires, Some(1));

        let enemy_row = model.rows.iter().find(|r| !r.is_self).expect("enemy row present");
        assert!(enemy_row.actual_damage.is_none());
        assert!(enemy_row.actual_damage_report.is_none());
        assert!(enemy_row.actual_damage_by_type.is_none());
        assert!(enemy_row.fires.is_none());
    }

    /// Without a results object the recording player's spotting and potential
    /// totals come from the controller, and so do their per-type lines.
    #[test]
    fn the_self_controller_fallback_carries_its_breakdown() {
        use std::collections::BTreeMap;

        use wows_replay_insights::battle_report::ControllerDamage;
        use wows_replay_insights::battle_report::ControllerWeaponGroup;

        let mut normalized = test_support::fixture_normalized_battle_report();
        let self_player = normalized.players.iter_mut().find(|p| p.is_self).expect("self player present");
        self_player.server_results = None;
        self_player.controller_spotting_damage = Some(ControllerDamage {
            total: 3_000,
            by_type: BTreeMap::from([(ControllerWeaponGroup::MainAp, 2_000), (ControllerWeaponGroup::Torpedo, 1_000)]),
        });
        self_player.controller_potential_damage =
            Some(ControllerDamage { total: 9_000, by_type: BTreeMap::from([(ControllerWeaponGroup::MainHe, 9_000)]) });

        let model = ReplayReportModel::build(
            &normalized,
            |species| species.name().to_string(),
            |_ship_index| None,
            str::to_string,
        );
        let self_row = model.rows.iter().find(|r| r.is_self).expect("self row present");

        assert_eq!(self_row.spotting_damage, Some(3_000));
        assert_eq!(
            self_row.spotting_damage_breakdown,
            Some(vec![
                BreakdownRow { label: "AP".to_string(), value: "2,000".to_string() },
                BreakdownRow { label: "Torps".to_string(), value: "1,000".to_string() },
            ])
        );
        assert_eq!(self_row.potential_damage, Some(9_000));
        assert_eq!(
            self_row.potential_damage_breakdown,
            Some(vec![BreakdownRow { label: "HE".to_string(), value: "9,000".to_string() }])
        );
        assert!(self_row.potential_damage_report.is_none());
    }

    #[test]
    fn should_hide_stats_matches_manual_toggle_or_non_self_test_ship() {
        let mut row = test_support::base_row(1, Relation::new(1), false);
        assert!(!row.should_hide_stats());

        row.is_test_ship = true;
        assert!(row.should_hide_stats(), "non-self test ship should hide stats");

        row.is_test_ship = false;
        row.manual_stat_hide_toggle = true;
        assert!(row.should_hide_stats(), "manual toggle should hide stats");

        let self_test_ship = PlayerRow { is_test_ship: true, ..test_support::base_row(1, Relation::new(0), true) };
        assert!(!self_test_ship.should_hide_stats(), "self player's own test ship is never hidden");
    }

    /// The two skill mistakes are told apart, because the table draws a
    /// different glyph for each.
    #[test]
    fn a_captain_s_two_skill_mistakes_are_reported_separately() {
        use super::SkillWarning;

        // Six skills, all tier 1.
        let tower = build_skill_label(6, 6, 1, 6, false, false);
        assert_eq!(tower.warning, Some(SkillWarning::TowerDefense));

        // Points spent, nothing above tier 2.
        let shallow = build_skill_label(10, 5, 2, 0, false, false);
        assert_eq!(shallow.warning, Some(SkillWarning::NoHighTier));

        // A build with neither problem.
        let fine = build_skill_label(21, 7, 4, 1, false, false);
        assert_eq!(fine.warning, None);
    }

    /// A login close enough to a name, seen inside the window, flags that
    /// row and no other.
    #[test]
    fn a_chat_login_that_names_a_row_flags_it() {
        let battle_at = jiff::Timestamp::from_second(1_700_000_000).expect("a valid instant");
        let mut model = ReplayReportModel {
            self_team: TeamId::from(0i64),
            rows: vec![
                PlayerRow {
                    display_name: "harvey635".to_string(),
                    ..test_support::base_row(1, Relation::new(0), true)
                },
                PlayerRow {
                    display_name: "somebodyelse".to_string(),
                    ..test_support::base_row(2, Relation::new(2), false)
                },
            ],
            battle_result: None,
            match_contribution_withheld: None,
            columns: ReplayColumn::ALL.to_vec(),
            map: "Test Map".to_string(),
            chat: Vec::new(),
            context: MatchContext::default(),
            economics: None,
            timestamp: battle_at,
        };

        let seen_at = battle_at + jiff::SignedDuration::from_mins(5);
        let far_away = battle_at + jiff::SignedDuration::from_mins(120);
        model.populate_twitch_candidates(&[
            ("harvey_635".to_string(), seen_at),
            ("harvey635".to_string(), far_away),
            ("stranger".to_string(), seen_at),
        ]);

        let flagged: Vec<&str> =
            model.rows[0].twitch_candidates.iter().map(|candidate| candidate.login.as_str()).collect();
        assert_eq!(flagged, vec!["harvey_635"], "only the in-window login that names the row counts");
        assert!(model.rows[1].twitch_candidates.is_empty(), "a row nobody named is not flagged");
    }

    /// Earlier Twitch matches land on the rows of the accounts they name, and
    /// never on a bot or the self row, whose accounts are not even asked for.
    #[test]
    fn twitch_history_reaches_only_the_rows_it_can_describe() {
        use wows_toolkit_config::index::rows::TwitchLogin;

        let battle_at = jiff::Timestamp::from_second(1_700_000_000).expect("a valid instant");
        let mut model = ReplayReportModel {
            self_team: TeamId::from(0i64),
            rows: vec![
                test_support::base_row(1, Relation::new(0), true),
                test_support::base_row(2, Relation::new(2), false),
                test_support::base_row(3, Relation::new(2), false),
                PlayerRow { is_bot: true, ..test_support::base_row(0, Relation::new(2), false) },
            ],
            battle_result: None,
            match_contribution_withheld: None,
            columns: ReplayColumn::ALL.to_vec(),
            map: "Test Map".to_string(),
            chat: Vec::new(),
            context: MatchContext::default(),
            economics: None,
            timestamp: battle_at,
        };
        assert_eq!(model.twitch_history_accounts(), [AccountId(2), AccountId(3)]);

        let earlier =
            TwitchHistory { battles: 2, logins: vec![TwitchLogin("viewer".to_owned())], last_seen: battle_at };
        let history: HashMap<AccountId, TwitchHistory> =
            [AccountId(0), AccountId(1), AccountId(2)].into_iter().map(|account| (account, earlier.clone())).collect();
        model.populate_twitch_history(&history);

        let carried: Vec<bool> = model.rows.iter().map(|row| row.twitch_history.is_some()).collect();
        assert_eq!(carried, [false, true, false, false], "only the matched player who is neither self nor a bot");
    }

    /// Anonymizing swaps every shown name and tag and every earlier Twitch
    /// login, keeps a clanless row clanless, and leaves the Twitch matches
    /// made against the real names.
    #[test]
    fn anonymizing_swaps_names_tags_and_earlier_twitch_logins_and_keeps_twitch_matches() {
        let battle_at = jiff::Timestamp::from_second(1_700_000_000).expect("a valid instant");
        let mut model = ReplayReportModel {
            self_team: TeamId::from(0i64),
            rows: vec![
                PlayerRow {
                    display_name: "harvey635".to_string(),
                    clan_tag: Some("[WTK]".to_string()),
                    ..test_support::base_row(1, Relation::new(0), true)
                },
                PlayerRow {
                    display_name: "somebodyelse".to_string(),
                    ..test_support::base_row(2, Relation::new(2), false)
                },
            ],
            battle_result: None,
            match_contribution_withheld: None,
            columns: ReplayColumn::ALL.to_vec(),
            map: "Test Map".to_string(),
            chat: Vec::new(),
            context: MatchContext {
                clan_tag: Some("[WTK]".to_string()),
                player_name: "harvey635".to_string(),
                ..MatchContext::default()
            },
            timestamp: battle_at,
            economics: None,
        };
        model.populate_twitch_candidates(&[("harvey_635".to_string(), battle_at)]);
        model.rows[1].twitch_history = Some(TwitchHistory {
            battles: 1,
            logins: vec![wows_toolkit_config::index::rows::TwitchLogin("somebody_tv".to_string())],
            last_seen: battle_at,
        });

        model.anonymize();

        let fake_tag = format!("[{}]", pseudonym::clan_tag("WTK"));
        assert_eq!(model.rows[0].display_name, pseudonym::player_name("harvey635"));
        assert_eq!(model.rows[0].clan_tag.as_deref(), Some(fake_tag.as_str()));
        assert_eq!(model.rows[1].clan_tag, None, "a clanless row stays clanless");
        assert_eq!(model.context.player_name, model.rows[0].display_name, "the header names the same pseudonym");
        assert_eq!(model.context.clan_tag.as_deref(), Some(fake_tag.as_str()));
        assert_eq!(model.rows[0].twitch_candidates.len(), 1, "the Twitch match made on the real name stays");
        let earlier = model.rows[1].twitch_history.as_ref().expect("the earlier match stays");
        assert_eq!(
            earlier.logins.iter().map(|login| login.0.as_str()).collect::<Vec<_>>(),
            [pseudonym::player_name("somebody_tv")],
            "under its login's pseudonym"
        );
    }

    /// The fixture battle as `game_type`/`match_group`, rated against expected
    /// values that exactly match the self row's stats (50,000 damage, 1 kill,
    /// a win), which land PR at the 700+300+150 baseline.
    fn model_rated_as(game_type: &str, match_group: &str) -> ReplayReportModel {
        use wows_replay_insights::personal_rating::ExpectedValuesData;
        use wows_replay_insights::personal_rating::PersonalRatingData;
        use wows_replay_insights::personal_rating::ShipExpectedValues;
        use wows_replay_insights::personal_rating::ShipExpectedValuesEntry;

        let mut normalized = test_support::fixture_normalized_battle_report();
        normalized.metadata.game_type = game_type.to_string();
        normalized.metadata.match_group = match_group.to_string();
        let self_ship_id = GameParamId::from(3_374_266_064u64);
        let mut model = ReplayReportModel::build(
            &normalized,
            |species| species.name().to_string(),
            |_ship_index| Some(self_ship_id),
            str::to_string,
        );
        model.battle_result = Some(BattleResult::Win(0));

        let mut expected = HashMap::new();
        expected.insert(
            self_ship_id.raw().to_string(),
            ShipExpectedValuesEntry::Values(ShipExpectedValues {
                average_damage_dealt: 50_000.0,
                average_frags: 1.0,
                win_rate: 100.0,
            }),
        );
        let mut pr_data = PersonalRatingData::new();
        pr_data.load(ExpectedValuesData { time: 0, data: expected });

        model.populate_personal_ratings(&pr_data);
        model
    }

    #[test]
    fn populate_personal_ratings_computes_pr_from_row_ship_id_damage_and_win() {
        use wows_replay_insights::personal_rating::PersonalRatingCategory;

        let model = model_rated_as("RandomBattle", "pvp");

        let self_row = model.rows.iter().find(|r| r.is_self).expect("self row present");
        let pr = self_row.personal_rating.as_ref().expect("PR should be computed for the self row");
        assert!((pr.pr - 1150.0).abs() < 1e-6, "expected PR 1150, got {}", pr.pr);
        assert_eq!(pr.category, PersonalRatingCategory::Average);

        // The enemy row has no `actual_damage` (no server results in the
        // fixture), so `populate_personal_ratings` leaves it untouched.
        let enemy_row = model.rows.iter().find(|r| !r.is_self).expect("enemy row present");
        assert!(enemy_row.personal_rating.is_none());
    }

    #[test]
    fn only_random_and_ranked_battles_are_rated() {
        let rated = |game_type: &str, match_group: &str| {
            let model = model_rated_as(game_type, match_group);
            let self_row = model.rows.iter().find(|r| r.is_self).expect("self row present");
            (self_row.rating_scope, self_row.personal_rating.as_ref().map(|pr| pr.pr.round()))
        };

        assert_eq!(rated("RandomBattle", "pvp"), (RatingScope::Rated(RatedBattle::Random), Some(1150.0)));
        assert_eq!(rated("RankedBattle", "ranked"), (RatingScope::Rated(RatedBattle::Ranked), Some(1150.0)));
        assert_eq!(rated("", "ranked"), (RatingScope::Rated(RatedBattle::Ranked), Some(1150.0)));
        assert_eq!(rated("CooperativeBattle", "cooperative"), (RatingScope::Unrated, None));
        assert_eq!(rated("EventBattle", "event"), (RatingScope::Unrated, None));
        assert_eq!(rated("", "pve"), (RatingScope::Unrated, None));
    }

    #[test]
    fn populate_personal_ratings_skips_rows_that_already_have_a_pr() {
        use wows_replay_insights::personal_rating::PersonalRatingData;

        let mut row = test_support::base_row(1, Relation::new(0), true);
        row.ship_id = Some(GameParamId::from(1u64));
        row.actual_damage = Some(10_000);
        row.personal_rating = Some(PersonalRatingResult::new(999.0));
        let mut model = ReplayReportModel {
            self_team: TeamId::from(0i64),
            rows: vec![row],
            battle_result: Some(BattleResult::Win(0)),
            match_contribution_withheld: None,
            columns: ReplayColumn::ALL.to_vec(),
            map: "Test Map".to_string(),
            chat: Vec::new(),
            timestamp: jiff::Timestamp::UNIX_EPOCH,
            context: MatchContext::default(),
            economics: None,
        };

        // Unloaded PR data would make `calculate_pr` return `None` for any
        // fresh computation, so a non-None result here proves the
        // already-computed row was left alone rather than recomputed.
        model.populate_personal_ratings(&PersonalRatingData::new());

        assert_eq!(model.rows[0].personal_rating.as_ref().map(|pr| pr.pr), Some(999.0));
    }

    /// Needs local game data to build a real `GameMetadataProvider` (species
    /// translation lookups require loaded game params + scripts, which
    /// cannot be cheaply fabricated). Run with, e.g.:
    ///
    /// ```text
    /// WOWS_REPLAY_INSPECTOR_TEST_GAME_DIR=G:\wows_builds\13.11.0 \
    /// WOWS_REPLAY_INSPECTOR_TEST_VERSION="13, 11, 0, 12668706" \
    /// cargo test -p wows-toolkit-replay-data -- --ignored from_normalized_resolves_species_text_from_a_real_provider
    /// ```
    ///
    /// See `reference_test_replays_and_builds.md` for the build-directory
    /// convention. The rest of the mapping logic (row count, self
    /// identification, damage/hits/xp scalars, NDA-relevant breakdown
    /// gating) is covered by the fabricated-fixture tests above, which need
    /// no game data.
    #[test]
    #[ignore = "needs a local game build directory; see the doc comment for the run command"]
    fn from_normalized_resolves_species_text_from_a_real_provider() {
        use wowsunpack::game_params::provider::GameMetadataProvider;

        let game_dir = std::env::var("WOWS_REPLAY_INSPECTOR_TEST_GAME_DIR")
            .expect("set WOWS_REPLAY_INSPECTOR_TEST_GAME_DIR to a dumped game build directory");
        let version_str = std::env::var("WOWS_REPLAY_INSPECTOR_TEST_VERSION").expect(
            "set WOWS_REPLAY_INSPECTOR_TEST_VERSION to a clientVersionFromExe string, e.g. \"13, 11, 0, 12668706\"",
        );
        let version = wowsunpack::data::Version::from_client_exe(&version_str);

        let resources = wowsunpack::game_data::load_game_resources(std::path::Path::new(&game_dir), &version)
            .expect("failed to load game resources from WOWS_REPLAY_INSPECTOR_TEST_GAME_DIR");
        let provider =
            GameMetadataProvider::from_vfs(&resources.vfs).expect("failed to build GameMetadataProvider from the VFS");

        let normalized = test_support::fixture_normalized_battle_report();
        let meta = test_support::fixture_replay_meta();
        let constants = serde_json::Value::Null;

        let model = ReplayReportModel::from_normalized(&normalized, &meta, &provider, &constants, &[], &[]);

        assert_eq!(model.rows.len(), normalized.players.len());
        let self_row = model.rows.iter().find(|r| r.is_self).expect("self row present");
        assert!(!self_row.ship_species_text.is_empty(), "provider-backed species text should resolve to a real string");
    }
}

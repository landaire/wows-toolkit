//! Pure assembly of the two-line replay-listing row: which stats win when both
//! the index and an in-memory parse have an opinion, and how the two lines read
//! for each grouping mode.
//!
//! The UI draws the assembled lines with its own text layout.

use jiff::Timestamp;
use jiff::tz::TimeZone;
use wows_core::pseudonym;
use wows_core::rating_scope::RatingScope;
use wows_replays::ReplayMeta;
use wows_replays::ReplayMetaRef;
use wows_replays::types::GameParamId;
use wows_toolkit_config::ReplayGrouping;
use wows_toolkit_config::index::rows::DivisionMate;
use wows_toolkit_config::index::rows::MatchHit;
use wows_toolkit_config::index::rows::MatchOutcome;
use wows_toolkit_config::index::rows::RecordCredits;
use wows_toolkit_config::index::rows::RowSummary;
use wows_toolkit_config::index::rows::TwitchChatter;
use wows_toolkit_config::index::rows::stored_rating_scope;
use wowsunpack::data::ResourceLoader;
use wowsunpack::game_params::provider::GameMetadataProvider;
use wt_translations::t;

use crate::formatting::separate_number;

/// What a listing keeps for one replay file: the raw metadata fields its row
/// draws, and nothing else.
///
/// A hydrated `Replay` holds an `Arc<GameMetadataProvider>` and an
/// `Arc<GameConstants>` for the build it was recorded on, plus the whole packet
/// stream. Keeping one per listed file makes a directory spanning thirty builds
/// hold thirty builds' game data resident. These fields are translated at draw
/// time against the currently loaded metadata provider, which is also what
/// makes a locale change show up without re-reading anything.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListedReplay {
    /// The perspective player's ship. `None` for a spectator recording.
    pub ship_id: Option<GameParamId>,
    pub map_name: String,
    /// `ReplayMeta::gameType`, empty when the replay carries none.
    pub game_type: String,
    pub scenario: String,
    /// Raw `dd.mm.yyyy HH:MM:SS` from the replay meta.
    pub date_time: String,
    /// The build the replay was recorded on, from
    /// `ReplayMeta::clientVersionFromExe`. `None` when the header names none
    /// or names one that will not parse. Read so a listing can warm the
    /// build its replays actually need, which is not always the installed
    /// one.
    pub build: Option<u32>,
    /// Whether the battle is a Random or Ranked one, from `gameType` and `matchGroup`, so an
    /// unindexed replay classifies too.
    pub rating_scope: RatingScope,
}

impl ListedReplay {
    pub fn from_meta(meta: &ReplayMeta) -> Self {
        let game_type = meta.gameType.clone().unwrap_or_default();
        // An absent matchGroup names no group, which classifies as unrated, as the index does.
        let rating_scope = stored_rating_scope(&game_type, meta.matchGroup.as_deref().unwrap_or(""));

        ListedReplay {
            ship_id: meta.vehicles.iter().find(|vehicle| vehicle.relation == 0).map(|vehicle| vehicle.shipId),
            map_name: meta.mapName.clone(),
            game_type,
            scenario: meta.scenario.clone(),
            date_time: meta.dateTime.clone(),
            build: wowsunpack::data::Version::try_from_client_exe(&meta.clientVersionFromExe)
                .and_then(|version| version.build)
                .map(|build| build.get()),
            rating_scope,
        }
    }

    /// Same extraction from the borrowed metadata parse, so bulk directory
    /// scans only allocate the handful of fields a row keeps.
    pub fn from_meta_ref(meta: &ReplayMetaRef<'_>) -> Self {
        // Absent gameType renders as an empty mode column, matching `from_meta`.
        let game_type = meta.gameType.clone().map(std::borrow::Cow::into_owned).unwrap_or_default();
        let rating_scope = stored_rating_scope(&game_type, meta.matchGroup.as_deref().unwrap_or(""));

        ListedReplay {
            ship_id: meta.vehicles.iter().find(|vehicle| vehicle.relation == 0).map(|vehicle| vehicle.shipId),
            map_name: meta.mapName.clone().into_owned(),
            game_type,
            scenario: meta.scenario.clone().into_owned(),
            date_time: meta.dateTime.clone().into_owned(),
            build: wowsunpack::data::Version::try_from_client_exe(&meta.clientVersionFromExe)
                .and_then(|version| version.build)
                .map(|build| build.get()),
            rating_scope,
        }
    }
}

/// Identity fields lifted off a `Replay` before any layout work.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowIdentity {
    pub ship: String,
    pub map: String,
    pub scenario: String,
    pub mode: String,
    /// Raw `dd.mm.yyyy HH:MM:SS` from the replay meta.
    pub date_time: String,
}

impl RowIdentity {
    /// The `HH:MM:SS` half of `date_time`, or the whole string when it does not
    /// split (a meta field we do not control).
    fn time_part(&self) -> &str {
        self.date_time.split(' ').nth(1).unwrap_or(&self.date_time)
    }
}

/// Drops a trailing `:SS` from a `HH:MM:SS`-shaped string, leaving anything
/// else untouched. `Replay::game_time()` is the raw `dateTime` field from
/// replay metadata, whose exact shape is not guaranteed across game versions,
/// so this only acts once two-digit groups are confirmed on both sides of the
/// last two colons (a plain `HH:MM` has only one colon, so its `MM` is never
/// mistaken for seconds). No fixed-width slicing, so a shorter or
/// differently-shaped string is returned unchanged rather than panicking.
fn strip_seconds(time: &str) -> &str {
    let two_digits = |s: &str| s.len() == 2 && s.bytes().all(|b| b.is_ascii_digit());

    let Some(last_colon) = time.rfind(':') else { return time };
    let seconds = &time[last_colon + 1..];
    if !two_digits(seconds) {
        return time;
    }

    let rest = &time[..last_colon];
    let Some(prev_colon) = rest.rfind(':') else { return time };
    let minutes = &rest[prev_colon + 1..];
    if !two_digits(minutes) {
        return time;
    }

    rest
}

/// When a battle started, as a listing row outside a date group writes it:
/// `dd.mm.yyyy HH:MM` local time. Written in the replay header's format first,
/// so the seconds go as they do from the row of the same replay.
pub fn listed_date_time(at: Timestamp) -> String {
    const HEADER_DATE_FORMAT: &str = "%d.%m.%Y %H:%M:%S";

    let header = at.to_zoned_datetime(TimeZone::system()).strftime(HEADER_DATE_FORMAT).to_string();

    strip_seconds(&header).to_owned()
}

/// Stats read off a fully parsed replay held in memory.
pub struct ParsedStats {
    pub outcome: MatchOutcome,
    pub damage: Option<u64>,
    pub kills: Option<i64>,
    pub in_division: bool,
}

/// What the row draws once precedence has been applied.
#[derive(Debug, Clone, PartialEq)]
pub struct RowStats {
    pub outcome: MatchOutcome,
    pub damage: Option<u64>,
    pub kills: Option<i64>,
    pub survived: Option<bool>,
    /// The recording player's credits. From the index on either branch: a parsed
    /// report in the listing carries none.
    pub credits: Option<RecordCredits>,
    pub in_division: bool,
    /// The other players who shared the division, for the hover tooltip. Always
    /// empty on the parsed branch: a parsed report carries no mate roster.
    pub division_mates: Vec<DivisionMate>,
    /// The other players seen in Twitch chat during the battle. From the index
    /// on either branch: a parsed report carries no Twitch matches.
    pub twitch_chatters: Vec<TwitchChatter>,
    /// False only when neither an index summary nor a parsed report exists.
    pub known: bool,
}

impl RowStats {
    /// Replaces the division mates' and Twitch chatters' names, clan tags and
    /// logins with their pseudonyms.
    pub fn anonymize(&mut self) {
        for mate in &mut self.division_mates {
            mate.player_name = pseudonym::player_name(&mate.player_name);
            mate.clan = pseudonym::clan_tag(&mate.clan);
        }
        for chatter in &mut self.twitch_chatters {
            chatter.player_name = pseudonym::player_name(&chatter.player_name);
            chatter.login.0 = pseudonym::player_name(&chatter.login.0);
        }
    }
}

/// A parsed report in memory is fresher than the index for everything it
/// carries, so it wins. Survival is the exception: `PlayerReport` records
/// `time_lived_secs` and no survival flag, so that field always comes from the
/// index regardless of what is parsed.
pub fn resolve_row_stats(parsed: Option<ParsedStats>, summary: Option<&RowSummary>) -> RowStats {
    let survived = summary.and_then(|s| s.self_survived);
    let credits = summary.and_then(|s| s.self_credits);
    // No summary means the index has not seen the battle, so there is no match to show.
    let twitch_chatters = summary.map_or_else(Vec::new, |s| s.twitch_chatters.clone());
    match parsed {
        Some(parsed) => RowStats {
            outcome: parsed.outcome,
            damage: parsed.damage,
            kills: parsed.kills,
            survived,
            credits,
            in_division: parsed.in_division,
            division_mates: Vec::new(),
            twitch_chatters,
            known: true,
        },
        None => match summary {
            // A division id with nobody else recorded in it is not a division:
            // deriving the flag from the mate list keeps the glyph and the
            // tooltip consistent, rather than the glyph firing on a division_id
            // whose mate line would then render empty.
            Some(s) => RowStats {
                outcome: s.outcome,
                damage: s.self_damage,
                kills: s.self_kills,
                survived,
                credits,
                in_division: !s.division_mates.is_empty(),
                division_mates: s.division_mates.clone(),
                twitch_chatters,
                known: true,
            },
            None => RowStats {
                outcome: MatchOutcome::Unknown,
                damage: None,
                kills: None,
                survived: None,
                credits: None,
                in_division: false,
                division_mates: Vec::new(),
                twitch_chatters,
                known: false,
            },
        },
    }
}

/// Line 1: what match this is. Each grouping omits the field its group header
/// already states.
pub fn identity_line(identity: &RowIdentity, grouping: ReplayGrouping) -> String {
    match grouping {
        ReplayGrouping::Ship => identity.map.clone(),
        ReplayGrouping::Date | ReplayGrouping::None => format!("{} - {}", identity.ship, identity.map),
    }
}

/// The timestamp half of line 2: just the time when the group header already
/// states the date, the full `dd.mm.yyyy HH:MM` otherwise. Seconds are
/// dropped in both cases so the value cannot be misread as a match duration.
fn timestamp_for(identity: &RowIdentity, grouping: ReplayGrouping) -> String {
    match grouping {
        ReplayGrouping::Date => strip_seconds(identity.time_part()).to_string(),
        ReplayGrouping::Ship | ReplayGrouping::None => strip_seconds(&identity.date_time).to_string(),
    }
}

/// Line 2 as drawn: icons instead of words, so adjacent stats never read as
/// one phrase (a word-based "0 kills sunk" was misread as "2 sunk"). Survival
/// is not shown here at all; it costs no row width in the hover tooltip
/// instead. The timestamp carries a clock glyph and drops its seconds so it
/// cannot be misread as a match duration.
pub fn stats_line(identity: &RowIdentity, stats: &RowStats, grouping: ReplayGrouping, locale: Option<&str>) -> String {
    stats_line_parts(identity, stats, grouping, locale)
        .iter()
        .map(|part| match part {
            LinePart::Text(text) => text.as_str(),
            LinePart::Glyph(glyph) => glyph.codepoint(),
        })
        .collect()
}

/// One piece of an assembled line.
///
/// A caller whose text font carries the icon glyphs draws the joined
/// [`stats_line`] and is done; one that draws its icons apart draws the
/// parts, mapping each [`LineGlyph`] to its own icon.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinePart {
    Text(String),
    Glyph(LineGlyph),
}

/// An icon that introduces a figure on the stats line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineGlyph {
    Clock,
    Crosshair,
    Sword,
}

impl LineGlyph {
    /// The Phosphor codepoint for a caller whose text font carries them.
    pub fn codepoint(self) -> &'static str {
        match self {
            Self::Clock => crate::glyphs::CLOCK,
            Self::Crosshair => crate::glyphs::CROSSHAIR_SIMPLE,
            Self::Sword => crate::glyphs::SWORD,
        }
    }
}

/// The stats line in pieces: which figures it carries, in what order, and
/// which glyph introduces each.
pub fn stats_line_parts(
    identity: &RowIdentity,
    stats: &RowStats,
    grouping: ReplayGrouping,
    locale: Option<&str>,
) -> Vec<LinePart> {
    let when = timestamp_for(identity, grouping);

    if !stats.known {
        return vec![
            LinePart::Text(format!("{}  ", t!("ui-replay-row_not_indexed"))),
            LinePart::Glyph(LineGlyph::Clock),
            LinePart::Text(format!(" {when}")),
        ];
    }

    // Two spaces separate the figures, and the timestamp always closes the
    // line, so each figure carries its own trailing separator.
    let mut parts = Vec::new();
    if let Some(damage) = stats.damage {
        parts.push(LinePart::Glyph(LineGlyph::Crosshair));
        parts.push(LinePart::Text(format!(" {}  ", separate_number(damage, locale))));
    }
    if let Some(kills) = stats.kills {
        parts.push(LinePart::Glyph(LineGlyph::Sword));
        parts.push(LinePart::Text(format!(" {kills}  ")));
    }
    parts.push(LinePart::Glyph(LineGlyph::Clock));
    parts.push(LinePart::Text(format!(" {when}")));
    parts
}

/// The word-based equivalent of [`stats_line`], used only for the hover
/// tooltip so the icon convention stays discoverable and the translation keys
/// stay in use.
fn stats_words(stats: &RowStats, when: &str, locale: Option<&str>) -> String {
    if !stats.known {
        return format!("{}  {when}", t!("ui-replay-row_not_indexed"));
    }

    let mut parts: Vec<String> = Vec::new();
    if let Some(damage) = stats.damage {
        parts.push(separate_number(damage, locale));
    }
    if let Some(kills) = stats.kills {
        parts.push(t!("ui-replay-row_kills", count = kills).to_string());
    }
    match stats.survived {
        Some(true) => parts.push(t!("ui-replay-row_survived").to_string()),
        Some(false) => parts.push(t!("ui-replay-row_sunk").to_string()),
        None => {}
    }
    parts.push(when.to_string());
    parts.join("  ")
}

/// The division member list line, formatted `[CLAN] Name` per member when the
/// member has a clan and bare `Name` otherwise. `None` when there are no
/// mates, so the tooltip never shows an empty division line.
fn division_line(stats: &RowStats) -> Option<String> {
    let members = division_members(stats)?;
    Some(t!("ui-replay-row_division", members = members).to_string())
}

/// The division mates, `[CLAN] Name` per member where there is a clan and a
/// bare name otherwise. `None` when the row has no mates.
fn division_members(stats: &RowStats) -> Option<String> {
    if stats.division_mates.is_empty() {
        return None;
    }
    let members = stats
        .division_mates
        .iter()
        .map(|m| if m.clan.is_empty() { m.player_name.clone() } else { format!("[{}] {}", m.clan, m.player_name) })
        .collect::<Vec<_>>()
        .join(", ");
    Some(members)
}

/// The Twitch chatters, `Name (login)` per player. `None` when there are none.
fn twitch_members(stats: &RowStats) -> Option<String> {
    if stats.twitch_chatters.is_empty() {
        return None;
    }
    let members = stats
        .twitch_chatters
        .iter()
        .map(|chatter| format!("{} ({})", chatter.player_name, chatter.login.0))
        .collect::<Vec<_>>()
        .join(", ");
    Some(members)
}

/// One labelled fact about a replay, for a hover that lays them out rather
/// than running them together.
///
/// The label is already translated: a caller draws the pair, it does not
/// decide what either side says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HoverFact {
    pub label: String,
    pub value: String,
}

/// What a row's hover says, one labelled fact per line.
///
/// The two drawn lines omit the scenario and the game mode to keep the panel
/// narrow, and the second draws icons rather than words, so the hover is
/// where both kinds of detail live. A fact with nothing to say is left out
/// rather than shown empty: an unindexed replay has no damage to report, and
/// a row with no division mates has no division.
pub fn hover_facts(identity: &RowIdentity, stats: &RowStats, locale: Option<&str>) -> Vec<HoverFact> {
    let fact = |key: &str, value: String| HoverFact { label: t!(key).into_owned(), value };

    let mut facts =
        vec![fact("ui-replay-hover-ship", identity.ship.clone()), fact("ui-replay-hover-map", identity.map.clone())];

    // The scenario and the mode name the same match from two angles
    // ("Domination", "Random Battle"); one line reads as one fact.
    let mode = match (identity.scenario.is_empty(), identity.mode.is_empty()) {
        (false, false) => format!("{} - {}", identity.scenario, identity.mode),
        (false, true) => identity.scenario.clone(),
        (true, false) => identity.mode.clone(),
        (true, true) => String::new(),
    };
    if !mode.is_empty() {
        facts.push(fact("ui-replay-hover-mode", mode));
    }
    facts.push(fact("ui-replay-hover-played", identity.date_time.clone()));

    if !stats.known {
        facts.push(fact("ui-replay-hover-result", t!("ui-replay-hover_not_indexed").into_owned()));
        return facts;
    }

    if let Some(damage) = stats.damage {
        facts.push(fact("ui-replay-hover-damage", separate_number(damage, locale)));
    }
    if let Some(kills) = stats.kills {
        facts.push(fact("ui-replay-hover-kills", kills.to_string()));
    }
    if let Some(credits) = stats.credits {
        facts.push(fact("ui-replay-hover-gross_credits", separate_number(credits.gross.value(), locale)));
        facts.push(fact("ui-replay-hover-battle_cost", separate_number(credits.battle_cost.value(), locale)));
        facts.push(fact("ui-replay-hover-net_credits", separate_number(credits.net.value(), locale)));
    }
    match stats.survived {
        Some(true) => facts.push(fact("ui-replay-hover-result", t!("ui-replay-hover_survived").into_owned())),
        Some(false) => facts.push(fact("ui-replay-hover-result", t!("ui-replay-hover_sunk").into_owned())),
        None => {}
    }
    if let Some(division) = division_members(stats) {
        facts.push(fact("ui-replay-hover-division", division));
    }
    if let Some(chatters) = twitch_members(stats) {
        facts.push(fact("ui-replay-hover-twitch", chatters));
    }
    facts
}

/// The same facts for a match the index found.
///
/// A search result carries what an index row holds rather than what a listing
/// row does, so the two are brought together here rather than at each surface: a
/// battle reads the same whether it was found by browsing or by searching.
///
/// `ship` is passed in because naming one needs the build's game data, which only
/// the caller has. The mode reads as the index stored it, which is the raw match
/// type rather than the translated name a listing row shows.
pub fn hover_facts_for_match(hit: &MatchHit, ship: String, locale: Option<&str>) -> Vec<HoverFact> {
    let identity = RowIdentity {
        ship,
        map: hit.map.clone(),
        // The index's `game_mode` is the scenario's display string, and its
        // `game_type` is the match type, which is the other way round from how
        // the two are named here.
        scenario: hit.game_mode.clone(),
        mode: hit.game_type.clone(),
        date_time: hit.timestamp.strftime("%Y-%m-%d %H:%M").to_string(),
    };
    let stats = RowStats {
        outcome: hit.outcome,
        damage: hit.self_damage,
        kills: hit.self_kills,
        survived: hit.self_survived,
        credits: hit.self_credits,
        // An index row records no division for the perspective player, so a hover
        // says nothing about one rather than claiming there was none.
        in_division: false,
        division_mates: Vec::new(),
        // A search result does not read the roster's Twitch matches.
        twitch_chatters: Vec::new(),
        known: hit.results_available,
    };
    hover_facts(&identity, &stats, locale)
}

/// Hover text for a row. The two drawn lines omit scenario and game mode to
/// keep the panel narrow, and line 2 draws icons rather than words, so the
/// tooltip is where both kinds of detail live. The division member line is
/// only present when the row has at least one division mate.
pub fn hover_text(identity: &RowIdentity, stats: &RowStats, locale: Option<&str>) -> String {
    let stats_text = stats_words(stats, &identity.date_time, locale);
    let mut lines = vec![
        identity.ship.clone(),
        identity.map.clone(),
        identity.scenario.clone(),
        identity.mode.clone(),
        identity.date_time.clone(),
    ];
    if let Some(division) = division_line(stats) {
        lines.push(division);
    }
    lines.push(stats_text);
    lines.join("\n")
}

/// The perspective player's ship name, translated against the currently loaded
/// metadata. A spectator recording names no ship, so it reads as such.
pub fn listed_ship_name(listed: &ListedReplay, metadata_provider: &GameMetadataProvider) -> String {
    listed
        .ship_id
        .and_then(|ship_id| metadata_provider.param_localization_id(ship_id.raw().into()))
        .and_then(|id| metadata_provider.localized_name_from_id(&wowsunpack::data::TranslationKey::new(id)))
        .unwrap_or_else(|| t!("ui-replay-spectator").into())
}

/// Translate a listed replay's raw metadata into what the row draws. Requires
/// the metadata provider for every field except the timestamp.
pub fn listed_row_identity(listed: &ListedReplay, metadata_provider: &GameMetadataProvider) -> RowIdentity {
    use wowsunpack::game_params::translations;

    RowIdentity {
        ship: listed_ship_name(listed, metadata_provider),
        map: translations::translate_map_name(&listed.map_name, metadata_provider),
        scenario: translations::translate_scenario(&listed.scenario, metadata_provider),
        mode: translations::translate_game_mode(&listed.game_type, metadata_provider),
        date_time: listed.date_time.clone(),
    }
}

/// Whether a listed replay's index row still describes the file on disk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowFreshness {
    Fresh,
    /// No index row for this path at all.
    Missing,
    /// The file changed since it was indexed, or one of the two mtimes is
    /// unavailable. Treated as stale rather than fresh so an unknown never
    /// masquerades as up to date.
    Stale,
}

pub fn row_freshness(summary: Option<&RowSummary>, on_disk_mtime: Option<i64>) -> RowFreshness {
    let Some(summary) = summary else {
        return RowFreshness::Missing;
    };
    match (summary.file_mtime, on_disk_mtime) {
        (Some(indexed), Some(on_disk)) if indexed == on_disk => RowFreshness::Fresh,
        _ => RowFreshness::Stale,
    }
}

/// Whether a summary reload should start. False while one is in flight, and
/// false when the cached map already reflects the current index generation.
pub fn should_reload_summaries(loading: bool, cached: Option<u64>, current: u64) -> bool {
    !loading && cached != Some(current)
}

/// Unix-seconds modification time, matching how the index mapper records it.
pub fn file_mtime_secs(path: &std::path::Path) -> Option<i64> {
    std::fs::metadata(path)
        .ok()?
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .map(|d| d.as_secs() as i64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use wows_core::rating_scope::RatedBattle;
    use wows_toolkit_config::index::rows::Credits;
    use wows_toolkit_config::index::rows::NetCredits;

    fn identity() -> RowIdentity {
        RowIdentity {
            ship: "Yamato".into(),
            map: "Ocean".into(),
            scenario: "Domination".into(),
            mode: "Randoms".into(),
            date_time: "28.07.2026 14:23:05".into(),
        }
    }

    fn hit() -> MatchHit {
        MatchHit {
            arena_id: wows_replays::types::ArenaId::new(1),
            timestamp: "2026-07-28T14:23:05Z".parse().expect("a fixed instant"),
            map: "Ocean".into(),
            // The index keeps the scenario's display string here and the match
            // type in `game_type`, which is the other way round from the names
            // a listing row uses.
            game_mode: "Domination".into(),
            game_mode_id: Some(7),
            game_type: "RandomBattle".into(),
            match_group: "pvp".into(),
            version_build: Some(12_830_008),
            source_id: wows_toolkit_config::index::rows::SourceId(1),
            outcome: MatchOutcome::Win,
            self_account_id: None,
            self_ship_id: None,
            self_ship_name: Some("Yamato".into()),
            self_survived: Some(true),
            self_damage: Some(114_230),
            self_kills: Some(3),
            self_pr: Some(1500.0),
            self_mc: Some(1300.0),
            // A battle that cost more than it earned, so the net reads negative.
            self_credits: Some(RecordCredits {
                base: Credits::new(80_000),
                gross: Credits::new(152_400),
                battle_cost: Credits::new(171_000),
                net: NetCredits::new(-18_600),
            }),
            self_experience: None,
            results_available: true,
            replay_path: std::path::PathBuf::from("a.wowsreplay"),
            file_mtime: Some(42),
        }
    }

    /// A search result reads the same facts a listing row does, and in the same
    /// order: the two surfaces word a battle one way.
    #[test]
    fn a_match_reads_the_same_facts_a_row_does() {
        let facts = hover_facts_for_match(&hit(), "Yamato".into(), None);
        let read: Vec<(&str, &str)> = facts.iter().map(|fact| (fact.label.as_str(), fact.value.as_str())).collect();

        assert_eq!(read[0], ("Ship", "Yamato"));
        assert_eq!(read[1], ("Map", "Ocean"));
        // The scenario and the match type read as one line, scenario first, as
        // the listing joins them.
        assert_eq!(read[2], ("Mode", "Domination - RandomBattle"));
        assert_eq!(read[3], ("Played", "2026-07-28 14:23"));
        assert!(read.contains(&("Damage", "114,230")), "{read:?}");
        assert!(read.contains(&("Kills", "3")), "{read:?}");
        let kills = read.iter().position(|fact| *fact == ("Kills", "3")).expect("a kills line");
        assert_eq!(
            read[kills + 1..kills + 4],
            [("Credits earned", "152,400"), ("Battle cost", "171,000"), ("Net credits", "-18,600")],
            "the credits follow the kills: {read:?}"
        );
        assert!(read.contains(&("Result", "Survived")), "{read:?}");
        // An index row records no division for the perspective player, so the
        // hover says nothing about one.
        assert!(!read.iter().any(|(label, _)| *label == "Division"), "{read:?}");
    }

    /// A match whose results were never read says so, rather than reporting a
    /// battle with no damage in it.
    #[test]
    fn a_match_with_no_results_says_it_is_not_indexed() {
        let mut hit = hit();
        hit.results_available = false;
        let facts = hover_facts_for_match(&hit, "Yamato".into(), None);
        let result = facts.iter().find(|fact| fact.label == "Result").expect("a result line");
        assert_eq!(result.value, "Not indexed");
        assert!(!facts.iter().any(|fact| fact.label == "Damage"), "{facts:?}");
    }

    /// A record that holds no credits says nothing about them, rather than
    /// reporting a battle that earned nothing.
    #[test]
    fn a_row_without_credits_has_no_credit_lines() {
        let facts = hover_facts(&identity(), &resolve_row_stats(None, Some(&summary())), Some("en-US"));
        let labels: Vec<&str> = facts.iter().map(|fact| fact.label.as_str()).collect();
        assert!(labels.contains(&"Kills"), "the fixture must carry other results: {labels:?}");
        for absent in ["Credits earned", "Battle cost", "Net credits"] {
            assert!(!labels.contains(&absent), "{absent} shown without credits: {labels:?}");
        }
    }

    /// A parsed report carries no credits, so it does not hide the ones the
    /// index holds.
    #[test]
    fn a_row_reads_its_credits_from_the_index_even_when_parsed() {
        let earned = RowSummary { self_credits: hit().self_credits, ..summary() };
        let parsed = ParsedStats { outcome: MatchOutcome::Loss, damage: Some(1), kills: Some(0), in_division: false };

        let facts = hover_facts(&identity(), &resolve_row_stats(Some(parsed), Some(&earned)), Some("en-US"));
        let net = facts.iter().find(|fact| fact.label == "Net credits").expect("a net credits line");
        assert_eq!(net.value, "-18,600");
    }

    fn summary() -> RowSummary {
        RowSummary {
            outcome: MatchOutcome::Win,
            self_damage: Some(114_230),
            self_kills: Some(3),
            self_survived: Some(true),
            self_pr: Some(1500.0),
            rating_scope: wowsunpack::rating_scope::RatingScope::Rated(wowsunpack::rating_scope::RatedBattle::Random),
            self_mc: Some(1300.0),
            self_is_test_ship: Some(false),
            self_credits: None,
            division_id: Some(4),
            division_mates: vec![DivisionMate { player_name: "Mate".into(), clan: "MATE".into() }],
            twitch_chatters: Vec::new(),
            results_available: true,
            file_mtime: Some(42),
        }
    }

    fn meta(vehicles: Vec<wows_replays::VehicleInfoMeta>) -> ReplayMeta {
        ReplayMeta {
            matchGroup: None,
            gameMode: 0,
            gameType: Some("RandomBattle".to_string()),
            clientVersionFromExe: "0,0,0,0".to_string(),
            scenarioUiCategoryId: None,
            mapDisplayName: String::new(),
            mapId: 0,
            clientVersionFromXml: String::new(),
            weatherParams: None,
            duration: 0,
            gameLogic: None,
            name: String::new(),
            scenario: "Domination".to_string(),
            playerID: wows_replays::types::AccountId(0),
            vehicles,
            playersPerTeam: 0,
            dateTime: "28.07.2026 14:23:05".to_string(),
            mapName: "spaces/ocean".to_string(),
            playerName: String::new(),
            scenarioConfigId: 0,
            teamsCount: 0,
            logic: None,
            playerVehicle: String::new(),
            battleDuration: None,
        }
    }

    fn vehicle(relation: u32, ship_id: u32) -> wows_replays::VehicleInfoMeta {
        wows_replays::VehicleInfoMeta {
            shipId: GameParamId::from(ship_id),
            relation,
            id: wows_replays::types::PlayerId::from(1i64),
            name: "Someone".to_string(),
        }
    }

    /// The listed entry keeps the raw metadata a row draws and nothing else, so
    /// the fields it carries have to be the ones the identity line needs.
    #[test]
    fn from_meta_keeps_the_perspective_players_ship_and_the_raw_identity_fields() {
        // relation 0 is the recording player; the others are on the roster too,
        // so an implementation taking the first vehicle picks the wrong ship.
        let listed = ListedReplay::from_meta(&meta(vec![vehicle(1, 777), vehicle(0, 4_281_269_200), vehicle(2, 999)]));
        assert_eq!(listed.ship_id, Some(GameParamId::from(4_281_269_200u32)));
        assert_eq!(listed.map_name, "spaces/ocean");
        assert_eq!(listed.game_type, "RandomBattle");
        assert_eq!(listed.scenario, "Domination");
        assert_eq!(listed.date_time, "28.07.2026 14:23:05");
    }

    /// The borrowed and owned constructors must extract identically, since the
    /// bulk scan uses one and single-file paths use the other. One fixture
    /// carries an escaped vehicle name (forcing serde's owned-Cow fallback)
    /// and the other an absent gameType classified by its matchGroup, so both
    /// divergence-prone branches are pinned.
    #[test]
    fn from_meta_ref_matches_from_meta() {
        let mut with_game_type = meta(vec![vehicle(1, 777), vehicle(0, 4_281_269_200), vehicle(2, 999)]);
        with_game_type.vehicles[0].name = "Some\"one".to_string();
        let mut without_game_type = meta(vec![vehicle(0, 777)]);
        without_game_type.gameType = None;
        without_game_type.matchGroup = Some("ranked".to_string());

        for owned in [with_game_type, without_game_type] {
            let json = serde_json::to_vec(&owned).expect("meta serializes");
            let borrowed = ReplayMetaRef::from_slice(&json).expect("meta parses");
            assert_eq!(ListedReplay::from_meta_ref(&borrowed), ListedReplay::from_meta(&owned));
        }
    }

    /// A spectator recording has no vehicle of its own, and an absent game type
    /// is an empty string rather than a missing field, since that is what the
    /// translation call takes.
    #[test]
    fn from_meta_leaves_a_spectator_recording_without_a_ship() {
        let mut spectator = meta(vec![vehicle(1, 777)]);
        spectator.gameType = None;
        let listed = ListedReplay::from_meta(&spectator);
        assert_eq!(listed.ship_id, None);
        assert_eq!(listed.game_type, "");
    }

    /// The listing tells Random and Ranked battles from the rest without the index, and an older
    /// replay with no gameType by its matchGroup.
    #[test]
    fn from_meta_classifies_the_battle() {
        let random = meta(vec![vehicle(0, 777)]);
        assert_eq!(ListedReplay::from_meta(&random).rating_scope, RatingScope::Rated(RatedBattle::Random));

        let mut coop = meta(vec![vehicle(0, 777)]);
        coop.gameType = Some("CooperativeBattle".to_string());
        coop.matchGroup = Some("pvp".to_string());
        assert_eq!(ListedReplay::from_meta(&coop).rating_scope, RatingScope::Unrated);

        let mut old_ranked = meta(vec![vehicle(0, 777)]);
        old_ranked.gameType = None;
        old_ranked.matchGroup = Some("ranked".to_string());
        assert_eq!(ListedReplay::from_meta(&old_ranked).rating_scope, RatingScope::Rated(RatedBattle::Ranked));

        let mut unnamed = meta(vec![vehicle(0, 777)]);
        unnamed.gameType = None;
        assert_eq!(ListedReplay::from_meta(&unnamed).rating_scope, RatingScope::Unrated);
    }

    #[test]
    fn summary_alone_supplies_every_stat() {
        let stats = resolve_row_stats(None, Some(&summary()));
        assert!(stats.known);
        assert_eq!(stats.outcome, MatchOutcome::Win);
        assert_eq!(stats.damage, Some(114_230));
        assert_eq!(stats.kills, Some(3));
        assert_eq!(stats.survived, Some(true));
        assert!(stats.in_division);
    }

    #[test]
    fn parsed_report_overrides_the_summary_except_for_survival() {
        // A parsed `PlayerReport` has no survival boolean at all, only
        // `time_lived_secs`, so survival must keep coming from the index.
        let parsed =
            ParsedStats { outcome: MatchOutcome::Loss, damage: Some(200_000), kills: Some(5), in_division: false };
        let stats = resolve_row_stats(Some(parsed), Some(&summary()));
        assert_eq!(stats.outcome, MatchOutcome::Loss);
        assert_eq!(stats.damage, Some(200_000));
        assert_eq!(stats.kills, Some(5));
        assert!(!stats.in_division);
        assert_eq!(stats.survived, Some(true), "survival still comes from the index");
    }

    #[test]
    fn parsed_report_alone_leaves_survival_unknown() {
        let parsed = ParsedStats { outcome: MatchOutcome::Win, damage: Some(1), kills: Some(0), in_division: true };
        let stats = resolve_row_stats(Some(parsed), None);
        assert!(stats.known);
        assert_eq!(stats.survived, None);
        assert!(stats.in_division);
    }

    #[test]
    fn neither_source_means_unknown() {
        let stats = resolve_row_stats(None, None);
        assert!(!stats.known);
        assert_eq!(stats.outcome, MatchOutcome::Unknown);
        assert_eq!(stats.damage, None);
        assert_eq!(stats.kills, None);
        assert_eq!(stats.survived, None);
        assert!(!stats.in_division);
    }

    #[test]
    fn strip_seconds_drops_only_a_genuine_hh_mm_ss_tail() {
        assert_eq!(strip_seconds("25.07.2026 16:35:06"), "25.07.2026 16:35");
        // Already seconds-less: the lone colon pair must not be mistaken for
        // minutes:seconds and truncated further.
        assert_eq!(strip_seconds("16:35"), "16:35");
        assert_eq!(strip_seconds(""), "");
        // No space and no colons at all: nothing for the helper to find.
        assert_eq!(strip_seconds("not_a_timestamp"), "not_a_timestamp");
    }

    /// A battle's start written from its timestamp reads as the listing row
    /// of the same replay writes it from the header.
    #[test]
    fn a_listed_date_reads_as_the_rows_timestamp() {
        let started = jiff::civil::date(2026, 7, 28)
            .at(14, 23, 5, 0)
            .to_zoned_datetime(TimeZone::system())
            .expect("the time exists in the local zone")
            .timestamp();

        assert_eq!(listed_date_time(started), timestamp_for(&identity(), ReplayGrouping::None));
    }

    #[test]
    fn identity_line_drops_the_field_its_group_already_states() {
        let id = identity();
        assert_eq!(identity_line(&id, ReplayGrouping::None), "Yamato - Ocean");
        // Date groups are headed by the date, so the row leads with the ship.
        assert_eq!(identity_line(&id, ReplayGrouping::Date), "Yamato - Ocean");
        // Ship groups are headed by the ship, so it would be redundant here.
        assert_eq!(identity_line(&id, ReplayGrouping::Ship), "Ocean");
    }

    #[test]
    fn stats_line_shows_numbers_with_thousands_separators() {
        let stats = resolve_row_stats(None, Some(&summary()));
        let line = stats_line(&identity(), &stats, ReplayGrouping::Date, Some("en-US"));
        assert!(line.contains("114,230"), "expected separated damage in {line:?}");
        assert!(line.contains(crate::glyphs::CROSSHAIR_SIMPLE), "expected the damage glyph in {line:?}");
        assert!(line.contains(&format!("{} 3", crate::glyphs::SWORD)), "expected the kill glyph and count in {line:?}");
        // Date grouping heads the group with the date, so the row shows the time
        // only, clock-prefixed and with the seconds dropped.
        assert!(
            line.contains(&format!("{} 14:23", crate::glyphs::CLOCK)),
            "expected the clock-prefixed time in {line:?}"
        );
        assert!(!line.contains("14:23:05"), "seconds must be dropped from the drawn row: {line:?}");
        assert!(!line.contains("28.07.2026"), "date is already in the group header: {line:?}");
        assert!(!line.contains(crate::glyphs::SKULL), "the skull glyph was removed from the drawn row: {line:?}");
    }

    #[test]
    fn hover_text_keeps_the_detail_the_drawn_rows_drop() {
        let stats = resolve_row_stats(None, Some(&summary()));
        let hover = hover_text(&identity(), &stats, Some("en-US"));
        assert!(hover.contains("Domination"), "scenario must survive in the tooltip: {hover:?}");
        assert!(hover.contains("Randoms"), "game mode must survive in the tooltip: {hover:?}");
        assert!(hover.contains("28.07.2026 14:23:05"));
        assert!(
            hover.contains(t!("ui-replay-row_kills", count = 3).as_ref()),
            "kills must read as words in the tooltip: {hover:?}"
        );
        assert!(
            hover.contains(t!("ui-replay-row_survived").as_ref()),
            "survival must read as a word in the tooltip: {hover:?}"
        );
    }

    #[test]
    fn hover_text_shows_sunk_in_words_when_the_player_died() {
        let died = RowSummary { self_survived: Some(false), ..summary() };
        let stats = resolve_row_stats(None, Some(&died));
        let hover = hover_text(&identity(), &stats, Some("en-US"));
        assert!(hover.contains("Domination"), "scenario must survive in the tooltip: {hover:?}");
        assert!(hover.contains("Randoms"), "game mode must survive in the tooltip: {hover:?}");
        assert!(
            hover.contains(t!("ui-replay-row_sunk").as_ref()),
            "death must read as a word in the tooltip: {hover:?}"
        );
        assert!(
            !hover.contains(t!("ui-replay-row_survived").as_ref()),
            "the survived and sunk words must not both appear: {hover:?}"
        );
    }

    #[test]
    fn hover_text_names_division_mates_with_clan_tags_when_present() {
        let with_mates = RowSummary {
            division_mates: vec![
                DivisionMate { player_name: "Clanned".into(), clan: "ABC".into() },
                DivisionMate { player_name: "Clanless".into(), clan: "".into() },
            ],
            ..summary()
        };
        let stats = resolve_row_stats(None, Some(&with_mates));
        let hover = hover_text(&identity(), &stats, Some("en-US"));
        assert!(hover.contains("[ABC] Clanned"), "a clanned mate must render as [CLAN] Name: {hover:?}");
        assert!(hover.contains("Clanless"), "a clanless mate must still be named: {hover:?}");
        assert!(!hover.contains("[] Clanless"), "an empty clan must not render bracketed: {hover:?}");
    }

    #[test]
    fn hover_text_has_no_division_line_when_there_are_no_mates() {
        let with_mates = summary();
        let solo = RowSummary { division_mates: Vec::new(), ..summary() };

        let with_mates_hover = hover_text(&identity(), &resolve_row_stats(None, Some(&with_mates)), Some("en-US"));
        let solo_hover = hover_text(&identity(), &resolve_row_stats(None, Some(&solo)), Some("en-US"));

        assert_eq!(
            with_mates_hover.lines().count(),
            solo_hover.lines().count() + 1,
            "a division line must be present exactly when there are mates: with_mates={with_mates_hover:?} solo={solo_hover:?}"
        );
        assert!(with_mates_hover.contains("Mate"), "the mates case must actually name the mate: {with_mates_hover:?}");
        assert!(!solo_hover.contains("Mate"), "the solo case must not carry over the mate name: {solo_hover:?}");
    }

    #[test]
    fn resolve_row_stats_treats_a_division_id_with_no_mates_as_not_in_a_division() {
        // division_id is Some, but the mate list is empty: this is the case that
        // proves in_division is derived from the mates, not from division_id.
        let orphaned = RowSummary { division_mates: Vec::new(), ..summary() };
        assert!(orphaned.division_id.is_some(), "the fixture must still carry a division id for this to be meaningful");
        let stats = resolve_row_stats(None, Some(&orphaned));
        assert!(!stats.in_division, "a division id with no recorded mates must not show the division glyph");
    }

    /// The hover names each player seen in Twitch chat with the login they matched, and says
    /// nothing about Twitch for a battle with no match.
    #[test]
    fn hover_facts_name_twitch_chatters_with_their_logins() {
        let chatter = |player_name: &str, login: &str| TwitchChatter {
            player_name: player_name.into(),
            login: wows_toolkit_config::index::rows::TwitchLogin(login.into()),
        };
        let seen = RowSummary { twitch_chatters: vec![chatter("Anna", "anna_tv"), chatter("Zed", "zed")], ..summary() };
        let label = t!("ui-replay-hover-twitch").into_owned();

        let facts = hover_facts(&identity(), &resolve_row_stats(None, Some(&seen)), Some("en-US"));
        let twitch = facts.iter().find(|fact| fact.label == label).expect("a Twitch line");
        assert_eq!(twitch.value, "Anna (anna_tv), Zed (zed)");

        let unseen = hover_facts(&identity(), &resolve_row_stats(None, Some(&summary())), Some("en-US"));
        assert!(!unseen.iter().any(|fact| fact.label == label), "{unseen:?}");
    }

    /// A parsed report wins the figures, but only the index knows who was seen in Twitch chat.
    #[test]
    fn parsed_report_keeps_the_twitch_chatters_of_the_summary() {
        let chatters = vec![TwitchChatter {
            player_name: "Anna".into(),
            login: wows_toolkit_config::index::rows::TwitchLogin("anna_tv".into()),
        }];
        let seen = RowSummary { twitch_chatters: chatters.clone(), ..summary() };
        let parsed = ParsedStats { outcome: MatchOutcome::Loss, damage: Some(1), kills: Some(0), in_division: false };

        assert_eq!(resolve_row_stats(Some(parsed), Some(&seen)).twitch_chatters, chatters);
    }

    #[test]
    fn stats_line_shows_the_full_timestamp_without_seconds_when_ungrouped() {
        let stats = resolve_row_stats(None, Some(&summary()));
        let line = stats_line(&identity(), &stats, ReplayGrouping::None, Some("en-US"));
        assert!(
            line.contains(&format!("{} 28.07.2026 14:23", crate::glyphs::CLOCK)),
            "expected the clock-prefixed full timestamp with no seconds in {line:?}"
        );
        assert!(!line.contains("14:23:05"), "seconds must be dropped from the drawn row: {line:?}");
    }

    #[test]
    fn stats_line_falls_back_to_the_not_indexed_string() {
        let stats = resolve_row_stats(None, None);
        let line = stats_line(&identity(), &stats, ReplayGrouping::Date, Some("en-US"));
        assert!(line.contains(t!("ui-replay-row_not_indexed").as_ref()));
        assert!(!line.contains(','), "no stat numbers should be rendered: {line:?}");
    }

    #[test]
    fn stats_line_never_shows_the_skull_regardless_of_survival() {
        // The drawn row carries no skull; survival shows up only in the hover
        // tooltip. Exact equality, not a substring check,
        // since the row is nothing but the clock-prefixed time once damage and
        // kills are absent.
        for survived in [Some(false), Some(true), None] {
            let partial = RowSummary { self_damage: None, self_kills: None, self_survived: survived, ..summary() };
            let stats = resolve_row_stats(None, Some(&partial));
            let line = stats_line(&identity(), &stats, ReplayGrouping::Date, Some("en-US"));
            assert_eq!(line, format!("{} 14:23", crate::glyphs::CLOCK), "survived={survived:?}");
            assert!(!line.contains(crate::glyphs::SKULL), "survived={survived:?}: {line:?}");
        }
    }

    #[test]
    fn no_summary_means_the_file_was_never_indexed() {
        assert!(matches!(row_freshness(None, Some(42)), RowFreshness::Missing));
        assert!(matches!(row_freshness(None, None), RowFreshness::Missing));
    }

    #[test]
    fn an_equal_mtime_is_fresh() {
        assert!(matches!(row_freshness(Some(&summary()), Some(42)), RowFreshness::Fresh));
    }

    #[test]
    fn a_changed_mtime_is_stale() {
        // The game appends battle results after a match, which is exactly this.
        assert!(matches!(row_freshness(Some(&summary()), Some(99)), RowFreshness::Stale));
    }

    #[test]
    fn an_unreadable_or_unrecorded_mtime_is_stale_not_fresh() {
        assert!(matches!(row_freshness(Some(&summary()), None), RowFreshness::Stale));
        let no_mtime = RowSummary { file_mtime: None, ..summary() };
        assert!(matches!(row_freshness(Some(&no_mtime), Some(42)), RowFreshness::Stale));
        let neither_mtime = RowSummary { file_mtime: None, ..summary() };
        assert!(
            matches!(row_freshness(Some(&neither_mtime), None), RowFreshness::Stale),
            "None == None is true, so equality-based implementations would wrongly report Fresh here"
        );
    }

    #[test]
    fn should_reload_summaries_starts_on_first_load() {
        assert!(should_reload_summaries(false, None, 5));
    }

    #[test]
    fn should_reload_summaries_skips_when_cached_matches_current() {
        assert!(!should_reload_summaries(false, Some(5), 5));
    }

    #[test]
    fn should_reload_summaries_reloads_when_cached_is_behind() {
        assert!(should_reload_summaries(false, Some(4), 5));
    }

    #[test]
    fn should_reload_summaries_blocks_while_loading() {
        assert!(!should_reload_summaries(true, None, 5), "in-flight load must block the never-loaded case too");
        assert!(!should_reload_summaries(true, Some(4), 5));
        assert!(!should_reload_summaries(true, Some(5), 5));
    }

    #[test]
    fn file_mtime_secs_returns_whole_unix_seconds() {
        // The exact value matters, not just that one is produced. `replay_index`
        // records the mtime as whole seconds since the Unix epoch, and
        // `row_freshness` compares the two for equality: a milliseconds or
        // otherwise-shifted implementation here would mark every indexed replay
        // Stale forever and re-parse the whole library on every launch.
        let dir = std::env::temp_dir().join(format!("wt_listing_row_mtime_test_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("a.wowsreplay");

        let file = std::fs::File::create(&path).unwrap();
        // Half a second past the mark, so a rounding implementation is caught too.
        let known = std::time::UNIX_EPOCH + std::time::Duration::from_millis(1_700_000_000_500);
        file.set_modified(known).unwrap();
        drop(file);

        assert_eq!(file_mtime_secs(&path), Some(1_700_000_000));
        assert_eq!(file_mtime_secs(&dir.join("absent.wowsreplay")), None);

        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_dir(&dir);
    }
}

//! Matching a Twitch chat login to an in-game name.
//!
//! Someone who was in a streamer's chat minutes before meeting you in a
//! battle may have been watching your stream. Deciding which logins plausibly
//! name which player, and which observations are close enough in time to
//! count, is decided here; where the observations come from is the caller's
//! concern.

use std::collections::BTreeMap;
use std::str::FromStr;

use jiff::Timestamp;
use jiff::tz::TimeZone;
use serde::Deserialize;
use serde::Serialize;
use wows_core::pseudonym::NameDisplay;
use wows_toolkit_config::index::rows::TwitchHistory;
use wows_toolkit_config::index::rows::TwitchLogin;
use wt_translations::t;

/// How long after a battle started a chat observation still counts.
pub const WINDOW_AFTER_MINUTES: f64 = 20.0;

/// How long before it started one counts. Negative because the observation
/// precedes the battle: someone in chat just before queueing is the case this
/// exists for.
pub const WINDOW_BEFORE_MINUTES: f64 = -2.0;

/// A Twitch credential, as the helper that produces it writes it out.
///
/// Stored as JSON under [`keys::TOKEN`], the key earlier releases
/// also wrote.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Token {
    username: String,
    user_id: u64,
    client_id: String,
    oauth_token: String,
}

impl Token {
    pub fn username(&self) -> &str {
        &self.username
    }

    pub fn user_id(&self) -> u64 {
        self.user_id
    }

    pub fn client_id(&self) -> &str {
        &self.client_id
    }

    pub fn oauth_token(&self) -> &str {
        &self.oauth_token
    }
}

/// Why a pasted credential is not one.
///
/// Carries the offending field rather than a message, so the UI can say
/// which part of the paste was wrong instead of showing the whole string
/// back.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TokenParseError {
    #[error("the credential has no {field}")]
    Missing { field: &'static str },
    #[error("the credential carries an unknown field {key:?}")]
    UnknownField { key: String },
    #[error("{key:?} has no value")]
    ValueMissing { key: String },
    #[error("the user id {value:?} is not a number")]
    UserIdNotANumber { value: String },
}

impl FromStr for Token {
    type Err = TokenParseError;

    /// Parses the `key=value;key=value` form the credential helper emits.
    ///
    /// Every field is required: a credential missing one cannot be used, and
    /// accepting it would fail later against Twitch with nothing to point at.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let mut username = None;
        let mut user_id = None;
        let mut client_id = None;
        let mut oauth_token = None;

        for part in s.split(';') {
            if part.is_empty() {
                continue;
            }

            let mut split = part.split('=');
            let key = split.next().unwrap_or_default();
            let value = split.next().ok_or_else(|| TokenParseError::ValueMissing { key: key.to_string() })?;
            match key {
                "username" => username = Some(value.to_string()),
                "user_id" => {
                    user_id = Some(
                        value.parse().map_err(|_| TokenParseError::UserIdNotANumber { value: value.to_string() })?,
                    )
                }
                "client_id" => client_id = Some(value.to_string()),
                "oauth_token" => oauth_token = Some(value.to_string()),
                key => return Err(TokenParseError::UnknownField { key: key.to_string() }),
            }
        }

        Ok(Token {
            username: username.ok_or(TokenParseError::Missing { field: "username" })?,
            user_id: user_id.ok_or(TokenParseError::Missing { field: "user_id" })?,
            client_id: client_id.ok_or(TokenParseError::Missing { field: "client_id" })?,
            oauth_token: oauth_token.ok_or(TokenParseError::Missing { field: "oauth_token" })?,
        })
    }
}

/// Where the credential and the watched channel live in the shared config
/// database.
pub mod keys {
    /// The credential, stored as JSON.
    pub const TOKEN: &str = "twitch_token";
    /// The channel whose chat is polled. Empty means the credential's own.
    pub const MONITORED_CHANNEL: &str = "twitch_monitored_channel";
}

/// How often the chat is polled for its current viewers.
pub const POLL_INTERVAL: std::time::Duration = std::time::Duration::from_secs(120);

/// A Twitch login or an in-game name, prepared for comparing with many others.
///
/// Twitch logins are always lower case, so letter case is never evidence
/// against a match. Beyond the same name, two names match when they differ only
/// in underscores, in a streaming word such as `_tv`, or, for long names, in
/// one character. Every looser rule is held to a minimum length, because short
/// names resemble each other by chance.
pub struct ComparedName<'a> {
    name: &'a str,
    compact: String,
}

impl<'a> ComparedName<'a> {
    pub fn new(name: &'a str) -> Self {
        Self { name, compact: compact(name) }
    }

    pub fn name(&self) -> &'a str {
        self.name
    }

    /// Whether the two plausibly name the same person.
    pub fn matches(&self, other: &ComparedName<'_>) -> bool {
        /// The shortest name compared without its underscores.
        const MIN_COMPACT_LEN: usize = 4;

        if self.name.eq_ignore_ascii_case(other.name) {
            return true;
        }
        if self.compact == other.compact {
            return self.compact.len() >= MIN_COMPACT_LEN;
        }

        adds_streaming_word(&self.compact, &other.compact)
            || adds_streaming_word(&other.compact, &self.compact)
            || is_misspelling(&self.compact, &other.compact)
    }
}

/// `name` in lower case and without underscores.
fn compact(name: &str) -> String {
    name.chars().filter(|&c| c != '_').map(|c| c.to_ascii_lowercase()).collect()
}

/// Whether `longer` is `name` with a word streamers add to theirs. Both are
/// compact.
fn adds_streaming_word(longer: &str, name: &str) -> bool {
    const SUFFIXES: [&str; 7] = ["ttv", "tv", "twitch", "live", "gaming", "plays", "yt"];
    const PREFIXES: [&str; 2] = ["ttv", "twitch"];
    const MIN_NAME_LEN: usize = 5;

    name.len() >= MIN_NAME_LEN
        && (SUFFIXES.iter().any(|word| longer.strip_suffix(word) == Some(name))
            || PREFIXES.iter().any(|word| longer.strip_prefix(word) == Some(name)))
}

/// Whether two compact names are long and differ in one character. Names that
/// both carry digits must carry the same ones: `player12` and `player13` are
/// two people.
fn is_misspelling(a: &str, b: &str) -> bool {
    const MIN_LEN: usize = 8;

    // The lengths first: they rule out most pairs without the edit distance.
    a.len().min(b.len()) >= MIN_LEN
        && a.len().abs_diff(b.len()) <= 1
        && digits_agree(a, b)
        && levenshtein::levenshtein(a, b) <= 1
}

fn digits_agree(a: &str, b: &str) -> bool {
    let digits_a = a.bytes().filter(u8::is_ascii_digit);
    let digits_b = b.bytes().filter(u8::is_ascii_digit);

    digits_a.clone().next().is_none() || digits_b.clone().next().is_none() || digits_a.eq(digits_b)
}

/// One chat login that plausibly names a player, and when it was seen.
///
/// `minutes` is each sighting measured from the battle start, so a negative
/// figure is someone who was in chat before the battle began. The UI shows
/// these in the chip's hover text in its own wording.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SniperCandidate {
    pub login: String,
    pub minutes: Vec<i64>,
}

/// The logins seen in chat close enough in time to one battle to count.
///
/// Every poll observes everyone in chat again, so the observations are gathered
/// by login once per battle rather than compared one by one with each player.
pub struct BattleChat<'a> {
    battle_start: Timestamp,
    /// Alphabetical, so a chip that names one login always names the same one.
    logins: Vec<SeenLogin<'a>>,
}

struct SeenLogin<'a> {
    login: ComparedName<'a>,
    seen_at: Vec<Timestamp>,
}

impl<'a> BattleChat<'a> {
    /// `observations` is every login seen in chat and when, which is what both
    /// the live poll and the persisted index carry.
    pub fn new(observations: impl Iterator<Item = (&'a str, Timestamp)>, battle_start: Timestamp) -> Self {
        let mut by_login: BTreeMap<&'a str, Vec<Timestamp>> = BTreeMap::new();
        for (login, seen_at) in observations {
            if in_window(seen_at, battle_start) {
                by_login.entry(login).or_default().push(seen_at);
            }
        }

        let logins = by_login
            .into_iter()
            .map(|(login, seen_at)| SeenLogin { login: ComparedName::new(login), seen_at })
            .collect();

        Self { battle_start, logins }
    }

    /// The logins that plausibly name `ign`, alphabetical. Empty when nothing
    /// matched, which is a row with no chip.
    pub fn candidates(&self, ign: &str) -> Vec<SniperCandidate> {
        let ign = ComparedName::new(ign);

        self.logins
            .iter()
            .filter(|seen| seen.login.matches(&ign))
            .map(|seen| SniperCandidate {
                login: seen.login.name().to_owned(),
                minutes: seen.seen_at.iter().map(|&at| (at - self.battle_start).as_mins()).collect(),
            })
            .collect()
    }
}

/// Whether an observation at `seen_at` is close enough to a battle that
/// started at `match_timestamp` to count.
///
/// Inclusive at both ends: an observation is stored with its seconds
/// truncated, so one recorded a fraction inside the window lands exactly on
/// the boundary, and excluding the boundary would drop it.
pub fn in_window(seen_at: Timestamp, match_timestamp: Timestamp) -> bool {
    let minutes = (seen_at - match_timestamp).as_secs_f64() / 60.0;
    (WINDOW_BEFORE_MINUTES..=WINDOW_AFTER_MINUTES).contains(&minutes)
}

/// The hover of the mark a player carries who was matched to a Twitch chat
/// login in earlier battles but not in this one: the logins, how many
/// battles, the date of the latest, and that this battle's chat did not
/// name them.
pub fn history_hover_text(history: &TwitchHistory) -> String {
    let logins: Vec<&str> = history.logins.iter().map(|login| login.0.as_str()).collect();
    let last = history.last_seen.to_zoned_datetime(TimeZone::system()).strftime("%Y-%m-%d").to_string();
    let seen = t!("ui-twitch-history", logins = logins.join(", "), count = history.battles, last = last);

    format!("{seen}\n{}\n\n{}", t!("ui-twitch-history_not_now"), t!("ui-twitch-click_to_copy"))
}

/// `history` with its logins as `names` shows names: their pseudonyms while
/// names are hidden, since a login is usually the player's name.
pub fn shown_history(history: &TwitchHistory, names: NameDisplay) -> TwitchHistory {
    TwitchHistory {
        battles: history.battles,
        logins: history.logins.iter().map(|login| TwitchLogin(names.player_name(&login.0).into_owned())).collect(),
        last_seen: history.last_seen,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_credential_round_trips_through_its_pasted_form() {
        let token: Token = "username=harvey;user_id=42;client_id=abc;oauth_token=def".parse().expect("it parses");
        assert_eq!(token.username(), "harvey");
        assert_eq!(token.user_id(), 42);
        assert_eq!(token.client_id(), "abc");
        assert_eq!(token.oauth_token(), "def");
    }

    /// Each rejection names what was wrong, so the settings tab can say which
    /// part of the paste to fix rather than showing the paste back.
    #[test]
    fn a_malformed_credential_names_what_is_wrong() {
        assert_eq!(
            "user_id=42;client_id=abc;oauth_token=def".parse::<Token>(),
            Err(TokenParseError::Missing { field: "username" })
        );
        assert_eq!(
            "username=harvey;user_id=nope;client_id=abc;oauth_token=def".parse::<Token>(),
            Err(TokenParseError::UserIdNotANumber { value: "nope".to_string() })
        );
        assert_eq!(
            "username=harvey;surprise=1".parse::<Token>(),
            Err(TokenParseError::UnknownField { key: "surprise".to_string() })
        );
        assert_eq!("username".parse::<Token>(), Err(TokenParseError::ValueMissing { key: "username".to_string() }));
    }

    /// Pinned against the stored form earlier releases wrote.
    #[test]
    fn the_stored_credential_is_json_with_the_field_names() {
        let token: Token = "username=harvey;user_id=42;client_id=abc;oauth_token=def".parse().expect("it parses");
        let json = serde_json::to_string(&token).expect("it encodes");
        assert_eq!(json, r#"{"username":"harvey","user_id":42,"client_id":"abc","oauth_token":"def"}"#);
        assert_eq!(serde_json::from_str::<Token>(&json).expect("it decodes"), token);
    }

    fn at(minutes: i64) -> Timestamp {
        Timestamp::from_second(1_700_000_000 + minutes * 60).expect("a valid timestamp")
    }

    fn matches(login: &str, ign: &str) -> bool {
        ComparedName::new(login).matches(&ComparedName::new(ign))
    }

    fn candidates(observations: &[(&str, Timestamp)], ign: &str, battle_start: Timestamp) -> Vec<SniperCandidate> {
        BattleChat::new(observations.iter().copied(), battle_start).candidates(ign)
    }

    /// Twitch reports logins in lower case whatever the in-game name's case,
    /// and short names are matched too when they are the same.
    #[test]
    fn the_same_name_matches_in_any_case_and_length() {
        for (login, ign) in
            [("harvey635", "harvey635"), ("hms_hood_fan", "HMS_Hood_Fan"), ("warspite", "WARSPITE"), ("abc", "ABC")]
        {
            assert!(matches(login, ign), "{login} names {ign}");
        }
    }

    #[test]
    fn a_login_that_varies_a_name_matches() {
        for (login, ign) in [
            ("harvey_635", "Harvey635"),
            ("hmshoodfan", "HMS_Hood_Fan"),
            ("harvey635_live", "Harvey635"),
            ("harvey", "Harvey_TTV"),
            ("ttv_harvey", "Harvey"),
            // The name ends in a letter the streaming word starts with.
            ("scott_tv", "Scott"),
            ("whitecrest1", "Whitecrest"),
            ("whitecrost", "Whitecrest_"),
        ] {
            assert!(matches(login, ign), "{login} names {ign}");
        }
    }

    #[test]
    fn a_login_that_only_resembles_a_name_does_not_match() {
        for (login, ign) in [
            ("someoneelse", "Harvey635"),
            ("harvey636", "Harvey635"),
            ("harvey63", "Harvey635"),
            // Too short for a differing character.
            ("harley", "Harvey"),
            ("dave02", "Dave"),
            // Too short for a streaming word.
            ("mike_tv", "Mike"),
            // Two characters apart.
            ("whitecrets", "Whitecrest"),
            ("dragonplays", "Dragon_Gaming"),
            ("warspite_enjoyer", "Warspite"),
            // Too short once the underscores are gone.
            ("a_bc", "abc"),
            ("____", "___"),
        ] {
            assert!(!matches(login, ign), "{login} does not name {ign}");
        }
    }

    #[test]
    fn the_window_opens_shortly_before_the_battle_and_closes_twenty_minutes_in() {
        let start = at(0);
        assert!(in_window(at(-1), start), "just before queueing counts");
        assert!(in_window(at(19), start));
        assert!(!in_window(at(-3), start), "too long before");
        assert!(!in_window(at(21), start), "after the battle would have ended");
        // The boundaries themselves count: a stored timestamp has its
        // seconds truncated onto them.
        assert!(in_window(at(-2), start));
        assert!(in_window(at(20), start));
    }

    #[test]
    fn only_matching_logins_inside_the_window_are_reported() {
        let start = at(0);
        let observations = [("harvey635", at(5)), ("harvey635", at(90)), ("stranger", at(5))];

        let found = candidates(&observations, "harvey635", start);

        let expected = SniperCandidate { login: "harvey635".to_owned(), minutes: vec![5] };
        assert_eq!(found, [expected], "only the matching login, and only its observation inside the window");
    }

    #[test]
    fn candidates_are_alphabetical_and_carry_each_sighting() {
        let start = at(0);
        let observations = [
            ("harvey_635", at(3)),
            ("harvey635", at(-1)),
            ("harvey635", at(5)),
            ("stranger", at(2)),
            // Outside the window, so it is not a sighting at all.
            ("harvey635", at(90)),
        ];

        let candidates = candidates(&observations, "harvey635", start);

        let logins: Vec<&str> = candidates.iter().map(|c| c.login.as_str()).collect();
        assert_eq!(logins, vec!["harvey635", "harvey_635"], "alphabetical, and the stranger is left out");

        let mut minutes = candidates[0].minutes.clone();
        minutes.sort();
        assert_eq!(minutes, vec![-1, 5], "each sighting inside the window, measured from the battle start");
    }

    #[test]
    fn a_player_nobody_matched_gets_no_candidates() {
        assert!(candidates(&[("stranger", at(1))], "harvey635", at(0)).is_empty());
    }

    /// The hover says where the mark comes from: the logins, how many earlier
    /// battles and the latest date, and that this battle's chat named nobody.
    #[test]
    fn the_twitch_history_hover_names_earlier_battles_and_not_this_one() {
        // Midday UTC, so the local date is the same in every zone a test runs in.
        let last_seen: Timestamp = "2026-03-14T12:00:00Z".parse().expect("a valid timestamp");
        let history = TwitchHistory {
            battles: 3,
            logins: vec![TwitchLogin("harvey635".to_owned()), TwitchLogin("harvey_635".to_owned())],
            last_seen,
        };
        assert_eq!(
            history_hover_text(&history),
            "Seen in Twitch chat in earlier battles as harvey635, harvey_635: 3 battles, last on 2026-03-14.\n\
             Not seen in this battle's chat.\n\nClick to copy"
        );

        let once = TwitchHistory { battles: 1, logins: vec![TwitchLogin("harvey635".to_owned())], last_seen };
        assert!(history_hover_text(&once).contains("as harvey635: 1 battle, "), "{}", history_hover_text(&once));
    }
}

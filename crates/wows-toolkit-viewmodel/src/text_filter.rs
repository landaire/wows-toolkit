//! Typed-text filtering shared by every filtered list in the app.
//!
//! Text and query are both folded the same way: each character is
//! transliterated to ASCII (`unidecode`), lowered, and everything that is
//! not a letter or a digit is dropped. "Smaland" finds "Smaland" with a ring
//! on its a, and "bow patch" finds "Bow_patch".
//!
//! A text matches when the folded query is, in order of preference:
//! 1. a run in it (a run starting a word scores higher than one inside a
//!    word, and one starting the text higher still),
//! 2. letters each following the one before or starting the word right
//!    after the one before ("arm op" finds "Armor Opacity", "mfs" finds
//!    "Bow_patch_MidFrontShape"),
//! 3. for a query of three or more letters, letters in order that skip at
//!    most two letters inside a word or else move to the start of the next
//!    word ("shrnhst" finds "Scharnhorst"), scored down for every letter
//!    between them.
//!
//! Outside a run the first letter starts a word, and no placement skips a
//! whole word: in a long text such as a file path nearly any short query is
//! in order somewhere, and a list that keeps its order cannot rank that away.
//!
//! Text in double quotes (straight or typographic) is a phrase: its folded
//! letters must be a run starting a word. `"Alsace" hull` keeps texts holding
//! the word Alsace that also match "hull". A quote left open runs to the end
//! of the query.
//!
//! The matched letters map back to whole characters of the original text,
//! which is what a row draws marked. A flat list ranks its matches with
//! [`FilterQuery::rank`]; a tree drops what does not match and orders its
//! rows as its owner decides.

use std::ops::Range;

/// A query as typed, folded once for scoring many texts.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FilterQuery {
    /// The unquoted text, folded as one.
    fuzzy: Box<[u8]>,
    /// Each quoted phrase that holds a letter, folded.
    phrases: Box<[Box<[u8]>]>,
}

/// A text folded once, to be scored against each query typed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FilterKey {
    letters: Box<[Letter]>,
}

/// The keys of a long list folded into one buffer, so that a list of
/// hundreds of thousands of rows costs no allocation a row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FilterKeyTable {
    letters: Vec<Letter>,
    /// Where each row's letters end in `letters`.
    ends: Vec<usize>,
}

/// How well a text matched a query; higher is better.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct MatchScore(u32);

/// A folded letter: a lowered ASCII letter or digit, with the top bit set
/// when it starts a word. Folded letters are ASCII, so the bit is free, and
/// a key costs one byte a letter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Letter(u8);

/// Which folded letters of a text a query took.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Alignment {
    Run { start: usize, len: usize },
    Letters(Vec<usize>),
}

/// A text folded with where each folded letter came from.
struct Folded {
    letters: Vec<Letter>,
    origins: Vec<Range<usize>>,
}

impl FilterQuery {
    pub fn new(query: &str) -> Self {
        const QUOTES: [char; 3] = ['"', '\u{201c}', '\u{201d}'];

        let mut fuzzy = Vec::with_capacity(query.len());
        let mut phrases = Vec::new();
        // Segments alternate between unquoted and quoted text.
        for (index, segment) in query.split(QUOTES).enumerate() {
            if index % 2 == 0 {
                fold(segment, |byte, _word_start, _origin| fuzzy.push(byte));
                continue;
            }

            let mut phrase = Vec::with_capacity(segment.len());
            fold(segment, |byte, _word_start, _origin| phrase.push(byte));
            if !phrase.is_empty() {
                phrases.push(phrase.into_boxed_slice());
            }
        }

        Self { fuzzy: fuzzy.into_boxed_slice(), phrases: phrases.into_boxed_slice() }
    }

    /// Whether the query holds a letter or a digit. Without one it keeps
    /// every text and marks nothing.
    pub fn is_active(&self) -> bool {
        !self.fuzzy.is_empty() || !self.phrases.is_empty()
    }

    /// The score of `key`, or `None` when it does not match. An inactive
    /// query matches every key with the same score.
    pub fn score(&self, key: &FilterKey) -> Option<MatchScore> {
        self.align(&key.letters, |_| {})
    }

    /// The score of row `index` of `table`, as [`Self::score`] scores a key.
    /// Panics past the table's last row.
    pub fn score_at(&self, table: &FilterKeyTable, index: usize) -> Option<MatchScore> {
        self.align(table.letters(index), |_| {})
    }

    /// The best score among `keys`, with the position of the key that has it.
    /// The first key wins a tie.
    pub fn best<'a>(&self, keys: impl IntoIterator<Item = &'a FilterKey>) -> Option<(usize, MatchScore)> {
        let mut best: Option<(usize, MatchScore)> = None;
        for (position, key) in keys.into_iter().enumerate() {
            let Some(score) = self.score(key) else { continue };

            if best.is_none_or(|(_, kept)| score > kept) {
                best = Some((position, score));
            }
        }

        best
    }

    /// Whether `text` matches, folding it now. For texts scored once; a list
    /// scored on every keystroke keeps a [`FilterKey`] per row.
    pub fn keeps(&self, text: &str) -> bool {
        self.ranges(text).is_some()
    }

    /// The byte ranges of `text` the query matched, merged where they touch.
    /// Letters matched one after the other are marked as one range with the
    /// spaces or punctuation between them. Empty for an inactive query;
    /// `None` when `text` does not match.
    pub fn ranges(&self, text: &str) -> Option<Vec<Range<usize>>> {
        if !self.is_active() {
            return Some(Vec::new());
        }

        let folded = Folded::new(text);
        let mut positions: Vec<usize> = Vec::new();
        self.align(&folded.letters, |alignment| match alignment {
            Alignment::Run { start, len } => positions.extend(start..start + len),
            Alignment::Letters(letters) => positions.extend(letters),
        })?;
        // Terms may take the same letters.
        positions.sort_unstable();
        positions.dedup();

        let mut ranges: Vec<Range<usize>> = Vec::new();
        let mut previous_position: Option<usize> = None;
        for position in positions {
            let matched = folded.origins[position].clone();
            let follows = previous_position.is_some_and(|previous| previous + 1 == position);
            match ranges.last_mut() {
                Some(previous) if follows || previous.end >= matched.start => {
                    previous.end = previous.end.max(matched.end);
                }
                _ => ranges.push(matched),
            }
            previous_position = Some(position);
        }

        Some(ranges)
    }

    /// The items whose key matches. An inactive query keeps every item in
    /// its order; an active one orders them best first, ties in their order.
    pub fn rank<T>(&self, items: impl IntoIterator<Item = T>, key: impl Fn(&T) -> &FilterKey) -> Vec<T> {
        if !self.is_active() {
            return items.into_iter().collect();
        }

        let mut scored: Vec<(MatchScore, T)> =
            items.into_iter().filter_map(|item| Some((self.score(key(&item))?, item))).collect();
        scored.sort_by_key(|(score, _)| std::cmp::Reverse(*score));

        scored.into_iter().map(|(_, item)| item).collect()
    }

    /// The summed score of every term on `text`, handing `placed` each
    /// term's placement, or `None` when a term does not match.
    fn align(&self, text: &[Letter], mut placed: impl FnMut(Alignment)) -> Option<MatchScore> {
        let mut total = MatchScore(0);
        for phrase in &self.phrases {
            let start = run_start(phrase, text, true)?;
            total.0 = total.0.saturating_add(run_score(start, phrase.len(), text).0);
            placed(Alignment::Run { start, len: phrase.len() });
        }

        if !self.fuzzy.is_empty() {
            let (score, alignment) = align(&self.fuzzy, text)?;
            total.0 = total.0.saturating_add(score.0);
            placed(alignment);
        }

        Some(total)
    }
}

impl FilterKey {
    pub fn new(text: &str) -> Self {
        let mut letters = Vec::with_capacity(text.len());
        fold(text, |byte, word_start, _origin| letters.push(Letter::new(byte, word_start)));

        Self { letters: letters.into_boxed_slice() }
    }
}

impl FilterKeyTable {
    pub fn new() -> Self {
        Self { letters: Vec::new(), ends: Vec::new() }
    }

    /// Folds `text` as the next row's key.
    pub fn push(&mut self, text: &str) {
        fold(text, |byte, word_start, _origin| self.letters.push(Letter::new(byte, word_start)));
        self.ends.push(self.letters.len());
    }

    pub fn len(&self) -> usize {
        self.ends.len()
    }

    pub fn is_empty(&self) -> bool {
        self.ends.is_empty()
    }

    /// The folded letters of row `index`. Panics past the last row, as
    /// slice indexing does.
    fn letters(&self, index: usize) -> &[Letter] {
        let start = index.checked_sub(1).map_or(0, |previous| self.ends[previous]);
        &self.letters[start..self.ends[index]]
    }
}

impl Default for FilterKeyTable {
    fn default() -> Self {
        Self::new()
    }
}

impl Letter {
    const WORD_START: u8 = 0x80;

    fn new(byte: u8, word_start: bool) -> Self {
        Self(if word_start { byte | Self::WORD_START } else { byte })
    }

    fn byte(self) -> u8 {
        self.0 & !Self::WORD_START
    }

    fn starts_word(self) -> bool {
        self.0 & Self::WORD_START != 0
    }
}

impl Folded {
    fn new(text: &str) -> Self {
        let mut folded = Self { letters: Vec::new(), origins: Vec::new() };
        fold(text, |byte, word_start, origin| {
            folded.letters.push(Letter::new(byte, word_start));
            folded.origins.push(origin);
        });

        folded
    }
}

/// Feeds `emit` each folded letter of `text`: the lowered ASCII letter or
/// digit, whether it starts a word, and the byte range of the character it
/// came from. Other characters split words and are dropped.
fn fold(text: &str, mut emit: impl FnMut(u8, bool, Range<usize>)) {
    let mut previous_alphanumeric = false;
    let mut previous_alphabetic = false;
    let mut previous_lowercase = false;
    for (start, c) in text.char_indices() {
        let origin = start..start + c.len_utf8();
        let ascii = if c.is_ascii() { &text[origin.clone()] } else { unidecode::unidecode_char(c) };
        // "MidFront" starts a word at the capital F.
        let camel = previous_lowercase && c.is_uppercase();

        let mut first = true;
        for byte in ascii.bytes() {
            if !byte.is_ascii_alphanumeric() {
                previous_alphanumeric = false;
                previous_alphabetic = false;
                continue;
            }

            let word_start =
                !previous_alphanumeric || (first && camel) || (byte.is_ascii_digit() && previous_alphabetic);
            emit(byte.to_ascii_lowercase(), word_start, origin.clone());
            previous_alphanumeric = true;
            previous_alphabetic = byte.is_ascii_alphabetic();
            first = false;
        }

        // A character that folds to nothing, such as an emoji, splits words
        // as punctuation does.
        if first {
            previous_alphanumeric = false;
            previous_alphabetic = false;
        }

        previous_lowercase = c.is_lowercase();
    }
}

/// The best placement of `query`, not empty, in `text`, both folded, and
/// its score.
fn align(query: &[u8], text: &[Letter]) -> Option<(MatchScore, Alignment)> {
    const ANCHORED: u32 = 2_000_000;
    const SCATTERED: u32 = 1_000_000;
    // Letters a scattered placement may skip inside a word, plus one.
    const SCATTERED_REACH: usize = 3;
    const SCATTERED_MIN_QUERY: usize = 3;

    if query.len() > text.len() {
        return None;
    }

    if let Some(start) = run_start(query, text, false) {
        return Some((run_score(start, query.len(), text), Alignment::Run { start, len: query.len() }));
    }

    if !in_order(query, text) {
        return None;
    }

    let cells = query.len() * text.len();
    if let Some(letters) = with_fits(cells, |fits| place(query, text, 1, fits)) {
        let runs = run_count(&letters);
        let score = ANCHORED + 500_000 - capped(runs, 99) * 2_000 - capped(letters[0], 255) * 4;
        return Some((MatchScore(score), Alignment::Letters(letters)));
    }

    if query.len() < SCATTERED_MIN_QUERY {
        return None;
    }

    let letters = with_fits(cells, |fits| place(query, text, SCATTERED_REACH, fits))?;
    let gaps = letters[letters.len() - 1] + 1 - letters[0] - query.len();
    let word_starts = letters.iter().filter(|&&position| text[position].starts_word()).count();
    let score = SCATTERED + 500_000 + capped(word_starts, 50) * 5_000
        - capped(gaps, 200) * 1_000
        - capped(run_count(&letters), 99) * 2_000;

    Some((MatchScore(score), Alignment::Letters(letters)))
}

/// Where `query`, not empty, first occurs as a run in `text`, preferring the
/// first run that starts a word. With `word_start` only such a run counts.
fn run_start(query: &[u8], text: &[Letter], word_start: bool) -> Option<usize> {
    let runs = text
        .windows(query.len())
        .enumerate()
        .filter(|(_, window)| window.iter().zip(query).all(|(letter, &byte)| letter.byte() == byte))
        .map(|(start, _)| start);
    let mut first_run = None;
    for start in runs {
        if text[start].starts_word() {
            return Some(start);
        }
        if !word_start {
            first_run.get_or_insert(start);
        }
    }

    first_run
}

fn run_score(start: usize, len: usize, text: &[Letter]) -> MatchScore {
    const RUN: u32 = 3_000_000;

    let mut bonus = 0;
    if start == 0 && len == text.len() {
        bonus += 400_000;
    }
    if start == 0 {
        bonus += 200_000;
    } else if text[start].starts_word() {
        bonus += 100_000;
    }

    // No term for the text's length: equal matches keep the list's own
    // order, which a curated list (completions, commands) chose.
    MatchScore(RUN + bonus - capped(start, 255) * 256)
}

fn capped(value: usize, cap: u32) -> u32 {
    u32::try_from(value).map_or(cap, |value| value.min(cap))
}

/// How many separate runs `letters`, ascending positions, fall in.
fn run_count(letters: &[usize]) -> usize {
    1 + letters.windows(2).filter(|pair| pair[1] != pair[0] + 1).count()
}

/// Whether `query` is in `text` in order: the cheap test that turns away
/// most texts before either placement is tried.
fn in_order(query: &[u8], text: &[Letter]) -> bool {
    let mut wanted = query.iter().peekable();
    for letter in text {
        if wanted.next_if_eq(&&letter.byte()).is_some() && wanted.peek().is_none() {
            return true;
        }
    }

    false
}

/// Runs `body` on a placement table of `cells` cells, kept between calls so
/// that scoring a long list allocates it once per thread rather than once
/// per row. The cells hold whatever the last call left; [`place`] writes
/// every cell before reading it.
fn with_fits<R>(cells: usize, body: impl FnOnce(&mut [bool]) -> R) -> R {
    thread_local! {
        static FITS: std::cell::RefCell<Vec<bool>> = const { std::cell::RefCell::new(Vec::new()) };
    }

    FITS.with(|fits| {
        let mut fits = fits.borrow_mut();
        if fits.len() < cells {
            fits.resize(cells, false);
        }
        body(&mut fits[..cells])
    })
}

/// The places in the same word within `reach` letters after `position`.
fn in_word_after(text: &[Letter], position: usize, reach: usize) -> impl Iterator<Item = usize> {
    (position + 1..text.len()).take(reach).take_while(|&next| !text[next].starts_word())
}

/// The leftmost positions in `text` that take `query` in order, the first on
/// a word start and each other within `reach` letters after the one before
/// in its word, or on the start of the next word.
///
/// Decided backward over every (letter, position) pair once, rather than by
/// trying placements forward and backing out of them, which costs time
/// exponential in the query's length on texts of many short words.
fn place(query: &[u8], text: &[Letter], reach: usize, fits: &mut [bool]) -> Option<Vec<usize>> {
    let width = text.len();
    let at = |letter: usize, position: usize| letter * width + position;

    // `fits[at(letter, position)]`: `query[letter..]` can be placed with
    // `query[letter]` at `position`.
    for (letter, &byte) in query.iter().enumerate().rev() {
        let next = letter + 1;
        // The first word start past `position`.
        let mut next_start: Option<usize> = None;
        for position in (0..width).rev() {
            let rest_fits = next == query.len()
                || in_word_after(text, position, reach).any(|after| fits[at(next, after)])
                || next_start.is_some_and(|start| fits[at(next, start)]);
            fits[at(letter, position)] = text[position].byte() == byte && rest_fits;
            if text[position].starts_word() {
                next_start = Some(position);
            }
        }
    }

    let mut picked = Vec::with_capacity(query.len());
    let mut previous = (0..width).find(|&position| text[position].starts_word() && fits[at(0, position)])?;
    picked.push(previous);
    for letter in 1..query.len() {
        let next_start = (previous + 1..width).find(|&position| text[position].starts_word());
        previous =
            in_word_after(text, previous, reach).chain(next_start).find(|&position| fits[at(letter, position)])?;
        picked.push(previous);
    }

    Some(picked)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn score(query: &str, text: &str) -> Option<MatchScore> {
        FilterQuery::new(query).score(&FilterKey::new(text))
    }

    fn ranges(query: &str, text: &str) -> Option<Vec<Range<usize>>> {
        FilterQuery::new(query).ranges(text)
    }

    #[test]
    fn accents_and_ligatures_fold_to_ascii() {
        assert!(score("Smaland", "Sm\u{e5}land").is_some());
        assert!(score("Sodermanland", "S\u{f6}dermanland").is_some());
        assert!(score("aegir", "\u{c6}gir").is_some());
        assert!(score("strasse", "Stra\u{df}e").is_some());
        assert!(score("sm\u{e5}", "Smaland").is_some());
    }

    #[test]
    fn spaces_and_punctuation_are_ignored() {
        assert!(score("bow patch", "Bow_patch_MidFrontShape").is_some());
        assert!(score("Hai-Tun", "hai tun").is_some());
        assert!(score("St. Louis", "St Louis").is_some());
    }

    #[test]
    fn a_query_without_letters_keeps_everything() {
        let query = FilterQuery::new("  -_ ");
        assert!(!query.is_active());
        assert_eq!(query.ranges("Roll"), Some(Vec::new()));
        assert!(query.score(&FilterKey::new("Roll")).is_some());
    }

    #[test]
    fn a_run_always_matches() {
        assert!(score("tch", "Bow_patch").is_some());
        assert!(score("idfro", "Bow_patch_MidFrontShape").is_some());
    }

    #[test]
    fn letters_in_order_match_and_others_do_not() {
        assert!(score("shrnhst", "Scharnhorst").is_some());
        assert_eq!(score("yamatox", "Yamato"), None);
        assert_eq!(score("otamay", "Yamato"), None);
    }

    #[test]
    fn scattered_letters_enter_each_word_at_its_start() {
        assert!(score("sodrmnlnd", "S\u{f6}dermanland").is_some());
        assert!(score("hwrk", "Hull Works").is_some());
        assert_eq!(score("opac", "Bow_patch_MidFrontShape"), None);
        assert_eq!(score("rnhrst", "Scharnhorst"), None);
        assert_eq!(ranges("shrnhst", "Scharnhorst"), Some(vec![0..1, 2..3, 4..7, 9..11]));
    }

    #[test]
    fn a_word_start_scores_above_the_middle_of_a_word() {
        assert!(score("rom", "Roma Exterior") > score("rom", "Chromed"));
        assert!(score("kid", "Kidd") > score("kid", "Skidder"));
        assert!(score("front", "MidFront") > score("front", "Affronted"));
    }

    #[test]
    fn a_run_scores_above_scattered_letters() {
        assert!(score("yama", "Yamato") > score("yama", "Yahagi Arm Mast A"));
        assert!(score("arm", "Armor") > score("arm", "Anti Rust Mesh"));
        assert!(score("arm op", "Armor Opacity") > score("arm op", "a ram oops"));
    }

    #[test]
    fn the_whole_text_scores_above_its_start() {
        assert!(score("Yamato", "Yamato") > score("Yamato", "Yamato Kai"));
        assert!(score("Yam", "Yamato") > score("Yam", "Old Yamato"));
    }

    #[test]
    fn rank_orders_best_first_and_keeps_ties_in_order() {
        let texts = ["Chromed", "Roma", "Old Roman", "Rome"];
        let keys: Vec<(&str, FilterKey)> = texts.iter().map(|text| (*text, FilterKey::new(text))).collect();
        let ranked: Vec<&str> =
            FilterQuery::new("rom").rank(&keys, |(_, key)| key).iter().map(|(text, _)| *text).collect();
        assert_eq!(ranked, ["Roma", "Rome", "Old Roman", "Chromed"]);

        let unfiltered: Vec<&str> =
            FilterQuery::new("").rank(&keys, |(_, key)| key).iter().map(|(text, _)| *text).collect();
        assert_eq!(unfiltered, texts);
    }

    #[test]
    fn a_key_table_row_scores_as_its_own_key_does() {
        let texts = ["content/a.xml", "Sm\u{e5}land/b.dds", "", "gui/c.png"];
        let mut table = FilterKeyTable::new();
        for text in texts {
            table.push(text);
        }
        assert_eq!(table.len(), 4);

        for query in ["xml", "smaland", "gc", "zzz", ""] {
            let query = FilterQuery::new(query);
            for (index, text) in texts.iter().enumerate() {
                assert_eq!(query.score_at(&table, index), query.score(&FilterKey::new(text)), "{query:?} on {text}");
            }
        }
    }

    #[test]
    fn a_character_that_folds_to_nothing_splits_words() {
        // An emoji is past unidecode's table and folds to nothing.
        assert!(score("bar", "A\u{1f600}bar") > score("bar", "Abar"));
    }

    #[test]
    fn best_names_the_key_that_matched_best() {
        let keys = [FilterKey::new("PJSB018"), FilterKey::new("Yamato"), FilterKey::new("Old Yamato")];
        assert_eq!(FilterQuery::new("yamato").best(&keys).map(|(position, _)| position), Some(1));
        assert_eq!(FilterQuery::new("zzz").best(&keys), None);
    }

    #[test]
    fn a_run_marks_one_span() {
        assert_eq!(ranges("OPAC", "Armor Opacity"), Some(std::iter::once(6..10).collect()));
    }

    #[test]
    fn word_start_letters_mark_each_run() {
        assert_eq!(ranges("arm op", "Armor Opacity"), Some(vec![0..3, 6..8]));
        assert_eq!(ranges("mfs", "Bow_patch_MidFrontShape"), Some(vec![10..11, 13..14, 18..19]));
    }

    #[test]
    fn spans_cover_whole_characters_outside_ascii() {
        // "Smaland" with a ring a: two bytes at 2..4.
        assert_eq!(ranges("smal", "Sm\u{e5}land"), Some(std::iter::once(0..5).collect()));
        assert_eq!(ranges("aland", "Sm\u{e5}land"), Some(std::iter::once(2..8).collect()));
        // An AE ligature folds to two letters; either marks all of it.
        assert_eq!(ranges("e", "\u{c6}gir"), Some(std::iter::once(0..2).collect()));
        assert_eq!(ranges("aeg", "\u{c6}gir"), Some(std::iter::once(0..3).collect()));
        // A sharp s folds to "ss".
        assert_eq!(ranges("asse", "Stra\u{df}e"), Some(std::iter::once(3..7).collect()));
    }

    #[test]
    fn a_run_marks_the_punctuation_inside_it() {
        assert_eq!(ranges("bowpa", "Bow_patch"), Some(std::iter::once(0..6).collect()));
        assert_eq!(ranges("raw xp", "Show Raw XP"), Some(std::iter::once(5..11).collect()));
    }

    #[test]
    fn spans_fall_on_character_boundaries_in_cyrillic() {
        // "Yamato" in Cyrillic, two bytes a letter, folds to "iamato".
        let text = "\u{42f}\u{43c}\u{430}\u{442}\u{43e}";
        assert_eq!(ranges("mato", text), Some(std::iter::once(2..10).collect()));
    }

    const ALSACE_PATH: &str = "content/gameplay/france/ship/battleship/FSB510_Alsace/FSB510_Alsace_Hull.geometry";

    #[test]
    fn letters_do_not_skip_whole_words() {
        assert!(score("game fr sh", ALSACE_PATH).is_some());
        assert_eq!(score("cfsa", ALSACE_PATH), None);
        assert_eq!(score("gfba", ALSACE_PATH), None);
        assert_eq!(score("mfs", "Bow_patch_Mid_Hull_FrontShape"), None);
    }

    #[test]
    fn scattered_letters_skip_at_most_two_letters_in_a_word() {
        assert!(score("scrn", "Scharnhorst").is_some());
        assert_eq!(score("scht", "Scharnhorst"), None);
        assert_eq!(score("sn", "Scharnhorst"), None);
    }

    #[test]
    fn a_quoted_phrase_is_a_run_starting_a_word() {
        assert!(score("\"Alsace\"", ALSACE_PATH).is_some());
        assert!(score("\"alsace hull\"", ALSACE_PATH).is_some());
        assert!(score("\"Alsace\"", "Alsace_hull").is_some());
        assert_eq!(score("\"Alsace\"", "XAlsacex"), None);
        assert_eq!(score("\"alsce\"", ALSACE_PATH), None);
        assert!(score("alsce", ALSACE_PATH).is_some());
    }

    #[test]
    fn quoted_and_unquoted_terms_must_all_match() {
        assert!(score("\"alsace\" hull", ALSACE_PATH).is_some());
        assert!(score("geo \"alsace\" \"france\"", ALSACE_PATH).is_some());
        assert_eq!(score("\"alsace\" yamato", ALSACE_PATH), None);
        assert_eq!(score("hull \"yamato\"", ALSACE_PATH), None);
    }

    #[test]
    fn an_open_quote_runs_to_the_end() {
        let query = FilterQuery::new("hull \"alsa");
        assert!(query.keeps("Alsace_Hull"));
        assert!(!query.keeps("Hull_Xalsace"));
        assert_eq!(FilterQuery::new("\"").ranges("Roll"), Some(Vec::new()));
    }

    #[test]
    fn typographic_quotes_mark_a_phrase() {
        assert!(score("\u{201c}Alsace\u{201d}", ALSACE_PATH).is_some());
        assert_eq!(score("\u{201c}Alsace\u{201d}", "XAlsacex"), None);
    }

    #[test]
    fn every_term_is_marked() {
        assert_eq!(ranges("\"Alsace\"", "FSB510_Alsace_Hull"), Some(std::iter::once(7..13).collect()));
        assert_eq!(ranges("\"hull\" \"alsace\"", "FSB510_Alsace_Hull"), Some(std::iter::once(7..18).collect()));
        assert_eq!(ranges("\"als\" fsb", "FSB510_Alsace_Hull"), Some(vec![0..3, 7..10]));
    }

    /// Many one-letter words and a query that almost fits them: placing
    /// letters forward and backing out takes on the order of 10^17 tries here.
    #[test]
    fn a_query_that_almost_fits_many_short_words_is_refused_quickly() {
        let text = vec!["s"; 60].join(" ");
        let query = format!("{}x", "s".repeat(30));
        assert_eq!(ranges(&query, &text), None);
    }
}

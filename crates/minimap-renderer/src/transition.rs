//! State changes eased over displayed time.
//!
//! A draw command carries when a change was first drawn and what it changed
//! from; a rasterizer evaluates it at the frame's clock and playback speed.
//! Seeking, a frame drawn between two baked frames and a video export
//! therefore show the same picture for the same clock and speed. Durations
//! are in displayed seconds, so a fast export shows a change for as long as
//! live playback does.

use wows_replays::types::GameClock;

use crate::timing::PlaybackRate;
use crate::timing::SPEED_LADDER;

/// Seconds of displayed time, as opposed to game time.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct DisplaySeconds(f32);

impl DisplaySeconds {
    pub const fn new(seconds: f32) -> Self {
        Self(seconds)
    }

    pub const fn value(self) -> f32 {
        self.0
    }

    /// The game time this covers when played at `rate`.
    pub fn game_seconds(self, rate: PlaybackRate) -> f32 {
        self.0 * rate.game_seconds_per_second()
    }
}

/// How long a bar takes to ease to a new value, a roster row to slide to its
/// new place, and a sunk ship's icon to give way to its marker.
pub const SETTLE: DisplaySeconds = DisplaySeconds(0.25);

/// How long a badge takes to fade in or out.
pub const FADE: DisplaySeconds = DisplaySeconds(0.2);

/// How long lost HP stays drawn as a chunk past the fill before it drains.
pub const CHUNK_HOLD: DisplaySeconds = DisplaySeconds(0.35);

/// How long a chunk of lost HP takes to drain.
pub const CHUNK_DRAIN: DisplaySeconds = DisplaySeconds(0.3);

/// How long a consumable slot stays lit after its consumable activates.
pub const FLASH: DisplaySeconds = DisplaySeconds(0.4);

/// The longest of the durations above.
const LONGEST: DisplaySeconds = DisplaySeconds(CHUNK_HOLD.0 + CHUNK_DRAIN.0);

/// The size a badge starts at when it appears, as a fraction of its own.
pub const APPEAR_SCALE: f32 = 0.6;

/// The size a sunk ship's icon shrinks to as it fades, as a fraction of its
/// own.
pub const SINK_SCALE: f32 = 0.5;

/// Peak opacity of the light over a consumable slot that just activated.
pub const FLASH_ALPHA: f32 = 0.55;

/// Opacity of the chunk of lost HP drawn past an HP bar's fill.
pub const CHUNK_ALPHA: f32 = 0.85;

/// The color of the chunk of lost HP drawn past an HP bar's fill.
pub const CHUNK_RGB: [u8; 3] = [255, 236, 200];

/// Cubic ease-out: fast start, gentle stop. `progress` is clamped to 0..=1.
pub fn ease_out_cubic(progress: f32) -> f32 {
    let progress = progress.clamp(0.0, 1.0);

    1.0 - (1.0 - progress).powi(3)
}

/// A change of playback speed: the clock it happened at, and the speed
/// before it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RateChange {
    pub at: GameClock,
    pub previous: PlaybackRate,
}

/// The clock a frame is drawn at and the speed it is played at, which is all
/// a rasterizer needs to place every transition in it.
///
/// With the last change of speed, game time before it is counted at the
/// speed it played at, so changing speed (even while paused) keeps every
/// transition where it was rather than jumping it along or back.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AnimationClock {
    pub clock: GameClock,
    pub rate: PlaybackRate,
    pub rate_change: Option<RateChange>,
}

impl AnimationClock {
    pub fn new(clock: GameClock, rate: PlaybackRate) -> Self {
        Self { clock, rate, rate_change: None }
    }

    /// This clock with game time before `change.at` counted at
    /// `change.previous`.
    pub fn with_rate_change(self, change: RateChange) -> Self {
        Self { rate_change: Some(change), ..self }
    }

    /// This clock with no speed faster than `fastest`.
    ///
    /// Baked commands keep a change only as long as it runs at
    /// [`RETAINED_RATE`]; drawn faster, it would be dropped mid-way and snap.
    /// Capped, it finishes within what was kept, which at such a speed is a
    /// frame or two of video anyway.
    pub fn within(self, fastest: PlaybackRate) -> Self {
        let cap = |rate: PlaybackRate| {
            if rate.game_seconds_per_second() > fastest.game_seconds_per_second() { fastest } else { rate }
        };
        let rate_change = self.rate_change.map(|change| RateChange { previous: cap(change.previous), ..change });

        Self { clock: self.clock, rate: cap(self.rate), rate_change }
    }

    /// The displayed seconds between game clocks `from` and `to`, `from` not
    /// after `to`.
    fn display_between(self, from: GameClock, to: GameClock) -> f32 {
        let at = |rate: PlaybackRate, game: f32| game / rate.game_seconds_per_second();
        match self.rate_change {
            Some(change) if to <= change.at => at(change.previous, to - from),
            Some(change) if from < change.at => at(change.previous, change.at - from) + at(self.rate, to - change.at),
            _ => at(self.rate, to - from),
        }
    }

    /// The displayed seconds since a change first drawn at `start`.
    fn display_since(self, start: GameClock) -> f32 {
        if self.clock <= start {
            return 0.0;
        }

        self.display_between(start, self.clock)
    }

    /// How far, from 0 to 1, a change first drawn at `start` that lasts
    /// `duration` has run, before easing.
    pub fn progress(self, start: GameClock, duration: DisplaySeconds) -> f32 {
        if duration.value() <= 0.0 {
            return 1.0;
        }

        (self.display_since(start) / duration.value()).clamp(0.0, 1.0)
    }
}

/// How far a change first drawn at `start` has eased over `duration`. A frame
/// drawn without a clock draws every change finished.
pub fn eased(clock: Option<AnimationClock>, start: GameClock, duration: DisplaySeconds) -> f32 {
    clock.map_or(1.0, |clock| ease_out_cubic(clock.progress(start, duration)))
}

/// The fastest speed a viewer of baked commands offers, which is what a bake
/// keeps every change long enough for.
pub const RETAINED_RATE: PlaybackRate = match PlaybackRate::new(SPEED_LADDER[SPEED_LADDER.len() - 1]) {
    Some(rate) => rate,
    None => PlaybackRate::REAL_TIME,
};

/// How long the renderer keeps a change in the commands it emits, in game
/// seconds: long enough that every transition has finished at
/// [`RETAINED_RATE`], or at `rate` when that is faster.
pub fn retention(rate: PlaybackRate) -> f32 {
    LONGEST.value() * RETAINED_RATE.game_seconds_per_second().max(rate.game_seconds_per_second())
}

/// How long the renderer keeps drawing an element that ended, in game
/// seconds, so it can fade out at [`RETAINED_RATE`], or at `rate` when that
/// is faster.
pub fn fade_retention(rate: PlaybackRate) -> f32 {
    FADE.value() * RETAINED_RATE.game_seconds_per_second().max(rate.game_seconds_per_second())
}

/// A value that eases between two others.
pub trait Lerp: Copy {
    fn lerp(self, to: Self, amount: f32) -> Self;
}

impl Lerp for f32 {
    fn lerp(self, to: Self, amount: f32) -> Self {
        self + (to - self) * amount
    }
}

/// Where a roster row sits in its panel, in unscaled panel pixels from the
/// panel's top.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "rkyv", derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize))]
pub struct RowPlace {
    pub top: f32,
    pub height: f32,
}

impl Lerp for RowPlace {
    fn lerp(self, to: Self, amount: f32) -> Self {
        Self { top: self.top.lerp(to.top, amount), height: self.height.lerp(to.height, amount) }
    }
}

/// One change of a [`Track`]: the value it changed to, and the clock of the
/// frame that first drew it.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "rkyv", derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize))]
pub struct Change<T> {
    pub at: GameClock,
    pub to: T,
}

/// A value's recent changes, oldest first, after `settled`.
///
/// Each change eases from wherever the one before had brought the value when
/// it began, so a change landing during another carries on from the value
/// shown rather than jumping.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "rkyv", derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize))]
pub struct Track<T> {
    pub settled: T,
    pub changes: Vec<Change<T>>,
}

impl<T: Lerp> Track<T> {
    /// The value every change leads to.
    pub fn latest(&self) -> T {
        self.changes.last().map_or(self.settled, |change| change.to)
    }

    /// The value shown at `clock`, each change easing over `duration`.
    pub fn shown(&self, clock: Option<AnimationClock>, duration: DisplaySeconds) -> T {
        self.chained(clock, |from, _, to, elapsed| from.lerp(to, eased_over(elapsed, duration)))
    }

    /// The value at `clock` when each change runs along `curve`, given the
    /// value it starts from, the value the change before it led to, the value
    /// it ends at and the displayed seconds since it began.
    fn chained(&self, clock: Option<AnimationClock>, curve: impl Fn(T, T, T, f32) -> T) -> T {
        let Some(clock) = clock else {
            return self.latest();
        };

        let mut from = self.settled;
        let mut target = self.settled;
        let mut current: Option<&Change<T>> = None;
        for change in self.changes.iter().take_while(|change| change.at <= clock.clock) {
            if let Some(previous) = current {
                from = curve(from, target, previous.to, clock.display_between(previous.at, change.at));
                target = previous.to;
            }
            current = Some(change);
        }

        match current {
            Some(change) => curve(from, target, change.to, clock.display_since(change.at)),
            None => self.settled,
        }
    }
}

impl Track<f32> {
    /// Where an HP bar's fill is drawn to at `clock`.
    pub fn fill(&self, clock: Option<AnimationClock>) -> f32 {
        self.shown(clock, SETTLE)
    }

    /// Where the chunk of lost HP past the fill ends at `clock`, never short
    /// of the fill: a hit leaves the HP it took drawn for [`CHUNK_HOLD`], then
    /// drains it over [`CHUNK_DRAIN`]. A heal, told by the HP it leads to
    /// against the HP before it, starts no hold: the chunk eases down with it.
    pub fn damage_chunk(&self, clock: Option<AnimationClock>) -> f32 {
        let chunk = self.chained(clock, |from, before, to, elapsed| {
            if to >= before {
                return from.lerp(to, eased_over(elapsed, SETTLE));
            }
            let hold = CHUNK_HOLD.value();
            if elapsed <= hold { from } else { from.lerp(to, eased_over(elapsed - hold, CHUNK_DRAIN)) }
        });

        chunk.max(self.fill(clock))
    }
}

/// How an element that comes and goes is faded in and out.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "rkyv", derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize))]
pub struct Fade {
    /// The clock of the frame that first drew it. `None` for an element
    /// already there when drawing began.
    pub appeared: Option<GameClock>,
    /// The clock of the first frame it was no longer there for. The renderer
    /// keeps drawing it for a while after so it can fade out.
    pub ended: Option<GameClock>,
}

impl Fade {
    /// An element drawn as it is, with nothing to fade.
    pub const SETTLED: Self = Self { appeared: None, ended: None };

    fn appearing(&self, clock: Option<AnimationClock>) -> f32 {
        self.appeared.map_or(1.0, |at| eased(clock, at, FADE))
    }

    /// How opaque the element is drawn at `clock`, from 0 to 1. An ended
    /// element drawn without a clock is not drawn at all.
    pub fn opacity(&self, clock: Option<AnimationClock>) -> f32 {
        let leaving = self.ended.map_or(1.0, |at| 1.0 - eased(clock, at, FADE));

        self.appearing(clock) * leaving
    }

    /// How large the element is drawn at `clock`, as a fraction of its size.
    pub fn scale(&self, clock: Option<AnimationClock>) -> f32 {
        APPEAR_SCALE.lerp(1.0, self.appearing(clock))
    }

    pub fn is_ended(&self) -> bool {
        self.ended.is_some()
    }
}

/// What the renderer remembers of a value from frame to frame, to hand its
/// rasterizers a [`Track`].
#[derive(Debug, Clone)]
pub struct History<T> {
    settled: T,
    last: T,
    changes: Vec<Change<T>>,
}

impl<T: Lerp + PartialEq> History<T> {
    /// The most changes kept. Past this the oldest is taken as settled, which
    /// at worst makes a long run of hits start its ease a little off.
    const MOST_CHANGES: usize = 6;

    /// A value first drawn as `value`, with nothing to ease.
    pub fn new(value: T) -> Self {
        Self { settled: value, last: value, changes: Vec::new() }
    }

    /// Records `value` as drawn by the frame at `at`. Changes are dropped once
    /// the newest of them is `retention` game seconds old, as every one has
    /// finished by then.
    pub fn observe(&mut self, at: GameClock, value: T, retention: f32) {
        if self.changes.last().is_some_and(|newest| at - newest.at > retention) {
            self.settled = self.last;
            self.changes.clear();
        }
        if value != self.last {
            self.changes.push(Change { at, to: value });
            self.last = value;
        }
        if self.changes.len() > Self::MOST_CHANGES {
            let oldest = self.changes.remove(0);
            self.settled = oldest.to;
        }
    }

    /// The track to draw, or `None` while nothing is easing.
    pub fn track(&self) -> Option<Track<T>> {
        (!self.changes.is_empty()).then(|| Track { settled: self.settled, changes: self.changes.clone() })
    }
}

/// Which elements of one kind the renderer drew last frame, so that one that
/// appears fades in and one that ends is drawn on while it fades out.
///
/// Elements are told apart by a key `K`; `V` is what is drawn for one.
#[derive(Debug, Clone)]
pub struct Presence<K, V> {
    started: bool,
    /// Last frame's elements, in the order they were drawn.
    last: Vec<Shown<K, V>>,
    /// Elements that ended, oldest first.
    ended: Vec<Ended<K, V>>,
}

#[derive(Debug, Clone)]
struct Shown<K, V> {
    key: K,
    appeared: Option<GameClock>,
    value: V,
}

#[derive(Debug, Clone)]
struct Ended<K, V> {
    shown: Shown<K, V>,
    at: GameClock,
}

impl<K, V> Default for Presence<K, V> {
    fn default() -> Self {
        Self::new()
    }
}

impl<K, V> Presence<K, V> {
    pub fn new() -> Self {
        Self { started: false, last: Vec::new(), ended: Vec::new() }
    }
}

impl<K: PartialEq + Clone, V: Clone> Presence<K, V> {
    /// Records the frame at `at` drawing `current`, and returns what to draw:
    /// `current` with each element's fade, then the elements that ended less
    /// than `retention` game seconds before `at`. Elements drawn by the first
    /// frame recorded are taken as already there.
    pub fn update(&mut self, at: GameClock, current: Vec<(K, V)>, retention: f32) -> Vec<(V, Fade)> {
        let first = !self.started;
        self.started = true;

        let mut shown: Vec<Shown<K, V>> = Vec::with_capacity(current.len());
        for (key, value) in current {
            let appeared = match self.last.iter().find(|last| last.key == key) {
                Some(last) => last.appeared,
                None => self
                    .ended
                    .iter()
                    .find(|ended| ended.shown.key == key)
                    .map_or(if first { None } else { Some(at) }, |ended| ended.shown.appeared),
            };
            self.ended.retain(|ended| ended.shown.key != key);
            shown.push(Shown { key, appeared, value });
        }

        let last = std::mem::take(&mut self.last);
        for gone in last.into_iter().filter(|last| !shown.iter().any(|now| now.key == last.key)) {
            self.ended.push(Ended { shown: gone, at });
        }
        self.ended.retain(|ended| at - ended.at <= retention);

        let mut drawn: Vec<(V, Fade)> =
            shown.iter().map(|now| (now.value.clone(), Fade { appeared: now.appeared, ended: None })).collect();
        drawn.extend(
            self.ended.iter().map(|ended| {
                (ended.shown.value.clone(), Fade { appeared: ended.shown.appeared, ended: Some(ended.at) })
            }),
        );
        self.last = shown;

        drawn
    }
}

/// `elapsed` displayed seconds into `duration`, eased.
fn eased_over(elapsed: f32, duration: DisplaySeconds) -> f32 {
    if duration.value() <= 0.0 {
        return 1.0;
    }

    ease_out_cubic(elapsed / duration.value())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rate(speed: f32) -> PlaybackRate {
        PlaybackRate::new(speed).expect("a positive rate")
    }

    fn at(clock: f32, speed: f32) -> Option<AnimationClock> {
        Some(AnimationClock::new(GameClock(clock), rate(speed)))
    }

    fn close(actual: f32, expected: f32) {
        assert!((actual - expected).abs() < 1e-4, "{actual} is not {expected}");
    }

    #[test]
    fn easing_starts_at_zero_ends_at_one_and_runs_ahead_of_linear() {
        close(ease_out_cubic(0.0), 0.0);
        close(ease_out_cubic(0.5), 0.875);
        close(ease_out_cubic(1.0), 1.0);
        close(ease_out_cubic(3.0), 1.0);
        close(ease_out_cubic(-1.0), 0.0);
    }

    #[test]
    fn a_change_is_eased_over_display_time_at_any_speed() {
        let start = GameClock(100.0);

        close(eased(at(100.0, 1.0), start, SETTLE), 0.0);
        close(eased(at(100.125, 1.0), start, SETTLE), 0.875);
        close(eased(at(100.25, 1.0), start, SETTLE), 1.0);

        // At 20x the same quarter second of display covers five game seconds.
        close(eased(at(102.5, 20.0), start, SETTLE), 0.875);
        close(eased(at(100.25, 20.0), start, SETTLE), ease_out_cubic(0.05));
    }

    #[test]
    fn a_clock_long_past_or_before_a_change_holds_it_at_an_end() {
        let start = GameClock(100.0);

        close(eased(at(900.0, 1.0), start, SETTLE), 1.0);
        close(eased(at(50.0, 1.0), start, SETTLE), 0.0);
        close(eased(None, start, SETTLE), 1.0);
    }

    fn hit(from: f32, to: f32, when: f32) -> Track<f32> {
        Track { settled: from, changes: vec![Change { at: GameClock(when), to }] }
    }

    #[test]
    fn a_fill_eases_to_its_new_value() {
        let track = hit(1.0, 0.5, 10.0);

        close(track.fill(at(9.0, 1.0)), 1.0);
        close(track.fill(at(10.0, 1.0)), 1.0);
        close(track.fill(at(10.125, 1.0)), 1.0 - 0.5 * 0.875);
        close(track.fill(at(11.0, 1.0)), 0.5);
        close(track.fill(None), 0.5);
    }

    #[test]
    fn lost_hp_holds_as_a_chunk_then_drains() {
        let track = hit(1.0, 0.5, 10.0);

        // Held for the whole of the hold, though the fill is already down.
        close(track.damage_chunk(at(10.3, 1.0)), 1.0);
        close(track.fill(at(10.3, 1.0)), 0.5);
        // Halfway through the drain.
        close(track.damage_chunk(at(10.5, 1.0)), 1.0 - 0.5 * ease_out_cubic(0.5));
        // Gone with the drain, down to the fill.
        close(track.damage_chunk(at(10.65, 1.0)), 0.5);
        // Ten times as long in game time at ten times the speed.
        close(track.damage_chunk(at(13.4, 10.0)), 1.0);
        close(track.damage_chunk(at(16.5, 10.0)), 0.5);
    }

    #[test]
    fn a_heal_eases_up_with_no_chunk() {
        let track = hit(0.4, 0.6, 10.0);

        let fill = track.fill(at(10.1, 1.0));
        assert!(fill > 0.4 && fill < 0.6, "{fill}");
        close(track.damage_chunk(at(10.1, 1.0)), fill);
    }

    #[test]
    fn a_change_during_another_carries_on_from_the_value_shown() {
        let track = Track {
            settled: 1.0,
            changes: vec![Change { at: GameClock(10.0), to: 0.5 }, Change { at: GameClock(10.125), to: 0.0 }],
        };
        let shown_at_second = 1.0 - 0.5 * 0.875;

        close(track.fill(at(10.125, 1.0)), shown_at_second);
        close(track.fill(at(10.25, 1.0)), shown_at_second * (1.0 - 0.875));
        close(track.fill(at(20.0, 1.0)), 0.0);
    }

    #[test]
    fn history_keeps_changes_until_every_one_has_finished() {
        let mut history = History::new(1.0f32);
        history.observe(GameClock(1.0), 1.0, 10.0);
        assert_eq!(history.track(), None);

        history.observe(GameClock(2.0), 0.5, 10.0);
        let track = history.track().expect("a change");
        assert_eq!(track.settled, 1.0);
        assert_eq!(track.changes, vec![Change { at: GameClock(2.0), to: 0.5 }]);

        history.observe(GameClock(11.0), 0.5, 10.0);
        assert!(history.track().is_some());
        history.observe(GameClock(12.5), 0.5, 10.0);
        assert_eq!(history.track(), None);
    }

    #[test]
    fn a_fade_runs_in_and_out_and_hides_an_ended_element_without_a_clock() {
        let fade = Fade { appeared: Some(GameClock(10.0)), ended: None };
        close(fade.opacity(at(10.0, 1.0)), 0.0);
        close(fade.scale(at(10.0, 1.0)), APPEAR_SCALE);
        close(fade.opacity(at(10.2, 1.0)), 1.0);
        close(fade.scale(at(10.2, 1.0)), 1.0);

        let ending = Fade { appeared: None, ended: Some(GameClock(20.0)) };
        close(ending.opacity(at(20.0, 1.0)), 1.0);
        close(ending.opacity(at(20.2, 1.0)), 0.0);
        close(ending.opacity(None), 0.0);
    }

    #[test]
    fn presence_fades_new_elements_in_and_keeps_ended_ones_for_their_fade() {
        let mut presence: Presence<u32, &str> = Presence::new();

        let first = presence.update(GameClock(1.0), vec![(1, "a")], 5.0);
        assert_eq!(first, vec![("a", Fade::SETTLED)]);

        let second = presence.update(GameClock(2.0), vec![(1, "a"), (2, "b")], 5.0);
        assert_eq!(second, vec![("a", Fade::SETTLED), ("b", Fade { appeared: Some(GameClock(2.0)), ended: None })]);

        let third = presence.update(GameClock(3.0), vec![(2, "b")], 5.0);
        assert_eq!(
            third,
            vec![
                ("b", Fade { appeared: Some(GameClock(2.0)), ended: None }),
                ("a", Fade { appeared: None, ended: Some(GameClock(3.0)) }),
            ]
        );

        let later = presence.update(GameClock(8.5), vec![(2, "b")], 5.0);
        assert_eq!(later, vec![("b", Fade { appeared: Some(GameClock(2.0)), ended: None })]);
    }

    #[test]
    fn an_element_back_before_its_fade_ends_is_drawn_once() {
        let mut presence: Presence<u32, &str> = Presence::new();
        presence.update(GameClock(1.0), vec![(1, "a")], 5.0);
        presence.update(GameClock(2.0), Vec::new(), 5.0);

        let back = presence.update(GameClock(2.5), vec![(1, "a")], 5.0);
        assert_eq!(back, vec![("a", Fade::SETTLED)]);
    }

    #[test]
    fn changing_speed_keeps_a_transition_where_it_was() {
        let start = GameClock(100.0);
        let slow = rate(1.0);
        let fast = rate(20.0);
        // Half way at 1x, a tenth of a second in.
        let before = AnimationClock::new(GameClock(100.125), slow).progress(start, SETTLE);
        close(before, 0.5);

        let change = RateChange { at: GameClock(100.125), previous: slow };
        let paused_after = AnimationClock::new(GameClock(100.125), fast).with_rate_change(change);
        close(paused_after.progress(start, SETTLE), before);

        // The rest runs at the new speed: an eighth of a display second is 2.5 game seconds at 20x.
        let later = AnimationClock::new(GameClock(102.625), fast).with_rate_change(change);
        close(later.progress(start, SETTLE), 1.0);
        let partway = AnimationClock::new(GameClock(101.375), fast).with_rate_change(change);
        close(partway.progress(start, SETTLE), 0.75);
    }

    #[test]
    fn a_speed_past_what_a_bake_keeps_finishes_within_it() {
        let start = GameClock(100.0);
        let kept_for = retention(PlaybackRate::REAL_TIME);
        let export = AnimationClock::new(GameClock(100.0 + kept_for), rate(1200.0));

        assert!(export.progress(start, CHUNK_HOLD) < 1.0, "uncapped, it is still running when the bake drops it");
        close(export.within(RETAINED_RATE).progress(start, CHUNK_HOLD), 1.0);
        let track = hit(1.0, 0.5, 100.0);
        close(track.damage_chunk(Some(export.within(RETAINED_RATE))), 0.5);
    }

    #[test]
    fn a_heal_after_a_hit_does_not_restart_the_hold() {
        let track = Track {
            settled: 1.0,
            changes: vec![Change { at: GameClock(10.0), to: 0.2 }, Change { at: GameClock(10.1), to: 0.4 }],
        };

        // Held at full until the heal lands, then easing down with it rather than held again.
        close(track.damage_chunk(at(10.1, 1.0)), 1.0);
        assert!(track.damage_chunk(at(10.2, 1.0)) < 0.7, "{}", track.damage_chunk(at(10.2, 1.0)));
        close(track.damage_chunk(at(10.4, 1.0)), 0.4);
    }
}

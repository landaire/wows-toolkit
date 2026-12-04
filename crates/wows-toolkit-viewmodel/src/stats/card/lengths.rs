//! How long the battles ran.

use std::collections::BTreeMap;
use std::time::Duration;

use crate::stats::card::CardBattle;

/// The most common battle length, to the whole minute.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LengthMode {
    /// Battles in it lasted at least this many minutes and less than one more.
    pub minute: u64,
    pub battles: usize,
}

/// The spread of battle lengths, over the battles that recorded one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LengthStats {
    pub min: Duration,
    /// The middle length, or the mean of the two middle ones for an even count.
    pub median: Duration,
    pub mode: LengthMode,
    pub max: Duration,
    /// Battles with a recorded length.
    pub measured: usize,
}

impl LengthStats {
    /// `None` when no battle recorded its length.
    pub(super) fn from_battles(battles: &[CardBattle]) -> Option<Self> {
        let mut lengths: Vec<Duration> = battles.iter().filter_map(|battle| battle.duration).collect();
        lengths.sort_unstable();
        let (&min, &max) = (lengths.first()?, lengths.last()?);

        let middle = lengths.len() / 2;
        let median = if lengths.len() % 2 == 1 { lengths[middle] } else { (lengths[middle - 1] + lengths[middle]) / 2 };

        let mut minutes: BTreeMap<u64, usize> = BTreeMap::new();
        for length in &lengths {
            *minutes.entry(length.as_secs() / 60).or_default() += 1;
        }
        // The shortest of equally common minutes, so the choice is stable.
        let (minute, count) = minutes.into_iter().fold(
            (0, 0),
            |best, (minute, count)| {
                if count > best.1 { (minute, count) } else { best }
            },
        );

        Some(Self { min, median, mode: LengthMode { minute, battles: count }, max, measured: lengths.len() })
    }
}

//! How the battles ended: the finish reason the battle end carries, and how one-sided or close
//! each win and loss was.

use std::time::Duration;

use wowsunpack::game_types::FinishType;
use wowsunpack::recognized::Recognized;

use crate::stats::card::CardBattle;

/// A win or loss at most this long is a stomp.
pub const STOMP_LIMIT: Duration = Duration::from_secs(5 * 60);

/// A battle decided on points that finished at most this many points apart is close.
pub const CLOSE_SCORE_MARGIN: i64 = 100;

/// A battle decided some other way than the clock with at most this much time left is close.
pub const CLOSE_FINAL_STRETCH: Duration = Duration::from_secs(60);

/// Why a battle ended, as the card groups the game's finish reasons.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Ending {
    /// Every ship of one team was sunk.
    Elimination,
    /// A team reached the mode's points limit.
    PointsLimit,
    /// The time limit ran out, decided by the points lead.
    Timeout,
    /// A team's points fell to zero.
    PointsDepleted,
    BaseCaptured,
    /// A finish reason of another mode, such as an operation's mission result.
    Other,
    /// The battle end carries no reason, or one this build does not recognize.
    Unknown,
}

impl Ending {
    pub const ALL: [Self; 7] = [
        Self::Elimination,
        Self::PointsLimit,
        Self::Timeout,
        Self::PointsDepleted,
        Self::BaseCaptured,
        Self::Other,
        Self::Unknown,
    ];

    pub fn from_finish_type(finish_type: Option<&Recognized<FinishType>>) -> Self {
        let Some(Recognized::Known(finish_type)) = finish_type else { return Self::Unknown };

        match finish_type {
            FinishType::Extermination => Self::Elimination,
            FinishType::Score | FinishType::ScoreExcess => Self::PointsLimit,
            FinishType::Timeout | FinishType::ScoreOnTimeout => Self::Timeout,
            FinishType::ScoreZero => Self::PointsDepleted,
            FinishType::BaseCaptured => Self::BaseCaptured,
            FinishType::Failure
            | FinishType::Technical
            | FinishType::PveMainTaskSucceeded
            | FinishType::PveMainTaskFailed => Self::Other,
            FinishType::Unknown => Self::Unknown,
        }
    }

    /// Whether the ending is always shown, even with no battle ending that way.
    pub fn is_common(self) -> bool {
        matches!(self, Self::Elimination | Self::PointsLimit | Self::Timeout)
    }

    fn slot(self) -> usize {
        Self::ALL.iter().position(|ending| *ending == self).expect("every ending is listed")
    }
}

/// Wins and losses by how they ended.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct EndingTally {
    wins: [usize; Ending::ALL.len()],
    losses: [usize; Ending::ALL.len()],
}

impl EndingTally {
    pub(super) fn from_battles(battles: &[CardBattle]) -> Self {
        let mut tally = Self::default();
        for battle in battles {
            if battle.game.is_win {
                tally.wins[battle.ending.slot()] += 1;
            } else if battle.game.is_loss {
                tally.losses[battle.ending.slot()] += 1;
            }
        }

        tally
    }

    pub fn wins(&self, ending: Ending) -> usize {
        self.wins[ending.slot()]
    }

    pub fn losses(&self, ending: Ending) -> usize {
        self.losses[ending.slot()]
    }
}

/// How many battles were one-sided or close, by the definitions of [`is_stomp`] and [`is_close`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MarginTally {
    pub stomps: usize,
    pub stomped: usize,
    pub close_wins: usize,
    pub close_losses: usize,
}

impl MarginTally {
    pub(super) fn from_battles(battles: &[CardBattle]) -> Self {
        let mut tally = Self::default();
        for battle in battles {
            let (stomp, close) = (is_stomp(battle), is_close(battle));
            if battle.game.is_win {
                tally.stomps += usize::from(stomp);
                tally.close_wins += usize::from(close);
            } else if battle.game.is_loss {
                tally.stomped += usize::from(stomp);
                tally.close_losses += usize::from(close);
            }
        }

        tally
    }
}

/// Whether the battle was over within [`STOMP_LIMIT`].
pub fn is_stomp(battle: &CardBattle) -> bool {
    battle.duration.is_some_and(|duration| duration <= STOMP_LIMIT)
}

/// Whether the battle was close: decided on points or the clock with the teams at most
/// [`CLOSE_SCORE_MARGIN`] apart, or decided any way but the clock with at most
/// [`CLOSE_FINAL_STRETCH`] left. A battle that ran out the clock always ends at the limit, so the
/// time left says nothing about it, nor about a battle whose end reason is unknown.
pub fn is_close(battle: &CardBattle) -> bool {
    let on_points = matches!(battle.ending, Ending::PointsLimit | Ending::Timeout)
        && battle.score.is_some_and(|score| score.margin() <= CLOSE_SCORE_MARGIN);
    let late = !matches!(battle.ending, Ending::Timeout | Ending::Unknown)
        && match (battle.duration, battle.time_limit) {
            (Some(duration), Some(limit)) => limit.saturating_sub(duration) <= CLOSE_FINAL_STRETCH,
            _ => false,
        };

    on_points || late
}

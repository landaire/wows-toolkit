//! Which of the session's windows open here without the reader asking.

use std::collections::HashSet;
use std::collections::VecDeque;
use std::time::Duration;
use std::time::Instant;

use wows_toolkit_services::collab::BoardId;
use wows_toolkit_services::collab::ReplayId;
use wows_toolkit_services::collab::ReplayNews;

/// How many replays are watched at once before one that opens by itself takes the place of another.
const WATCH_LIMIT: usize = 2;

/// A host that opens this many replays inside [`BURST_WINDOW`] is left.
const BURST_LIMIT: usize = 5;
const BURST_WINDOW: Duration = Duration::from_secs(10);

/// The host opened [`BURST_LIMIT`] replays inside [`BURST_WINDOW`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("the host opened too many replays at once")]
pub struct OpenedTooFast;

/// The watches to open and to close.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WatchPlan {
    pub open: Vec<ReplayId>,
    /// The oldest watches, closed to make room.
    pub close: Vec<ReplayId>,
}

/// A replay this end was asked to watch.
struct Watch {
    replay_id: ReplayId,
    /// Whether its viewport has been seen up. One that has and is gone was closed.
    shown: bool,
}

/// What has opened by itself in one session.
#[derive(Default)]
pub struct AutoOpen {
    /// The replays the host has open that were dealt with, so one it announces twice opens once.
    replays: HashSet<ReplayId>,
    /// The boards that were dealt with, so one the reader closed stays closed.
    boards: HashSet<BoardId>,
    /// When the host opened each replay of the last [`BURST_WINDOW`], oldest first.
    opened_at: VecDeque<Instant>,
    /// The replays watched, oldest first.
    watches: Vec<Watch>,
}

impl AutoOpen {
    /// Lets go of the watches the reader has closed, `is_up` being whether a replay's viewport is
    /// up.
    pub fn settle(&mut self, is_up: impl Fn(ReplayId) -> bool) {
        self.watches.retain_mut(|watch| {
            let up = is_up(watch.replay_id);
            watch.shown |= up;

            up || !watch.shown
        });
    }

    /// Notes a watch the reader asked for.
    pub fn asked(&mut self, replay_id: ReplayId) {
        if !self.is_watching(replay_id) {
            self.watches.push(Watch { replay_id, shown: false });
        }
    }

    /// What to watch after `news`. `forced` is what a host opened for everyone, which `declined`,
    /// the reader's setting against windows opening by themselves, does not stop.
    pub fn plan(
        &mut self,
        news: &[ReplayNews],
        forced: &[ReplayId],
        declined: bool,
        now: Instant,
    ) -> Result<WatchPlan, OpenedTooFast> {
        let mut plan = WatchPlan::default();
        for one in news {
            match *one {
                ReplayNews::OpenBeforeJoining(replay_id) => {
                    let first = self.replays.insert(replay_id);
                    if first && !declined && self.watches.len() < WATCH_LIMIT {
                        self.open(&mut plan, replay_id);
                    }
                }
                ReplayNews::Opened(replay_id) => {
                    if !self.replays.insert(replay_id) {
                        continue;
                    }
                    self.count_opening(now)?;
                    if !declined {
                        self.open(&mut plan, replay_id);
                    }
                }
                ReplayNews::Closed(replay_id) => {
                    self.replays.remove(&replay_id);
                    self.watches.retain(|watch| watch.replay_id != replay_id);
                    plan.open.retain(|open| *open != replay_id);
                }
            }
        }
        for replay_id in forced {
            self.open(&mut plan, *replay_id);
        }

        Ok(plan)
    }

    /// Whether `board` has been dealt with.
    pub fn knows_board(&self, board: BoardId) -> bool {
        self.boards.contains(&board)
    }

    pub fn note_board(&mut self, board: BoardId) {
        self.boards.insert(board);
    }

    fn is_watching(&self, replay_id: ReplayId) -> bool {
        self.watches.iter().any(|watch| watch.replay_id == replay_id)
    }

    fn count_opening(&mut self, now: Instant) -> Result<(), OpenedTooFast> {
        self.opened_at.push_back(now);
        while self.opened_at.front().is_some_and(|opened| now.duration_since(*opened) >= BURST_WINDOW) {
            self.opened_at.pop_front();
        }

        if self.opened_at.len() >= BURST_LIMIT { Err(OpenedTooFast) } else { Ok(()) }
    }

    /// Puts `replay_id` on `plan`, in place of the oldest watch where there is no room.
    fn open(&mut self, plan: &mut WatchPlan, replay_id: ReplayId) {
        if self.is_watching(replay_id) {
            return;
        }
        if self.watches.len() >= WATCH_LIMIT {
            let oldest = self.watches.remove(0).replay_id;
            // One not opened yet has nothing to close.
            match plan.open.iter().position(|open| *open == oldest) {
                Some(at) => {
                    plan.open.remove(at);
                }
                None => plan.close.push(oldest),
            }
        }
        self.watches.push(Watch { replay_id, shown: false });
        plan.open.push(replay_id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(raw: u64) -> ReplayId {
        ReplayId::from_raw(raw)
    }

    /// The replays opened and closed here when the host opens `raw` at `now`.
    fn host_opens(auto: &mut AutoOpen, raw: u64, now: Instant) -> Result<(Vec<u64>, Vec<u64>), OpenedTooFast> {
        let plan = auto.plan(&[ReplayNews::Opened(id(raw))], &[], false, now)?;
        let raw = |ids: Vec<ReplayId>| ids.into_iter().map(ReplayId::raw).collect();

        Ok((raw(plan.open), raw(plan.close)))
    }

    /// Two replays are watched at once: a third takes the place of the first, unless the reader
    /// has closed one already.
    #[test]
    fn a_third_replay_takes_the_place_of_the_oldest() {
        let now = Instant::now();
        let mut auto = AutoOpen::default();

        assert_eq!(host_opens(&mut auto, 1, now), Ok((vec![1], vec![])));
        assert_eq!(host_opens(&mut auto, 2, now), Ok((vec![2], vec![])));
        auto.settle(|_| true);
        assert_eq!(host_opens(&mut auto, 3, now), Ok((vec![3], vec![1])));

        auto.settle(|_| true);
        auto.settle(|replay| replay != id(2));
        assert_eq!(host_opens(&mut auto, 4, now), Ok((vec![4], vec![])), "the reader closed the second");
    }

    /// A burst is counted over a window that moves on, so a host opening replays through an
    /// evening is not taken for one.
    #[test]
    fn openings_far_apart_are_no_burst() {
        let start = Instant::now();
        let mut auto = AutoOpen::default();

        for raw in 0..20 {
            let now = start + Duration::from_secs(3 * raw);
            assert!(host_opens(&mut auto, raw, now).is_ok(), "replay {raw}");
        }

        let hurried = start + Duration::from_secs(100);
        for raw in 100..104 {
            assert!(host_opens(&mut auto, raw, hurried).is_ok(), "replay {raw}");
        }
        assert_eq!(host_opens(&mut auto, 104, hurried), Err(OpenedTooFast));
    }

    /// The replays a host already had open say nothing of how fast it opens them.
    #[test]
    fn joining_a_session_with_many_replays_is_no_burst() {
        let mut auto = AutoOpen::default();
        let news: Vec<ReplayNews> = (0..8).map(|raw| ReplayNews::OpenBeforeJoining(id(raw))).collect();

        let plan = auto.plan(&news, &[], false, Instant::now()).expect("no burst");

        assert_eq!(plan, WatchPlan { open: vec![id(0), id(1)], close: Vec::new() }, "the first two open");
    }
}

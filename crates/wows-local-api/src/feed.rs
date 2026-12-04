//! The messages `GET /api/v1/ws` sends.

use serde::Deserialize;
use serde::Serialize;

use crate::current_match::CurrentMatch;
use crate::current_match::MatchId;

/// One WebSocket text message.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum FeedMessage {
    /// The battle in progress as `GET /api/v1/current-match` gives it, sent on connect and after
    /// every change. `match` is `null` while no battle is in progress.
    Snapshot {
        #[serde(rename = "match")]
        current: Option<Box<CurrentMatch>>,
    },
    /// A battle began. The snapshot that describes it follows.
    MatchStarted { match_id: MatchId },
    /// The battle the game was in ended, or was left.
    MatchEnded { match_id: MatchId },
}

impl FeedMessage {
    /// The snapshot of the feed's `latest` match: the match while it is in progress, `null`
    /// otherwise.
    pub fn snapshot(latest: Option<&CurrentMatch>) -> Self {
        Self::Snapshot { current: in_progress(latest).cloned().map(Box::new) }
    }
}

fn in_progress(latest: Option<&CurrentMatch>) -> Option<&CurrentMatch> {
    latest.filter(|latest| latest.in_progress)
}

/// The messages that move a client from `previous` to `next`: ends, then a start, then the new
/// snapshot. Empty when nothing changed.
///
/// The feed keeps only the latest match, so a battle that started and ended between two updates
/// arrives already over; it is still announced with both a start and an end, so every start a
/// client sees is followed by an end.
pub fn transition(previous: Option<&CurrentMatch>, next: Option<&CurrentMatch>) -> Vec<FeedMessage> {
    if previous == next {
        return Vec::new();
    }

    let running_before = previous.filter(|current| current.in_progress);
    let mut messages = Vec::new();

    if let Some(before) = running_before
        && next.is_none_or(|now| now.match_id != before.match_id || !now.in_progress)
    {
        messages.push(FeedMessage::MatchEnded { match_id: before.match_id });
    }
    if let Some(now) = next {
        let is_new = previous.is_none_or(|before| before.match_id != now.match_id);
        let resumed = !is_new && now.in_progress && running_before.is_none();
        if is_new || resumed {
            messages.push(FeedMessage::MatchStarted { match_id: now.match_id });
        }
        if is_new && !now.in_progress {
            messages.push(FeedMessage::MatchEnded { match_id: now.match_id });
        }
    }
    if in_progress(previous) != in_progress(next) {
        messages.push(FeedMessage::snapshot(next));
    }

    messages
}

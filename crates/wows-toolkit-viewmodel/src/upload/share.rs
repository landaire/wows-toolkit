//! The ShipBuilds replay-share protocol: the request headers, the service's
//! size limit, the response shape and what each refusal means.
//!
//! A share goes to [`RAW_REPLAYS_URL`](super::RAW_REPLAYS_URL). It never
//! carries the analysis consent headers: sharing a render is not agreement to
//! contribute the replay to the service's datasets.

use std::time::Duration;

use serde::Deserialize;

/// The largest replay the service accepts.
pub const MAX_REPLAY_BYTES: u64 = 10 * 1024 * 1024;

/// Asks for a shared, interactive render.
pub const RENDER_HEADER: &str = "x-replay-render";
pub const RENDER_HEADER_VALUE: &str = "1";
/// How the render names the players; see [`ShareNames`].
pub const NAMES_HEADER: &str = "x-replay-render-names";

/// Every share link starts with this. A link that does not is not opened.
pub const SHARE_URL_PREFIX: &str = "https://shipbuilds.com/";

/// How the shared render names the players.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShareNames {
    /// The names and clan tags in the replay.
    Real,
    /// Generated names and clan tags. The text of chat messages is not changed.
    Pseudonym,
}

impl ShareNames {
    pub const fn header_value(self) -> &'static str {
        match self {
            Self::Real => "real",
            Self::Pseudonym => "pseudonym",
        }
    }
}

/// The service's name for one share. The same file shared with the same
/// [`ShareNames`] always has the same id.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(transparent)]
pub struct ShareId(pub String);

/// The page that shows the share, on ShipBuilds itself.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(try_from = "String")]
pub struct ShareUrl(String);

impl ShareUrl {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("the share link {url:?} is not on ShipBuilds")]
pub struct ForeignShareUrl {
    pub url: String,
}

impl TryFrom<String> for ShareUrl {
    type Error = ForeignShareUrl;

    fn try_from(url: String) -> Result<Self, Self::Error> {
        if url.starts_with(SHARE_URL_PREFIX) { Ok(Self(url)) } else { Err(ForeignShareUrl { url }) }
    }
}

/// How far the render has come. The page at [`ShareUrl`] follows it, so the
/// link is usable while the render is still pending.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ShareStatus {
    Pending,
    Ready,
    /// The render will not finish, most often because the service has no game
    /// data for the replay's version yet.
    Failed,
}

/// The service's answer to an accepted share.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ShareResponse {
    pub share_id: ShareId,
    pub share_url: ShareUrl,
    pub share_status: ShareStatus,
}

/// Why the service did not take a share.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ShareRefusal {
    #[error("the replay is larger than ShipBuilds accepts")]
    TooLarge,
    #[error("ShipBuilds could not read the replay: {reason}")]
    Unreadable { reason: String },
    #[error("ShipBuilds is limiting how often this address shares")]
    RateLimited,
    #[error("the ShipBuilds render queue is full")]
    QueueFull { retry_after: Option<Duration> },
    #[error("ShipBuilds answered HTTP {status}")]
    Http { status: u16 },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_accepted_share_is_read() {
        let body = r#"{
            "share_id": "GKhVlf_2jiuTeTwJ",
            "share_url": "https://shipbuilds.com/replay/GKhVlf_2jiuTeTwJ",
            "share_status": "pending"
        }"#;

        let response: ShareResponse = serde_json::from_str(body).unwrap();

        insta::assert_debug_snapshot!(response, @r#"
        ShareResponse {
            share_id: ShareId(
                "GKhVlf_2jiuTeTwJ",
            ),
            share_url: ShareUrl(
                "https://shipbuilds.com/replay/GKhVlf_2jiuTeTwJ",
            ),
            share_status: Pending,
        }
        "#);
    }

    #[test]
    fn a_link_off_shipbuilds_is_rejected() {
        for url in ["file:///C:/Windows/System32/calc.exe", "https://shipbuilds.com.example.org/replay/x"] {
            let body = format!(r#"{{"share_id": "x", "share_url": "{url}", "share_status": "ready"}}"#);

            assert!(serde_json::from_str::<ShareResponse>(&body).is_err(), "{url}");
        }
    }
}

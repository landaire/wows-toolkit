//! Polling a Twitch channel's chat for who is watching.
//!
//! The roster's possible-stream-sniper chip is drawn from observations in the
//! shared config database, which this poll writes.
//!
//! Who a login plausibly names, and how long an observation counts for, are
//! `wows_toolkit_viewmodel::twitch`; this module is only the fetching.

use std::time::Duration;

use futures::TryStreamExt;
use sqlx::sqlite::SqlitePool;
use twitch_api::HelixClient;
use twitch_api::HttpClient;
use twitch_api::helix::ClientRequestError;
use twitch_api::helix::HelixRequestGetError;
use twitch_api::helix::chat::Chatter;
use twitch_api::twitch_oauth2::AccessToken;
use twitch_api::twitch_oauth2::TwitchToken as _;
use twitch_api::twitch_oauth2::UserToken;
use twitch_api::twitch_oauth2::tokens::errors::ValidationError;
use twitch_api::types::UserId;
use twitch_api::types::UserIdRef;
use wows_toolkit_config::index::query;
use wows_toolkit_viewmodel::twitch::POLL_INTERVAL;
use wows_toolkit_viewmodel::twitch::Token;

/// Why a poll produced nothing.
#[derive(Debug, thiserror::Error)]
pub enum PollError {
    #[error("the stored credential was refused by Twitch: {0}")]
    Credential(String),
    /// Twitch could not be asked, or its answer not read: says nothing about the credential.
    #[error("the stored credential could not be checked: {0}")]
    Unchecked(String),
    /// Only a channel's moderators may read who is in its chat.
    #[error("the credential's account is not a moderator of the watched channel")]
    NotModerator,
    #[error("the chatter list could not be read: {0}")]
    Chatters(String),
    #[error("the observations could not be recorded: {0}")]
    Record(#[from] wows_toolkit_config::index::rows::IndexError),
}

/// A validated credential and the channel it will poll.
pub struct Session {
    client: HelixClient<'static, reqwest::Client>,
    token: UserToken,
    channel: UserId,
    unknown_channel: Option<String>,
}

impl Session {
    /// Validates `token` against Twitch and resolves which channel to watch.
    ///
    /// An empty `channel` watches the credential's own: the common case is
    /// streaming under the account the credential belongs to.
    pub async fn open(token: &Token, channel: &str, client: reqwest::Client) -> Result<Self, PollError> {
        let client: HelixClient<'static, reqwest::Client> = HelixClient::with_client(client);
        let access = AccessToken::new(token.oauth_token().to_string());
        let token =
            UserToken::from_existing(&client, access, None, None).await.map_err(|err| validation_error(err.error))?;

        let mut unknown_channel = None;
        let channel = if channel.is_empty() {
            token.user_id.clone()
        } else {
            // A channel that cannot be found watches the credential's own; a failed lookup is
            // returned so the caller retries instead of silently polling the wrong channel.
            match find_channel(&client, channel, &token).await? {
                Some(id) => id,
                None => {
                    tracing::warn!("twitch: no channel {channel:?}; watching the credential's own");
                    unknown_channel = Some(channel.to_owned());
                    token.user_id.clone()
                }
            }
        };

        Ok(Self { client, token, channel, unknown_channel })
    }

    /// The channel asked for, when Twitch has none by that name and the credential's own is watched
    /// in its place.
    pub fn unknown_channel(&self) -> Option<&str> {
        self.unknown_channel.as_deref()
    }

    /// One poll: who is in chat now, recorded against this moment.
    ///
    /// Returns how many logins were seen. Observations are insert-or-ignore,
    /// so a viewer who stays in chat across polls is recorded once per
    /// distinct second rather than accumulating duplicates.
    pub async fn poll_once(&self, pool: &SqlitePool, now: jiff::Timestamp) -> Result<usize, PollError> {
        if self.token.expires_in().is_zero() {
            return Err(PollError::Credential("access token has expired".to_owned()));
        }

        let chatters = read_chatters(&self.client, &self.channel, &self.token).await?;

        let seen_at = now.as_second();
        let observations: Vec<(String, i64)> =
            chatters.iter().map(|chatter| (chatter.user_login.to_string(), seen_at)).collect();
        if observations.is_empty() {
            return Ok(0);
        }

        query::record_twitch_observations(pool, &observations).await?;

        // The table only grows otherwise: a channel of a few hundred chatters
        // polled every two minutes is tens of thousands of rows a day, and a
        // sighting from last year says nothing about who is in this battle.
        let pruned = query::prune_twitch_observations(pool, seen_at - OBSERVATION_RETENTION_SECS).await?;
        if pruned > 0 {
            tracing::debug!(pruned, "twitch: dropped observations older than the retention window");
        }

        Ok(observations.len())
    }
}

/// The channel named `login`, or `None` when Twitch has none.
async fn find_channel<'a, C>(
    client: &'a HelixClient<'a, C>,
    login: &str,
    token: &UserToken,
) -> Result<Option<UserId>, PollError>
where
    C: HttpClient + Sync + 'a,
{
    match client.get_user_from_login(login, token).await {
        Ok(user) => Ok(user.map(|user| user.id)),
        Err(err) => match refused_status(&err) {
            // Not a well-formed login, such as a link to the channel, so no channel has it.
            Some(400) => Ok(None),
            Some(401) => Err(PollError::Credential(err.to_string())),
            _ => Err(PollError::Unchecked(err.to_string())),
        },
    }
}

/// Everyone in the chat of `channel`, over every page Twitch splits the list into.
async fn read_chatters<'a, C>(
    client: &'a HelixClient<'a, C>,
    channel: &'a UserIdRef,
    token: &'a UserToken,
) -> Result<Vec<Chatter>, PollError>
where
    C: HttpClient + Sync + 'a,
{
    /// The most Twitch puts on one page.
    const PAGE_SIZE: usize = 1000;

    let moderator: &UserIdRef = &token.user_id;

    let mut listed = client.get_chatters(channel, moderator, PAGE_SIZE, token);
    let mut chatters = Vec::new();
    loop {
        match listed.try_next().await {
            Ok(Some(chatter)) => chatters.push(chatter),
            Ok(None) => break,
            // Twitch refuses the cursor of a later page when enough viewers left since the page
            // before it that the list ends sooner.
            Err(err) if !chatters.is_empty() && refused_status(&err) == Some(400) => break,
            Err(err) => return Err(chatters_error(err)),
        }
    }

    Ok(chatters)
}

fn chatters_error<RE>(err: ClientRequestError<RE>) -> PollError
where
    RE: std::error::Error + Send + Sync + 'static,
{
    // The error's own text holds the whole answer, which can list everyone in chat.
    if let ClientRequestError::HelixRequestGetError(HelixRequestGetError::DeserializeError(_, _, _, status)) = &err {
        return PollError::Chatters(format!("Twitch sent an unreadable answer with status {}", status.as_u16()));
    }

    match refused_status(&err) {
        Some(401) => PollError::Credential(err.to_string()),
        Some(403) => PollError::NotModerator,
        _ => PollError::Chatters(err.to_string()),
    }
}

/// The HTTP status Twitch refused a Helix GET request with, or `None` when the request failed some
/// other way.
fn refused_status<RE>(err: &ClientRequestError<RE>) -> Option<u16>
where
    RE: std::error::Error + Send + Sync + 'static,
{
    match err {
        ClientRequestError::HelixRequestGetError(
            HelixRequestGetError::Error { status, .. } | HelixRequestGetError::InvalidResponse { status, .. },
        ) => Some(status.as_u16()),
        _ => None,
    }
}

/// Whether Twitch refused the credential, or could not be asked about it.
fn validation_error<RE>(err: ValidationError<RE>) -> PollError
where
    RE: std::error::Error + Send + Sync + 'static,
{
    match err {
        ValidationError::NotAuthorized | ValidationError::InvalidToken(_) => PollError::Credential(err.to_string()),
        // A failed request, an unreadable answer, or a cause this version does not name: none
        // says the credential is bad, so it is checked again later.
        _ => PollError::Unchecked(err.to_string()),
    }
}

/// How long a sighting is kept: thirty days.
const OBSERVATION_RETENTION_SECS: i64 = 30 * 24 * 60 * 60;

/// How long to wait before polling again.
pub const fn poll_interval() -> Duration {
    POLL_INTERVAL
}

#[cfg(test)]
mod tests {
    use twitch_api::client::Bytes;
    use twitch_api::client::Request;
    use twitch_api::client::Response;
    use twitch_api::twitch_oauth2::ClientId;
    use twitch_api::twitch_oauth2::RequestParseError;
    use twitch_api::types::UserName;

    use super::*;

    /// Answers each request with the status and body its query string gets.
    struct FakeTwitch(fn(&str) -> (u16, &'static str));

    impl HttpClient for FakeTwitch {
        type Error = std::io::Error;

        fn req(&self, request: Request) -> impl Future<Output = Result<Response, Self::Error>> + Send + use<> {
            let (status, body) = (self.0)(request.uri().query().expect("the request names a channel"));
            let mut response = Response::new(Bytes::from_static(body.as_bytes()));
            *response.status_mut() = status.try_into().expect("a valid status");

            std::future::ready(Ok(response))
        }
    }

    fn token() -> UserToken {
        UserToken::from_existing_unchecked(
            AccessToken::new("token".to_owned()),
            None,
            ClientId::new("client".to_owned()),
            None,
            UserName::new("streamer".to_owned()),
            UserId::new("1".to_owned()),
            None,
            None,
        )
    }

    fn chatters_from(answer: fn(&str) -> (u16, &'static str)) -> Result<Vec<String>, PollError> {
        let client = HelixClient::with_client(FakeTwitch(answer));
        let channel = UserId::new("1".to_owned());

        let chatters = futures::executor::block_on(read_chatters(&client, &channel, &token()))?;

        Ok(chatters.into_iter().map(|chatter| chatter.user_login.to_string()).collect())
    }

    #[test]
    fn a_chatter_on_a_later_page_is_read() {
        let logins = chatters_from(|query| {
            if query.contains("after=page2") {
                return (
                    200,
                    r#"{"data":[{"user_id":"3","user_login":"second","user_name":"Second"}],"pagination":{},"total":2}"#,
                );
            }

            (
                200,
                r#"{"data":[{"user_id":"2","user_login":"first","user_name":"First"}],"pagination":{"cursor":"page2"},"total":2}"#,
            )
        });

        assert_eq!(logins.expect("both pages are read"), ["first", "second"]);
    }

    /// Twitch refuses a cursor past the end of the list, which happens when viewers leave between
    /// two pages. Any other failure is reported.
    #[test]
    fn a_list_that_shrinks_between_pages_keeps_what_was_read() {
        const FIRST_PAGE: (u16, &str) = (
            200,
            r#"{"data":[{"user_id":"2","user_login":"first","user_name":"First"}],"pagination":{"cursor":"page2"},"total":2}"#,
        );

        let shrunk = chatters_from(|query| {
            if query.contains("after=page2") {
                return (400, r#"{"error":"Bad Request","status":400,"message":"invalid cursor"}"#);
            }

            FIRST_PAGE
        });
        assert_eq!(shrunk.expect("the first page is kept"), ["first"]);

        let limited = chatters_from(|query| {
            if query.contains("after=page2") {
                return (429, r#"{"error":"Too Many Requests","status":429,"message":"later"}"#);
            }

            FIRST_PAGE
        });
        assert!(matches!(limited, Err(PollError::Chatters(_))), "{limited:?}");
    }

    /// The answer can list everyone in chat, and the error is shown in Settings.
    #[test]
    fn an_unreadable_answer_is_not_quoted() {
        let unreadable = chatters_from(|_| (502, "<html>secret_viewer</html>"));
        let shown = unreadable.expect_err("the answer is not a chatter list").to_string();
        assert!(!shown.contains("secret_viewer"), "{shown}");
        assert!(shown.contains("502"), "{shown}");
    }

    #[test]
    fn a_channel_name_twitch_calls_malformed_is_no_channel() {
        let find = |answer| {
            let client = HelixClient::with_client(FakeTwitch(answer));
            futures::executor::block_on(find_channel(&client, "some channel", &token()))
        };

        let malformed = find(|_| (400, r#"{"error":"Bad Request","status":400,"message":"Invalid login"}"#));
        assert!(matches!(malformed, Ok(None)), "{malformed:?}");

        let missing = find(|_| (200, r#"{"data":[]}"#));
        assert!(matches!(missing, Ok(None)), "{missing:?}");

        let down = find(|_| (503, r#"{"error":"Service Unavailable","status":503,"message":"later"}"#));
        assert!(matches!(down, Err(PollError::Unchecked(_))), "{down:?}");
    }

    #[test]
    fn a_channel_the_account_does_not_moderate_is_told_apart() {
        let refused = chatters_from(|_| (403, r#"{"error":"Forbidden","status":403,"message":"not a moderator"}"#));
        assert!(matches!(refused, Err(PollError::NotModerator)), "{refused:?}");

        let expired = chatters_from(|_| (401, r#"{"error":"Unauthorized","status":401,"message":"invalid token"}"#));
        assert!(matches!(expired, Err(PollError::Credential(_))), "{expired:?}");

        let broken = chatters_from(|_| (500, r#"{"error":"Internal Server Error","status":500,"message":"later"}"#));
        assert!(matches!(broken, Err(PollError::Chatters(_))), "{broken:?}");
    }

    /// Only Twitch saying no refuses the credential. A network failure or an unreadable answer
    /// leaves it to be checked again.
    #[test]
    fn only_a_refusal_counts_against_the_credential() {
        let refused = validation_error(ValidationError::<std::io::Error>::NotAuthorized);
        assert!(matches!(refused, PollError::Credential(_)), "{refused:?}");

        let offline = validation_error(ValidationError::Request(std::io::Error::other("connection reset")));
        assert!(matches!(offline, PollError::Unchecked(_)), "{offline:?}");

        let unreadable =
            validation_error(ValidationError::<std::io::Error>::RequestParseError(RequestParseError::NotJson {
                found: "text/html".to_owned(),
            }));
        assert!(matches!(unreadable, PollError::Unchecked(_)), "{unreadable:?}");
    }
}

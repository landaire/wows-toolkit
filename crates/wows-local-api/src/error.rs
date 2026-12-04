use std::net::SocketAddr;

use hyper::StatusCode;
use serde::Deserialize;
use serde::Serialize;

/// What kind of failure an error response reports. Clients branch on this rather than on the
/// message, which is written for people and may change.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    /// No endpoint has this path.
    NotFound,
    /// The endpoint exists but does not take this method.
    MethodNotAllowed,
    /// A query parameter, path segment or body is malformed.
    BadRequest,
    /// The request's `Host` names something other than this machine.
    ForbiddenHost,
    /// The request comes from a web page served from another machine.
    ForbiddenOrigin,
    /// The request body is larger than the endpoint accepts.
    PayloadTooLarge,
    /// The request body did not arrive in time.
    RequestTimeout,
    /// No match has been observed since the program started.
    NoMatch,
    /// No battle is in progress.
    NoMatchInProgress,
    /// The program has no game data loaded, or none for the build asked for.
    NoGameData,
    /// The game data names no ship by this id or index.
    UnknownShip,
    /// The game files hold no picture of this kind for the ship.
    ImageNotFound,
    /// The build has no translations in this language.
    UnknownLanguage,
    /// The replay index is not open.
    IndexUnavailable,
    /// The replay index holds no replay of this arena id.
    UnknownReplay,
    /// The replay file could not be read or parsed.
    ReplayUnreadable,
    /// Every WebSocket slot is taken.
    TooManyConnections,
    /// The program failed in a way the request could not have prevented.
    Internal,
}

impl ErrorCode {
    pub const fn status(self) -> StatusCode {
        match self {
            Self::NotFound
            | Self::NoMatch
            | Self::NoMatchInProgress
            | Self::UnknownShip
            | Self::ImageNotFound
            | Self::UnknownReplay
            | Self::UnknownLanguage => StatusCode::NOT_FOUND,
            Self::MethodNotAllowed => StatusCode::METHOD_NOT_ALLOWED,
            Self::BadRequest => StatusCode::BAD_REQUEST,
            Self::ForbiddenHost | Self::ForbiddenOrigin => StatusCode::FORBIDDEN,
            Self::PayloadTooLarge => StatusCode::PAYLOAD_TOO_LARGE,
            Self::RequestTimeout => StatusCode::REQUEST_TIMEOUT,
            Self::NoGameData | Self::IndexUnavailable | Self::TooManyConnections => StatusCode::SERVICE_UNAVAILABLE,
            Self::ReplayUnreadable => StatusCode::UNPROCESSABLE_ENTITY,
            Self::Internal => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }
}

/// A failed request, as the response body reports it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[error("{code:?}: {message}")]
pub struct ApiError {
    pub code: ErrorCode,
    pub message: String,
}

impl ApiError {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self { code, message: message.into() }
    }
}

/// The body of every error response: `{ "error": { "code": ..., "message": ... } }`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ErrorBody {
    pub error: ApiError,
}

/// Why the server could not start serving.
#[derive(Debug, thiserror::Error)]
pub enum ListenError {
    #[error("{address} is not a loopback address; the API listens only on this computer")]
    NotLoopback { address: SocketAddr },

    #[error("cannot listen on {address}: {source}")]
    Bind {
        address: SocketAddr,
        #[source]
        source: std::io::Error,
    },

    #[error("cannot read the address bound for {address}: {source}")]
    LocalAddress {
        address: SocketAddr,
        #[source]
        source: std::io::Error,
    },
}

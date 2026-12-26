//! Errors from WGNI authentication.
//!
//! `client.rs`'s fallible functions return `rootcause::Result<T, AuthError>`:
//! the `AuthError` here is the classified error kind (a report's
//! `current_context()`), and diagnostic detail -- what the client was doing,
//! or the raw [`TokenRejection`] a classification was made from -- is
//! attached to the `rootcause::Report` rather than folded into a string
//! field. `store`'s functions are synchronous and return plain
//! `Result<T, AuthError>`.
//!
//! `Rejected` is the catch-all for a WGNI token-endpoint error this crate
//! does not recognize; it always carries the full [`TokenRejection`] so no
//! upstream detail is lost, unlike a stringly-matched description.

use std::path::PathBuf;
use std::time::Duration;

use thiserror::Error;

use crate::realm::AccountRealm;
use crate::token::TwoFactorToken;

/// A WGNI OAuth token-endpoint error body, verbatim.
///
/// `error` is WG's OAuth machine code (RFC 6749 `error` field); `error_description`
/// is WG's human text. Both are captured unconditionally so a caller never
/// needs to re-parse a `Display` string to recover them.
#[derive(Debug, Clone)]
pub struct TokenRejection {
    pub status: u16,
    pub error: Option<String>,
    pub error_description: Option<String>,
}

impl std::fmt::Display for TokenRejection {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "HTTP {}", self.status)?;
        if let Some(error) = &self.error {
            write!(f, "; error={error}")?;
        }
        if let Some(description) = &self.error_description {
            write!(f, "; error_description={description:?}")?;
        }
        Ok(())
    }
}

#[derive(Debug, Error)]
pub enum AuthError {
    #[error("network request to {url} failed: {source}")]
    Request {
        url: String,
        #[source]
        source: reqwest::Error,
    },

    #[error("the proxy address cannot be used: {source}")]
    ProxyAddress {
        #[source]
        source: reqwest::Error,
    },

    #[error("WGNI rejected the request: {0}")]
    Rejected(TokenRejection),

    #[error("WGNI rejected the {parameters}")]
    InvalidCredentials { parameters: CredentialParameters },

    #[error("account not found")]
    AccountNotFound,

    #[error("account is banned")]
    AccountBanned,

    #[error("two-factor authentication required")]
    TwoFactorRequired { twofactor_token: TwoFactorToken },

    #[error("two-factor code was invalid")]
    TwoFactorInvalidCode,

    #[error("two-factor login is locked")]
    TwoFactorLoginLocked,

    #[error("account was banned during two-factor login")]
    TwoFactorBanned,

    #[error("this login requires solving a CAPTCHA, which wgc-auth does not support")]
    CaptchaRequired,

    #[error(
        "login is awaiting a second factor; approve it in Wargaming Auth or via the emailed code, then sign in again"
    )]
    VerificationPending,

    #[error("WGNI is limiting sign-in requests; try again later")]
    RateLimited,

    #[error("WGNI is unavailable (HTTP {status})")]
    ServiceUnavailable { status: u16 },

    #[error("proof-of-work challenge could not be solved before timeout")]
    ProofOfWorkTimeout,

    #[error("proof-of-work solver task did not complete: {source}")]
    TaskJoin {
        #[source]
        source: tokio::task::JoinError,
    },

    #[error("stored session token was rejected by the server; re-authentication required")]
    SessionExpired,

    #[error("keyring access failed: {source}")]
    Keyring {
        #[source]
        source: keyring_core::Error,
    },

    #[error("no OS secret store is available")]
    NoSecretStore,

    #[error("the OS secret store is locked, or its unlock prompt was dismissed")]
    KeyringLocked,

    #[error("cannot access the unencrypted session file {path}: {source}")]
    PlaintextStore {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("cannot read or write the unencrypted session file {path}: {source}")]
    PlaintextStoreFormat {
        path: PathBuf,
        #[source]
        source: serde_json::Error,
    },

    #[error("could not serialize session for storage: {source}")]
    SerializeSession {
        #[source]
        source: serde_json::Error,
    },

    #[error("could not parse stored session: {source}")]
    DeserializeSession {
        #[source]
        source: serde_json::Error,
    },

    #[error("could not parse response from {url}: {source}")]
    MalformedResponse {
        url: String,
        #[source]
        source: serde_json::Error,
    },

    #[error("unexpected response from WGNI: {detail}")]
    BadResponse { detail: String },

    #[error("WGNI did not issue a game token within {limit:?}")]
    GameTokenTimeout { limit: Duration },

    #[error("request is for realm {requested:?} but the client targets realm {client:?}")]
    RealmMismatch { client: AccountRealm, requested: AccountRealm },
}

/// Which sign-in parameters WGNI reported invalid, from its `error_description`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CredentialParameters {
    Username,
    Password,
    /// WGNI's answer to a wrong password for an existing account: it does not say which.
    UsernameOrPassword,
    MissingPassword,
}

impl std::fmt::Display for CredentialParameters {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            CredentialParameters::Username => "username",
            CredentialParameters::Password => "password",
            CredentialParameters::UsernameOrPassword => "username or password",
            CredentialParameters::MissingPassword => "missing password",
        })
    }
}

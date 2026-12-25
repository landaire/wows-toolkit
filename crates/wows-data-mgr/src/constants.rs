//! Fetch versioned game constants from the padtrack/wows-constants GitHub repo.
//!
//! This module is gated behind the `constants` feature to avoid pulling in
//! reqwest/tokio when not needed. As in `download_repo`, the caller installs a
//! rustls crypto provider before building the `reqwest::Client` it passes in.

use std::collections::BTreeMap;
use std::time::Duration;

/// One entry in the repo's root `manifest.json`: the friendly version a build
/// maps to. `version` is `major.minor`; `patch` is the third component, written
/// as a float (`0.0`).
#[derive(Debug, Clone, serde::Deserialize)]
pub struct ConstantsVersion {
    pub version: String,
    pub patch: Option<f64>,
}

impl ConstantsVersion {
    /// Reconstruct the full friendly version, e.g. version "15.4" + patch 0.0 -> "15.4.0".
    /// `None` when the entry has no patch.
    pub fn friendly_version(&self) -> Option<String> {
        let patch = self.patch?;

        Some(format!("{}.{}", self.version, patch as i64))
    }
}

/// The constants repository, as GitHub's API serves it.
const REPOSITORY: &str = "https://api.github.com/repos/padtrack/wows-constants";

/// Asks for a file's own bytes rather than GitHub's description of it.
const RAW_FILE: &str = "application/vnd.github.raw+json";
const JSON: &str = "application/vnd.github+json";

/// Why a constants fetch did not produce data.
#[derive(Debug, thiserror::Error)]
pub enum ConstantsFetchError {
    #[error("GitHub API rate limit is spent for this IP address; it resets hourly")]
    RateLimited,
    #[error("GitHub returned HTTP {status}")]
    Http { status: u16 },
    #[error("could not reach GitHub: {message}")]
    Transport { message: String },
    #[error("GitHub returned data that is not valid JSON: {source}")]
    Malformed {
        #[source]
        source: serde_json::Error,
    },
    #[error("the constants repository lists no commits")]
    NoCommits,
    #[error("no runtime to fetch on: {source}")]
    Runtime {
        #[source]
        source: std::io::Error,
    },
}

impl ConstantsFetchError {
    /// Classify a GitHub response. A 403 with `x-ratelimit-remaining: 0` is the
    /// shape a spent unauthenticated quota takes, which is worth naming since it
    /// is shared per public IP address and resolves on its own.
    pub fn from_status(status: u16, rate_limit_remaining: Option<&str>) -> Self {
        if status == 403 && rate_limit_remaining == Some("0") {
            return Self::RateLimited;
        }
        Self::Http { status }
    }

    fn transport(error: reqwest::Error) -> Self {
        // The path is logged with the error, and the address says nothing to a reader.
        Self::Transport { message: error_chain(&error.without_url()) }
    }

    /// Whether asking again shortly may succeed.
    fn is_transient(&self) -> bool {
        match self {
            Self::Transport { .. } => true,
            Self::Http { status } => *status >= 500,
            Self::RateLimited | Self::Malformed { .. } | Self::NoCommits | Self::Runtime { .. } => false,
        }
    }
}

/// Render `err` and its full `source()` chain on one line.
fn error_chain(err: &dyn std::error::Error) -> String {
    // Cap the walk so a pathological self-referencing source() can't loop forever.
    const MAX_DEPTH: usize = 16;
    let mut message = err.to_string();
    let mut source = err.source();
    let mut depth = 0;
    while let Some(cause) = source {
        depth += 1;
        if depth > MAX_DEPTH {
            message.push_str(": ...");
            break;
        }
        message.push_str(": ");
        message.push_str(&cause.to_string());
        source = cause.source();
    }
    message
}

/// A client for a caller with no HTTP settings of its own. Honors the proxy
/// environment variables.
///
/// Install a process default crypto provider before calling this.
pub fn default_client() -> reqwest::Result<reqwest::Client> {
    const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
    const READ_TIMEOUT: Duration = Duration::from_secs(30);

    reqwest::Client::builder()
        // GitHub refuses a request that names no agent.
        .user_agent(concat!("wows-data-mgr/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(CONNECT_TIMEOUT)
        .read_timeout(READ_TIMEOUT)
        .build()
}

/// GET `path` under [`REPOSITORY`], asking again when the failure may pass.
async fn get(client: &reqwest::Client, path: &str, accept: &str) -> Result<Vec<u8>, ConstantsFetchError> {
    const ATTEMPTS: u32 = 3;
    const FIRST_DELAY: Duration = Duration::from_millis(500);

    let mut attempt = 1;
    loop {
        let err = match get_once(client, path, accept).await {
            Ok(bytes) => return Ok(bytes),
            Err(err) => err,
        };
        tracing::warn!(repository = REPOSITORY, path, attempt, %err, "asking GitHub for the constants");
        if attempt == ATTEMPTS || !err.is_transient() {
            return Err(err);
        }
        tokio::time::sleep(FIRST_DELAY * attempt).await;
        attempt += 1;
    }
}

async fn get_once(client: &reqwest::Client, path: &str, accept: &str) -> Result<Vec<u8>, ConstantsFetchError> {
    let response = client
        .get(format!("{REPOSITORY}/{path}"))
        .header(reqwest::header::ACCEPT, accept)
        .send()
        .await
        .map_err(ConstantsFetchError::transport)?;
    let status = response.status();
    if !status.is_success() {
        let rate_limit_remaining = response.headers().get("x-ratelimit-remaining").and_then(|v| v.to_str().ok());
        return Err(ConstantsFetchError::from_status(status.as_u16(), rate_limit_remaining));
    }

    Ok(response.bytes().await.map_err(ConstantsFetchError::transport)?.to_vec())
}

async fn get_json<T: serde::de::DeserializeOwned>(
    client: &reqwest::Client,
    path: &str,
    accept: &str,
) -> Result<T, ConstantsFetchError> {
    let bytes = get(client, path, accept).await?;

    serde_json::from_slice(&bytes).map_err(|source| {
        let err = ConstantsFetchError::Malformed { source };
        tracing::warn!(repository = REPOSITORY, path, %err, "reading the constants");
        err
    })
}

/// Fetch the repo's root manifest.json mapping build number -> friendly version.
async fn fetch_constants_manifest(
    client: &reqwest::Client,
) -> Result<BTreeMap<u32, ConstantsVersion>, ConstantsFetchError> {
    // Manifest keys are build numbers as strings.
    let raw: BTreeMap<String, ConstantsVersion> = get_json(client, "contents/manifest.json?ref=main", RAW_FILE).await?;

    Ok(raw.into_iter().filter_map(|(k, v)| k.parse::<u32>().ok().map(|b| (b, v))).collect())
}

/// Resolve which build's constants to fetch for a replay's (build, friendly_version),
/// given the repo manifest. Exact build wins; else the highest build whose friendly
/// version matches; else None.
pub fn resolve_manifest_build(
    target_build: u32,
    target_version: Option<&str>,
    manifest: &BTreeMap<u32, ConstantsVersion>,
) -> Option<u32> {
    if manifest.contains_key(&target_build) {
        return Some(target_build);
    }
    let want = target_version?;
    manifest.iter().filter(|(_, v)| v.friendly_version().as_deref() == Some(want)).map(|(b, _)| *b).max()
}

/// Select constants for `target_build` given a pre-fetched `available` list:
/// exact match first, otherwise nearest older build. Returns `None` only when
/// nothing usable is published upstream.
async fn pick_constants(
    client: &reqwest::Client,
    target_build: u32,
    available: &[u32],
) -> Option<(serde_json::Value, u32)> {
    if available.contains(&target_build)
        && let Ok(data) = fetch_build(client, target_build).await
    {
        return Some((data, target_build));
    }

    for &build in available.iter().rev().filter(|build| **build < target_build) {
        if let Ok(data) = fetch_build(client, build).await {
            return Some((data, build));
        }
    }
    None
}

/// Stateful fetcher that caches the upstream manifest and available-build list
/// so the listing requests run once per process even when constants are fetched
/// for many builds in a row (e.g. backfilling via `wows-data-mgr refresh-derived`).
pub struct ConstantsFetcher {
    runtime: tokio::runtime::Runtime,
    client: reqwest::Client,
    manifest: Option<BTreeMap<u32, ConstantsVersion>>,
    available: Vec<u32>,
}

impl ConstantsFetcher {
    /// Create a fetcher that asks through `client`, and pre-load the manifest
    /// and list of available builds.
    pub fn new(client: reqwest::Client) -> Result<Self, ConstantsFetchError> {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|source| ConstantsFetchError::Runtime { source })?;
        let manifest = match runtime.block_on(fetch_constants_manifest(&client)) {
            Ok(manifest) => Some(manifest),
            Err(e) => {
                tracing::warn!("constants manifest unavailable, will use version-blind lookup: {e}");
                None
            }
        };
        let available = runtime.block_on(list_available_builds(&client))?;
        Ok(Self { runtime, client, manifest, available })
    }

    /// Returns `(json_data, actual_build_fetched)` resolving the build via the
    /// cached manifest (friendly-version match for `target_version`), falling
    /// back to exact match or the nearest older build.
    pub fn fetch(&self, target_build: u32, target_version: Option<&str>) -> Option<(serde_json::Value, u32)> {
        if let Some(manifest) = self.manifest.as_ref()
            && let Some(resolved) = resolve_manifest_build(target_build, target_version, manifest)
            && let Ok(data) = self.runtime.block_on(fetch_build(&self.client, resolved))
        {
            return Some((data, resolved));
        }
        self.runtime.block_on(pick_constants(&self.client, target_build, &self.available))
    }
}

/// List all available build numbers from the padtrack/wows-constants repo.
async fn list_available_builds(client: &reqwest::Client) -> Result<Vec<u32>, ConstantsFetchError> {
    #[derive(serde::Deserialize)]
    struct Item {
        name: String,
    }

    let items: Vec<Item> = get_json(client, "contents/data/versions?ref=main", JSON).await?;
    let mut builds: Vec<u32> =
        items.iter().filter_map(|item| item.name.strip_suffix(".json")?.parse::<u32>().ok()).collect();
    builds.sort();
    Ok(builds)
}

/// The newest published constants, and the commit they were published in.
pub struct LatestConstants {
    /// The file as published, to be written out as it is.
    pub data: Vec<u8>,
    /// The commit it was read at, which is what the next check compares against.
    pub commit: String,
}

/// Fetches `data/latest.json` when the repository has moved since
/// `known_commit`.
///
/// `Ok(None)` means what the caller already has is the newest there is. The
/// commit is asked for first because that is one small request, where the file
/// itself is the whole mapping.
pub async fn fetch_latest_constants(
    client: &reqwest::Client,
    known_commit: Option<&str>,
) -> Result<Option<LatestConstants>, ConstantsFetchError> {
    #[derive(serde::Deserialize)]
    struct Commit {
        sha: String,
    }

    // A repository that cannot be asked is an error rather than an answer:
    // reporting it as "up to date" would tell a caller its year-old mapping is
    // the newest there is.
    let commits: Vec<Commit> = get_json(client, "commits?per_page=1", JSON).await?;
    let commit = commits.into_iter().next().ok_or(ConstantsFetchError::NoCommits)?.sha;
    if known_commit == Some(commit.as_str()) {
        return Ok(None);
    }

    let data = get(client, "contents/data/latest.json?ref=main", RAW_FILE).await?;

    Ok(Some(LatestConstants { data, commit }))
}

/// Fetch constants JSON for a specific build number.
async fn fetch_build(client: &reqwest::Client, build: u32) -> Result<serde_json::Value, ConstantsFetchError> {
    get_json(client, &format!("contents/data/versions/{build}.json?ref=main"), RAW_FILE).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_spent_rate_limit_is_named_as_one() {
        let e = ConstantsFetchError::from_status(403, Some("0"));
        assert!(matches!(e, ConstantsFetchError::RateLimited));
        assert!(e.to_string().contains("rate limit"));
    }

    #[test]
    fn a_forbidden_response_with_quota_left_is_not_a_rate_limit() {
        assert!(matches!(ConstantsFetchError::from_status(403, Some("57")), ConstantsFetchError::Http { status: 403 }));
        assert!(matches!(ConstantsFetchError::from_status(403, None), ConstantsFetchError::Http { status: 403 }));
    }

    #[test]
    fn other_statuses_carry_their_code() {
        assert!(matches!(ConstantsFetchError::from_status(404, None), ConstantsFetchError::Http { status: 404 }));
    }

    #[test]
    #[ignore = "requires GitHub"]
    fn the_published_constants_are_read_through_one_client() {
        // Fails only when a provider is already installed.
        let _ = rustls_graviola::default_provider().install_default();
        let client = default_client().expect("the client is built");

        let fetcher = ConstantsFetcher::new(client.clone()).expect("the listings are read");
        let newest = *fetcher.available.last().expect("the repository publishes builds");
        assert_eq!(fetcher.fetch(newest, None).expect("the newest build is published").1, newest);
        drop(fetcher);

        // The fetcher's runtime is gone, and the client still works on another.
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().expect("second tokio runtime");
        let latest = runtime.block_on(fetch_latest_constants(&client, None)).expect("GitHub answers");
        let latest = latest.expect("no commit is known, so the newest is fetched");
        assert!(serde_json::from_slice::<serde_json::Value>(&latest.data).is_ok_and(|data| data.is_object()));
        let again = runtime.block_on(fetch_latest_constants(&client, Some(&latest.commit))).expect("GitHub answers");
        assert!(again.is_none(), "the commit just read is the newest");
    }
}

#[cfg(test)]
mod manifest_tests {
    use std::collections::BTreeMap;

    use super::*;
    fn m() -> BTreeMap<u32, ConstantsVersion> {
        let mut m = BTreeMap::new();
        m.insert(11965230, ConstantsVersion { version: "15.1".into(), patch: Some(0.0) });
        m.insert(12506899, ConstantsVersion { version: "15.4".into(), patch: Some(0.0) });
        m.insert(12600000, ConstantsVersion { version: "15.4".into(), patch: None });
        m
    }
    #[test]
    fn friendly_version_reconstructs() {
        assert_eq!(
            ConstantsVersion { version: "15.4".into(), patch: Some(0.0) }.friendly_version().as_deref(),
            Some("15.4.0")
        );
        assert_eq!(ConstantsVersion { version: "15.4".into(), patch: None }.friendly_version(), None);
    }
    #[test]
    fn exact_build_wins() {
        assert_eq!(resolve_manifest_build(12506899, Some("15.4.0"), &m()), Some(12506899));
    }
    #[test]
    fn cross_region_resolves_by_version() {
        // CN build not in manifest, same friendly version -> RoW build.
        assert_eq!(resolve_manifest_build(99999999, Some("15.1.0"), &m()), Some(11965230));
    }
    #[test]
    fn no_match_is_none() {
        assert_eq!(resolve_manifest_build(99999999, Some("9.9.9"), &m()), None);
        assert_eq!(resolve_manifest_build(99999999, None, &m()), None);
    }
}

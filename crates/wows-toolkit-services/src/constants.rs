//! Keeping the result mappings up to date.
//!
//! Post-battle results are read through a per-build mapping published in
//! `padtrack/wows-constants`, cached as `constants_{build}.json` under the shared
//! storage directory. Reading that file is `wows_toolkit_replay_data::load`;
//! what is here is everything that puts it there: the check for a newer
//! published mapping, the fetch of a build's own mapping, and the reader's own
//! file when they have one the repository does not.
//!
//! Fetches and imports share one commit row with earlier releases, so a
//! fetch made by either serves both.

use std::path::Path;
use std::path::PathBuf;

use crate::http::UserAgent;

/// What a check of the published constants came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Checked {
    /// A newer mapping was written for `build`, at this commit.
    Written { build: u32, commit: String },
    /// The repository is where it was when the mapping was last written.
    UpToDate,
    /// The repository could not be asked, or what it gave could not be written.
    Failed(String),
}

/// Where a build's mapping is cached.
///
/// `None` when there is no storage directory at all, which is the one case
/// nothing can be cached anywhere.
pub fn cached_path(build: u32) -> Option<PathBuf> {
    Some(wows_toolkit_config::storage_dir()?.join(format!("constants_{build}.json")))
}

/// Whether this build's mapping is already cached.
pub fn is_cached(build: u32) -> bool {
    cached_path(build).is_some_and(|path| path.exists())
}

/// Asks whether the published mapping has moved since `known_commit`, and writes
/// it for `build` when it has.
///
/// `build` is the installed one, which is what the newest published mapping is
/// for. A future for the tokio runtime.
pub async fn check_latest(agent: UserAgent, proxy_url: &str, build: u32, known_commit: Option<String>) -> Checked {
    let client = match crate::http::client(agent, proxy_url, reqwest::redirect::Policy::default()) {
        Ok(client) => client,
        Err(err) => return Checked::Failed(err.to_string()),
    };
    // A build with no mapping at all is not up to date whatever the commit says,
    // so the shortcut is skipped for it.
    let known_commit = known_commit.filter(|_| is_cached(build));

    match wows_data_mgr::constants::fetch_latest_constants(&client, known_commit.as_deref()).await {
        Ok(Some(latest)) => match write_cached(build, &latest.data) {
            Ok(()) => Checked::Written { build, commit: latest.commit },
            Err(err) => Checked::Failed(err),
        },
        Ok(None) => Checked::UpToDate,
        Err(err) => Checked::Failed(err.to_string()),
    }
}

/// How many builds one sweep asks the repository about.
///
/// The repository is GitHub, which allows sixty requests an hour to a caller it
/// does not know, and a directory of archived replays can name forty builds. What
/// a sweep leaves is picked up by the next one, so a cold cache fills over a few
/// scans rather than spending the whole allowance at once.
pub const BUILDS_PER_SWEEP: usize = 8;

/// Takes a `constants.json` the reader points at as `build`'s mapping.
///
/// For a build the repository does not publish: the file is read and parsed
/// before anything is written, so a file that is not a mapping cannot replace one
/// that is.
pub fn import(from: &Path, build: u32) -> Result<(), String> {
    let bytes = std::fs::read(from).map_err(|err| err.to_string())?;
    let parsed: serde_json::Value = serde_json::from_slice(&bytes).map_err(|err| err.to_string())?;
    if !parsed.is_object() {
        return Err("that file is not a constants mapping".to_owned());
    }
    write_cached(build, &bytes)
}

/// Writes `bytes` as `build`'s cached mapping.
pub fn write_cached(build: u32, bytes: &[u8]) -> Result<(), String> {
    let Some(path) = cached_path(build) else {
        return Err("there is no storage directory to cache constants in".to_owned());
    };
    let beside = path.with_extension("json.part");
    std::fs::write(&beside, bytes).map_err(|err| format!("{}: {err}", beside.display()))?;
    // Renamed over rather than written in place: a crash or a second app writing
    // the same path would otherwise leave a half-written file, which reads as a
    // mapping with nothing in it and silently changes what results decode to.
    std::fs::rename(&beside, &path).map_err(|err| format!("{}: {err}", path.display()))
}

#[cfg(test)]
mod tests {
    /// The check goes out through the reader's proxy, not around it.
    #[tokio::test]
    async fn the_check_asks_through_the_proxy() {
        use tokio::io::AsyncReadExt as _;

        let proxy = tokio::net::TcpListener::bind(("127.0.0.1", 0)).await.expect("a local port");
        let address = proxy.local_addr().expect("the port is bound").to_string();
        let asked = tokio::spawn(async move {
            let (mut stream, _) = proxy.accept().await.expect("the check connects");
            let mut request = [0; 64];
            let read = stream.read(&mut request).await.expect("the check asks");
            String::from_utf8_lossy(&request[..read]).into_owned()
        });

        let agent = crate::http::UserAgent::new("wows-toolkit-test");
        let checked = super::check_latest(agent, &address, 1, None).await;

        let asked = asked.await.expect("the proxy ran");
        assert!(asked.starts_with("CONNECT api.github.com:443"), "{asked}");
        assert!(matches!(checked, super::Checked::Failed(_)), "the proxy answered nothing");
    }

    /// A file that is not a mapping does not replace one that is.
    #[test]
    fn an_import_of_something_else_is_refused() {
        let dir = tempfile::tempdir().expect("a temp directory");
        let path = dir.path().join("constants.json");
        std::fs::write(&path, b"[1, 2, 3]").expect("the file is written");

        assert!(super::import(&path, 7062104).is_err(), "a list is not a mapping");

        std::fs::write(&path, b"not json at all").expect("the file is written");
        assert!(super::import(&path, 7062104).is_err());
    }
}

//! Keeping the personal-rating expected values current.
//!
//! The table is cached on disk under the toolkit's storage directory. The
//! policy -- where it lives, when it is stale, what counts as
//! a usable payload -- is `wows_toolkit_viewmodel::personal_rating`; this
//! module is only the fetch, a future for the tokio runtime.

use std::time::Duration;
use std::time::Instant;

use tokio::sync::Mutex;
use wows_toolkit_viewmodel::personal_rating;
use wows_toolkit_viewmodel::personal_rating::PersonalRatingData;

use crate::http::UserAgent;

/// When the last refresh failed, or `None` when it has not failed since the
/// process started or since the last refresh that succeeded.
///
/// Held across a refresh. A caller arriving meanwhile reads any usable cached
/// table at once rather than waiting on a stalled endpoint; without a cache it
/// waits for the refresh in flight to finish.
static LAST_FAILURE: Mutex<Option<Instant>> = Mutex::const_new(None);

#[derive(Debug, thiserror::Error)]
pub enum RefreshError {
    #[error(transparent)]
    Client(#[from] crate::http::HttpError),
    #[error("the expected values could not be fetched")]
    Request(#[source] reqwest::Error),
    #[error("the expected values were rejected")]
    Rejected(#[source] personal_rating::ExpectedValuesError),
}

/// Fetches the published expected values.
async fn fetch(agent: UserAgent, proxy_url: &str) -> Result<Vec<u8>, RefreshError> {
    let client = crate::http::client(agent, proxy_url, reqwest::redirect::Policy::default())?;

    let response = client
        .get(personal_rating::EXPECTED_VALUES_URL)
        .send()
        .await
        .and_then(|response| response.error_for_status())
        .map_err(RefreshError::Request)?;

    response.bytes().await.map(|bytes| bytes.to_vec()).map_err(RefreshError::Request)
}

/// Fetches the expected values and replaces the cache with them.
///
/// The payload is validated before it is written: wows-numbers downtime has
/// served HTML error pages under a 200 status, and one of those must not
/// overwrite a good cache.
async fn fetch_and_cache(agent: UserAgent, proxy_url: &str) -> Result<(), RefreshError> {
    let bytes = fetch(agent, proxy_url).await?;
    personal_rating::save_cached(&bytes).map_err(RefreshError::Rejected)
}

/// The expected-values table, refreshed first when the cache is missing or
/// stale, no other refresh is under way, and none failed in the last ten
/// minutes.
///
/// A failed refresh is logged rather than surfaced: a cache from last week
/// still rates every replay correctly enough to show, and the alternative is
/// an error banner over a feature the user did not ask to refresh.
///
/// With the `test-support` feature nothing is downloaded: the table comes from
/// a third party, and a stalled answer holds a test for the client's whole
/// read timeout.
pub async fn load_refreshed(agent: UserAgent, proxy_url: &str) -> Option<PersonalRatingData> {
    if cfg!(not(feature = "test-support"))
        && let Some(cached) = refresh_if_stale(agent, proxy_url).await
    {
        return Some(cached);
    }

    match personal_rating::load_cached() {
        Ok(table) => Some(table),
        Err(err) => {
            tracing::info!("personal rating: no usable expected values: {err}");
            None
        }
    }
}

/// Refreshes the cache when it is missing or stale, unless a refresh is under
/// way with a usable cache on disk or one failed within the last `RETRY_AFTER`.
///
/// While wows-numbers stalls, each attempt waits out the client's timeouts,
/// and every indexed replay asks for the table.
async fn refresh_if_stale(agent: UserAgent, proxy_url: &str) -> Option<PersonalRatingData> {
    refresh_with(&LAST_FAILURE, personal_rating::load_cached, personal_rating::needs_update, || {
        fetch_and_cache(agent, proxy_url)
    })
    .await
}

async fn refresh_with<L, N, F, Fut>(
    gate: &Mutex<Option<Instant>>,
    load_cached: L,
    needs_update: N,
    fetch: F,
) -> Option<PersonalRatingData>
where
    L: Fn() -> Result<PersonalRatingData, personal_rating::ExpectedValuesError>,
    N: Fn() -> bool,
    F: FnOnce() -> Fut,
    Fut: Future<Output = Result<(), RefreshError>>,
{
    const RETRY_AFTER: Duration = Duration::from_secs(10 * 60);

    let mut last_failure = match gate.try_lock() {
        Ok(guard) => guard,
        Err(_) => {
            // Return an existing cache immediately so a stalled download does not block callers;
            // without a cache, wait for the in-flight refresh to populate it.
            if let Ok(cached) = load_cached() {
                return Some(cached);
            }
            gate.lock().await
        }
    };
    if !needs_update() {
        return None;
    }
    if last_failure.is_some_and(|failed| failed.elapsed() < RETRY_AFTER) {
        return None;
    }

    match fetch().await {
        Ok(()) => {
            *last_failure = None;
            tracing::info!("personal rating: refreshed the expected values");
        }
        Err(err) => {
            *last_failure = Some(Instant::now());
            tracing::warn!("personal rating: could not refresh the expected values: {err}");
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::AtomicBool;
    use std::sync::atomic::Ordering;

    use tokio::sync::Mutex;
    use wows_toolkit_viewmodel::personal_rating;
    use wows_toolkit_viewmodel::personal_rating::ExpectedValuesError;
    use wows_toolkit_viewmodel::personal_rating::PersonalRatingData;

    use super::fetch;
    use super::refresh_with;
    use crate::http::UserAgent;

    fn sample_table() -> PersonalRatingData {
        let mut data = PersonalRatingData::new();
        data.load_from_bytes(
            br#"{"time":1,"data":{"1":{"average_damage_dealt":1.0,"average_frags":1.0,"win_rate":50.0}}}"#,
        )
        .expect("sample expected values parse");
        data
    }

    #[tokio::test]
    async fn a_caller_with_a_cache_does_not_wait_for_a_refresh_in_flight() {
        let gate = Mutex::new(None);
        let _in_flight = gate.lock().await;
        let fetched = AtomicBool::new(false);

        let cached = refresh_with(
            &gate,
            || Ok(sample_table()),
            || true,
            || async {
                fetched.store(true, Ordering::SeqCst);
                Ok(())
            },
        )
        .await;

        assert!(cached.is_some(), "the cached table is returned without waiting");
        assert!(!fetched.load(Ordering::SeqCst), "no second refresh starts");
    }

    #[tokio::test]
    async fn a_caller_without_a_cache_waits_for_a_refresh_in_flight() {
        let gate = Arc::new(Mutex::new(None));
        let ready = Arc::new(AtomicBool::new(false));
        let fetched = Arc::new(AtomicBool::new(false));

        let guard = Arc::clone(&gate).lock_owned().await;
        let ready_writer = Arc::clone(&ready);
        let releaser = tokio::spawn(async move {
            tokio::task::yield_now().await;
            ready_writer.store(true, Ordering::SeqCst);
            drop(guard);
        });

        let ready_check = Arc::clone(&ready);
        let fetched_flag = Arc::clone(&fetched);
        let early = refresh_with(
            &gate,
            || Err(ExpectedValuesError::NotCached),
            move || !ready_check.load(Ordering::SeqCst),
            move || async move {
                fetched_flag.store(true, Ordering::SeqCst);
                Ok(())
            },
        )
        .await;

        releaser.await.expect("the in-flight refresh finishes");
        assert!(early.is_none());
        assert!(ready.load(Ordering::SeqCst), "the caller waited until the in-flight refresh finished");
        assert!(!fetched.load(Ordering::SeqCst), "once refreshed, the waiter does not fetch again");
    }

    /// Hits the live wows-numbers endpoint. Ignored because it needs the
    /// network; it writes nothing, so it cannot disturb the real cache. Run
    /// with:
    ///
    /// ```text
    /// cargo test -p wows-toolkit-services -- --ignored --nocapture the_published_expected_values_are_a_usable_table
    /// ```
    #[test]
    #[ignore = "needs network access to api.wows-numbers.com"]
    fn the_published_expected_values_are_a_usable_table() {
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().expect("a tokio runtime");
        let agent = UserAgent::new(concat!("wows-toolkit-services/", env!("CARGO_PKG_VERSION")));
        let bytes = runtime.block_on(fetch(agent, "")).expect("the endpoint answered");

        personal_rating::validate_expected_values(&bytes).expect("the published payload is a usable table");
        println!("fetched {} bytes of expected values", bytes.len());
    }
}

//! Work run off the UI thread and awaited on it.
//!
//! A long job can hold a thread for seconds: replay walks and bakes, game data loads, directory
//! passes, downloads, bulk writes. A short job is a quick probe a view waits on: a folder check, a
//! listing read, a thumbnail.
//!
//! zgui's [`blocking`] runs on a pool of at most four threads that the whole process shares, and
//! short jobs run there. Four long jobs on that pool stall every probe behind them, so long jobs
//! run on a pool of their own that starts threads as jobs arrive and lets idle ones exit.
//!
//! Either kind resolves to [`JobPanicked`] when its work panics, rather than unwinding where it is
//! awaited: an unwind out of a UI task ends the UI thread.

use std::panic::AssertUnwindSafe;
use std::pin::Pin;
use std::sync::LazyLock;
use std::task::Context;
use std::task::Poll;
use std::time::Duration;

use tokio::runtime::Runtime;
use tokio::task::JoinHandle;
use wows_toolkit_services::supervision::PanicReport;
use zgui::task::Background;
use zgui::task::blocking;

/// A long job's work panicked. The panic hook logged it, with its backtrace, on the job's thread.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("a background job panicked: {report}")]
pub struct JobPanicked {
    pub report: PanicReport,
}

/// What a long job resolves to.
pub type JobResult<T> = Result<T, JobPanicked>;

/// A fallible long job that ended without its value: the work's own error, or a panic.
#[derive(Debug, thiserror::Error)]
pub enum JobError<E> {
    #[error(transparent)]
    Failed(E),
    #[error(transparent)]
    Panicked(#[from] JobPanicked),
}

/// A value being computed off the UI thread, awaited on the UI thread.
///
/// Dropping it before it resolves abandons the result; the work runs on. Work that should stop
/// early takes a cancel flag of its own.
#[must_use = "a job's result is only delivered when it is awaited"]
pub struct Job<T> {
    running: Running<T>,
}

impl<T> Future for Job<T> {
    type Output = JobResult<T>;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<JobResult<T>> {
        match &mut self.get_mut().running {
            Running::Own(handle) => match std::task::ready!(Pin::new(handle).poll(cx)) {
                Ok(outcome) => Poll::Ready(outcome),
                // The pool's runtime is never shut down, and the work catches its own panic.
                Err(err) => unreachable!("a long-job task ended without its outcome: {err}"),
            },
            Running::Shared(background) => Pin::new(background).poll(cx),
        }
    }
}

impl<T, E> Job<Result<T, E>> {
    /// Resolves to the work's value, with its own error and a panic as one error.
    pub async fn flattened(self) -> Result<T, JobError<E>> {
        match self.await {
            Ok(outcome) => outcome.map_err(JobError::Failed),
            Err(panicked) => Err(JobError::Panicked(panicked)),
        }
    }
}

enum Running<T> {
    /// On the long-job pool.
    Own(JoinHandle<JobResult<T>>),
    /// On zgui's pool: a short job, or a long job when the long-job pool did not start.
    Shared(Background<JobResult<T>>),
}

/// Runs `work` on a long-job thread, and resolves on the UI thread with what it produced.
///
/// For work that may hold its thread for more than a moment. A stat, a canonicalize or one small
/// read belongs in [`short_job`].
pub fn long_job<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Job<T> {
    let running = match POOL.as_ref() {
        Some(pool) => Running::Own(pool.spawn_blocking(caught(work))),
        None => Running::Shared(blocking(caught(work))),
    };

    Job { running }
}

/// Runs `work` on zgui's shared pool, and resolves on the UI thread with what it produced.
///
/// For a quick probe: a stat, a canonicalize, one small read or decode. Work that may hold its
/// thread for longer belongs in [`long_job`].
pub fn short_job<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Job<T> {
    Job { running: Running::Shared(blocking(caught(work))) }
}

/// `work`, with a panic in it caught on its own thread and read there into a [`JobPanicked`].
fn caught<T>(work: impl FnOnce() -> T + Send + 'static) -> impl FnOnce() -> JobResult<T> + Send + 'static {
    // Shared state is left as the panic left it; the awaiting task learns of it through the error.
    move || {
        std::panic::catch_unwind(AssertUnwindSafe(work))
            .map_err(|payload| JobPanicked { report: PanicReport::caught(payload.as_ref()) })
    }
}

/// The long-job pool, started on first use. `None` when it could not be built.
///
/// A runtime that is never dropped, used only for its blocking pool: dropping a runtime waits for
/// the blocking work still running on it, and a job may be minutes from done.
static POOL: LazyLock<Option<Runtime>> = LazyLock::new(|| {
    // A ceiling against a burst, not a target: a job past it waits for a long-job thread, never
    // for zgui's pool.
    const MAX_THREADS: usize = 16;
    // Long enough that one job after another reuses a thread.
    const KEEP_ALIVE: Duration = Duration::from_secs(30);

    tokio::runtime::Builder::new_current_thread()
        .max_blocking_threads(MAX_THREADS)
        .thread_keep_alive(KEEP_ALIVE)
        .thread_name("wt-long-job")
        .build()
        .inspect_err(|err| tracing::error!(%err, "the long-job pool did not start; long jobs share zgui's pool"))
        .ok()
});

#[cfg(test)]
mod tests {
    use super::*;

    /// A panic in the work reaches the awaiting task as an error carrying its message, and the
    /// task continues.
    #[test]
    fn a_panicking_job_resolves_to_its_panic() {
        let outcome = futures::executor::block_on(long_job(|| -> u32 { panic!("the bake ran out of frames") }));

        let err = outcome.expect_err("the work panicked");
        assert_eq!(err.report.message(), Some("the bake ran out of frames"));
        assert_eq!(futures::executor::block_on(long_job(|| 7)), Ok(7), "the pool still runs jobs");
    }

    /// The same holds for a short job on zgui's pool.
    #[test]
    fn a_panicking_short_job_resolves_to_its_panic() {
        let outcome = futures::executor::block_on(short_job(|| -> u32 { panic!("the folder probe failed") }));

        let err = outcome.expect_err("the work panicked");
        assert_eq!(err.report.message(), Some("the folder probe failed"));
        assert_eq!(futures::executor::block_on(short_job(|| 7)), Ok(7), "the pool still runs jobs");
    }
}

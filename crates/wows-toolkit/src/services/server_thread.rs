//! What the in-app servers share about the thread each runs on: which start of a server an event
//! is about, why one is not serving, and when its thread has ended.

use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::Condvar;
use std::sync::Mutex;
use std::sync::PoisonError;
use std::time::Duration;

/// Which start of a server an event is about, so one from a server already replaced is ignored.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Generation(u64);

impl Generation {
    pub const FIRST: Self = Self(0);

    pub fn next(self) -> Self {
        Self(self.0 + 1)
    }
}

/// Why a server is not serving.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StartFailure {
    /// Another program holds the address.
    PortInUse {
        address: SocketAddr,
    },
    Listen {
        address: SocketAddr,
        reason: String,
    },
    /// The tokio runtime or the thread could not be started.
    Runtime {
        reason: String,
    },
    /// The watchdog stopped restarting a server that kept failing.
    GaveUp {
        reason: String,
    },
}

/// Set when a server's thread has ended, panic included.
#[derive(Default)]
pub struct Finished {
    done: Mutex<bool>,
    ended: Condvar,
}

impl Finished {
    fn set(&self) {
        *self.done.lock().unwrap_or_else(PoisonError::into_inner) = true;
        self.ended.notify_all();
    }

    /// Waits up to `timeout` for the thread to end. Whether it did.
    pub fn wait(&self, timeout: Duration) -> bool {
        let done = self.done.lock().unwrap_or_else(PoisonError::into_inner);
        let (done, _) =
            self.ended.wait_timeout_while(done, timeout, |done| !*done).unwrap_or_else(PoisonError::into_inner);

        *done
    }
}

/// Marks the thread ended however it ends.
pub struct FinishOnDrop(pub Arc<Finished>);

impl Drop for FinishOnDrop {
    fn drop(&mut self) {
        self.0.set();
    }
}

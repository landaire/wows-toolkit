//! The local API: whether it serves, what it reports about the current match, and the thread it
//! runs on.
//!
//! [`LocalApi`] owns at most one running server. Starting replaces the running one; its thread is
//! waited for before the new one binds, so a restart on the same port does not collide with
//! itself.

mod backend;
pub mod snapshot;
mod worker;

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use futures::channel::mpsc::UnboundedReceiver;
use futures::channel::mpsc::UnboundedSender;
use tokio::sync::watch;
use wows_local_api::Endpoint;
use wows_local_api::current_match::CurrentMatch;
use wows_toolkit_replay_data::load::LoadedGameData;
use wows_toolkit_services::supervision::watchdog::Watchdog;
use wows_toolkit_services::supervision::watchdog::WatchdogError;
use zgui::reactive::LocalStorage;
use zgui::reactive::RwSignal;
use zgui::reactive::StoredValue;
use zgui::reactive::prelude::Get;
use zgui::reactive::prelude::GetUntracked;
use zgui::reactive::prelude::GetValue;
use zgui::reactive::prelude::Set;
use zgui::reactive::prelude::SetValue;
use zgui::reactive::prelude::UpdateValue;
use zgui::reactive::prelude::WithValue;

use crate::services::local_api::worker::LocalApiLaunch;
use crate::services::local_api::worker::LocalApiWorker;
use crate::services::mcp::tools::ToolContext;
use crate::services::server_thread::Generation;
use crate::services::server_thread::StartFailure;

pub use crate::services::local_api::worker::LocalApiEvent;

/// What the server is doing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LocalApiStatus {
    Stopped,
    /// Its thread is binding the address.
    Starting {
        address: SocketAddr,
    },
    Running {
        endpoint: Endpoint,
    },
    Failed {
        failure: StartFailure,
    },
}

impl LocalApiStatus {
    /// Whether a server is started or starting.
    pub const fn is_on(&self) -> bool {
        matches!(self, Self::Starting { .. } | Self::Running { .. })
    }
}

/// The server's state, as one handle.
#[derive(Clone, Copy)]
pub struct LocalApi {
    status: RwSignal<LocalApiStatus, LocalStorage>,
    worker: StoredValue<Option<LocalApiWorker>, LocalStorage>,
    /// The generation the next start takes.
    next: StoredValue<Generation>,
    /// The current match as the server reports it.
    feed: StoredValue<watch::Sender<Option<CurrentMatch>>>,
    /// The app's loaded build, which ship details, pictures and the default translations come from.
    build: StoredValue<watch::Sender<Option<Arc<LoadedGameData>>>>,
    events: StoredValue<UnboundedSender<LocalApiEvent>>,
    /// Taken once by the shell, which reports what the server's thread says.
    receiver: StoredValue<Option<UnboundedReceiver<LocalApiEvent>>, LocalStorage>,
}

impl LocalApi {
    pub fn new() -> Self {
        let (events, receiver) = futures::channel::mpsc::unbounded();
        let (feed, _) = watch::channel(None);
        let (build, _) = watch::channel(None);

        Self {
            status: RwSignal::new_local(LocalApiStatus::Stopped),
            worker: StoredValue::new_local(None),
            next: StoredValue::new(Generation::FIRST),
            feed: StoredValue::new(feed),
            build: StoredValue::new(build),
            events: StoredValue::new(events),
            receiver: StoredValue::new_local(Some(receiver)),
        }
    }

    /// What the server is doing, tracked.
    pub fn status(self) -> LocalApiStatus {
        self.status.get()
    }

    pub fn status_untracked(self) -> LocalApiStatus {
        self.status.get_untracked()
    }

    /// Replaces the current match the server reports. Clients are sent it only when it differs
    /// from the last one.
    pub fn publish_match(self, current: Option<CurrentMatch>) {
        self.feed.with_value(|sender| {
            sender.send_if_modified(|shown| {
                if *shown == current {
                    return false;
                }
                *shown = current;
                true
            });
        });
    }

    /// Replaces the build ship details and pictures are read from.
    pub fn share_build(self, build: Option<Arc<LoadedGameData>>) {
        self.build.with_value(|sender| {
            sender.send_if_modified(|shared| {
                let same = match (shared.as_ref(), build.as_ref()) {
                    (Some(shared), Some(build)) => Arc::ptr_eq(shared, build),
                    (None, None) => true,
                    _ => false,
                };
                if same {
                    return false;
                }
                *shared = build;
                true
            });
        });
    }

    /// The events of every server started from here. `None` once taken.
    pub fn take_events(self) -> Option<UnboundedReceiver<LocalApiEvent>> {
        self.receiver.try_update_value(Option::take).flatten()
    }

    /// Stops any running server and starts one on `address`, reading replays and game data
    /// through `context`.
    pub fn start(
        self,
        watchdog: &Watchdog,
        address: SocketAddr,
        context: watch::Receiver<ToolContext>,
    ) -> Result<(), WatchdogError> {
        let replaced = self.worker.try_update_value(Option::take).flatten();
        let replaces = replaced.as_ref().map(LocalApiWorker::finished);
        drop(replaced);

        let generation = self.next.get_value();
        self.next.set_value(generation.next());
        let launch = LocalApiLaunch {
            generation,
            address,
            context,
            build: self.build.with_value(watch::Sender::subscribe),
            feed: self.feed.with_value(watch::Sender::subscribe),
            events: self.events.with_value(UnboundedSender::clone),
            replaces,
        };
        match LocalApiWorker::start(watchdog, launch) {
            Ok(worker) => {
                self.worker.set_value(Some(worker));
                self.status.set(LocalApiStatus::Starting { address });
                Ok(())
            }
            Err(error) => {
                self.status.set(LocalApiStatus::Stopped);
                Err(error)
            }
        }
    }

    /// Asks the running server to stop, and returns at once.
    pub fn stop(self) {
        drop(self.worker.try_update_value(Option::take).flatten());
        self.status.try_set(LocalApiStatus::Stopped);
    }

    /// Stops the running server and waits up to `timeout` for its thread to end, so open
    /// connections are closed before the process exits.
    pub fn shut_down(self, timeout: Duration) {
        let Some(worker) = self.worker.try_update_value(Option::take).flatten() else {
            return;
        };

        let finished = worker.finished();
        drop(worker);
        if !finished.wait(timeout) {
            tracing::warn!("the local API did not stop within {timeout:?}");
        }
    }

    /// Takes in `event` from the server's thread. The event back when it is about the running
    /// server, `None` when that server has since been replaced or stopped.
    pub fn receive(self, event: LocalApiEvent) -> Option<LocalApiEvent> {
        let current = self.worker.with_value(|worker| worker.as_ref().map(LocalApiWorker::generation));
        if current != Some(event.generation()) {
            return None;
        }

        let status = match &event {
            LocalApiEvent::Started { endpoint, .. } => LocalApiStatus::Running { endpoint: *endpoint },
            LocalApiEvent::Failed { failure, .. } => LocalApiStatus::Failed { failure: failure.clone() },
            LocalApiEvent::Stopped { .. } => LocalApiStatus::Stopped,
        };
        if !status.is_on() {
            self.worker.set_value(None);
        }
        self.status.set(status);

        Some(event)
    }
}

impl Default for LocalApi {
    fn default() -> Self {
        Self::new()
    }
}

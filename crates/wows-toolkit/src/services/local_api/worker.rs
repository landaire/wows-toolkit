//! The local API's thread: a tokio runtime of its own serving one bound address, under the
//! watchdog, which starts it again if it panics.

use std::net::SocketAddr;
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;

use futures::channel::mpsc::UnboundedSender;
use tokio::sync::watch;
use tokio_util::sync::CancellationToken;
use wows_local_api::Endpoint;
use wows_local_api::ListenError;
use wows_local_api::LocalApiServer;
use wows_local_api::current_match::CurrentMatch;
use wows_toolkit_replay_data::load::LoadedGameData;
use wows_toolkit_services::supervision::WorkerStop;
use wows_toolkit_services::supervision::watchdog::Heartbeat;
use wows_toolkit_services::supervision::watchdog::Registration;
use wows_toolkit_services::supervision::watchdog::Supervised;
use wows_toolkit_services::supervision::watchdog::Watchdog;
use wows_toolkit_services::supervision::watchdog::WatchdogError;
use wows_toolkit_services::supervision::watchdog::WorkerName;
use wows_toolkit_services::supervision::watchdog::WorkerSpec;

use crate::services::local_api::backend::AppBackend;
use crate::services::mcp::tools::ToolContext;
use crate::services::server_thread::FinishOnDrop;
use crate::services::server_thread::Finished;
use crate::services::server_thread::Generation;
use crate::services::server_thread::StartFailure;

/// What one start of the server serves.
pub struct LocalApiLaunch {
    pub generation: Generation,
    pub address: SocketAddr,
    pub context: watch::Receiver<ToolContext>,
    pub build: watch::Receiver<Option<Arc<LoadedGameData>>>,
    pub feed: watch::Receiver<Option<CurrentMatch>>,
    pub events: UnboundedSender<LocalApiEvent>,
    /// The server this one replaces. It is waited for, so its listener is closed before this one
    /// binds the same address.
    pub replaces: Option<Arc<Finished>>,
}

/// What the server's thread reports.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LocalApiEvent {
    Started {
        generation: Generation,
        endpoint: Endpoint,
    },
    Failed {
        generation: Generation,
        failure: StartFailure,
    },
    /// A started server stopped serving.
    Stopped {
        generation: Generation,
    },
}

impl LocalApiEvent {
    pub const fn generation(&self) -> Generation {
        match self {
            Self::Started { generation, .. } | Self::Failed { generation, .. } | Self::Stopped { generation } => {
                *generation
            }
        }
    }
}

/// The running server. Dropping it asks the server to stop and returns at once.
pub struct LocalApiWorker {
    /// `None` once dropped, which is done before the server is told to stop so its end is not
    /// taken for a crash.
    registration: Option<Registration>,
    shared: Arc<WorkerShared>,
}

impl LocalApiWorker {
    /// The server's name under the watchdog and on its thread.
    pub const WORKER: &str = "local-api-server";

    pub fn start(watchdog: &Watchdog, launch: LocalApiLaunch) -> Result<Self, WatchdogError> {
        // The runtime beats every five seconds; half a minute without one is a runtime whose
        // workers are all blocked.
        const STALL_AFTER: Duration = Duration::from_secs(30);

        let shared = Arc::new(WorkerShared {
            launch,
            shutdown: CancellationToken::new(),
            finished: Arc::new(Finished::default()),
        });
        let spec = WorkerSpec { name: WorkerName::new(Self::WORKER), stall_after: Some(STALL_AFTER) };
        let registration = watchdog.register(spec, Arc::new(LocalApiSupervisor { shared: Arc::clone(&shared) }))?;

        Ok(Self { registration: Some(registration), shared })
    }

    pub fn generation(&self) -> Generation {
        self.shared.launch.generation
    }

    /// What a successor waits on before it binds.
    pub fn finished(&self) -> Arc<Finished> {
        Arc::clone(&self.shared.finished)
    }
}

impl Drop for LocalApiWorker {
    fn drop(&mut self) {
        drop(self.registration.take());
        self.shared.shutdown.cancel();
    }
}

struct WorkerShared {
    launch: LocalApiLaunch,
    shutdown: CancellationToken,
    finished: Arc<Finished>,
}

impl WorkerShared {
    fn report(&self, event: LocalApiEvent) {
        // The receiver is gone once the window has closed, and nothing is left to tell.
        let _ = self.launch.events.unbounded_send(event);
    }
}

/// The server as the watchdog sees it.
struct LocalApiSupervisor {
    shared: Arc<WorkerShared>,
}

impl Supervised for LocalApiSupervisor {
    fn start(&self, heartbeat: Heartbeat) -> std::io::Result<JoinHandle<()>> {
        let shared = Arc::clone(&self.shared);
        std::thread::Builder::new().name(LocalApiWorker::WORKER.to_owned()).spawn(move || {
            let finished = FinishOnDrop(Arc::clone(&shared.finished));
            serve(&shared, heartbeat);
            drop(finished);
        })
    }

    /// The next thread binds again; the watchdog's report says it restarted.
    fn stopped(&self, _stop: &WorkerStop) {}

    fn gave_up(&self, stop: &WorkerStop) {
        let generation = self.shared.launch.generation;
        self.shared
            .report(LocalApiEvent::Failed { generation, failure: StartFailure::GaveUp { reason: stop.to_string() } });
    }
}

/// Builds the runtime and serves until asked to stop.
fn serve(shared: &WorkerShared, heartbeat: Heartbeat) {
    // The predecessor's drain is bounded at five seconds in wows-local-api.
    const PREDECESSOR_WAIT: Duration = Duration::from_secs(7);
    const RUNTIME_DRAIN: Duration = Duration::from_secs(2);

    let launch = &shared.launch;
    if let Some(replaced) = &launch.replaces
        && !replaced.wait(PREDECESSOR_WAIT)
    {
        tracing::warn!("the previous local API server has not stopped; binding anyway");
    }

    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .thread_name("local-api-runtime")
        .enable_all()
        .build();
    let runtime = match runtime {
        Ok(runtime) => runtime,
        Err(error) => {
            shared.report(LocalApiEvent::Failed {
                generation: launch.generation,
                failure: StartFailure::Runtime { reason: error.to_string() },
            });
            return;
        }
    };

    runtime.block_on(async {
        // Proves the runtime still schedules work; a stall is reported on the status bar.
        const BEAT: Duration = Duration::from_secs(5);

        let beating = tokio::spawn(async move {
            loop {
                heartbeat.beat();
                tokio::time::sleep(BEAT).await;
            }
        });

        let backend = Arc::new(AppBackend::new(launch.context.clone(), launch.build.clone()));
        match LocalApiServer::bind(launch.address, backend, launch.feed.clone()).await {
            Ok(server) => {
                shared.report(LocalApiEvent::Started { generation: launch.generation, endpoint: server.endpoint() });
                server.run(shared.shutdown.clone()).await;
                shared.report(LocalApiEvent::Stopped { generation: launch.generation });
            }
            Err(error) => {
                shared.report(LocalApiEvent::Failed { generation: launch.generation, failure: start_failure(error) });
                // Held until stopped, so the watchdog does not start a server that cannot bind.
                shared.shutdown.cancelled().await;
            }
        }

        beating.abort();
    });
    runtime.shutdown_timeout(RUNTIME_DRAIN);
}

fn start_failure(error: ListenError) -> StartFailure {
    match &error {
        ListenError::Bind { address, source } if source.kind() == std::io::ErrorKind::AddrInUse => {
            StartFailure::PortInUse { address: *address }
        }
        ListenError::Bind { address, source } | ListenError::LocalAddress { address, source } => {
            StartFailure::Listen { address: *address, reason: source.to_string() }
        }
        ListenError::NotLoopback { address } => StartFailure::Listen { address: *address, reason: error.to_string() },
    }
}

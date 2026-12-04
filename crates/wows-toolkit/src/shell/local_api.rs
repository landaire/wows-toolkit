//! The local API as the reader controls it: the settings that start and place it, what it reports
//! about the current match, and the messages that say where it serves or why it does not.

use std::time::Duration;

use futures::StreamExt;
use landaire_ui::Notice;
use landaire_ui::ToastKey;
use wows_toolkit_viewmodel::local_api::LocalApiSettings;
use wows_toolkit_viewmodel::mcp::McpPort;
use wows_toolkit_viewmodel::settings::keys;
use wows_toolkit_viewmodel::settings_drawer::Setting;
use wt_translations::t;
use zgui::reactive::LocalStorage;
use zgui::reactive::RenderEffect;
use zgui::reactive::RwSignal;
use zgui::reactive::on_cleanup_local;
use zgui::reactive::prelude::Get;
use zgui::reactive::prelude::Set;
use zgui::reactive::prelude::With;
use zgui::task::spawn_local;

use crate::services::GameDataState;
use crate::services::local_api::LocalApiEvent;
use crate::services::local_api::LocalApiStatus;
use crate::services::local_api::snapshot;
use crate::services::local_api::snapshot::MatchSources;
use crate::services::server_thread::StartFailure;
use crate::shell::Shell;
use crate::shell::mcp::failure_message;

/// The key every message about the server is shown under, so a newer one replaces an older one.
const LOCAL_API_TOAST: &str = "local-api-server";

/// Typed port text the port field did not take, kept so its row says why.
#[derive(Clone, Copy)]
pub struct LocalApiLink {
    port_refused: RwSignal<Option<String>, LocalStorage>,
}

impl LocalApiLink {
    pub fn new() -> Self {
        Self { port_refused: RwSignal::new_local(None) }
    }

    /// The port text last refused, tracked. `None` once a valid one is entered.
    pub fn port_refused(self) -> Option<String> {
        self.port_refused.get()
    }
}

impl Default for LocalApiLink {
    fn default() -> Self {
        Self::new()
    }
}

impl Shell {
    /// Reports the server's events, keeps what it serves current, and stops it with the window.
    /// Called once, from the shell's body.
    pub fn begin_local_api(self) {
        let services = self.services();
        let local_api = services.local_api;

        if let Some(mut events) = local_api.take_events() {
            spawn_local(async move {
                while let Some(event) = events.next().await {
                    if self.is_unmounted() {
                        return;
                    }
                    if let Some(event) = local_api.receive(event) {
                        self.announce_local_api(&event);
                    }
                }
            });
        }

        let sharing = RenderEffect::new(move |_| {
            let loaded = match services.game_data.state() {
                GameDataState::Ready(loaded) => Some(loaded),
                GameDataState::NoInstall | GameDataState::Loading { .. } | GameDataState::Failed(_) => None,
            };
            local_api.share_build(loaded);
        });

        let live = self.live;
        // The API reports the current match whether or not its view is shown, so it asks for the
        // match's statistics itself.
        let demanding = RenderEffect::new(move |_| {
            live.set_api_demand(services, local_api.status().is_on());
        });

        let publishing = RenderEffect::new(move |_| {
            // Built only while a client could read it.
            if !local_api.status().is_on() {
                return;
            }
            let latest = live.matches.with(|matches| matches.last().copied());
            let current = latest.and_then(|model| {
                let roster = model.roster()?;
                let in_progress = live.in_battle.get();
                let metadata = model.metadata.get();
                let arena = model.arena.get();
                model.live_match.with(|live_match| {
                    let live_match = live_match.as_ref()?;
                    model.stats.with(|stats| {
                        model.twitch.with(|twitch| {
                            model.twitch_history.with(|twitch_history| {
                                Some(snapshot::current_match(MatchSources {
                                    live: live_match,
                                    in_progress,
                                    roster: &roster,
                                    arena: arena.as_deref(),
                                    metadata: metadata.as_deref(),
                                    stats,
                                    twitch,
                                    twitch_history,
                                }))
                            })
                        })
                    })
                })
            });
            local_api.publish_match(current);
        });

        on_cleanup_local(move || {
            // Bounded above the server's own five second drain of open connections.
            const SHUTDOWN_WAIT: Duration = Duration::from_secs(7);

            drop(sharing);
            drop(demanding);
            drop(publishing);
            local_api.shut_down(SHUTDOWN_WAIT);
        });
    }

    /// Starts the server when the reader turned it on. Called once the settings are read.
    pub fn start_local_api_at_launch(self) {
        let settings = self.services().settings.read_untracked(|settings| settings.local_api);
        if settings.is_some_and(|settings| settings.enabled) {
            self.start_local_api();
        }
    }

    /// Turns the server on or off, and keeps that for the next launch.
    pub fn set_local_api_enabled(self, on: bool) {
        let Some(current) = self.services().settings.read_untracked(|settings| settings.local_api) else {
            return;
        };

        self.save_local_api(LocalApiSettings { enabled: on, ..current });
        if on {
            self.start_local_api();
        } else {
            self.services().local_api.stop();
            self.toasts().withdraw(&ToastKey::new(LOCAL_API_TOAST));
        }
    }

    /// Adopts typed text as the port when it is one, restarting a running server there.
    pub fn commit_local_api_port(self, text: String) {
        let Some(current) = self.services().settings.read_untracked(|settings| settings.local_api) else {
            return;
        };
        let port = match McpPort::parse(&text) {
            Ok(port) => port,
            Err(_) => {
                self.local_api.port_refused.set(Some(text));
                return;
            }
        };

        self.local_api.port_refused.set(None);
        if port == current.port {
            return;
        }
        self.save_local_api(LocalApiSettings { port, ..current });
        if self.services().local_api.status_untracked().is_on() {
            self.start_local_api();
        }
    }

    /// Starts the server on the saved port, replacing a running one.
    pub fn start_local_api(self) {
        let services = self.services();
        let Some(settings) = services.settings.read_untracked(|settings| settings.local_api) else {
            return;
        };
        let Some(watchdog) = services.watchdog() else {
            self.local_api_failed(t!("ui-mcp-no_watchdog").into_owned());
            return;
        };

        let context = services.mcp.subscribe_context();
        if let Err(error) = services.local_api.start(&watchdog, settings.socket_address(), context) {
            self.local_api_failed(error.to_string());
        }
    }

    /// Whether the last started server could not bind because its port is taken.
    pub fn local_api_port_in_use(self) -> bool {
        matches!(self.services().local_api.status(), LocalApiStatus::Failed { failure: StartFailure::PortInUse { .. } })
    }

    fn save_local_api(self, local_api: LocalApiSettings) {
        self.services().settings.edit(keys::LOCAL_API, |settings| {
            settings.local_api = local_api;
            local_api
        });
    }

    /// Says what the server's thread reported about the running server.
    fn announce_local_api(self, event: &LocalApiEvent) {
        let Some(toasts) = self.try_toasts() else { return };

        match event {
            LocalApiEvent::Started { endpoint, .. } => {
                let url = endpoint.url();
                toasts.show(
                    Notice::ok(t!("ui-local_api-started", url = url.clone()).into_owned())
                        .keyed(ToastKey::new(LOCAL_API_TOAST))
                        .action(t!("ui-mcp-copy_url").into_owned(), move || self.copy_text(url.clone())),
                );
            }
            LocalApiEvent::Failed { failure, .. } => self.local_api_failed(failure_message(failure)),
            // Stopped by the reader, who knows; a crash is restarted by the watchdog.
            LocalApiEvent::Stopped { .. } => {}
        }
    }

    /// Puts up a message that the server could not start, with a button to its settings.
    fn local_api_failed(self, reason: String) {
        let Some(toasts) = self.try_toasts() else { return };
        let open = self.settings_drawer;

        toasts.show(
            Notice::failed(t!("ui-local_api-start_failed", reason = reason).into_owned())
                .keyed(ToastKey::new(LOCAL_API_TOAST))
                .sticky()
                .action_keeping_open(t!("ui-settings-panel-open").into_owned(), move || {
                    open.open_at(Setting::LocalApiPort);
                }),
        );
    }
}

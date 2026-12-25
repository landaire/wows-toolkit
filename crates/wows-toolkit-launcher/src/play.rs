//! Starting the game off the UI thread: the runner and its Wine prefix, the install view, the
//! WGC relay that signs the client in as the chosen account or serves a replay signed out, and
//! the session's lifetime.

use std::ffi::OsString;
use std::path::Path;
use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;
use std::time::Duration;

use wgc_ipc::AccountEvent;
use wgc_ipc::AccountObserver;
use wgc_ipc::AccountResponder;
use wgc_ipc::GameLanguage;
use wgc_ipc::RelayBinaries;
use wgc_ipc::RelayListener;
use wgc_launch::GameHandle;
use wgc_launch::GameProcess;
use wgc_launch::InstallView;
use wgc_launch::LaunchArgs;
use wgc_launch::LaunchSpec;
use wgc_launch::ResolvedRunner;
use wgc_launch::RunnerChoice;
use wgc_launch::RuntimeDirs;
use wgc_launch::SessionLock;
use wgc_launch::WindowsProgram;

use crate::error::LaunchFailure;
use crate::game::GameBuild;
use crate::game::GameEvent;
use crate::game::GameExit;
use crate::game::LaunchId;
use crate::launcher::Event;
use crate::launcher::EventSender;
use crate::settings::AccountKey;
use crate::steam::LaunchDelta;

/// Decorates the runner command before it spawns, for process hardening.
pub(crate) type PrepareCommand = Box<dyn FnOnce(&mut Command) + Send>;

/// Everything a launch needs, gathered on the UI thread.
pub(crate) struct LaunchPlan {
    pub(crate) launch: LaunchId,
    pub(crate) runner: RunnerChoice,
    pub(crate) dirs: RuntimeDirs,
    pub(crate) install: PathBuf,
    /// The WGC layer, for a Steam install that signs in through the toolkit.
    pub(crate) delta: Option<LaunchDelta>,
    pub(crate) args: LaunchArgs,
    pub(crate) program: Program,
}

pub(crate) enum Program {
    /// The client, signed in through the relay as one account.
    SignIn(SignIn),
    /// The client for the replay's build playing it, with the relay serving WGC signed out.
    Replay { replay: PathBuf, build: Option<GameBuild>, realm: wgc_auth::AccountRealm },
}

pub(crate) struct SignIn {
    pub(crate) key: AccountKey,
    pub(crate) session: Arc<wgc_auth::StoredSession>,
    pub(crate) tracking_id: wgc_core::TrackingId,
    pub(crate) credentials: wgc_auth::CredentialStore,
    pub(crate) proxy_url: Option<String>,
}

struct ReplayResponder {
    realm: wgc_auth::AccountRealm,
    language: GameLanguage,
}

impl wgc_ipc::IpcResponder for ReplayResponder {
    fn client_realm(&self) -> wgc_auth::AccountRealm {
        self.realm
    }

    fn login_info(&self) -> Option<wgc_ipc::LoginInfo> {
        None
    }

    fn game_language(&self) -> GameLanguage {
        self.language.clone()
    }

    fn query_token1(&self) -> wgc_ipc::BoxFuture<'_, Result<wgc_ipc::Token1Grant, wgc_ipc::Token1Failure>> {
        Box::pin(async { Err(wgc_ipc::Token1Failure::NoUser) })
    }

    fn load_token2(&self) -> wgc_ipc::BoxFuture<'_, Option<wgc_ipc::Token2Grant>> {
        Box::pin(async { None })
    }

    fn save_token2(&self, _spa_id: wgc_auth::AccountId, _token2: wgc_auth::GameToken2) -> wgc_ipc::BoxFuture<'_, ()> {
        Box::pin(async {})
    }
}

/// The runner, view and prefix work, which blocks for seconds on a first launch, done under the
/// session lock that the spawned session keeps.
struct Prepared {
    lock: SessionLock,
    runner: ResolvedRunner,
    view: InstallView,
    /// The relay's copy inside the prefix.
    relay_exe: PathBuf,
}

/// Starts the launch and follows the game session to its end, reporting progress as events.
pub(crate) async fn run(plan: LaunchPlan, prepare: PrepareCommand, sender: EventSender) {
    let launch = plan.launch;
    let install = plan.install.clone();
    let sign_in = matches!(plan.program, Program::SignIn(_));

    let (process, serving) = match start(plan, prepare, &sender).await {
        Ok(started) => started,
        Err(failure) => {
            sender.send(Event::Game(GameEvent::Failed { launch, failure }));
            return;
        }
    };

    if sign_in {
        let sender = sender.clone();
        let handle = process.handle();
        let watching = spawn_detached("game-client-watch", move || watch_for_client(launch, &handle, &sender));
        if let Err(err) = watching {
            tracing::warn!("could not start watching for the game client: {err}");
        }
    }

    let waiting = spawn_detached("game-session", move || {
        let waited = process.wait();
        // The relay outlives the stub but not the session; nothing connects after this.
        serving.abort();

        let status = match waited {
            Ok(exit) => Some(exit.runner_status),
            Err(err) => {
                tracing::warn!("could not wait for the game session: {err}");
                None
            }
        };
        sender.send(Event::Game(GameEvent::Exited { launch, exit: GameExit { install, status } }));
    });
    // The exit then goes unreported, so the launcher shows the game running until it restarts.
    if let Err(err) = waiting {
        tracing::error!("could not start following the game session: {err}");
    }
}

/// Runs `work` on its own thread. A game session can outlive the toolkit, and a runtime shutdown
/// waits for its blocking tasks but not for plain threads.
pub(crate) fn spawn_detached(name: &str, work: impl FnOnce() + Send + 'static) -> std::io::Result<()> {
    std::thread::Builder::new().name(name.to_owned()).spawn(work).map(drop)
}

/// Spawns the session. Its relay listener serves until the returned task is aborted.
async fn start(
    plan: LaunchPlan,
    prepare: PrepareCommand,
    sender: &EventSender,
) -> Result<(GameProcess, tokio::task::JoinHandle<()>), LaunchFailure> {
    let LaunchPlan { launch, runner, dirs, install, delta, args, program } = plan;
    #[cfg(all(debug_assertions, target_os = "linux", target_arch = "x86_64"))]
    let capture_dirs = dirs.clone();

    #[cfg(all(debug_assertions, target_os = "linux", target_arch = "x86_64"))]
    let signs_in = matches!(program, Program::SignIn(_));
    let Prepared { lock, runner, view, relay_exe } =
        tokio::task::spawn_blocking(move || prepare_launch(&runner, &dirs, &install, delta.as_ref())).await??;
    #[cfg(all(debug_assertions, target_os = "linux", target_arch = "x86_64"))]
    let (sign_in_trigger, capture) = crate::diagnostics::prepare(launch, &capture_dirs, view.files());

    let (program, serving) = match program {
        Program::Replay { replay, build, realm } => {
            let language = game_language(&view, realm);
            let listener = RelayListener::bind().await?;
            let program = replay_program(&view, relay_exe, &replay, build, listener.relay_env());
            let responder = ReplayResponder { realm, language };
            let serving = tokio::spawn(async move {
                if let Err(err) = listener.serve(Arc::new(responder)).await {
                    tracing::warn!("the Game Center relay listener stopped: {err}");
                }
            });
            (program, serving)
        }
        Program::SignIn(sign_in) => {
            let language = game_language(&view, sign_in.key.realm);
            let listener = RelayListener::bind().await?;
            let env = listener.relay_env();
            let observer = account_observer(launch, sign_in.key, sender);
            #[cfg(all(debug_assertions, target_os = "linux", target_arch = "x86_64"))]
            let observer = sign_in_trigger.observe(observer);
            let responder = account_responder(sign_in, language, observer)?;
            let serving = tokio::spawn(async move {
                if let Err(err) = listener.serve(Arc::new(responder)).await {
                    tracing::warn!("the Game Center relay listener stopped: {err}");
                }
            });
            let program = WindowsProgram {
                exe: relay_exe,
                args: vec![wgc_launch::dos_path(&view.game_exe())],
                env,
                shared_dirs: Vec::new(),
            };
            (program, serving)
        }
    };

    let spawned = tokio::task::spawn_blocking(move || {
        let spec = LaunchSpec { lock, runner: &runner, view: &view, program, args: &args };
        wgc_launch::spawn(spec, prepare)
    })
    .await;
    let spawned = match spawned {
        Ok(Ok(process)) => Ok(process),
        Ok(Err(err)) => Err(LaunchFailure::from(err)),
        Err(err) => Err(LaunchFailure::from(err)),
    };
    match spawned {
        Ok(process) => {
            #[cfg(all(debug_assertions, target_os = "linux", target_arch = "x86_64"))]
            if signs_in {
                crate::diagnostics::spawn(capture, process.handle());
            }
            Ok((process, serving))
        }
        Err(failure) => {
            serving.abort();
            Err(failure)
        }
    }
}

/// The relay starting the client for `build`, else the stub, on `replay`. The client still asks
/// WGC over its pipe before it plays a replay, so it needs the relay without a sign-in. It starts
/// in the install root, where the stub would start it, to keep the player's preferences and
/// profile.
fn replay_program(
    view: &InstallView,
    relay_exe: PathBuf,
    replay: &Path,
    build: Option<GameBuild>,
    mut env: Vec<(OsString, OsString)>,
) -> WindowsProgram {
    let game_exe = match build {
        Some(build) => build.client_exe(view.game_root()),
        None => view.game_exe(),
    };
    env.push((wgc_ipc::GAME_DIR_ENV.into(), wgc_launch::dos_path(view.game_root())));

    WindowsProgram {
        exe: relay_exe,
        args: vec![wgc_launch::dos_path(&game_exe), wgc_launch::dos_path(replay)],
        env,
        shared_dirs: replay.parent().map(Path::to_path_buf).into_iter().collect(),
    }
}

fn prepare_launch(
    choice: &RunnerChoice,
    dirs: &RuntimeDirs,
    install: &Path,
    delta: Option<&LaunchDelta>,
) -> Result<Prepared, LaunchFailure> {
    let lock = SessionLock::acquire(dirs)?;

    let runner = wgc_launch::Runner::detect(choice, dirs)?;
    if runner.first_run_work().prefix_creation {
        runner.initialize_prefix(&lock)?;
    }

    // The layer is checked against the install, written and selected under the session lock,
    // while nothing mounts it.
    if let Some(delta) = delta {
        delta.prepare_for(install)?;
    }
    InstallView::select_delta(install, dirs, delta.map(LaunchDelta::delta_dir).as_deref())?;
    let view = InstallView::prepare(install, dirs)?;

    let drive_c = runner.prefix().drive_c().ok_or(LaunchFailure::NoWinePrefix)?;
    let relay_exe = wgc_ipc::prepare_prefix(&drive_c, &RelayBinaries::locate()?)?.relay_exe;

    Ok(Prepared { lock, runner, view, relay_exe })
}

/// Reports the account's sign-in and a rejected session as game events.
fn account_observer(launch: LaunchId, key: AccountKey, sender: &EventSender) -> AccountObserver {
    let sender = sender.clone();

    Arc::new(move |event| {
        let event = match event {
            AccountEvent::Token2Saved => GameEvent::SignedIn { launch },
            AccountEvent::SessionRejected => GameEvent::SessionRejected { key },
        };
        sender.send(Event::Game(event));
    })
}

fn account_responder(
    sign_in: SignIn,
    language: GameLanguage,
    observer: AccountObserver,
) -> Result<AccountResponder, LaunchFailure> {
    let SignIn { key, session, tracking_id, credentials, proxy_url } = sign_in;
    let client = wgc_auth::AuthClient::with_proxy(key.realm, tracking_id, proxy_url.as_deref())
        .map_err(LaunchFailure::SignInClient)?;

    Ok(AccountResponder::new(session, client, credentials, language, observer))
}

/// Reports the client once the stub has started it, which means WGC checks passed.
fn watch_for_client(launch: LaunchId, handle: &GameHandle, sender: &EventSender) {
    const POLL: Duration = Duration::from_secs(1);

    loop {
        match handle.client_pid() {
            Ok(Some(_)) => {
                sender.send(Event::Game(GameEvent::ClientStarted { launch }));
                return;
            }
            Ok(None) => {}
            Err(err) => {
                tracing::warn!("could not look for the game client: {err}");
                return;
            }
        }

        match handle.is_running() {
            Ok(true) => std::thread::sleep(POLL),
            // The session ended before the client started; the exit reports it.
            Ok(false) => return,
            Err(err) => {
                tracing::warn!("could not check the game session: {err}");
                return;
            }
        }
    }
}

/// The content language the install was set up with for `realm`, which WGC reports to the
/// client.
fn game_language(view: &InstallView, realm: wgc_auth::AccountRealm) -> GameLanguage {
    // WGC's own default, which every WoWs realm ships.
    const DEFAULT: &str = "en";

    let read = view
        .files()
        .resolve_read(Path::new("game_info.xml"))
        .and_then(|path| path.map(std::fs::read_to_string).transpose());
    let language = match read {
        Ok(Some(text)) => content_language(&text, realm),
        Ok(None) => None,
        Err(err) => {
            tracing::warn!("could not read game_info.xml: {err}");
            None
        }
    };

    language.unwrap_or_else(|| {
        tracing::warn!("game_info.xml names no content language for {realm:?}; reporting {DEFAULT}");
        GameLanguage::new(DEFAULT)
    })
}

/// `<content_localization realm="eu">en</content_localization>` for `realm` in `game_info.xml`.
fn content_language(game_info: &str, realm: wgc_auth::AccountRealm) -> Option<GameLanguage> {
    let realm = match realm {
        wgc_auth::AccountRealm::Eu => "eu",
        wgc_auth::AccountRealm::Na => "na",
        wgc_auth::AccountRealm::Asia => "asia",
    };
    let open = format!("<content_localization realm=\"{realm}\">");

    let start = game_info.find(&open)? + open.len();
    let end = game_info[start..].find("</content_localization>")? + start;
    let language = game_info[start..end].trim();

    (!language.is_empty()).then(|| GameLanguage::new(language))
}

#[cfg(test)]
mod tests {
    use super::*;

    const GAME_INFO: &str = r#"<game>
        <localization>EN</localization>
        <content_localizations>
            <content_localization realm="asia">zh_sg</content_localization>
            <content_localization realm="eu">de</content_localization>
            <content_localization realm="na">en</content_localization>
        </content_localizations>
    </game>"#;

    #[test]
    fn the_content_language_is_the_realms() {
        let language = |realm| content_language(GAME_INFO, realm).map(|language| language.as_str().to_owned());

        assert_eq!(language(wgc_auth::AccountRealm::Eu).as_deref(), Some("de"));
        assert_eq!(language(wgc_auth::AccountRealm::Asia).as_deref(), Some("zh_sg"));
        assert!(content_language("<game/>", wgc_auth::AccountRealm::Na).is_none());
    }

    #[test]
    fn a_replay_runs_the_client_for_its_build_through_the_relay_from_the_install_root() {
        let view = InstallView::Direct { root: PathBuf::from("/games/World of Warships") };
        let relay_exe = PathBuf::from("/prefix/drive_c/wgc-relay.exe");
        let replay = Path::new("/my replays/test.wowsreplay");
        let relay_env = (OsString::from("RELAY"), OsString::from("addr"));

        let program =
            replay_program(&view, relay_exe.clone(), replay, Some(GameBuild::new(13_533_378)), vec![relay_env.clone()]);

        assert_eq!(program.exe, relay_exe);
        assert_eq!(
            program.args,
            vec![
                OsString::from(r"Z:\games\World of Warships\bin\13533378\bin64\WorldOfWarships64.exe"),
                OsString::from(r"Z:\my replays\test.wowsreplay"),
            ]
        );
        assert_eq!(
            program.env,
            vec![relay_env, (OsString::from(wgc_ipc::GAME_DIR_ENV), OsString::from(r"Z:\games\World of Warships"))]
        );
        assert_eq!(program.shared_dirs, vec![PathBuf::from("/my replays")]);
    }

    #[test]
    fn a_replay_of_an_unknown_build_runs_the_stub_through_the_relay_from_the_install_root() {
        let view = InstallView::Direct { root: PathBuf::from("/game") };
        let relay_exe = PathBuf::from("/prefix/drive_c/wgc-relay.exe");
        let replay = Path::new("/replays/test.wowsreplay");
        let relay_env = (OsString::from("RELAY"), OsString::from("addr"));

        let program = replay_program(&view, relay_exe.clone(), replay, None, vec![relay_env.clone()]);

        assert_eq!(program.exe, relay_exe);
        assert_eq!(
            program.args,
            vec![OsString::from(r"Z:\game\WorldOfWarships.exe"), OsString::from(r"Z:\replays\test.wowsreplay")]
        );
        assert_eq!(program.env, vec![relay_env, (OsString::from(wgc_ipc::GAME_DIR_ENV), OsString::from(r"Z:\game"))]);
        assert_eq!(program.shared_dirs, vec![PathBuf::from("/replays")]);
    }

    #[test]
    fn a_replay_relay_answers_signed_out() {
        let responder = ReplayResponder { realm: wgc_auth::AccountRealm::Eu, language: GameLanguage::new("en") };
        let runtime = tokio::runtime::Builder::new_current_thread().build().expect("runtime");

        assert_eq!(wgc_ipc::IpcResponder::client_realm(&responder), wgc_auth::AccountRealm::Eu);
        assert!(wgc_ipc::IpcResponder::login_info(&responder).is_none());
        assert_eq!(wgc_ipc::IpcResponder::game_language(&responder).as_str(), "en");
        assert!(matches!(
            runtime.block_on(wgc_ipc::IpcResponder::query_token1(&responder)),
            Err(wgc_ipc::Token1Failure::NoUser)
        ));
        assert!(runtime.block_on(wgc_ipc::IpcResponder::load_token2(&responder)).is_none());
    }
}

//! The game session the launcher started: Play for an account, or a replay, and its lifetime.

use std::fmt;
use std::path::Path;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::RwLock;
use std::sync::RwLockReadGuard;

use wgc_launch::GameHandle;
use wgc_launch::InstallFiles;
use wgc_launch::RuntimeDirs;
use wows_game_settings::PrefsDocument;
use wows_game_settings::PrefsPath;

use crate::accounts::AccountSession;
use crate::error::LaunchDeltaError;
use crate::error::LaunchFailure;
use crate::error::NativeReplayError;
use crate::error::PlayError;
use crate::error::ReplayLaunchError;
use crate::launcher::Event;
use crate::launcher::EventSender;
use crate::launcher::Launcher;
use crate::launcher::LauncherEnv;
use crate::play::LaunchPlan;
use crate::play::Program;
use crate::play::SignIn;
use crate::settings::AccountKey;
use crate::settings::LauncherSettings;
use crate::settings::SavedAccount;
use crate::steam::PlayRoute;

/// A game build number: the `bin/<build>` directory of an install, and the build a replay was
/// recorded with.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct GameBuild(u32);

impl GameBuild {
    pub fn new(build: u32) -> GameBuild {
        GameBuild(build)
    }

    pub fn get(self) -> u32 {
        self.0
    }

    pub(crate) fn client_exe(self, game_root: &Path) -> PathBuf {
        game_root.join("bin").join(self.to_string()).join("bin64").join("WorldOfWarships64.exe")
    }
}

impl fmt::Display for GameBuild {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// The game the launcher started, if any. One client runs at a time: the runner holds a global
/// mutex while the game runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GameState {
    Idle,
    /// Spawned; the client has not signed in yet. `account` is `None` for a replay.
    Starting {
        account: Option<AccountKey>,
        install: PathBuf,
    },
    /// Signed in and in port, or playing a replay.
    Running {
        account: Option<AccountKey>,
        install: PathBuf,
    },
}

impl GameState {
    pub fn is_idle(&self) -> bool {
        matches!(self, GameState::Idle)
    }

    /// The install the game runs from, unless idle.
    pub fn install(&self) -> Option<&Path> {
        match self {
            GameState::Idle => None,
            GameState::Starting { install, .. } | GameState::Running { install, .. } => Some(install),
        }
    }

    pub fn account(&self) -> Option<AccountKey> {
        match self {
            GameState::Idle => None,
            GameState::Starting { account, .. } | GameState::Running { account, .. } => *account,
        }
    }
}

/// Whether the launcher's game is stopped, shared with work off the UI thread. Starting the game
/// takes it for writing; a game settings save holds it for reading, so Play cannot start the game
/// in the middle of a save.
#[derive(Debug, Clone)]
pub struct GameGate(Arc<RwLock<GameActivityState>>);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GameActivityState {
    Stopped,
    Active,
}

impl GameGate {
    pub(crate) fn new() -> GameGate {
        GameGate(Arc::new(RwLock::new(GameActivityState::Stopped)))
    }

    /// Marks the game active, unless a save holds the gate. Returns whether it did.
    pub(crate) fn try_activate(&self) -> bool {
        let Ok(mut state) = self.0.try_write() else {
            return false;
        };
        *state = GameActivityState::Active;

        true
    }

    /// Marks the game active once any save holding the gate finishes. Blocks meanwhile.
    fn activate(&self) {
        let mut state = self.0.write().unwrap_or_else(std::sync::PoisonError::into_inner);
        *state = GameActivityState::Active;
    }

    fn stop(&self) {
        // A poisoned lock still holds the state; the panic that poisoned it is reported where it
        // happened.
        let mut state = self.0.write().unwrap_or_else(std::sync::PoisonError::into_inner);
        *state = GameActivityState::Stopped;
    }
}

/// Keeps the game from starting while it lives.
#[derive(Debug)]
pub struct GameHold<'gate>(
    #[allow(dead_code, reason = "held for its lock, never read")] RwLockReadGuard<'gate, GameActivityState>,
);

impl wows_game_settings::GameActivity for GameGate {
    type Hold<'state> = GameHold<'state>;

    fn hold_stopped(&self) -> Option<Self::Hold<'_>> {
        let state = self.0.read().unwrap_or_else(std::sync::PoisonError::into_inner);
        (*state == GameActivityState::Stopped).then_some(GameHold(state))
    }
}

/// How the last game session ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameExit {
    pub install: PathBuf,
    /// `None` when the process could not be waited on.
    pub status: Option<std::process::ExitStatus>,
}

/// Names one launch, so an exit reported for an older session is ignored.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct LaunchId(u64);

#[cfg(all(debug_assertions, target_os = "linux", target_arch = "x86_64"))]
impl LaunchId {
    pub(crate) fn number(self) -> u64 {
        self.0
    }
}

pub(crate) enum GameEvent {
    /// The launch failed before the game started.
    Failed {
        launch: LaunchId,
        failure: LaunchFailure,
    },
    /// The stub started `WorldOfWarships64.exe`.
    ClientStarted {
        launch: LaunchId,
    },
    /// The client signed in and saved its token2.
    SignedIn {
        launch: LaunchId,
    },
    /// WGNI refused the account's session when the client asked for a token1.
    SessionRejected {
        key: AccountKey,
    },
    /// A session an earlier toolkit process started is running from `install`.
    Adopted {
        launch: LaunchId,
        install: PathBuf,
    },
    /// The scan for a session an earlier toolkit process started found none to follow.
    NothingAdopted {
        launch: LaunchId,
    },
    Exited {
        launch: LaunchId,
        exit: GameExit,
    },
}

impl Launcher {
    pub fn game_state(&self) -> &GameState {
        &self.game
    }

    /// The gate a game settings save checks and holds.
    pub fn game_gate(&self) -> GameGate {
        self.gate.clone()
    }

    /// How the last game session ended, until the next one starts.
    pub fn last_exit(&self) -> Option<&GameExit> {
        self.last_exit.as_ref()
    }

    /// Why the last launch failed after Play or a replay returned, once. The app takes it
    /// after applying events to tell the user.
    pub fn take_launch_failure(&mut self) -> Option<LaunchFailure> {
        self.launch_failure.take()
    }

    /// Why the last launch failed after Play or a replay returned, until it is taken.
    pub fn launch_failure(&self) -> Option<&LaunchFailure> {
        self.launch_failure.as_ref()
    }

    /// The install `key` plays, given the app's game directory.
    pub fn play_target(
        &self,
        key: AccountKey,
        settings: &LauncherSettings,
        wows_dir: Option<&Path>,
    ) -> Option<PathBuf> {
        settings.account(key)?.install.resolve(wows_dir)
    }

    /// Starts the game for `key` from the install it plays, signed in as that account through
    /// the WGC relay. Returns once the launch is under way; a later failure is reported through
    /// [`Launcher::take_launch_failure`]. `prepare` decorates the runner command before it
    /// spawns.
    pub fn play(
        &mut self,
        key: AccountKey,
        wows_dir: Option<&Path>,
        safe_mode: bool,
        settings: &LauncherSettings,
        env: &LauncherEnv,
        prepare: impl FnOnce(&mut std::process::Command) + Send + 'static,
    ) -> Result<(), PlayError> {
        if self.adopting {
            return Err(PlayError::CheckingForGame);
        }
        if !self.game.is_idle() {
            return Err(PlayError::GameRunning);
        }
        let Some(account) = settings.account(key) else {
            return Err(PlayError::UnknownAccount { key });
        };
        let AccountSession::SignedIn { session, .. } = self.account_session(key) else {
            return Err(PlayError::NotSignedIn { key, status: self.account_status(key) });
        };
        let session = Arc::clone(session);
        // Every sign-in and restore mints the tracking id first, so a signed-in account has one.
        let Some(tracking_id) = settings.tracking_id() else {
            return Err(PlayError::NotSignedIn { key, status: self.account_status(key) });
        };
        let Some(path) = account.install.resolve(wows_dir) else {
            return Err(PlayError::NoInstall { key });
        };
        if self.download_state(&path).is_some_and(|state| state.is_active()) {
            return Err(PlayError::InstallBusy { path });
        }
        let delta = match self.play_route(&path, settings) {
            PlayRoute::Toolkit => None,
            PlayRoute::Steam => return Err(PlayError::PlaysThroughSteam { path }),
            PlayRoute::WgcLogin => Some(self.launch_delta(&path, settings, env)?),
        };
        let Some(dirs) = env.runtime_dirs.clone() else {
            return Err(PlayError::NoDataDir);
        };

        if !self.gate.try_activate() {
            return Err(PlayError::SavingGameSettings);
        }

        let launch = self.next_launch();
        self.game = GameState::Starting { account: Some(key), install: path.clone() };
        let plan = LaunchPlan {
            launch,
            runner: settings.runner.clone(),
            dirs,
            install: path,
            delta,
            args: settings.launch_args(safe_mode),
            program: Program::SignIn(SignIn {
                key,
                session,
                tracking_id,
                credentials: env.credentials.clone(),
                proxy_url: env.proxy_url.clone(),
            }),
        };
        self.spawn_launch(plan, prepare, env);

        Ok(())
    }

    /// Opens `replay` in the game through the runner and the Game Center relay, which answers
    /// signed out on the install's realm. A replay of a known `build` plays in that build's
    /// client, from an install that has it complete; a replay of an unknown build plays through
    /// the stub of the app's game directory. Needs no sign-in, but a realm from the settings or
    /// the install. A failure after this returns is reported through
    /// [`Launcher::take_launch_failure`].
    pub fn open_replay(
        &mut self,
        replay: PathBuf,
        build: Option<GameBuild>,
        wows_dir: Option<&Path>,
        settings: &LauncherSettings,
        env: &LauncherEnv,
        prepare: impl FnOnce(&mut std::process::Command) + Send + 'static,
    ) -> Result<(), ReplayLaunchError> {
        if self.adopting {
            return Err(ReplayLaunchError::CheckingForGame);
        }
        if !self.game.is_idle() {
            return Err(ReplayLaunchError::GameRunning);
        }
        let path = match build {
            Some(build) => {
                self.replay_install(build, settings, wows_dir).ok_or(ReplayLaunchError::NoInstallForBuild { build })?
            }
            None => wows_dir.map(Path::to_path_buf).ok_or(ReplayLaunchError::NoInstall)?,
        };
        let Some(dirs) = env.runtime_dirs.clone() else {
            return Err(ReplayLaunchError::NoDataDir);
        };
        let realm = configured_realm(settings, wows_dir, &path)
            .or_else(|| install_realm(&path, &dirs))
            .ok_or(ReplayLaunchError::NoRealm)?;
        let delta = match self.play_route(&path, settings) {
            PlayRoute::WgcLogin => match self.launch_delta(&path, settings, env) {
                Ok(delta) => Some(delta),
                // Replays are offline and need no sign-in, so until the layer is ready the install
                // plays them as it is. An install Steam may change still refuses.
                Err(LaunchDeltaError::WgcLayerNotReady { .. }) => None,
                Err(err) => return Err(err.into()),
            },
            PlayRoute::Toolkit | PlayRoute::Steam => None,
        };

        if !self.gate.try_activate() {
            return Err(ReplayLaunchError::SavingGameSettings);
        }

        let launch = self.next_launch();
        self.game = GameState::Running { account: None, install: path.clone() };
        let plan = LaunchPlan {
            launch,
            runner: settings.runner.clone(),
            dirs,
            install: path,
            delta,
            args: settings.launch_args(false),
            program: Program::Replay { replay, build, realm },
        };
        self.spawn_launch(plan, prepare, env);

        Ok(())
    }

    /// The first install with the complete client for `build` among the app's game directory,
    /// the accounts' installs and the discovered ones, in that order.
    pub fn replay_install(
        &self,
        build: GameBuild,
        settings: &LauncherSettings,
        wows_dir: Option<&Path>,
    ) -> Option<PathBuf> {
        let accounts = settings.accounts.iter().filter_map(|account| account.install.resolve(wows_dir));
        let discovered = self.installs().iter().map(|install| install.path.clone());
        wows_dir
            .map(Path::to_path_buf)
            .into_iter()
            .chain(accounts)
            .chain(discovered)
            .find(|path| has_build(path, build))
    }

    pub(crate) fn apply_game(&mut self, event: GameEvent, env: &LauncherEnv) {
        match event {
            GameEvent::Failed { launch, failure } => {
                if launch != self.launch {
                    return;
                }
                if let Some(install) = self.game.install().map(Path::to_path_buf) {
                    self.finish_pending_delta_clear(&install, env);
                }
                self.game = GameState::Idle;
                self.gate.stop();
                self.launch_failure = Some(failure);
            }
            GameEvent::ClientStarted { launch } | GameEvent::SignedIn { launch } => {
                if launch != self.launch {
                    return;
                }
                if let GameState::Starting { account, install } = &self.game {
                    self.game = GameState::Running { account: *account, install: install.clone() };
                }
            }
            GameEvent::SessionRejected { key } => self.expire_session(key),
            GameEvent::Adopted { launch, install } => {
                if launch != self.launch || !self.adopting {
                    return;
                }
                self.adopting = false;
                self.game = GameState::Running { account: None, install };
            }
            GameEvent::NothingAdopted { launch } => {
                if launch != self.launch || !self.adopting {
                    return;
                }
                self.adopting = false;
                self.gate.stop();
            }
            GameEvent::Exited { launch, exit } => {
                if launch != self.launch {
                    return;
                }
                self.game = GameState::Idle;
                self.gate.stop();
                let install = exit.install.clone();
                self.last_exit = Some(exit);
                self.finish_pending_delta_clear(&install, env);
                // The game may have updated itself; its catalog state is stale.
                self.catalog.remove(&install);
            }
        }
    }

    /// Looks for a game session an earlier toolkit process left running and follows it to its
    /// exit, so Play reports the game running instead of failing at launch. Play and game settings
    /// saves wait for the answer.
    pub fn start_session_adoption(&mut self, env: &LauncherEnv) {
        if !self.game.is_idle() || self.adopting {
            return;
        }

        let launch = self.next_launch();
        let sender = self.sender(env);
        // A save holding the gate now is waited for off the UI thread, before the scan.
        let closed = self.gate.try_activate();
        let gate = self.gate.clone();
        let scanning = crate::play::spawn_detached("game-session-adoption", move || {
            if !closed {
                gate.activate();
            }
            follow_adopted(launch, &sender);
        });

        match scanning {
            Ok(()) => self.adopting = true,
            Err(err) => {
                tracing::warn!("could not start looking for a running game session: {err}");
                if closed {
                    self.gate.stop();
                }
            }
        }
    }

    pub(crate) fn next_launch(&mut self) -> LaunchId {
        self.launch = LaunchId(self.launch.0 + 1);
        self.last_exit = None;
        self.launch_failure = None;

        self.launch
    }

    fn spawn_launch(
        &self,
        plan: LaunchPlan,
        prepare: impl FnOnce(&mut std::process::Command) + Send + 'static,
        env: &LauncherEnv,
    ) {
        let sender = self.sender(env);
        env.runtime.spawn(crate::play::run(plan, Box::new(prepare), sender));
    }
}

/// Opens `replay` in the game installed at `wows_dir` by starting its executable directly,
/// for when the launcher is off. Replay playback is offline and never gated. `prepare`
/// decorates the command before it spawns.
pub fn open_replay_natively(
    wows_dir: &Path,
    replay: &Path,
    prepare: impl FnOnce(&mut std::process::Command),
) -> Result<(), NativeReplayError> {
    let exe = wows_dir.join("WorldOfWarships.exe");
    if !exe.is_file() {
        return Err(NativeReplayError::ExeMissing { path: exe });
    }

    let mut command = std::process::Command::new(&exe);
    command.arg(replay).current_dir(wows_dir);
    prepare(&mut command);
    command.spawn().map_err(|source| NativeReplayError::Spawn { path: exe, source })?;

    Ok(())
}

/// Reports a running session left by an earlier toolkit process as `launch`, then its exit, or
/// that there is none to follow.
fn follow_adopted(launch: LaunchId, sender: &EventSender) {
    let Some((handle, install)) = adoptable_session() else {
        sender.send(Event::Game(GameEvent::NothingAdopted { launch }));
        return;
    };

    sender.send(Event::Game(GameEvent::Adopted { launch, install: install.clone() }));
    handle.wait_exit();
    sender.send(Event::Game(GameEvent::Exited { launch, exit: GameExit { install, status: None } }));
}

fn adoptable_session() -> Option<(GameHandle, PathBuf)> {
    let handle = match GameHandle::find_running() {
        Ok(handle) => handle?,
        Err(err) => {
            tracing::warn!("could not look for a running game session: {err}");
            return None;
        }
    };
    // Game sessions name their install. Prefix setup does not, and is left to the session lock,
    // which refuses a launch while it runs.
    let Some(install) = handle.install().map(Path::to_path_buf) else {
        tracing::warn!("game session {} names no install; not following it", handle.session().as_str());
        return None;
    };

    Some((handle, install))
}

/// Whether the install at `path` has the client for `build`. A `bin/<build>` left by an
/// interrupted update may lack it.
fn has_build(path: &Path, build: GameBuild) -> bool {
    build.client_exe(path).is_file()
}

/// The realm of an account playing `install`, the default one first, else the realm of the
/// account signed in last.
fn configured_realm(
    settings: &LauncherSettings,
    wows_dir: Option<&Path>,
    install: &Path,
) -> Option<wgc_auth::AccountRealm> {
    let plays_install = |account: &&SavedAccount| account.install.resolve(wows_dir).as_deref() == Some(install);
    let default = settings.default_account().filter(plays_install);
    let playing = settings.accounts.iter().find(plays_install);

    default.or(playing).map(|account| account.key.realm).or(settings.sign_in_realm)
}

/// The realm of the server the game last signed in to from `install`, as its `preferences.xml`
/// keeps it. `None` when the game never signed in there or the file cannot be read.
fn install_realm(install: &Path, dirs: &RuntimeDirs) -> Option<wgc_auth::AccountRealm> {
    let files = match InstallFiles::existing(install, dirs) {
        Ok(files) => files,
        Err(err) => {
            tracing::warn!("could not find the files of {}: {err}", install.display());
            return None;
        }
    };

    let read =
        files.resolve_read(Path::new("preferences.xml")).and_then(|path| path.map(std::fs::read_to_string).transpose());
    let preferences = match read {
        Ok(Some(text)) => text,
        Ok(None) => return None,
        Err(err) => {
            tracing::warn!("could not read preferences.xml of {}: {err}", install.display());
            return None;
        }
    };

    active_server_realm(preferences)
}

/// The realm of `net_credentials/active_server` in `preferences.xml`. The game stores the alias
/// of the server's host there; its `scripts_config.xml` gives each alias a realm.
fn active_server_realm(preferences: String) -> Option<wgc_auth::AccountRealm> {
    const ACTIVE_SERVER: PrefsPath = PrefsPath::new("scriptsPreferences/net_credentials/active_server");

    let document = match PrefsDocument::parse(preferences) {
        Ok(document) => document,
        Err(err) => {
            tracing::warn!("could not parse preferences.xml: {err}");
            return None;
        }
    };

    match document.value(&ACTIVE_SERVER)? {
        "WOWS EU" => Some(wgc_auth::AccountRealm::Eu),
        "WOWS NA" => Some(wgc_auth::AccountRealm::Na),
        "WOWS ASIA" => Some(wgc_auth::AccountRealm::Asia),
        server => {
            tracing::warn!("preferences.xml names server {server:?}, which has no known realm");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use wows_game_settings::GameActivity;

    use super::*;
    use crate::launcher::test_env;
    use crate::settings::InstallChoice;

    const INSTALL: &str = "/games/World_of_Warships";

    fn key() -> AccountKey {
        AccountKey { realm: wgc_auth::AccountRealm::Eu, account_id: wgc_auth::AccountId::new(697_769_785) }
    }

    fn account(realm: wgc_auth::AccountRealm, account_id: u64, install: InstallChoice) -> SavedAccount {
        SavedAccount {
            key: AccountKey { realm, account_id: wgc_auth::AccountId::new(account_id) },
            nickname: wgc_auth::Nickname::new("captain"),
            install,
        }
    }

    fn preferences(server: &str) -> String {
        format!(
            "<preferences.xml>\n\t<scriptsPreferences>\n\t\t<net_credentials>\n\t\t\t<active_server>\t{server}\t</active_server>\n\t\t</net_credentials>\n\t</scriptsPreferences>\n</preferences.xml>\n"
        )
    }

    #[test]
    fn an_adopted_session_blocks_play_until_it_exits() {
        let runtime = tokio::runtime::Builder::new_current_thread().build().unwrap();
        let env = test_env(&runtime);
        let settings = LauncherSettings::default();
        let install = PathBuf::from("/games/World_of_Warships");
        let (mut launcher, _events) = Launcher::new();
        launcher.start_session_adoption(&env);
        let launch = launcher.launch;

        launcher.apply_game(GameEvent::Adopted { launch, install: install.clone() }, &env);
        assert_eq!(launcher.game_state(), &GameState::Running { account: None, install: install.clone() });
        assert!(launcher.game_gate().hold_stopped().is_none());
        let played = launcher.play(key(), None, false, &settings, &env, |_| {});
        assert!(matches!(played, Err(PlayError::GameRunning)));

        launcher.apply_game(GameEvent::Exited { launch, exit: GameExit { install, status: None } }, &env);
        assert!(launcher.game_state().is_idle());
        assert!(launcher.game_gate().hold_stopped().is_some());
    }

    #[test]
    fn play_and_saves_wait_for_the_running_session_scan() {
        let runtime = tokio::runtime::Builder::new_current_thread().build().unwrap();
        let env = test_env(&runtime);
        let settings = LauncherSettings::default();
        let (mut launcher, _events) = Launcher::new();

        launcher.start_session_adoption(&env);
        let launch = launcher.launch;
        assert!(launcher.game_gate().hold_stopped().is_none());
        let played = launcher.play(key(), None, false, &settings, &env, |_| {});
        assert!(matches!(played, Err(PlayError::CheckingForGame)));

        launcher.apply_game(GameEvent::NothingAdopted { launch }, &env);
        assert!(launcher.game_state().is_idle());
        assert!(launcher.game_gate().hold_stopped().is_some());
        let played = launcher.play(key(), None, false, &settings, &env, |_| {});
        assert!(matches!(played, Err(PlayError::UnknownAccount { .. })));
    }

    #[test]
    fn a_replay_takes_the_realm_of_the_default_account_playing_its_install() {
        let install = Path::new(INSTALL);
        let na = account(wgc_auth::AccountRealm::Na, 1, InstallChoice::Path(install.to_path_buf()));
        let eu = account(wgc_auth::AccountRealm::Eu, 2, InstallChoice::Toolkit);
        let settings = LauncherSettings {
            default_account: Some(eu.key),
            sign_in_realm: Some(wgc_auth::AccountRealm::Asia),
            accounts: vec![na, eu],
            ..LauncherSettings::default()
        };

        assert_eq!(configured_realm(&settings, Some(install), install), Some(wgc_auth::AccountRealm::Eu));
    }

    #[test]
    fn a_replay_falls_back_to_another_account_playing_its_install_then_the_last_sign_in() {
        let install = Path::new(INSTALL);
        let elsewhere = account(wgc_auth::AccountRealm::Asia, 1, InstallChoice::Path(PathBuf::from("/games/other")));
        let na = account(wgc_auth::AccountRealm::Na, 2, InstallChoice::Path(install.to_path_buf()));
        let mut settings = LauncherSettings {
            default_account: Some(elsewhere.key),
            sign_in_realm: Some(wgc_auth::AccountRealm::Eu),
            accounts: vec![elsewhere, na],
            ..LauncherSettings::default()
        };

        assert_eq!(configured_realm(&settings, None, install), Some(wgc_auth::AccountRealm::Na));
        settings.accounts.truncate(1);
        assert_eq!(configured_realm(&settings, None, install), Some(wgc_auth::AccountRealm::Eu));
        settings.sign_in_realm = None;
        assert_eq!(configured_realm(&settings, None, install), None);
    }

    #[test]
    fn the_install_realm_is_the_last_server_the_game_signed_in_to() {
        assert_eq!(active_server_realm(preferences("WOWS EU")), Some(wgc_auth::AccountRealm::Eu));
        assert_eq!(active_server_realm(preferences("WOWS NA")), Some(wgc_auth::AccountRealm::Na));
        assert_eq!(active_server_realm(preferences("WOWS ASIA")), Some(wgc_auth::AccountRealm::Asia));
        assert_eq!(active_server_realm(preferences("WOWS RU")), None);
        assert_eq!(
            active_server_realm("<preferences.xml>\n\t<scriptsPreferences/>\n</preferences.xml>\n".to_owned()),
            None
        );
    }

    #[test]
    fn a_replay_without_a_known_realm_is_refused() {
        let runtime = tokio::runtime::Builder::new_current_thread().build().unwrap();
        let tmp = tempfile::tempdir().unwrap();
        let install = tmp.path().join("World_of_Warships");
        std::fs::create_dir_all(&install).unwrap();
        let dirs = RuntimeDirs::new(&tmp.path().join("app"));
        let env = LauncherEnv { runtime_dirs: Some(dirs.clone()), ..test_env(&runtime) };
        let (mut launcher, _events) = Launcher::new();

        let replay = PathBuf::from("/replays/test.wowsreplay");
        let opened = launcher.open_replay(replay, None, Some(&install), &LauncherSettings::default(), &env, |_| {});

        assert!(matches!(opened, Err(ReplayLaunchError::NoRealm)));
        assert!(launcher.game_state().is_idle());
        std::fs::write(install.join("preferences.xml"), preferences("WOWS NA")).unwrap();
        assert_eq!(install_realm(&install, &dirs), Some(wgc_auth::AccountRealm::Na));
    }

    #[test]
    fn a_build_without_its_client_has_no_install() {
        let tmp = tempfile::tempdir().unwrap();
        let build = GameBuild::new(13_533_378);
        let bin64 = tmp.path().join("bin").join(build.to_string()).join("bin64");
        std::fs::create_dir_all(&bin64).unwrap();

        assert!(!has_build(tmp.path(), build));
        std::fs::write(bin64.join("WorldOfWarships64.exe"), "").unwrap();
        assert!(has_build(tmp.path(), build));
    }
}

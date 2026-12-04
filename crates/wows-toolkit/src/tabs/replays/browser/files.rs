//! What a replay row's menu does with the files themselves. Public for the other lists of
//! replays, such as the search results.

use std::path::PathBuf;

use landaire_ui::Toasts;
use wows_toolkit_services::paths::without_verbatim_prefix;
use wt_translations::t;

#[cfg(target_os = "linux")]
use crate::launcher::LauncherState;
use crate::shell::Shell;
use crate::tabs::replays::browser::controls;
use crate::tabs::replays::browser::view::confirm;

/// Why a replay cannot be opened in the game.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InGameBlock {
    /// No game install is known to play it.
    NoInstall,
    /// The launcher's game is starting or running.
    GameRunning,
}

impl InGameBlock {
    pub fn reason(self) -> String {
        let reason = match self {
            Self::NoInstall => t!("ui-messages-wows_dir_not_set"),
            Self::GameRunning => t!("ui-replay-open_in_game-game_running"),
        };

        reason.into_owned()
    }
}

/// Puts the paths on the clipboard as text, one per line.
pub fn copy_paths(shell: Shell, paths: &[PathBuf]) {
    let text = paths
        .iter()
        .map(|path| without_verbatim_prefix(path).to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("\n");
    shell.copy_text(text);
}

/// Puts the replay files themselves on the clipboard, so they paste into a file manager or an
/// upload dialog rather than as their paths.
///
/// zgui's clipboard writes text only, so this goes through `arboard`.
pub fn copy_replay_files(toasts: Toasts, paths: &[PathBuf]) {
    let outcome = arboard::Clipboard::new().and_then(|mut clipboard| clipboard.set().file_list(paths));
    match outcome {
        Ok(()) => {
            toasts.ok(t!("ui-replay-context-copy_replays", count = paths.len()).into_owned());
        }
        Err(err) => {
            tracing::warn!("the replay files could not be copied: {err}");
            toasts.failed(err.to_string());
        }
    }
}

/// What stops a replay from being opened in the game, subscribing to the settings and the
/// launcher. `None` when it can be asked for; the launcher may still refuse once it reads the
/// replay's build.
pub fn in_game_block(shell: Shell) -> Option<InGameBlock> {
    let has_wows_dir = shell.services().settings.read(|settings| wows_dir(&settings.wows_dir)).flatten().is_some();

    #[cfg(target_os = "linux")]
    {
        let (enabled, blocked) = shell.launcher.with(|state| (state.is_enabled(), launcher_block(state, has_wows_dir)));
        if enabled || blocked == Some(InGameBlock::GameRunning) {
            return blocked;
        }
    }

    (!has_wows_dir).then_some(InGameBlock::NoInstall)
}

/// Asks before playing `replay` in the game.
pub fn ask_to_open_in_game(shell: Shell, replay: PathBuf) {
    confirm(
        shell,
        t!("ui-replay-context-open_in_game").into_owned(),
        t!("confirm-open_in_game").into_owned(),
        move || open_replay_in_game(shell, replay.clone()),
    );
}

/// Asks the game to play `replay`, saying so when it cannot be started, and shows the replay
/// controls once it was. With the launcher enabled it picks the install with the replay's build
/// and runs it through the launcher's runner; otherwise the game in the app's game directory is
/// started directly.
fn open_replay_in_game(shell: Shell, replay: PathBuf) {
    let show_controls = move || controls::show(shell);

    #[cfg(target_os = "linux")]
    if shell.launcher.with_untracked(LauncherState::is_enabled) {
        crate::launcher::replay::open(shell, shell.launcher, replay, show_controls);
        return;
    }

    let toasts = shell.toasts();
    let Some(wows_dir) = shell.services().settings.read_untracked(|settings| wows_dir(&settings.wows_dir)).flatten()
    else {
        toasts.failed(InGameBlock::NoInstall.reason());
        return;
    };

    let opened = wows_toolkit_launcher::open_replay_natively(&wows_dir, &replay, |command| {
        wows_toolkit_services::child_process::prepare(command);
    });
    match opened {
        Ok(()) => show_controls(),
        Err(err) => {
            tracing::warn!("the game in {} could not be launched: {err}", wows_dir.display());
            toasts.failed(err.to_string());
        }
    }
}

/// The app's game directory as the settings store it. Empty is no directory.
fn wows_dir(stored: &str) -> Option<PathBuf> {
    (!stored.is_empty()).then(|| PathBuf::from(stored))
}

/// Why the launcher cannot take a replay now: its game is busy, or it knows of no install.
#[cfg(target_os = "linux")]
fn launcher_block(state: &LauncherState, has_wows_dir: bool) -> Option<InGameBlock> {
    if !state.launcher.game_state().is_idle() {
        return Some(InGameBlock::GameRunning);
    }

    let mut accounts = state.settings.iter().flat_map(|settings| settings.accounts.iter());
    let has_install = has_wows_dir
        || !state.launcher.installs().is_empty()
        || accounts.any(|account| account.install.resolve(None).is_some());

    (!has_install).then_some(InGameBlock::NoInstall)
}

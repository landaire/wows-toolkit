//! What happens once the window is open: the settings read, and everything that waits on it.

use std::path::PathBuf;
use std::time::Duration;

use sqlx::sqlite::SqlitePool;
use wows_toolkit_config::index::rows::IndexError;
use wows_toolkit_replay_data::force_reindex::version_said;
use wows_toolkit_replay_data::heap_profile;
use wows_toolkit_replay_data::replay_folder::ReplayFolder;
use wows_toolkit_replay_data::replay_index::has_stale_records_in;
use wows_toolkit_replay_data::replay_index::has_unindexed_replays;
use wows_toolkit_services::constants::Checked;
use wows_toolkit_services::settings::StartupSettings;
use wows_toolkit_viewmodel::bug_report::ConstantsFetchStatus;
use wows_toolkit_viewmodel::bug_report::record_constants_fetch;
use wows_toolkit_viewmodel::first_run::adopt_found_install;
use wows_toolkit_viewmodel::first_run::adopt_system_locale;
use wows_toolkit_viewmodel::settings::keys;
use wt_translations::t;
use zgui::reactive::RenderEffect;
use zgui::reactive::RwSignal;
use zgui::reactive::StoredValue;
use zgui::reactive::on_cleanup_local;
use zgui::reactive::prelude::Set;
use zgui::reactive::prelude::SetValue;
use zgui::reactive::prelude::Track;
use zgui::reactive::prelude::Update;
use zgui::reactive::prelude::UpdateValue;
use zgui::reactive::prelude::WithValue;
use zgui::task::spawn_detached;
use zgui::task::spawn_local;

use crate::http::USER_AGENT;
use crate::i18n::LanguageCode;
use crate::long_job::long_job;
use crate::long_job::short_job;
use crate::services::GameDataRequest;
use crate::services::GameDataState;
use crate::services::Services;
use crate::services::TokioError;
use crate::services::constants::Provenance;
use crate::services::constants::Wanted;
use crate::shell::ReplayRequest;
use crate::shell::Shell;
use crate::shell::crash;
use crate::shell::first_run;
use crate::shell::replay_index::BuildStart;
use crate::shell::settings::Setting;
use crate::shell::update;
use crate::tabs::replays::arrivals::AutoExport;

/// The message key a game directory that holds no install stays up under until it is fixed.
pub const STUCK_WOWS_DIR: &str = "wows-dir";

/// Reads the settings, and applies them when they land. Called once, from the shell's body.
pub fn begin(services: Services, shell: Shell) {
    announce_game_data(services, shell);
    maintain_game_data_cache(services);
    check_published_constants(services, shell);
    catch_up_index(services, shell);

    let system_locale = sys_locale::get_locale();
    let fallback_locale = system_locale.clone();
    let loaded = services.on_tokio(async move {
        let pool = wows_toolkit_config::open_db().await?;
        // First, so settings carried over from `app.ron` are what the steps below see as saved.
        if let Some(storage_dir) = wows_toolkit_config::storage_dir()
            && let Err(err) = wows_toolkit_services::app_ron::migrate(&pool, &storage_dir).await
        {
            tracing::error!("the settings in app.ron were not migrated: {err}");
        }
        // Before the settings are read, so the language question offers what was saved and the
        // game data loads from the install found.
        if let Err(err) = adopt_system_locale(&pool, system_locale.as_deref()).await {
            tracing::warn!("the machine's language was not saved: {err}");
        }
        let found = async { tokio::task::spawn_blocking(find_install).await.ok().flatten() };
        if let Err(err) = adopt_found_install(&pool, found).await {
            tracing::warn!("the install found was not saved: {err}");
        }
        let settings = StartupSettings::load(&pool).await;
        // The pool comes back so settings edits have somewhere to go.
        Ok::<_, sqlx::Error>((settings, pool))
    });

    spawn_local(async move {
        let loaded = loaded.await;
        heap_profile::mark("startup_settings.loaded");

        match loaded {
            Ok(Ok((settings, pool))) => apply(services, shell, settings, pool),
            Ok(Err(err)) => {
                tracing::error!("failed to load settings from the config DB: {err:#}");
                run_on_defaults(services, err.to_string(), fallback_locale, find_install);
            }
            // The database was never tried. The install found is not adopted either, which keeps
            // a shell opened without a runtime, as the tests open it, off the machine's install.
            Err(err @ TokioError::NoRuntime) => {
                tracing::error!("settings-load task did not run: {err}");
                services.settings.fail(err.to_string());
            }
            Err(err) => {
                tracing::error!("settings-load task did not complete: {err}");
                run_on_defaults(services, err.to_string(), fallback_locale, find_install);
            }
        }
    });
}

/// Runs on the defaults when the settings could not be read: the install
/// `find` finds still loads. The defaults already applied to the shell stay, and the drawer
/// reports the failure instead of loading forever.
fn run_on_defaults<F>(services: Services, reason: String, system_locale: Option<String>, find: F)
where
    F: FnOnce() -> Option<PathBuf> + Send + 'static,
{
    services.settings.fail(reason);

    let locale = system_locale.as_deref().and_then(wt_translations::system_locale_to_wows).map(LanguageCode::new);
    spawn_detached(async move {
        // A search that panicked found no install.
        let wows_dir = short_job(find)
            .await
            .inspect_err(|err| tracing::warn!(%err, "the game install was not searched for"))
            .ok()
            .flatten();
        // An empty cache directory is the default location, and auto-dump is off by default.
        services.game_data.adopt(GameDataRequest { wows_dir, cache_dir: String::new(), locale, auto_dump: false });
    });
}

/// What the game data needs from `settings`.
pub fn game_data_request(settings: &StartupSettings) -> GameDataRequest {
    GameDataRequest {
        wows_dir: (!settings.wows_dir.is_empty()).then(|| PathBuf::from(&settings.wows_dir)),
        cache_dir: settings.game_data_cache_dir.clone(),
        locale: settings.locale.clone().map(LanguageCode::new),
        auto_dump: settings.auto_dump_game_data,
    }
}

/// Whether `wows_dir` could hold an install: set, and with the `bin` directory every install has.
pub fn is_wows_dir_invalid(wows_dir: &str) -> bool {
    !wows_dir.is_empty() && !std::path::Path::new(wows_dir).join("bin").is_dir()
}

/// The first install the launcher's discovery or the installer's default path holds.
fn find_install() -> Option<PathBuf> {
    let standard = PathBuf::from(r"C:\Games\World_of_Warships");

    wgc_install::discover_all(None, &[standard])
        .into_iter()
        .map(|install| install.path)
        .find(|path| path.join("bin").is_dir())
}

/// Applies the settings read at startup.
pub fn apply(services: Services, shell: Shell, settings: StartupSettings, pool: SqlitePool) {
    shell.appearance.zoom.set(settings.zoom);
    shell.appearance.theme.set(settings.theme);
    let debug_mode_chosen = shell.take_debug_mode_before_load();
    shell.debug_mode.set(debug_mode_chosen.unwrap_or(settings.debug_mode));
    if let Some(code) = settings.locale.clone() {
        services.locale.choose(LanguageCode::new(code));
    }

    check_wows_dir(shell, settings.wows_dir.clone());
    services.game_data.adopt(game_data_request(&settings));

    let check_for_updates = settings.check_for_updates;
    let answered = first_run::Answered::of(&settings);
    services.settings.adopt(settings, pool);
    services.session.read_saved();
    services.annotations.read_saved();
    if let Some(on) = debug_mode_chosen {
        shell.save_debug_mode(on);
    }

    // Before anything else the app does with the settings: what may be shared is the reader's to
    // answer.
    first_run::ask(services, shell, answered);
    crash::report_last_crash(shell);
    if check_for_updates {
        update::check_unasked(services, shell);
    }
    shell.restart_twitch_poll();
    shell.start_mcp_at_launch();
    shell.start_local_api_at_launch();
}

/// Marks the game directory read at startup when it holds no install, off the UI thread: the
/// directory may be on a share that is slow to answer.
pub(crate) fn check_wows_dir(shell: Shell, wows_dir: String) {
    let check = shell.settings_drawer.begin_wows_dir_check();
    // Detached: started once the settings land, outside any component. The check generation
    // drops the answer once the shell is gone or a directory has been looked at since.
    spawn_detached(async move {
        let invalid = short_job(move || is_wows_dir_invalid(&wows_dir)).await;
        if shell.settings_drawer.is_latest_wows_dir_check(check) != Some(true) {
            return;
        }
        // Not said to be invalid when it could not be looked at.
        let invalid = match invalid {
            Ok(invalid) => invalid,
            Err(err) => {
                tracing::warn!(%err, "the game directory was not checked");
                return;
            }
        };

        shell.settings_drawer.wows_dir_invalid.set(invalid);
        if invalid {
            warn_wows_dir_invalid(shell);
        }
    });
}

/// Puts up the message that stays until the game directory is fixed or its button opens the
/// setting.
pub fn warn_wows_dir_invalid(shell: Shell) {
    let open = shell.settings_drawer;
    shell.toasts().show(
        landaire_ui::Notice::warn(t!("ui-messages-wows_dir_invalid").into_owned())
            .keyed(landaire_ui::ToastKey::new(STUCK_WOWS_DIR))
            .sticky()
            .action_keeping_open(t!("ui-settings-panel-open").into_owned(), move || {
                open.open_at(Setting::WowsDirectory);
            }),
    );
}

/// Says when the game data has loaded, or why it did not.
fn announce_game_data(services: Services, shell: Shell) {
    let announcing = RenderEffect::new(move |previous: Option<Option<bool>>| {
        let finished = match services.game_data.state() {
            GameDataState::Ready(_) => Some(true),
            GameDataState::Failed(reason) => {
                // Said once per failure, not again when something else reads the state.
                if previous != Some(Some(false)) {
                    shell.toasts().failed(reason);
                }
                Some(false)
            }
            GameDataState::NoInstall | GameDataState::Loading { .. } => None,
        };
        if finished == Some(true) && previous != Some(Some(true)) {
            shell.toasts().ok(t!("ui-messages-game_data_loaded").into_owned());
        }

        finished
    });
    on_cleanup_local(move || drop(announcing));
}

/// Tidies the game data cache once a session, as soon as a cache directory is set.
fn maintain_game_data_cache(services: Services) {
    let maintaining = RenderEffect::new(move |maintained: Option<bool>| {
        // Returns before reading the settings, so the effect stops running once it has started the
        // work.
        if maintained == Some(true) {
            return true;
        }
        let base = services
            .settings
            .read(|settings| wows_toolkit_services::game_data_cache::base(&settings.game_data_cache_dir))
            .flatten();
        let Some(base) = base else { return false };
        spawn_detached(async move {
            if let Err(err) = long_job(move || wows_toolkit_services::game_data_cache::maintain(&base)).await {
                tracing::warn!(%err, "the game data cache was not maintained");
            }
        });
        true
    });
    on_cleanup_local(move || drop(maintaining));
}

/// Once a session, as soon as the game data and the settings are in: asks whether the published
/// result mappings have moved since they were last written, and writes the newest over the
/// installed build's. A mapping a year old reads this year's results wrongly. Then brings the
/// installed build's mapping up to date, generating it from the client when nothing published
/// fits it.
fn check_published_constants(services: Services, shell: Shell) {
    let checking = RenderEffect::new(move |started: Option<bool>| {
        if started == Some(true) {
            return true;
        }
        let GameDataState::Ready(loaded) = services.game_data.state() else { return false };
        let read = services.settings.read(|settings| (settings.constants_commit.clone(), settings.proxy_url.clone()));
        let Some((known, proxy_url)) = read else { return false };

        let installed =
            Wanted { build: loaded.build(), release: loaded.version().map(|version| version_said(&version)) };
        let build = loaded.build();
        let checked = services.on_tokio(async move {
            wows_toolkit_services::constants::check_latest(USER_AGENT, &proxy_url, build, known).await
        });
        spawn_local(async move {
            let outcome = checked.await.unwrap_or_else(|err| Checked::Failed(err.to_string()));
            constants_checked(services, shell, outcome);
            // After the check, which writes the newest published mapping whatever build it is for.
            update_installed_constants(shell, installed).await;
        });
        true
    });
    on_cleanup_local(move || drop(checking));
}

/// Brings the installed build's mapping up to date, and has the open replays read again through
/// one that arrived.
async fn update_installed_constants(shell: Shell, installed: Wanted) {
    #[cfg(test)]
    if !crate::tabs::replays::testing::fetches_allowed() {
        return;
    }

    let outcomes = crate::shell::constants::update(shell, vec![installed]).await;
    let arrived = outcomes
        .iter()
        .any(|(_, outcome)| matches!(outcome.provenance(), Some(Provenance::GitHub | Provenance::Generated { .. })));
    if arrived {
        shell.request_replay(ReplayRequest::ReparseOpen);
    }
}

fn constants_checked(services: Services, shell: Shell, outcome: Checked) {
    match outcome {
        Checked::Written { build, commit } => {
            record_constants_fetch(ConstantsFetchStatus::Succeeded);
            tracing::info!(build, "constants: the newest result mapping was written");
            // Stored as a nullable string, the row's existing format.
            services.settings.edit(keys::CONSTANTS_FILE_COMMIT, |settings| {
                settings.constants_commit = Some(commit.clone());
                Some(commit)
            });
            shell.toasts().info(t!("ui-replay-constants_latest_written").into_owned());
            shell.request_replay(ReplayRequest::ReparseOpen);
        }
        Checked::UpToDate => record_constants_fetch(ConstantsFetchStatus::Succeeded),
        Checked::Failed(reason) => {
            record_constants_fetch(ConstantsFetchStatus::Failed(reason.clone()));
            // A notice rather than a failure: the cached mappings still read.
            tracing::warn!(%reason, "constants: the published mappings could not be checked");
            shell.toasts().warn(t!("ui-replay-constants_check_failed", reason = reason).into_owned());
        }
    }
}

/// How long the catch-up waits after a check that failed before it checks again.
const CATCH_UP_RETRY: Duration = Duration::from_secs(60);

/// Where the catch-up stands, for the game directory it names.
#[derive(Clone, Debug, PartialEq, Eq)]
enum CatchUp {
    Unchecked,
    Checking(String),
    /// Nothing was missing, or the pass that adds it started.
    Done(String),
}

/// Once for each game directory set, as soon as the game data is in: indexes the install's
/// replays the index does not hold, the battles played while the app was closed, and those whose
/// rows an older parse wrote, so an update's fixes reach rows already indexed. The battles read
/// are exported when the reader asked for every battle to be.
///
/// A directory counts as caught up only once nothing is missing or its pass has started. A check
/// that failed is made again after a while, and one another pass refused once that pass ends.
fn catch_up_index(services: Services, shell: Shell) {
    let state = StoredValue::new_local(CatchUp::Unchecked);
    let attempts = RwSignal::new_local(0u32);
    let checking = RenderEffect::new(move |_| {
        attempts.track();
        if services.game_data.cache().is_none() {
            return;
        }
        let Some(wows_dir) = services.settings.read(|settings| settings.wows_dir.clone()) else { return };
        // A pass running now would refuse the catch-up; this runs again when it ends.
        if shell.replay_index.is_busy() {
            return;
        }
        let settled = state.with_value(|state| match state {
            CatchUp::Checking(dir) | CatchUp::Done(dir) => *dir == wows_dir,
            CatchUp::Unchecked => false,
        });
        if settled {
            return;
        }
        let (Some(pool), Some(runtime)) = (services.settings.pool(), services.runtime()) else { return };
        if wows_dir.is_empty() {
            state.set_value(CatchUp::Done(wows_dir));
            return;
        }

        state.set_value(CatchUp::Checking(wows_dir.clone()));
        let install = PathBuf::from(&wows_dir);
        spawn_local(async move {
            let checked = long_job(move || {
                let folder = ReplayFolder::from_app_install(&install);
                let rateable_mc = crate::shell::replay_index::cached_rateable_mc();
                let stale = runtime.block_on(has_stale_records_in(&pool, &folder.content_dirs(), rateable_mc))?;

                Ok::<_, IndexError>(stale || has_unindexed_replays(&runtime, &pool, &folder, rateable_mc)?)
            })
            .flattened()
            .await;
            let failed = checked.is_err();
            let done = match checked {
                Ok(true) => {
                    let export =
                        services.settings.read_untracked(|settings| AutoExport::from_settings(&settings.replay));
                    shell.catch_up_replay_index(export.flatten()) == BuildStart::Started
                }
                Ok(false) => true,
                Err(err) => {
                    tracing::warn!(%err, "replay index could not be checked against the install");
                    false
                }
            };
            // A directory set meanwhile is the newer check's to settle.
            let checking = CatchUp::Checking(wows_dir.clone());
            let _ = state.try_update_value(|state| {
                if *state == checking {
                    *state = if done { CatchUp::Done(wows_dir) } else { CatchUp::Unchecked };
                }
            });
            if failed && services.on_tokio(async { tokio::time::sleep(CATCH_UP_RETRY).await }).await.is_ok() {
                let _ = attempts.try_update(|attempts| *attempts = attempts.wrapping_add(1));
            }
        });
    });
    on_cleanup_local(move || drop(checking));
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use wows_toolkit_services::settings::StartupSettings;
    use wows_toolkit_viewmodel::settings::keys;
    use zgui::reactive::prelude::GetUntracked;
    use zgui::vocab::Modifiers;

    use crate::interaction_tests::open_bare_shell;
    use crate::interaction_tests::shell;
    use crate::services::GameDataState;
    use crate::services::SettingsState;
    use crate::services::saved_for_test;

    fn debug_mode_saves() -> Vec<String> {
        saved_for_test().into_iter().filter(|(key, _)| *key == keys::DEBUG_MODE).map(|(_, json)| json).collect()
    }

    /// The bare shell has no runtime, so the read is done here and the save is asked for but never
    /// written to the database the tests share.
    #[test]
    fn the_debug_shortcut_pressed_while_the_settings_load_is_saved_once_they_do() {
        let mut window = open_bare_shell();
        let earlier = debug_mode_saves().len();
        window.press_character('d', Modifiers::PRIMARY | Modifiers::SHIFT);
        window.advance(Duration::from_millis(400));
        assert!(shell().debug_mode.get_untracked(), "the shortcut turns debug mode on");
        assert_eq!(debug_mode_saves().len(), earlier, "nothing is saved before the settings load");

        let runtime = wows_toolkit_services::runtime::build().expect("a tokio runtime starts");
        let (mut settings, pool) = runtime.block_on(async {
            let pool = wows_toolkit_config::open_db().await.expect("the settings database opens");
            (StartupSettings::load(&pool).await, pool)
        });
        settings.debug_mode = false;
        super::apply(shell().services(), shell(), settings, pool);
        window.advance(Duration::from_millis(400));

        assert!(shell().debug_mode.get_untracked(), "the loaded settings do not undo the shortcut");
        assert_eq!(debug_mode_saves()[earlier..], ["true"], "the choice is saved over the loaded value");
        assert_eq!(shell().services().settings.read_untracked(|settings| settings.debug_mode), Some(true));
    }

    /// Settings that could not be read leave the drawer saying so, and the game data still loads
    /// from the install found.
    #[test]
    fn unreadable_settings_still_load_the_install_found() {
        let mut window = open_bare_shell();
        let services = shell().services();
        let install = tempfile::tempdir().expect("a temp directory");
        std::fs::create_dir(install.path().join("bin")).expect("the install has a bin directory");
        let found = install.path().to_path_buf();

        super::run_on_defaults(services, "the database is locked".to_owned(), Some("de-DE".to_owned()), move || {
            Some(found)
        });
        // The install is looked for on another thread.
        crate::interaction_tests::settle_in_real_time(&mut window);

        let failed = services.settings.with_state(|state| matches!(state, SettingsState::Failed(_)));
        assert!(failed, "the drawer reports the failure");
        let state = services.game_data.state_untracked();
        assert!(!matches!(state, GameDataState::NoInstall), "the install found is loaded rather than none");
    }

    /// The zoom shortcuts step from the default zoom when the settings could not be read.
    #[test]
    fn the_zoom_shortcuts_work_when_the_settings_could_not_be_read() {
        let mut window = open_bare_shell();
        let services = shell().services();
        services.settings.fail("the database is locked".to_owned());
        let before = shell().appearance.zoom.get_untracked().get();

        window.press_character('=', Modifiers::PRIMARY);
        window.advance(Duration::from_millis(400));

        assert!(shell().appearance.zoom.get_untracked().get() > before, "the zoom stepped in");
    }
}

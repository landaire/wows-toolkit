//! The WoWs Toolkit desktop app.
//!
//! # Layout
//!
//! - `services/`: what the whole process shares, reached through [`services::Services`]: the
//!   tokio runtime, the settings snapshot and its writer, the game data, the running jobs and the
//!   interface language. No view code.
//! - `shell/`: the main window's chrome, reached through [`shell::Shell`]: the tab strip, the
//!   status bar, the settings drawer, the command palette, dialogs, messages and file drops.
//! - `tabs/`: one module per tab, dispatched by [`tabs::TabBody`].
//! - `windows/`: windows other than the main one.
//! - `frames`: frames rasterised on the CPU, pushed through a [`frames::FrameSink`] from any thread
//!   and shown by a [`frames::FrameView`].
//! - `preview/`: the minimap preview a replay row plays when hovered, [`preview::HoverPreview`].
//!
//! # Contexts
//!
//! [`shell::AppRoot`] provides [`services::Services`] and [`shell::Shell`] as local contexts.
//! Both are `Copy` handles over signals: read them once in a component's body
//! (`Services::current()`, `Shell::current()`) and move them into closures.
//!
//! - `Services`: `settings`, `game_data`, `jobs`, `locale`, and `on_tokio`.
//! - `Shell`: tab selection and replay set stats tabs, `request_replay`/`take_replay_requests`,
//!   `dialogs`, `toasts()`, `copy_text`, `chosen_path` (a file dialog's answer), `settings_drawer`,
//!   `palette`, `set_theme`, `set_zoom`, `set_locale`, `apply_wows_dir`, `debug_mode`, and the jobs
//!   that outlive the drawer: `cache` (game-data cache maintenance), `replay_index`
//!   (`build_replay_index`) and `twitch` (the chat poll).
//!
//! # Tabs
//!
//! A tab is a [`shell::tabs::TabKey`]: an [`shell::tabs::AppTab`] or an open stats tab over a
//! directory's replays or a search's.
//! [`tabs::TabBody`] maps the key to the tab's component. The shell builds it the first time the
//! tab is selected and keeps it built, hidden, after that, so a tab keeps its state.
//!
//! Each tab's content finds its own [`shell::tabs::TabChrome`] with `TabChrome::current()`.
//! `set_toggles` puts its side panel toggles in the status bar and `set_mode` names the view a
//! held modifier key switches to. The status bar shows the selected tab's.
//!
//! A tab offers its commands on the palette as it is built: `Shell::palette.offer` for a root
//! command and `offer_mode` for a list the root leads into, with the builders in
//! [`shell::palette::modes`]. An offer lasts as long as the scope that made it. A command meant
//! for a tab that may not be built yet is a `PaletteRun::Request`, which the tab takes with
//! `palette.take_requests`.
//!
//! # Background work
//!
//! Work runs off the UI thread, and its result comes back in a task spawned with `spawn_local`
//! from the component that asked:
//!
//! - network and database work: [`services::Services::on_tokio`], on the shared tokio runtime.
//!   Dropping the returned future aborts the work.
//! - CPU-bound work: [`long_job::long_job`] for work that can hold a thread for seconds
//!   (parsing, loading game data, walking directories), [`long_job::short_job`] for a quick
//!   probe. Either resolves to [`long_job::JobPanicked`] when the work panics, so a fault in it
//!   never unwinds on the UI thread.
//! - progress: `Services::jobs.start(Job)` puts a job on the status bar until the returned
//!   `JobHandle` is dropped; `JobHandle::report` updates its name and progress. Hold the handle
//!   in the task doing the work.
//!
//! A task is cancelled with the component that spawned it. Re-check what was asked for after the
//! await, since the reader may have asked for something else in the meantime.
//!
//! # Settings
//!
//! `Services::settings.read(|s| ..)` reads the loaded snapshot reactively; `None` until the
//! startup read lands. `settings.edit(key, |s| { s.field = v; v })` changes the snapshot and
//! saves the returned value under `key`; `settings.save(key, &v)` writes a row the snapshot does
//! not hold. Writes run in the background, in order per key.
//!
//! # Windows
//!
//! [`windows::open`] opens a secondary window themed like the main one, with `Services` provided
//! to its content. It has no `Shell`.
//!
//! # Translations
//!
//! Strings come from the shared catalog through `t!`. A
//! string read in a reactive hole calls [`i18n::Locale::track`] first so it follows a change of
//! language.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod app_icon;
mod build_view;
mod cli;
mod desktop;
mod frames;
mod game_art;
mod game_icon;
mod graphics_start;
mod http;
mod i18n;
mod icons;
#[cfg(test)]
mod interaction_tests;
#[cfg(target_os = "linux")]
mod launcher;
mod long_job;
mod player_name;
mod preview;
mod services;
mod shell;
#[cfg(test)]
mod site_shots;
mod tabs;
mod text_marks;
mod theme;
mod ticker;
mod window_shell;
mod windows;
mod zoom;

use std::fmt::Write;
use std::sync::Arc;

use wows_toolkit_replay_data::heap_profile;
use wows_toolkit_services::memory;
use zgui::AdapterPreference;
use zgui::runtime::AppError;
use zgui::view;

use crate::graphics_start::StartRenderer;
use crate::shell::AppRootProps;

/// What the desktop entry and the Wayland compositor know the application as.
const APPLICATION_ID: &str = "io.github.landaire.WoWsToolkit";

/// The smallest the main window may be dragged to.
const MIN_WINDOW_SIZE: (f32, f32) = (640.0, 480.0);

#[cfg(not(feature = "dhat-heap"))]
#[global_allocator]
static ALLOCATOR: memory::ReserveAlloc = memory::ReserveAlloc::new(std::alloc::System);

#[cfg(feature = "dhat-heap")]
#[global_allocator]
static ALLOCATOR: dhat::Alloc = dhat::Alloc;

/// The installed allocator's reserve, which the memory watcher frees and takes again.
fn reserve() -> Option<&'static dyn memory::Reserve> {
    #[cfg(not(feature = "dhat-heap"))]
    {
        Some(&ALLOCATOR)
    }
    #[cfg(feature = "dhat-heap")]
    {
        None
    }
}

/// What the log and the startup dialog say when the window could not be run.
///
/// Where no graphics device opened, each adapter that was tried is named with why it was refused,
/// so a bug report carries the reason.
fn startup_failure_text(err: &AppError) -> String {
    let mut text = format!("{err}\n");
    if let AppError::GpuUnavailable(unavailable) = err {
        for rejected in &unavailable.candidates {
            let _ = writeln!(text, "{}: {}", rejected.name, rejected.reason);
        }
    }

    text
}

fn main() {
    // The MCP server's gameparams_query runs jq in a copy of this program; in that copy this
    // evaluates the filter and exits, before any argument is read.
    wows_query::jq_worker::init();

    // `ring` and `aws_lc_rs` are both enabled in the dependency graph, so rustls cannot pick a
    // provider by crate features and `ClientConfig::builder()` panics unless one is installed.
    // Before the arguments, since a replayshark command may fetch.
    let _ = rustls::crypto::ring::default_provider().install_default();

    // Before anything is opened: an argument this build does not take is reported and the process
    // exits. The update's cleanup step runs first: the binary it replaced is only deletable once
    // the process that spawned this one has exited, and it has.
    let asked = match cli::parse() {
        cli::Invocation::FinalizeUpdate(replaced) => {
            wows_toolkit_services::update::finalize(&replaced);
            cli::Cli::default()
        }
        cli::Invocation::ListGpus(asked) => {
            let title = format!("{} display adapters", wows_toolkit_config::APP_NAME);
            cli::report_startup_message(&title, &cli::adapter_report(&asked), false);
            std::process::exit(0);
        }
        cli::Invocation::Replayshark(args) => {
            cli::attach_console_output();
            let code = match replayshark::cli::run(*args) {
                Ok(()) => 0,
                Err(report) => {
                    eprintln!("{report}");
                    1
                }
            };
            std::process::exit(code);
        }
        cli::Invocation::Run(asked) => *asked,
    };

    // Only for the app itself: the copies above exit without it. A machine that cannot spare it
    // runs without one.
    if let Some(reserve) = reserve() {
        reserve.take();
    }

    let renderer = if asked.cpu_renderer || asked.gpu_adapter.is_some() {
        StartRenderer::Preferred
    } else {
        graphics_start::begin()
    };
    let (adapter, render_mode) = match renderer {
        StartRenderer::Preferred => (asked.adapter_preference(), asked.render_mode()),
        StartRenderer::SoftwareFallback => {
            (AdapterPreference::Software, "software renderer (an earlier launch drew no window)".to_owned())
        }
    };

    // Before any thread starts, the heap profiler's among them: the Vulkan loader keeps lavapipe
    // and its LLVM out only while the process has one thread. The CPU renderer may want lavapipe.
    if adapter != AdapterPreference::Software {
        zgui_render_wgpu::gpu::loader::prefer_hardware_vulkan();
    }

    // As early as the line above allows. Inert without `dhat-heap`.
    heap_profile::start();
    heap_profile::mark("main.begin");

    // The log file is what a bug report is copied from, so it is started before anything that could
    // fail, with the setting read straight from the database. A database that cannot be read reads
    // the same as one that has never been written, and both mean logging.
    let to_file =
        wows_toolkit_config::load_startup_setting::<bool>(wows_toolkit_viewmodel::settings::keys::ENABLE_LOGGING)
            .unwrap_or(None)
            .unwrap_or(true);
    let _log_guard = wows_toolkit_services::logging::init(to_file);
    wows_toolkit_services::logging::install_panic_hook();
    wows_toolkit_services::logging::record_render_mode(render_mode);
    graphics_start::log_decision();
    if let Err(err) = memory::start_watcher(reserve()) {
        tracing::error!("failed to start the memory watcher: {err}");
    }

    // Before any window exists, which is the only moment these are worth applying.
    let report = wows_toolkit_hardening::apply_startup_mitigations(wows_toolkit_hardening::HardeningRequest {
        hardening: asked.hardening(),
        code_integrity: wows_toolkit_hardening::CodeIntegrityPreference::from_startup_read(
            wows_toolkit_config::load_startup_setting(wows_toolkit_viewmodel::settings::keys::CODE_INTEGRITY),
        ),
    });
    for (mitigation, outcome) in report.entries() {
        tracing::info!("hardening: {mitigation} {outcome}");
    }

    let runtime = match wows_toolkit_services::runtime::build() {
        Ok(runtime) => Some(Arc::new(runtime)),
        Err(err) => {
            tracing::error!("failed to start the tokio runtime: {err}");
            None
        }
    };

    // Read before the window opens: a position can only be asked for when it is made.
    let geometry = window_shell::MainWindowGeometry::remembered();
    let title = window_shell::main_window_title();
    let app = zgui::app()
        .with_title(title.clone())
        .with_application_id(APPLICATION_ID)
        .with_icon(app_icon::window_icon())
        .with_min_size(MIN_WINDOW_SIZE.0, MIN_WINDOW_SIZE.1)
        .with_zoom(zoom::to_window(wows_toolkit_viewmodel::settings::ZoomFactor::DEFAULT))
        .with_adapter_preference(adapter)
        // Secondary windows hold handles the main window owns, so none outlives it.
        .with_exit_policy(zgui::prelude::ExitPolicy::WhenPrimaryCloses);
    let app = geometry.apply(app);

    heap_profile::mark("app.run");
    // The view is built once the window has its graphics device, so the check runs after the
    // renderer has made its choice and never delays it.
    let mut adapter_check = asked.gpu_adapter.is_some().then_some(asked);
    let view_runtime = runtime.clone();
    let ran = app.run(move || {
        // Overlays hook at swapchain creation, which has happened by now, and the panic hook
        // must not list modules itself.
        wows_toolkit_hardening::modules::take_snapshot();
        if let Some(asked) = adapter_check.take() {
            cli::check_unmatched_adapter(asked);
        }
        let runtime = view_runtime.clone();
        view! { AppRoot(runtime = runtime, opened_with = geometry.opened_with()) }
    });
    match ran {
        // A window closed before its second frame was not a hang.
        Ok(()) => graphics_start::drawn(),
        Err(err) => {
            let text = startup_failure_text(&err);
            tracing::error!("the window could not be run: {text}");
            cli::report_startup_message(&title, &text, true);
        }
    }

    // A write still queued at quit is otherwise lost.
    if let Some(runtime) = runtime {
        services::finish_pending_writes(&runtime, services::WRITE_GRACE);
    }
}

/// Every `t!` key this crate names has to exist in the catalog: a missing one does not fail to
/// compile, it silently draws the key itself.
#[cfg(test)]
mod translation_keys {
    use std::path::Path;
    use std::path::PathBuf;

    /// The literal keys of every `t!` call under `src`. A key is hyphenated and has no spaces, which is
    /// how a match inside a comment is told from a real one.
    fn keys_in_source(root: &Path) -> Vec<String> {
        let mut keys = Vec::new();
        let mut pending: Vec<PathBuf> = vec![root.to_path_buf()];
        while let Some(dir) = pending.pop() {
            for entry in std::fs::read_dir(&dir).expect("the source directory is readable").flatten() {
                let path = entry.path();
                if path.is_dir() {
                    pending.push(path);
                    continue;
                }
                if path.extension().and_then(|ext| ext.to_str()) != Some("rs") {
                    continue;
                }

                let source = std::fs::read_to_string(&path).expect("a source file is readable");
                let bytes = source.as_bytes();
                let mut from = 0;
                while let Some(at) = source[from..].find("t!(\"") {
                    let at = from + at;
                    from = at + 4;
                    // `format!("` ends in the same three characters.
                    let preceded_by_name = at > 0 && (bytes[at - 1].is_ascii_alphanumeric() || bytes[at - 1] == b'_');
                    if preceded_by_name {
                        continue;
                    }
                    let Some(end) = source[from..].find('"') else { break };
                    let key = &source[from..from + end];
                    from += end;
                    if key.contains('-') && !key.contains(' ') {
                        keys.push(key.to_owned());
                    }
                }
            }
        }

        keys
    }

    #[test]
    fn every_key_the_port_names_is_in_the_catalog() {
        let mut keys = keys_in_source(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"));
        assert!(!keys.is_empty(), "the scan found no keys, so it is not reading the source");

        keys.sort();
        keys.dedup();
        for key in keys {
            let rendered = wt_translations::t!(&key).into_owned();
            assert_ne!(rendered, key, "no catalog entry for {key}");
            assert!(!rendered.trim().is_empty(), "empty catalog entry for {key}");
        }
    }
}

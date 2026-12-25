//! Detects a launch that never drew its window, and starts the next one on the software renderer.
//!
//! A graphics driver that hangs raises no panic and writes no log. What it leaves behind is a
//! marker written before the graphics device is made and removed once a frame has been drawn. The
//! state is kept in files because it is needed before the database is opened.

use std::io::Write;
use std::path::Path;
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::Duration;

use landaire_ui::Notice;
use wt_translations::t;
use zgui::reactive::StoredValue;
use zgui::reactive::prelude::SetValue;
use zgui::view::Timers;

use crate::shell::Shell;

/// Present between the start of a launch and its first drawn frame. Holds the app version.
const MARKER_FILE: &str = "graphics_start.marker";
/// Present while the software renderer is used in place of the graphics card. Holds the version
/// that fell back, so an update tries the graphics card again.
const FALLBACK_FILE: &str = "graphics_fallback.txt";

/// A marker younger than this belongs to another copy of the app that is still starting.
const STARTING_FOR: Duration = Duration::from_secs(5);

/// What a launch without a renderer argument draws with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartRenderer {
    Preferred,
    SoftwareFallback,
}

struct GraphicsStart {
    dir: PathBuf,
    renderer: StartRenderer,
    marker: Marker,
    /// Why a file could not be written, held until logging has started.
    problem: Option<std::io::Error>,
}

/// Whose the marker in the directory is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Marker {
    Ours,
    /// Another copy's, which removes it itself.
    AnotherCopys,
}

/// What a launch found and did.
struct Plan {
    renderer: StartRenderer,
    marker: Marker,
    written: std::io::Result<()>,
}

static CURRENT: OnceLock<GraphicsStart> = OnceLock::new();

/// Chooses the renderer from what the previous launch left behind, and marks this one as starting.
/// Not called for a launch told which renderer to use, which says nothing about the usual one.
pub fn begin() -> StartRenderer {
    let Some(dir) = wows_toolkit_config::storage_dir() else { return StartRenderer::Preferred };
    let Plan { renderer, marker, written } = plan(&dir, env!("CARGO_PKG_VERSION"));
    let _ = CURRENT.set(GraphicsStart { dir, renderer, marker, problem: written.err() });

    renderer
}

/// Logs what [`begin`] decided, which runs before the log is open.
pub fn log_decision() {
    let Some(start) = CURRENT.get() else { return };
    if start.renderer == StartRenderer::SoftwareFallback {
        tracing::warn!("an earlier launch never drew its window; using the software renderer");
    }
    if let Some(err) = &start.problem {
        tracing::warn!("the graphics start marker was not written, so a hang will not be detected: {err}");
    }
}

/// Records that the graphics device works.
pub fn drawn() {
    let Some(start) = CURRENT.get().filter(|start| start.marker == Marker::Ours) else { return };
    if let Err(err) = remove(&start.dir.join(MARKER_FILE)) {
        tracing::warn!("the graphics start marker was not removed: {err}");
    }
}

/// Follows the window to its first drawn frame, and says when the software renderer stands in for
/// the graphics card. Called from the main window's shell.
pub fn follow(shell: Shell) {
    let Some(start) = CURRENT.get() else { return };
    if let Some(timers) = Timers::current() {
        // A callback runs before its frame is drawn, so only the second proves that one was.
        let first = StoredValue::new_local(None);
        let second = StoredValue::new_local(None);
        let next = timers.clone();
        first.set_value(Some(timers.request_frame(move |_| {
            second.set_value(Some(next.request_frame(|_| drawn())));
        })));
    }

    if start.renderer == StartRenderer::SoftwareFallback {
        shell.toasts().show(
            Notice::warn(t!("ui-messages-graphics_fallback").into_owned())
                .sticky()
                .action(t!("ui-messages-graphics_fallback_retry").into_owned(), forget_fallback),
        );
    }
}

/// Lets the next launch use the graphics card again.
fn forget_fallback() {
    let Some(start) = CURRENT.get() else { return };
    if let Err(err) = remove(&start.dir.join(FALLBACK_FILE)) {
        tracing::warn!("the software renderer choice was not removed: {err}");
    }
}

fn plan(dir: &Path, version: &str) -> Plan {
    let marker = dir.join(MARKER_FILE);
    let fallback = dir.join(FALLBACK_FILE);
    let holds_version = |path: &Path| std::fs::read_to_string(path).is_ok_and(|held| held.trim() == version);

    let mut renderer =
        if holds_version(&fallback) { StartRenderer::SoftwareFallback } else { StartRenderer::Preferred };
    if holds_version(&marker) {
        // The clock may have been set back since the marker was written, which says nothing of
        // another copy starting.
        let age =
            std::fs::metadata(&marker).and_then(|held| held.modified()).ok().and_then(|written| written.elapsed().ok());
        if age.is_some_and(|age| age < STARTING_FOR) {
            return Plan { renderer, marker: Marker::AnotherCopys, written: Ok(()) };
        }
        renderer = StartRenderer::SoftwareFallback;
    }

    let written = std::fs::create_dir_all(dir).and_then(|()| {
        if renderer == StartRenderer::SoftwareFallback {
            write_synced(&fallback, version)?;
        }
        write_synced(&marker, version)
    });

    if written.is_err() {
        // What cannot be written cannot be taken back either, and would hold every later launch on
        // the software renderer.
        renderer = StartRenderer::Preferred;
    }

    Plan { renderer, marker: Marker::Ours, written }
}

/// Written through to the disk, because a driver fault can take the whole machine down.
fn write_synced(path: &Path, contents: &str) -> std::io::Result<()> {
    let mut file = std::fs::File::create(path)?;
    file.write_all(contents.as_bytes())?;
    file.sync_all()
}

fn remove(path: &Path) -> std::io::Result<()> {
    match std::fs::remove_file(path) {
        Err(err) if err.kind() != std::io::ErrorKind::NotFound => Err(err),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use std::time::SystemTime;

    use super::*;

    fn launch(dir: &Path, version: &str) -> StartRenderer {
        let Plan { renderer, written, .. } = plan(dir, version);
        written.expect("the state is written");
        renderer
    }

    /// Makes the marker as old as one a hung launch left behind.
    fn age_marker(dir: &Path) {
        let marker = std::fs::File::options().write(true).open(dir.join(MARKER_FILE)).expect("the marker is there");
        marker.set_modified(SystemTime::now() - STARTING_FOR * 2).expect("the time is set");
    }

    #[test]
    fn a_launch_that_drew_nothing_moves_the_next_ones_to_the_software_renderer() {
        let dir = tempfile::tempdir().expect("a directory");
        assert_eq!(launch(dir.path(), "1.0.0"), StartRenderer::Preferred);
        age_marker(dir.path());

        assert_eq!(launch(dir.path(), "1.0.0"), StartRenderer::SoftwareFallback);
        remove(&dir.path().join(MARKER_FILE)).expect("the window was drawn");
        assert_eq!(launch(dir.path(), "1.0.0"), StartRenderer::SoftwareFallback, "a working fallback is kept");
    }

    #[test]
    fn a_launch_that_drew_its_window_changes_nothing() {
        let dir = tempfile::tempdir().expect("a directory");
        launch(dir.path(), "1.0.0");
        remove(&dir.path().join(MARKER_FILE)).expect("the window was drawn");

        assert_eq!(launch(dir.path(), "1.0.0"), StartRenderer::Preferred);
    }

    #[test]
    fn an_update_tries_the_graphics_card_again() {
        let dir = tempfile::tempdir().expect("a directory");
        launch(dir.path(), "1.0.0");
        age_marker(dir.path());
        assert_eq!(launch(dir.path(), "1.0.0"), StartRenderer::SoftwareFallback);
        age_marker(dir.path());

        assert_eq!(launch(dir.path(), "1.0.1"), StartRenderer::Preferred);
    }

    #[test]
    fn a_second_copy_opened_while_the_first_starts_is_not_a_hang() {
        let dir = tempfile::tempdir().expect("a directory");
        launch(dir.path(), "1.0.0");

        let second = plan(dir.path(), "1.0.0");
        assert_eq!(second.renderer, StartRenderer::Preferred);
        assert_eq!(second.marker, Marker::AnotherCopys, "the first still answers for its own start");
    }
}

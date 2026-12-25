//! A replay played back on its own minimap, at whatever speed the reader asks for.
//!
//! The bake, the playback clock, the drawing tools and the export are the shared
//! `wows_toolkit_replay_data::replay_render`; this is the zgui half. A battle is baked to draw
//! commands once, and one frame at a time is rasterised off the UI thread and shown through a
//! [`FrameView`](crate::frames::FrameView): the newest frame asked for wins, and the frame on
//! screen stays up while the next is drawn.
//!
//! A host opens a [`RendererSession`] for a [`RenderRequest`] and shows it with
//! [`view::ReplayRenderer`]:
//!
//! ```text
//! let session = RendererSession::open(RenderRequest { path, alts }, collab.link());
//! view! { ReplayRenderer(session = session) }
//! ```
//!
//! The session outlives the view, so the pop-out control moves it into a window of its own
//! without baking again. The host follows `session.popped_out` to take its tab away, and calls
//! [`RendererSession::close`] when the tab is closed; a popped-out session closes with its window.
//! [`watched::WatchedPlayback`] shows a battle a collab peer is playing back instead.

#[cfg(test)]
mod annotate_tests;
mod export;
mod hover;
pub(crate) mod options;
#[cfg(test)]
mod options_tests;
mod overlays;
mod player_card;
#[cfg(test)]
mod renderer_tests;
mod roster_pin;
pub mod session;
mod shape_edit;
mod ship_menu;
#[cfg(test)]
mod shot_tests;
pub mod surface;
#[cfg(test)]
mod sync_tests;
pub(crate) mod timeline;
mod tools;
pub mod view;
pub mod watched;
#[cfg(test)]
mod watched_tests;

use wows_toolkit_config::WindowKind;
use zgui::prelude::WindowHandle;
use zgui::reactive::on_cleanup_local;
use zgui::reactive::prelude::GetUntracked;

use crate::window_shell::RememberGeometryProps;
use crate::window_shell::secondary_window_options;
use crate::windows::renderer::session::RendererSession;
use crate::windows::renderer::view::ReplayRendererProps;

/// Where a renderer's window opens when nothing was remembered, and the smallest it may be made.
const DEFAULT_SIZE: (f32, f32) = (1000.0, 860.0);
const MIN_SIZE: (f32, f32) = (480.0, 420.0);

/// Moves `session` into a window of its own. The session closes with the window.
///
/// Called from a listener inside the main window.
pub fn pop_out(session: RendererSession) -> Option<WindowHandle> {
    if !session.is_open() || session.popped_out.get_untracked() {
        return None;
    }
    let remembered = session.remembered_window();
    let options =
        secondary_window_options(session.title(), remembered, DEFAULT_SIZE).with_min_size(MIN_SIZE.0, MIN_SIZE.1);
    session.mark_popped_out();
    let handle = crate::windows::open(options, move || {
        on_cleanup_local(move || session.close());
        zgui::view! {
            RememberGeometry(kind = WindowKind::ReplayRenderer, opened_with = remembered)
            ReplayRenderer(session = session)
        }
    });
    session.hold_window(handle.clone());
    Some(handle)
}

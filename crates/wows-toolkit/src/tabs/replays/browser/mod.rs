//! The replays tab's side panel: the replays of the install's directory and of every directory
//! the reader opened, one tab each, as a tree of two-line rows.
//!
//! The container shows [`ReplayBrowser`] and hears what the reader asks of a replay through its
//! `on_event` callback; it routes `Shell::take_replay_requests`'s `OpenFolder` to
//! [`BrowserControl::open_folder`] and `OpenRecentFolder` to [`BrowserControl::open_recent_folder`].

mod actions;
pub mod controls;
pub mod files;
mod folders;
mod header;
mod listing;
#[cfg(test)]
mod session_tests;
#[cfg(test)]
mod tests;
mod thumbnails;
mod tree;
mod view;

use std::path::PathBuf;
use std::rc::Rc;

use wows_toolkit_replay_data::force_reindex::Confirm;
use wows_toolkit_replay_data::force_reindex::ReindexCandidate;
use wows_toolkit_replay_data::replay_dir::MissingBuild;
use zgui::component;
use zgui::reactive::Callable;
use zgui::reactive::UnsyncCallback;
use zgui::view::IntoView;

use crate::tabs::replays::browser::listing::Listing;

pub(crate) use crate::tabs::replays::browser::actions::LandingIndex;
pub(crate) use crate::tabs::replays::browser::actions::cache_base;
pub(crate) use crate::tabs::replays::browser::actions::landed_indexed;
pub(crate) use crate::tabs::replays::browser::actions::landing_index;
pub(crate) use crate::tabs::replays::browser::actions::proxy_url;
pub use crate::tabs::replays::browser::folders::BrowserControl;
pub(crate) use crate::tabs::replays::browser::folders::FolderId;

/// What the reader asked of the listed replays, for the replays tab to carry out.
#[derive(Clone, Debug, PartialEq)]
pub enum ReplayBrowserEvent {
    /// Opens the replay in place of the replay tab showing.
    Open(PathBuf),
    OpenInNewTab(PathBuf),
    /// Plays the battle back on the minimap.
    RenderReplay(PathBuf),
    RenderManyToVideo(Vec<PathBuf>),
    RenderManyToClipboard(Vec<PathBuf>),
    /// Reads the replays into one stats card and shows it.
    GenerateStatsCard(Vec<PathBuf>),
    /// Uploads the replay to ShipBuilds for a shared render, once the reader has chosen how its
    /// players are named.
    ShareOnShipBuilds(PathBuf),
    /// Makes the replays the session's stats, or adds them to it.
    SessionStats {
        paths: Vec<PathBuf>,
        replace: bool,
    },
    /// A watched directory gained a replay, in the directory tab `folder`. `battle` is its
    /// "Ship - Map"; `followed` says whether it landed in the install's directory or in the folder
    /// on screen, which is what autoloading and the announcement follow.
    ReplayAppeared {
        path: PathBuf,
        battle: String,
        followed: bool,
        folder: FolderId,
    },
    /// A listed replay of directory tab `folder` was written again.
    ReplayChanged {
        path: PathBuf,
        folder: FolderId,
    },
    ReplayRemoved(PathBuf),
    /// The listed replays need builds nothing here can read.
    BuildsMissing(Vec<MissingBuild>),
    /// The builds the listed replays were recorded on, with the version each one's replays name,
    /// so a result mapping can be fetched for each.
    BuildsListed(Vec<(u32, Option<String>)>),
    /// The reader asked which builds the listed replays need.
    CheckGameData(Vec<MissingBuild>),
    /// A result mapping was imported for `build`, so the open replays read through it are worth
    /// reading again.
    ConstantsImported {
        build: u32,
    },
}

#[cfg(test)]
thread_local! {
    /// Every event a listing sent on this thread, for a test to read.
    static SENT: std::cell::RefCell<Vec<ReplayBrowserEvent>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Where a listing sends what the reader asks of it.
#[derive(Clone)]
pub struct BrowserEvents {
    send: Rc<dyn Fn(ReplayBrowserEvent)>,
    control: BrowserControl,
}

impl BrowserEvents {
    pub fn send(&self, event: ReplayBrowserEvent) {
        #[cfg(test)]
        SENT.with(|sent| sent.borrow_mut().push(event.clone()));
        (self.send)(event);
    }

    /// Reads `paths` of `listing` again and rewrites their index entries, once confirmed as
    /// `confirm` asks.
    pub fn force_reindex(&self, listing: Listing, paths: &[PathBuf], confirm: Confirm) {
        let candidates: Vec<ReindexCandidate> =
            listing.reindex_candidates().into_iter().filter(|candidate| paths.contains(&candidate.path)).collect();
        actions::force_reindex(self.control, candidates, confirm);
    }
}

/// The side panel: the header, a tab per directory, and the selected directory's listing.
#[component]
pub fn ReplayBrowser(control: BrowserControl, on_event: UnsyncCallback<ReplayBrowserEvent>) -> impl IntoView {
    let events = BrowserEvents { send: Rc::new(move |event| on_event.run(event)), control };
    folders::FolderPanels(control, events)
}

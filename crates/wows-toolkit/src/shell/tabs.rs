//! The tabs of the strip, and what a tab puts in the shell around it.

use std::path::Path;
use std::path::PathBuf;

use landaire_ui::PanelSide;
use wows_core::pseudonym::NameDisplay;
use wows_toolkit_config::index::query_ast::MatchExpr;
use wows_toolkit_icons::Glyph;
use wows_toolkit_replay_data::paths::shortened_path;
use wows_toolkit_replay_data::paths::shown_path;
use wows_toolkit_viewmodel::query_bar::label::NameCache;
use wows_toolkit_viewmodel::query_bar::tokens::query_line;
use wt_translations::t;
use zgui::reactive::LocalStorage;
use zgui::reactive::RwSignal;
use zgui::reactive::prelude::Get;
use zgui::reactive::prelude::Set;
use zgui::reactive::provide_local_context;
use zgui::reactive::use_local_context;

/// One of the tabs every window has, in the order the strip shows them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AppTab {
    ReplayInspector,
    CurrentMatch,
    Stats,
    PlayerTracker,
    Search,
    ArmorViewer,
    Unpacker,
}

impl AppTab {
    /// Left to right. Settings are not a tab but the drawer the gear at the end of the strip opens.
    pub const ALL: [Self; 7] = [
        Self::ReplayInspector,
        Self::CurrentMatch,
        Self::Stats,
        Self::PlayerTracker,
        Self::ArmorViewer,
        Self::Unpacker,
        Self::Search,
    ];

    pub const fn label_key(self) -> &'static str {
        match self {
            Self::ReplayInspector => "ui-tabs-replay_parser",
            Self::CurrentMatch => "ui-player_tracker-subtab_current_match",
            Self::Stats => "ui-tabs-stats",
            Self::PlayerTracker => "ui-tabs-player_tracker",
            Self::Search => "ui-tabs-search",
            Self::ArmorViewer => "ui-tabs-model_viewer",
            Self::Unpacker => "ui-tabs-unpacker",
        }
    }

    /// The tab's name in the reader's language.
    pub fn label(self) -> String {
        t!(self.label_key()).into_owned()
    }

    pub const fn glyph(self) -> Glyph {
        match self {
            Self::ReplayInspector => Glyph::ClipboardList,
            Self::CurrentMatch => Glyph::Crosshair,
            Self::Stats => Glyph::ChartColumn,
            Self::PlayerTracker => Glyph::VenetianMask,
            Self::Search => Glyph::Search,
            Self::ArmorViewer => Glyph::Box,
            Self::Unpacker => Glyph::Archive,
        }
    }

    /// What the strip knows the tab by, and what a test finds it by.
    pub const fn name(self) -> &'static str {
        match self {
            Self::ReplayInspector => "replay-inspector",
            Self::CurrentMatch => "current-match",
            Self::Stats => "stats",
            Self::PlayerTracker => "player-tracker",
            Self::Search => "search",
            Self::ArmorViewer => "armor-viewer",
            Self::Unpacker => "unpacker",
        }
    }
}

/// Names one replay set's stats tab for as long as it is open. Not saved: the tabs last one run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ReplaySetStatsId(pub u64);

/// A search as it was run, with the names its ids stand for.
#[derive(Clone)]
pub struct SearchedQuery {
    pub expr: MatchExpr,
    /// Players by their real names.
    pub names: NameCache,
}

impl SearchedQuery {
    /// The query on one line, players named as `display` shows them.
    fn title(&self, display: NameDisplay) -> String {
        if self.expr.is_empty_all() {
            return t!("ui-stats-search_all_replays").into_owned();
        }

        query_line(&self.expr, &self.names.clone().with_display(display))
    }
}

/// Which replays a stats tab reads.
#[derive(Clone)]
pub enum ReplaySetSource {
    /// Every replay at or below a directory. Canonical, so two spellings of one directory share a
    /// tab.
    Directory(PathBuf),
    /// Every replay a search matches.
    Search(SearchedQuery),
}

impl ReplaySetSource {
    /// Whether `other` reads the same replays, and so shares a tab with this.
    pub fn is_same_set(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Directory(root), Self::Directory(other)) => root == other,
            (Self::Search(query), Self::Search(other)) => query.expr == other.expr,
            (Self::Directory(_), Self::Search(_)) | (Self::Search(_), Self::Directory(_)) => false,
        }
    }

    /// The set in full: the directory's path, or the query.
    pub fn title(&self, display: NameDisplay) -> String {
        match self {
            Self::Directory(root) => shown_path(root),
            Self::Search(query) => query.title(display),
        }
    }

    /// The name of the tab over the set.
    pub fn tab_label(&self, display: NameDisplay) -> String {
        match self {
            Self::Directory(root) => t!("ui-tabs-directory_stats", dir = shortened_path(root)).into_owned(),
            Self::Search(query) => t!("ui-tabs-search_stats", query = query.title(display)).into_owned(),
        }
    }

    pub const fn glyph(&self) -> Glyph {
        match self {
            Self::Directory(_) => Glyph::FolderOpen,
            Self::Search(_) => Glyph::Search,
        }
    }

    /// Translation key of what closes the tab.
    pub const fn close_label_key(&self) -> &'static str {
        match self {
            Self::Directory(_) => "ui-tabs-close_directory_stats",
            Self::Search(_) => "ui-tabs-close_search_stats",
        }
    }

    /// Translation key of the background job reading the set.
    pub const fn reading_task_key(&self) -> &'static str {
        match self {
            Self::Directory(_) => "ui-stats-directory_reading_task",
            Self::Search(_) => "ui-stats-search_reading_task",
        }
    }

    /// Translation key of what a reload does.
    pub const fn reload_tooltip_key(&self) -> &'static str {
        match self {
            Self::Directory(_) => "ui-stats-directory_reload_tooltip",
            Self::Search(_) => "ui-stats-search_reload_tooltip",
        }
    }

    /// The tab shown once this one closes.
    pub const fn tab_after_close(&self) -> AppTab {
        match self {
            Self::Directory(_) => AppTab::Stats,
            Self::Search(_) => AppTab::Search,
        }
    }
}

/// A stats tab over a set of replays, shown beside the session's.
#[derive(Clone)]
pub struct ReplaySetStatsTab {
    pub id: ReplaySetStatsId,
    pub source: ReplaySetSource,
}

/// Any tab of the strip.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TabKey {
    App(AppTab),
    ReplaySetStats(ReplaySetStatsId),
}

impl TabKey {
    /// The strip's value for the tab.
    pub fn value(self) -> String {
        match self {
            Self::App(tab) => tab.name().to_owned(),
            Self::ReplaySetStats(id) => format!("replay-set-stats-{}", id.0),
        }
    }

    /// The tab the strip's `value` names, if it names one.
    pub fn parse(value: &str) -> Option<Self> {
        if let Some(tab) = AppTab::ALL.into_iter().find(|tab| tab.name() == value) {
            return Some(Self::App(tab));
        }

        let id = value.strip_prefix("replay-set-stats-")?.parse().ok()?;
        Some(Self::ReplaySetStats(ReplaySetStatsId(id)))
    }
}

/// Canonical, so two spellings of one directory share a tab. A path that will not resolve is
/// kept as given: the read reports it empty.
pub fn canonical_root(root: &Path) -> PathBuf {
    std::fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf())
}

/// The icon a toggle for a panel on `side` shows.
pub const fn panel_glyph(side: PanelSide) -> Glyph {
    match side {
        PanelSide::Left => Glyph::PanelLeft,
        PanelSide::Right => Glyph::PanelRight,
        PanelSide::Bottom => Glyph::PanelBottom,
    }
}

/// The side's name, for a panel that has no better one, such as a dock's.
pub fn panel_side_name(side: PanelSide) -> String {
    match side {
        PanelSide::Left => t!("ui-app-panel_left"),
        PanelSide::Right => t!("ui-app-panel_right"),
        PanelSide::Bottom => t!("ui-app-panel_bottom"),
    }
    .into_owned()
}

/// One side panel a tab can show or put away from the status bar.
#[derive(Clone, Debug)]
pub struct PanelToggle {
    /// What a test finds the toggle by.
    pub test_id: &'static str,
    /// What the panel is called, already translated, for the toggle's tooltip.
    pub name: String,
    pub side: PanelSide,
    /// Whether the panel is showing. The toggle writes it, and the tab's panel follows it.
    pub open: RwSignal<bool, LocalStorage>,
}

/// A modifier key that switches a view to an alternate reading while held.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModifierKey {
    /// Ctrl, or Cmd on macOS.
    Primary,
    Shift,
    /// Alt, or Option on macOS.
    Alt,
}

impl ModifierKey {
    /// The key as the platform's keyboard labels it.
    pub const fn label(self) -> &'static str {
        let mac = cfg!(target_os = "macos");
        match self {
            Self::Primary if mac => "Cmd",
            Self::Primary => "Ctrl",
            Self::Shift => "Shift",
            Self::Alt if mac => "Option",
            Self::Alt => "Alt",
        }
    }

    pub const fn is_down(self, modifiers: zgui::vocab::Modifiers) -> bool {
        match self {
            Self::Primary => modifiers.primary(),
            Self::Shift => modifiers.shift(),
            Self::Alt => modifiers.alt(),
        }
    }
}

/// What a view shows while `key` is held, named for the status bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModeHint {
    pub key: ModifierKey,
    /// Translation key of the mode's name.
    pub name_key: &'static str,
}

/// What one tab puts in the shell around it: its panel toggles and its held-key mode in the
/// status bar.
///
/// The shell makes one per tab and provides it to the tab's content, which finds it with
/// [`TabChrome::current`]. The status bar shows the selected tab's.
#[derive(Clone, Copy)]
pub struct TabChrome {
    toggles: RwSignal<Vec<PanelToggle>, LocalStorage>,
    mode: RwSignal<Option<ModeHint>, LocalStorage>,
}

impl TabChrome {
    pub fn new() -> Self {
        Self { toggles: RwSignal::new_local(Vec::new()), mode: RwSignal::new_local(None) }
    }

    /// Publishes this chrome to the tab content built below the calling scope.
    pub fn provide(self) {
        provide_local_context(self);
    }

    /// The chrome of the tab the caller is in. Called from a component's body; `None` outside a
    /// tab, such as in a secondary window.
    pub fn current() -> Option<Self> {
        use_local_context::<Self>()
    }

    /// Replaces the panel toggles the status bar shows for this tab.
    pub fn set_toggles(self, toggles: Vec<PanelToggle>) {
        self.toggles.set(toggles);
    }

    /// Says which mode the tab is in, or that it is in none. The status bar names it while its key
    /// is held.
    pub fn set_mode(self, mode: Option<ModeHint>) {
        self.mode.set(mode);
    }

    pub fn toggles(self) -> Vec<PanelToggle> {
        self.toggles.get()
    }

    pub fn mode(self) -> Option<ModeHint> {
        self.mode.get()
    }
}

impl Default for TabChrome {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tab_value_names_its_tab() {
        for tab in AppTab::ALL {
            assert_eq!(TabKey::parse(&TabKey::App(tab).value()), Some(TabKey::App(tab)));
        }

        let replay_set = TabKey::ReplaySetStats(ReplaySetStatsId(7));
        assert_eq!(TabKey::parse(&replay_set.value()), Some(replay_set));
        assert_eq!(TabKey::parse("settings"), None);
    }
}

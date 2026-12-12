//! The main window's chrome: the tab strip, the page the selected tab fills, the status bar, the
//! settings drawer, the command palette, hosted dialogs, messages and file drops.
//!
//! [`Shell`] is the handle every part of the window reaches the chrome through. It is provided by
//! [`AppRoot`] inside the window's message host, so [`Shell::toasts`] always has somewhere to put
//! a message.

mod about;
pub mod collab;
pub mod constants;
mod crash;
mod dialogs;
mod drop;
mod file_dialog;
mod first_run;
pub mod game_data_cache;
pub mod local_api;
pub mod mcp;
mod menu;
mod notices;
pub mod palette;
pub mod replay_index;
pub mod settings;
mod startup;
mod status_bar;
pub mod supervision;
pub mod tabs;
mod twitch;
mod update;
mod wows_dir;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use landaire_ui::MotionPreference;
use landaire_ui::TabStripProps;
use landaire_ui::TabStripTabProps;
use landaire_ui::ThemeRootProps;
use landaire_ui::ToastHostProps;
use landaire_ui::Toasts;
use landaire_ui::TooltipContentProps;
use landaire_ui::TooltipProps;
use landaire_ui::TooltipTriggerProps;
use landaire_ui::WorkspaceInsetProps;
use tokio::runtime::Runtime;
#[cfg(target_os = "linux")]
use wows_toolkit_launcher::LauncherEvents;
use wows_toolkit_replay_data::paths::shown_path;
use wows_toolkit_viewmodel::settings::DataSharingMode;
use wows_toolkit_viewmodel::settings::ThemeChoice;
use wows_toolkit_viewmodel::settings::ZoomFactor;
use wows_toolkit_viewmodel::settings::keys;
use zgui::component;
use zgui::css;
use zgui::geom::Device;
use zgui::geom::DevicePx;
use zgui::geom::Rect;
use zgui::prelude::ClipboardKind;
use zgui::prelude::Clipboards;
use zgui::prelude::try_use_clipboard;
use zgui::prelude::try_use_window;
use zgui::reactive::LocalStorage;
use zgui::reactive::RenderEffect;
use zgui::reactive::RwSignal;
use zgui::reactive::Signal;
use zgui::reactive::StoredValue;
use zgui::reactive::UnsyncCallback;
use zgui::reactive::on_cleanup_local;
use zgui::reactive::prelude::Get;
use zgui::reactive::prelude::GetUntracked;
use zgui::reactive::prelude::GetValue;
use zgui::reactive::prelude::Set;
use zgui::reactive::prelude::SetValue;
use zgui::reactive::prelude::Update;
use zgui::reactive::prelude::UpdateValue;
use zgui::reactive::prelude::With;
use zgui::reactive::prelude::WithUntracked;
use zgui::reactive::prelude::WithValue;
use zgui::reactive::provide_local_context;
use zgui::reactive::use_local_context;
use zgui::task::spawn_local;
use zgui::view;
use zgui::view::AnyView;
use zgui::view::EventCx;
use zgui::view::ForProps;
use zgui::view::IntoView;
use zgui::view::ListenerGuard;
use zgui::view::ListenerOptions;
use zgui::view::NodeRef;
use zgui::view::ShowProps;
use zgui::view::events;
use zgui::view::install_stylesheet;
use zgui::vocab::Key;
use zgui::vocab::Modifiers;
use zgui_ui::ToastCorner;
use zgui_ui::prelude::Binding;

use crate::i18n::LanguageCode;
use crate::i18n::Locale;
use crate::icons::AppIconProps;
#[cfg(target_os = "linux")]
use crate::launcher::LauncherModel;
#[cfg(target_os = "linux")]
use crate::launcher::PlayControlProps;
use crate::services::Services;
use crate::shell::collab::CollabHost;
pub(crate) use crate::shell::dialogs::DialogHostProps;
use crate::shell::drop::DropIntent;
use crate::shell::drop::DropScrimProps;
use crate::shell::drop::DropScrimState;
use crate::shell::game_data_cache::GameDataCacheJobs;
use crate::shell::local_api::LocalApiLink;
use crate::shell::mcp::McpLink;
use crate::shell::menu::AppMenuProps;
use crate::shell::palette::CommandPaletteProps;
use crate::shell::palette::PaletteControl;
use crate::shell::replay_index::ReplayIndexJobs;
use crate::shell::settings::SettingsButtonProps;
use crate::shell::settings::SettingsDrawerControl;
use crate::shell::settings::SettingsDrawerProps;
use crate::shell::settings::watch_auto_export_dir;
use crate::shell::status_bar::ShellStatusBarProps;
use crate::shell::tabs::AppTab;
use crate::shell::tabs::DirectoryStatsId;
use crate::shell::tabs::DirectoryStatsTab;
use crate::shell::tabs::TabChrome;
use crate::shell::tabs::TabKey;
use crate::shell::twitch::TwitchLink;
use crate::shell::update::UpdateFlow;
use crate::tabs::TabBodyProps;
use crate::tabs::armor_viewer::library::ArmorLibrary;
use crate::tabs::player_tracker::live::LiveModel;
use crate::tabs::player_tracker::model::TrackerModel;
use crate::tabs::tab_menu_strings;
use crate::theme::SemanticTokensProps;
use crate::theme::palette_choice;
use crate::window_shell::DecoratedWindowProps;
use crate::window_shell::RememberGeometryProps;
use crate::window_shell::main_window_title;
use crate::windows::tactics::TacticsHost;

pub use crate::shell::dialogs::DialogHandle;
pub use crate::shell::dialogs::Dialogs;
pub use crate::shell::dialogs::HostedDialogProps;
pub use crate::shell::dialogs::focus_when_bound;

const SHEET: &str = "wt-shell";

const CSS: &str = css!(
    ".wt-shell {
        position: relative;
        display: flex;
        flex-direction: column;
        flex: 1 1 auto;
        width: 100%;
        height: 100%;
        min-width: 0;
        min-height: 0;
        background-color: var(--lui-color-surface);
        color: var(--lui-color-text);
        font-family: var(--lui-font-family);
        font-size: var(--lui-font-size);
    }
    .wt-shell__strip {
        display: flex;
        flex-direction: row;
        flex: none;
        align-items: center;
    }
    .wt-shell__tabs {
        display: flex;
        flex: 1 1 auto;
        min-width: 0;
    }
    /* The list spans the strip, so Search can stand at its end; a narrow window scrolls it. */
    .wt-shell__tabs .lui-tab-strip,
    .wt-shell__tabs .lui-tab-strip__menu-area,
    .wt-shell__tabs .lui-tab-strip__scroller {
        flex: 1 1 auto;
        min-width: 0;
    }
    .wt-shell__tabs .lui-tab-strip__track,
    .wt-shell__tabs .lui-tab-strip .lui-tab-strip__track .lui-tab-strip__list.zui-tabs__list {
        flex: 1 0 auto;
    }
    .wt-shell__tabs .lui-tab-strip .lui-tab-strip__list .lui-tab-strip__tab.wt-tab--primary {
        color: var(--lui-color-text);
        font-weight: 500;
    }
    .wt-shell__tabs .lui-tab-strip .lui-tab-strip__list .lui-tab-strip__tab.wt-tab--primary[data-state=\"active\"] {
        color: var(--lui-color-text-bright);
        font-weight: 600;
    }
    .wt-shell__tabs .lui-tab-strip .lui-tab-strip__list .lui-tab-strip__tab.wt-tab--tools {
        position: relative;
        margin-left: 12px;
    }
    .wt-shell__tabs .lui-tab-strip .lui-tab-strip__list .lui-tab-strip__tab.wt-tab--tools::before {
        content: \"\";
        position: absolute;
        left: -7px;
        top: 50%;
        width: 1px;
        height: 14px;
        margin-top: -7px;
        background-color: var(--lui-color-border-bright);
    }
    .wt-shell__tabs .lui-tab-strip .lui-tab-strip__list .lui-tab-strip__tab.wt-tab--end {
        margin-left: auto;
    }
    .wt-shell[data-compact] .wt-strip-label { display: none; }
    .wt-tab-label {
        display: flex;
        flex-direction: row;
        align-items: center;
        gap: 6px;
    }
    .wt-shell__strip-end {
        display: flex;
        flex-direction: row;
        flex: none;
        align-items: center;
        gap: 2px;
        padding: 0 4px;
    }
    .wt-shell__rule {
        flex: none;
        height: 1px;
        background-color: var(--lui-color-border-bright);
    }
    .wt-shell__page {
        position: relative;
        display: flex;
        flex: 1 1 auto;
        min-height: 0;
        min-width: 0;
    }
    .wt-tab-page {
        display: flex;
        flex-direction: column;
        flex: 1 1 auto;
        min-width: 0;
        min-height: 0;
    }
    .wt-shell__foot {
        display: flex;
        flex-direction: column;
        flex: none;
    }
    /* A band of its own under the status bar, so it reads as a notice about the build rather
       than as part of the status. */
    .wt-debug-notice {
        display: flex;
        flex-direction: row;
        flex: none;
        align-items: center;
        justify-content: center;
        gap: 4px;
        padding: 4px 8px;
        border-top: 1px solid var(--lui-color-border);
        background-color: var(--lui-color-panel);
        color: var(--wt-color-warn);
        font-size: 12px;
    }"
);

/// What dropping files, a palette entry or another tab asks the replays tab to do. Queued until
/// the replays tab takes it, which it does as it is built and whenever one arrives.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReplayRequest {
    OpenReplay(PathBuf),
    /// Lists replays dropped together in a folder tab of their own.
    ListReplays(Vec<PathBuf>),
    /// Lists the directory in a folder tab of the replays tab.
    OpenFolder(PathBuf),
    /// Lists a directory from the recent list, or says it is gone and drops it from the list.
    OpenRecentFolder(PathBuf),
    /// Plays the battle back on its minimap.
    RenderReplay(PathBuf),
    /// Renders the battle to a video in the background and puts the file on the clipboard.
    RenderToClipboard(PathBuf),
    /// Reads the open replays again, through a result mapping that has since been written.
    ReparseOpen,
}

impl ReplayRequest {
    /// Whether the replays tab comes forward for it. A clipboard render reports through messages
    /// and a reparse changes only what is already open, so the reader stays where they are.
    const fn shows_replays(&self) -> bool {
        !matches!(self, Self::RenderToClipboard(_) | Self::ReparseOpen)
    }
}

/// The palette and size the window draws in, seeded from the settings once they are read.
#[derive(Clone, Copy)]
pub struct Appearance {
    /// The saved palette.
    pub theme: RwSignal<ThemeChoice, LocalStorage>,
    /// A palette shown in place of the saved one while the settings drawer previews it.
    pub theme_preview: RwSignal<Option<ThemeChoice>, LocalStorage>,
    pub zoom: RwSignal<ZoomFactor, LocalStorage>,
    pub motion: RwSignal<MotionPreference, LocalStorage>,
}

impl Appearance {
    pub(crate) fn new() -> Self {
        Self {
            theme: RwSignal::new_local(ThemeChoice::default()),
            theme_preview: RwSignal::new_local(None),
            zoom: RwSignal::new_local(ZoomFactor::DEFAULT),
            motion: RwSignal::new_local(MotionPreference::Full),
        }
    }

    /// The palette on screen: the preview while there is one, else the saved choice.
    pub fn shown_theme(self) -> ThemeChoice {
        self.theme_preview.get().unwrap_or_else(|| self.theme.get())
    }

    /// [`Self::shown_theme`] for a reader in a secondary window, which can outlive the main window
    /// that owns the appearance. `None` once it is gone.
    pub fn try_shown_theme(self) -> Option<ThemeChoice> {
        let preview = self.theme_preview.try_get()?;
        let saved = self.theme.try_get()?;

        Some(preview.unwrap_or(saved))
    }
}

/// The main window's chrome, as one handle.
#[derive(Clone, Copy)]
pub struct Shell {
    /// The tab strip's value, which is a [`TabKey::value`].
    selected: RwSignal<String, LocalStorage>,
    directory_stats: RwSignal<Vec<DirectoryStatsTab>, LocalStorage>,
    next_directory_stats: StoredValue<u64>,
    /// Every tab's chrome, made as the tab is first shown.
    chrome: RwSignal<HashMap<TabKey, TabChrome>, LocalStorage>,
    /// The tabs shown at least once, which stay built while hidden.
    visited: RwSignal<Vec<TabKey>, LocalStorage>,
    held: RwSignal<Modifiers, LocalStorage>,
    /// Unhides NDA-hidden stats and the raw viewers. Seeded from the settings and flipped by
    /// Ctrl+Shift+D, which saves it.
    pub debug_mode: RwSignal<bool, LocalStorage>,
    /// What Ctrl+Shift+D chose before the settings loaded, which wins over the saved value.
    debug_mode_before_load: StoredValue<Option<bool>>,
    replay_requests: RwSignal<Vec<ReplayRequest>, LocalStorage>,
    pub appearance: Appearance,
    pub settings_drawer: SettingsDrawerControl,
    /// The game-data cache's maintenance jobs and what they found.
    pub cache: GameDataCacheJobs,
    pub replay_index: ReplayIndexJobs,
    pub twitch: TwitchLink,
    /// The MCP server's field input the settings did not take.
    pub mcp: McpLink,
    /// The local API's port input the settings did not take.
    pub local_api: LocalApiLink,
    pub palette: PaletteControl,
    pub dialogs: Dialogs,
    /// The tactics board's window, the layouts it starts from and the session it joins.
    pub tactics: TacticsHost,
    /// The window's collaborative session.
    pub collab: CollabHost,
    /// The Armor Viewer's ship data, which the palette lists from any tab.
    pub armor: ArmorLibrary,
    /// Session matches, watched from startup whether or not the Player Tracker is open.
    pub live: LiveModel,
    /// The players met, which Player Tracker lists and Current Match marks in the battle.
    pub tracker: TrackerModel,
    /// The game launcher, whichever tab is open. Its surfaces show only once the user opts in.
    #[cfg(target_os = "linux")]
    pub launcher: LauncherModel,
    /// Its background work's results, until [`ShellFrame`] starts listening to them.
    #[cfg(target_os = "linux")]
    launcher_events: StoredValue<Option<LauncherEvents>, LocalStorage>,
    drop_scrim: DropScrimState,
    toasts: Toasts,
    services: Services,
    update: UpdateFlow,
    recent_crash: StoredValue<Option<String>>,
    /// `None` on a platform with no clipboard.
    clipboard: StoredValue<Option<Clipboards>, LocalStorage>,
}

impl Shell {
    fn new(services: Services, appearance: Appearance, toasts: Toasts, clipboard: Option<Clipboards>) -> Self {
        let first = TabKey::App(AppTab::ReplayInspector);
        let live = LiveModel::new();
        #[cfg(target_os = "linux")]
        let (launcher, launcher_events) = LauncherModel::new(services);
        Self {
            selected: RwSignal::new_local(first.value()),
            directory_stats: RwSignal::new_local(Vec::new()),
            next_directory_stats: StoredValue::new(0),
            chrome: RwSignal::new_local(HashMap::new()),
            visited: RwSignal::new_local(vec![first]),
            held: RwSignal::new_local(Modifiers::NONE),
            debug_mode: RwSignal::new_local(false),
            debug_mode_before_load: StoredValue::new(None),
            replay_requests: RwSignal::new_local(Vec::new()),
            appearance,
            settings_drawer: SettingsDrawerControl::new(),
            cache: GameDataCacheJobs::new(),
            replay_index: ReplayIndexJobs::new(),
            twitch: TwitchLink::new(),
            mcp: McpLink::new(),
            local_api: LocalApiLink::new(),
            palette: PaletteControl::new(),
            dialogs: Dialogs::new(),
            tactics: TacticsHost::new(),
            collab: CollabHost::new(),
            armor: ArmorLibrary::new(),
            live,
            tracker: TrackerModel::new(services, live),
            #[cfg(target_os = "linux")]
            launcher,
            #[cfg(target_os = "linux")]
            launcher_events: StoredValue::new_local(Some(launcher_events)),
            drop_scrim: DropScrimState::new(),
            toasts,
            services,
            update: UpdateFlow::new(),
            recent_crash: StoredValue::new(None),
            clipboard: StoredValue::new_local(clipboard),
        }
    }

    /// The chrome of the window the caller is in. Called from a component's body.
    ///
    /// # Panics
    ///
    /// Outside the main window's shell.
    pub fn current() -> Self {
        use_local_context::<Self>().expect("a component reads the shell from inside the main window")
    }

    /// The window's messages.
    pub fn toasts(self) -> Toasts {
        self.toasts
    }

    /// Whether the shell has been unmounted, for work that can finish after its window has closed.
    pub fn is_unmounted(self) -> bool {
        self.held.try_get_untracked().is_none()
    }

    /// The window's messages, or `None` once the shell has been unmounted.
    pub fn try_toasts(self) -> Option<Toasts> {
        (!self.is_unmounted()).then_some(self.toasts)
    }

    /// The process's services, for a method called from a listener, where no context is found.
    pub fn services(self) -> Services {
        self.services
    }

    /// Puts `text` on the clipboard.
    pub fn copy_text(self, text: String) {
        self.clipboard.with_value(|clipboard| {
            if let Some(clipboard) = clipboard {
                clipboard.set_text(ClipboardKind::Standard, text);
            }
        });
    }

    fn remember_crash(self, report: String) {
        self.recent_crash.set_value(Some(report));
    }

    /// The crash report shown this session, which a bug report carries.
    pub fn recent_crash(self) -> Option<String> {
        self.recent_crash.get_value()
    }

    /// Switches the interface to `code`, and saves it.
    pub fn set_locale(self, code: LanguageCode) {
        let unchanged =
            self.services.settings.read_untracked(|settings| settings.locale.as_deref() == Some(code.as_str()));
        if unchanged == Some(true) {
            return;
        }

        self.services.locale.choose(code.clone());
        self.services.game_data.set_locale(code.clone());
        self.services.settings.edit(keys::LOCALE, |settings| {
            settings.locale = Some(code.as_str().to_owned());
            code.as_str().to_owned()
        });
    }

    /// Flips debug mode, and saves it. Before the settings load, the choice is held for
    /// [`startup::apply`] to save over the loaded value.
    pub fn toggle_debug_mode(self) {
        let on = !self.debug_mode.get_untracked();
        self.debug_mode.set(on);
        if self.services.settings.read_untracked(|_| ()).is_none() {
            self.debug_mode_before_load.set_value(Some(on));
            return;
        }
        self.save_debug_mode(on);
    }

    /// Takes what Ctrl+Shift+D chose before the settings loaded.
    fn take_debug_mode_before_load(self) -> Option<bool> {
        let chosen = self.debug_mode_before_load.get_value();
        self.debug_mode_before_load.set_value(None);
        chosen
    }

    fn save_debug_mode(self, on: bool) {
        self.services.settings.edit(keys::DEBUG_MODE, |settings| {
            settings.debug_mode = on;
            on
        });
    }

    /// Adopts what may be shared, and saves it.
    pub fn adopt_data_sharing(self, mode: DataSharingMode) {
        self.services.settings.edit(keys::DATA_SHARING_MODE, |settings| {
            settings.data_sharing = mode;
            mode
        });
        // The older bool beside it, which the mode is reconciled against on load: writing only
        // the mode would have that reconcile undo this choice on the next start.
        self.services.settings.save(keys::SEND_REPLAY_DATA, &mode.shares_anything());
    }

    /// The selected tab.
    pub fn selected(self) -> Option<TabKey> {
        TabKey::parse(&self.selected.get())
    }

    pub fn selected_untracked(self) -> Option<TabKey> {
        TabKey::parse(&self.selected.get_untracked())
    }

    /// Shows `tab`. The strip and the drawer beside it are one surface, so choosing a tab shuts
    /// the drawer.
    pub fn select(self, tab: TabKey) {
        self.settings_drawer.close();
        self.selected.set(tab.value());
    }

    /// Every tab, left to right, with each directory's stats beside the session's.
    pub fn tab_order(self) -> Vec<TabKey> {
        let directories = self.directory_stats.get();
        let mut order = Vec::new();
        for tab in AppTab::ALL {
            order.push(TabKey::App(tab));
            if tab == AppTab::Stats {
                order.extend(directories.iter().map(|directory| TabKey::DirectoryStats(directory.id)));
            }
        }

        order
    }

    /// The directory stats tab `id`, while it is open.
    pub fn directory_stats(self, id: DirectoryStatsId) -> Option<DirectoryStatsTab> {
        self.directory_stats.get().into_iter().find(|tab| tab.id == id)
    }

    /// Opens a stats tab over the replays in `root`, or shows the one already open for it.
    pub fn open_directory_stats(self, root: PathBuf) {
        let root = tabs::canonical_root(&root);
        let open = self.directory_stats.get_untracked().into_iter().find(|tab| tab.root == root);
        if let Some(open) = open {
            self.select(TabKey::DirectoryStats(open.id));
            return;
        }

        let id = DirectoryStatsId(self.next_directory_stats.get_value());
        self.next_directory_stats.update_value(|next| *next += 1);
        self.directory_stats.update(|tabs| tabs.push(DirectoryStatsTab { id, root }));
        self.select(TabKey::DirectoryStats(id));
    }

    /// Drops the tab, which stops its read.
    pub fn close_directory_stats(self, id: DirectoryStatsId) {
        let key = TabKey::DirectoryStats(id);
        self.directory_stats.update(|tabs| tabs.retain(|tab| tab.id != id));
        self.visited.update(|visited| visited.retain(|tab| *tab != key));
        self.chrome.update(|chrome| {
            chrome.remove(&key);
        });
        if self.selected_untracked() == Some(key) {
            self.select(TabKey::App(AppTab::Stats));
        }
    }

    /// The chrome of `tab`, made the first time it is asked for.
    pub fn chrome_of(self, tab: TabKey) -> TabChrome {
        if let Some(chrome) = self.chrome.with_untracked(|chrome| chrome.get(&tab).copied()) {
            return chrome;
        }

        let chrome = TabChrome::new();
        self.chrome.update(|all| {
            all.insert(tab, chrome);
        });
        chrome
    }

    /// The selected tab's chrome, once it has been built. Reactive, so a reader sees a tab's
    /// chrome once its page is first built.
    pub fn selected_chrome(self) -> Option<TabChrome> {
        let tab = self.selected()?;
        self.chrome.with(|chrome| chrome.get(&tab).copied())
    }

    /// The modifier keys held down in the window.
    pub fn held_modifiers(self) -> Modifiers {
        self.held.get()
    }

    fn sync_held(self, modifiers: Modifiers) {
        if self.held.get_untracked() != modifiers {
            self.held.set(modifiers);
        }
    }

    /// Asks the replays tab to carry out `request`, and shows it unless the request runs in the
    /// background.
    pub fn request_replay(self, request: ReplayRequest) {
        let shows = request.shows_replays();
        self.replay_requests.update(|requests| requests.push(request));
        if shows {
            self.select(TabKey::App(AppTab::ReplayInspector));
        }
    }

    /// Takes every waiting request, oldest first, subscribing to the next one.
    pub fn take_replay_requests(self) -> Vec<ReplayRequest> {
        if self.replay_requests.get().is_empty() {
            return Vec::new();
        }
        let mut taken = Vec::new();
        self.replay_requests.update(|requests| taken = std::mem::take(requests));

        taken
    }

    /// Applies `zoom` to the window and saves it.
    pub fn set_zoom(self, zoom: ZoomFactor) {
        crate::zoom::apply(self.services, self.appearance, zoom);
    }

    /// Shows `choice` and saves it.
    pub fn set_theme(self, choice: ThemeChoice) {
        let services = self.services;
        self.appearance.theme_preview.set(None);
        self.appearance.theme.set(choice);
        services.settings.edit(wows_toolkit_viewmodel::settings::keys::THEME, |settings| {
            settings.theme = choice;
            choice
        });
    }

    /// Does what dropping files on the window asked for.
    fn apply_drop(self, intent: DropIntent) {
        if let Some(refusal) = intent.refusal() {
            self.toasts.warn(refusal);
        }

        let DropIntent { mut replays, folders, skipped: _ } = intent;
        for folder in folders {
            self.request_replay(ReplayRequest::OpenFolder(folder));
        }
        match replays.len() {
            0 => {}
            1 => self.request_replay(ReplayRequest::OpenReplay(replays.remove(0))),
            _ => self.request_replay(ReplayRequest::ListReplays(replays)),
        }
    }

    /// Notes files dragged over the window, for the scrim.
    pub fn drag_entered(self, paths: Vec<PathBuf>) {
        self.drop_scrim.enter(paths);
    }

    /// Takes the scrim down, for a drag that left the window.
    pub fn drag_left(self) {
        self.drop_scrim.leave();
    }

    /// Takes files dropped on the window.
    pub fn dropped(self, paths: Vec<PathBuf>) {
        self.drop_scrim.leave();
        spawn_local(async move {
            let intent = drop::classify(paths).await;
            self.apply_drop(intent);
        });
    }
}

/// Everything in the main window: the theme, the messages and the shell.
#[component]
pub fn AppRoot(
    /// The shared runtime, or `None` when it could not be started.
    runtime: Option<Arc<Runtime>>,
    /// The geometry the window opened with.
    #[prop(optional)]
    opened_with: Option<wows_toolkit_config::WindowSettings>,
) -> impl IntoView {
    Services::provide(runtime);
    let appearance = Appearance::new();
    provide_local_context(appearance);

    let choice = Signal::derive_local(move || palette_choice(appearance.shown_theme()));
    let shown = Signal::derive_local(move || appearance.shown_theme());
    let motion = Signal::derive_local(move || appearance.motion.get());
    let zoom = Signal::derive_local(move || crate::zoom::to_window(appearance.zoom.get()));

    view! {
        ThemeRoot(choice = choice, motion = motion, zoom = zoom) {
            SemanticTokens(choice = shown)
            // Clear of the controls at the end of the tab strip, which a launch is pressed from.
            ToastHost(corner = ToastCorner::BottomRight) {
                DecoratedWindow(title = main_window_title()) {
                    ShellFrame(appearance = appearance, opened_with = opened_with)
                }
            }
        }
    }
}

/// The main window's contexts and theme around `children` alone, for a component's tests.
#[cfg(test)]
#[component]
pub(crate) fn ShellHarness(theme: ThemeChoice, children: zgui::view::Children) -> impl IntoView {
    Services::provide(None);
    let appearance = Appearance::new();
    appearance.theme.set(theme);
    provide_local_context(appearance);
    let choice = Signal::derive_local(move || palette_choice(appearance.shown_theme()));
    let shown = Signal::derive_local(move || appearance.shown_theme());

    view! {
        ThemeRoot(choice = choice) {
            SemanticTokens(choice = shown)
            ToastHost(corner = ToastCorner::BottomRight) {
                HarnessShell(appearance = appearance) {{children.into_view_once()}}
            }
        }
    }
}

#[cfg(test)]
#[component]
fn HarnessShell(appearance: Appearance, children: zgui::view::Children) -> impl IntoView {
    let services = Services::current();
    let toasts = Toasts::current().expect("HarnessShell is placed inside ToastHost");
    let shell = Shell::new(services, appearance, toasts, None);
    provide_local_context(shell);
    crate::tabs::player_tracker::begin(shell);

    view! { column(style = "width: 100%; height: 100%") {{children.into_view_once()}} }
}

/// The shell itself, inside the window's message host.
#[component]
fn ShellFrame(appearance: Appearance, opened_with: Option<wows_toolkit_config::WindowSettings>) -> impl IntoView {
    install_stylesheet(SHEET, CSS);
    let services = Services::current();
    let toasts = Toasts::current().expect("ShellFrame is placed inside ToastHost, which publishes its messages");
    let shell = Shell::new(services, appearance, toasts, try_use_clipboard());
    provide_local_context(shell);
    #[cfg(test)]
    crate::interaction_tests::capture_shell(shell);

    startup::begin(services, shell);
    watch_auto_export_dir(shell);
    supervision::begin(services);
    shell.tactics.begin(services);
    shell.collab.begin(shell);
    shell.armor.begin(services);
    shell.live.follow_install(services);
    crate::tabs::player_tracker::begin(shell);
    #[cfg(target_os = "linux")]
    if let Some(events) = shell.launcher_events.try_update_value(Option::take).flatten() {
        crate::launcher::begin(shell, shell.launcher, events);
    }
    shell.begin_mcp();
    shell.begin_local_api();
    follow_selection(shell);
    let root = NodeRef::new();
    // Messages stand above the status bar and the debug notice under it.
    let foot = NodeRef::new();
    toasts.stand_above(foot);
    hear_unfocused_keys(root);
    follow_held_modifiers(shell, root);
    crate::zoom::hear_zoom_keys(root, services, appearance, toasts);

    // A window that loses focus never sees the release of a key held as it went.
    let window_focused = try_use_window().map(|window| window.focused());
    let releasing = RenderEffect::new(move |_| {
        if window_focused.is_some_and(|focused| !focused.get()) {
            shell.held.set(Modifiers::NONE);
        }
    });
    on_cleanup_local(move || drop(releasing));

    let locale = services.locale;
    let on_close_tab = move |id: DirectoryStatsId| UnsyncCallback::new(move |()| shell.close_directory_stats(id));
    let chosen_tab = Binding::controlled(shell.selected, move |value: String| {
        let Some(tab) = TabKey::parse(&value) else { return };
        shell.select(tab);
    });
    let strip_strings = tab_menu_strings(locale);
    let fit = StripFit::new();
    let compact = fit.compact(shell, locale);

    view! {
        column(
            class = "wt-shell",
            attr:data-testid = "app-root",
            attr:data-compact = move || compact.get().then(String::new),
            node_ref = root,
            on:key_down = move |ev| {
                let modifiers = ev.modifiers;
                if shell_shortcut(shell, ev, modifiers) {
                    ev.prevent_default();
                    ev.stop_propagation();
                }
            },
            on:drag_enter = move |ev| shell.drag_entered(ev.data.paths.clone()),
            on:drag_leave = move |_| shell.drag_left(),
            on:drop = move |ev| shell.dropped(ev.data.paths.clone())
        ) {
            row(class = "wt-shell__strip", node_ref = fit.strip) {
                box(class = "wt-shell__tabs", node_ref = fit.tabs) {
                    TabStrip(value = chosen_tab, label = "Tabs", strings = strip_strings, attr:data-testid = "app-tabs") {
                        for tab in move || shell.tab_order(), key = |tab: &TabKey| *tab {
                            {match tab {
                                TabKey::App(app_tab) => AnyView::new(view! {
                                    TabStripTab(
                                        value = tab.value(),
                                        class = tab_class(app_tab),
                                        a11y:label = locale.text(app_tab.label_key()),
                                        attr:data-testid = tab.value()
                                    ) {
                                        row(class = "wt-tab-label", node_ref = fit.label_of(app_tab)) {
                                            AppIcon(glyph = app_tab.glyph())
                                            text(class = label_class(app_tab)) {{locale.text(app_tab.label_key())}}
                                        }
                                    }
                                }),
                                TabKey::DirectoryStats(id) => AnyView::new(view! {
                                    TabStripTab(
                                        value = tab.value(),
                                        on_close = on_close_tab(id),
                                        close_label = Signal::derive_local(locale.text("ui-tabs-close_directory_stats")),
                                        a11y:label = move || {
                                            locale.track();
                                            shell.directory_stats(id).map(|tab| tab.label()).unwrap_or_default()
                                        },
                                        attr:data-testid = tab.value()
                                    ) {
                                        Tooltip {
                                            TooltipTrigger {
                                                row(class = "wt-tab-label") {
                                                    AppIcon(glyph = AppTab::Stats.glyph())
                                                    text(class = "wt-strip-label") {{move || {
                                                        locale.track();
                                                        shell.directory_stats(id).map(|tab| tab.label()).unwrap_or_default()
                                                    }}}
                                                }
                                            }
                                            TooltipContent {{move || {
                                                shell.directory_stats(id).map(|tab| shown_path(&tab.root)).unwrap_or_default()
                                            }}}
                                        }
                                    }
                                }),
                            }}
                        }
                    }
                }
                row(class = "wt-shell__strip-end") {
                    {strip_play_control(shell)}
                    SettingsButton(shell = shell)
                    AppMenu(shell = shell)
                }
            }
            // The rule under the strip, in the tone meant to be seen: it separates the chrome
            // from the page rather than two greys meeting.
            box(class = "wt-shell__rule")
            // The drawer covers the page below the strip, not the strip, so the tabs and the gear
            // stay where they are while it is open.
            box(class = "wt-shell__page") {
                WorkspaceInset {
                    TabPages(shell = shell)
                }
                SettingsDrawer(shell = shell)
            }
            column(class = "wt-shell__foot", node_ref = foot) {
                ShellStatusBar(shell = shell)
                Show(when = move || shell.debug_mode.get()) {
                    row(class = "wt-debug-notice", attr:data-testid = "app-debug-notice") {
                        AppIcon(glyph = wows_toolkit_icons::Glyph::TriangleAlert)
                        text {{locale.text("ui-app-debug_build")}}
                        AppIcon(glyph = wows_toolkit_icons::Glyph::TriangleAlert)
                    }
                }
            }
            DropScrim(state = shell.drop_scrim)
            DialogHost(dialogs = shell.dialogs)
            CommandPalette(shell = shell)
            RememberGeometry(kind = wows_toolkit_config::WindowKind::Main, opened_with = opened_with)
        }
    }
}

/// The two tabs read most are drawn larger, apart from the tools; Search ends the strip.
const fn tab_class(tab: AppTab) -> &'static str {
    match tab {
        AppTab::ReplayInspector | AppTab::CurrentMatch => "wt-tab--primary",
        AppTab::Stats => "wt-tab--tools",
        AppTab::Search => "wt-tab--end",
        AppTab::PlayerTracker | AppTab::ArmorViewer | AppTab::Unpacker => "",
    }
}

/// The primary tabs keep their names however narrow the window; the rest show their icons alone
/// when the names do not fit.
const fn label_class(tab: AppTab) -> &'static str {
    match tab {
        AppTab::ReplayInspector | AppTab::CurrentMatch => "",
        AppTab::Stats | AppTab::PlayerTracker | AppTab::ArmorViewer | AppTab::Unpacker | AppTab::Search => {
            "wt-strip-label"
        }
    }
}

/// Measures whether every name on the strip fits beside its icon.
#[derive(Clone, Copy)]
struct StripFit {
    strip: NodeRef,
    tabs: NodeRef,
    first: NodeRef,
    /// The two tools ahead of Search, whose labels are as far apart as two packed tabs.
    before_last: NodeRef,
    last: NodeRef,
    search: NodeRef,
}

impl StripFit {
    fn new() -> Self {
        Self {
            strip: NodeRef::new(),
            tabs: NodeRef::new(),
            first: NodeRef::new(),
            before_last: NodeRef::new(),
            last: NodeRef::new(),
            search: NodeRef::new(),
        }
    }

    fn label_of(self, tab: AppTab) -> NodeRef {
        match tab {
            AppTab::ReplayInspector => self.first,
            AppTab::ArmorViewer => self.before_last,
            AppTab::Unpacker => self.last,
            AppTab::Search => self.search,
            AppTab::CurrentMatch | AppTab::Stats | AppTab::PlayerTracker => NodeRef::new(),
        }
    }

    /// Whether the names are hidden. The width the strip needs is read while they show, so hiding
    /// them cannot make them seem to fit again; a change of language, zoom or tabs reads it anew.
    fn compact(self, shell: Shell, locale: Locale) -> RwSignal<bool, LocalStorage> {
        let compact = RwSignal::new_local(false);
        let needed = StoredValue::new(None::<f32>);
        let strip = self.strip.observe_border_size();
        let tabs = self.tabs.observe_border_size();
        let [first, before_last, last, search] =
            [self.first, self.before_last, self.last, self.search].map(|label| label.observe_border_box());
        let zoom = try_use_window().map(|window| window.zoom());

        let resetting = RenderEffect::new(move |_| {
            locale.track();
            let _ = zoom.map(|zoom| zoom.get());
            let _ = shell.tab_order();
            needed.set_value(None);
            compact.set(false);
        });
        let fitting = RenderEffect::new(move |_| {
            let Some(width) = strip.get().map(|size| size.width.0) else { return };
            if needed.get_value().is_none() && !compact.get_untracked() {
                let (Some(tabs), Some(first), Some(before_last), Some(last), Some(search)) =
                    (tabs.get(), first.get(), before_last.get(), last.get(), search.get())
                else {
                    return;
                };
                let right = |rect: &Rect<DevicePx, Device>| rect.origin.x.0 + rect.size.width.0;
                let packed = last.origin.x.0 - right(&before_last);
                let slack = (search.origin.x.0 - right(&last) - packed).max(0.0);
                let content = right(&search) - first.origin.x.0 + packed - slack;
                needed.set_value(Some(content + width - tabs.width.0));
            }
            let fits = needed.get_value().is_none_or(|needed| width + 0.5 >= needed);
            if compact.get_untracked() == fits {
                compact.set(!fits);
            }
        });
        on_cleanup_local(move || {
            drop(resetting);
            drop(fitting);
        });

        compact
    }
}

/// The launcher's Play control, on Linux; nothing elsewhere.
fn strip_play_control(shell: Shell) -> AnyView {
    #[cfg(target_os = "linux")]
    return AnyView::new(view! { PlayControl(shell = shell, model = shell.launcher) });
    #[cfg(not(target_os = "linux"))]
    {
        let _ = shell;
        AnyView::new(())
    }
}

/// Every tab shown so far, each built once and hidden while another is selected, so a tab keeps
/// what the reader did in it.
#[component]
fn TabPages(shell: Shell) -> impl IntoView {
    view! {
        for tab in move || shell.visited.get(), key = |tab: &TabKey| *tab {
            box(
                class = "wt-tab-page",
                attr:data-testid = format!("tab-page-{}", tab.value()),
                style:display = move || (shell.selected() != Some(tab)).then(|| "none".to_owned())
            ) {
                TabPage(shell = shell, tab = tab)
            }
        }
    }
}

/// One tab's content, with its chrome published to it.
#[component]
fn TabPage(shell: Shell, tab: TabKey) -> impl IntoView {
    shell.chrome_of(tab).provide();

    view! { TabBody(tab = tab) }
}

/// Builds a tab the first time it is selected.
fn follow_selection(shell: Shell) {
    let visiting = RenderEffect::new(move |_| {
        let Some(tab) = shell.selected() else { return };
        if !shell.visited.get_untracked().contains(&tab) {
            shell.visited.update(|visited| visited.push(tab));
        }
    });
    on_cleanup_local(move || drop(visiting));
}

/// Lets the shell's own shortcuts work before anything in the window has focus.
fn hear_unfocused_keys(root: NodeRef) {
    let held = StoredValue::new_local(None);
    let registering = RenderEffect::new(move |_| {
        if root.get().is_some() && held.with_value(Option::is_none) {
            held.set_value(Some(root.window_shortcut()));
        }
    });
    on_cleanup_local(move || {
        drop(registering);
        held.set_value(None);
    });
}

/// Follows the held modifier keys on the window root's capture leg, so a key pressed or released
/// in an overlay, or under a handler that stops propagation, still reaches the shell. A key
/// pressed while another window had focus is only seen on the pointer's events.
fn follow_held_modifiers(shell: Shell, root: NodeRef) {
    let guards = StoredValue::new_local(Vec::<ListenerGuard>::new());
    let attaching = RenderEffect::new(move |_| {
        if root.get().is_none() || guards.with_value(|held| !held.is_empty()) {
            return;
        }
        let Some(window) = root.window_root() else {
            return;
        };

        let mut held = Vec::new();
        held.extend(window.listen(
            events::KEY_DOWN,
            ListenerOptions::CAPTURE,
            move |ev: &mut EventCx<'_, events::KeyDown>| shell.sync_held(ev.modifiers),
        ));
        held.extend(window.listen(
            events::KEY_UP,
            ListenerOptions::CAPTURE,
            move |ev: &mut EventCx<'_, events::KeyUp>| shell.sync_held(ev.modifiers),
        ));
        held.extend(window.listen(
            events::POINTER_DOWN,
            ListenerOptions::CAPTURE,
            move |ev: &mut EventCx<'_, events::PointerDown>| shell.sync_held(ev.modifiers),
        ));
        held.extend(window.listen(
            events::POINTER_MOVE,
            ListenerOptions::CAPTURE,
            move |ev: &mut EventCx<'_, events::PointerMove>| shell.sync_held(ev.modifiers),
        ));
        guards.set_value(held);
    });
    on_cleanup_local(move || {
        drop(attaching);
        guards.set_value(Vec::new());
    });
}

/// Runs the window-wide shortcut `key` with `modifiers` is, and says whether it was one.
fn shell_shortcut(shell: Shell, key: &zgui::vocab::KeyEvent, modifiers: Modifiers) -> bool {
    if key.repeat || !modifiers.primary() || modifiers.alt() {
        return false;
    }

    let Key::Character(text) = &key.key_without_modifiers else {
        return false;
    };
    match (modifiers.shift(), text.to_lowercase().as_str()) {
        (true, "d") => {
            shell.toggle_debug_mode();
            true
        }
        // In the Armor Viewer, ctrl+p goes straight to the ship list.
        (false, "p") if shell.selected_untracked() == Some(TabKey::App(AppTab::ArmorViewer)) => {
            shell.palette.open_mode(wows_toolkit_viewmodel::palette::PaletteMode::ArmorShips);
            true
        }
        // Either opens the palette.
        (false, "k" | "p") => {
            shell.palette.open_root();
            true
        }
        (false, ",") => {
            shell.settings_drawer.toggle();
            true
        }
        _ => false,
    }
}

//! The Armor Viewer tab's state: its panes and which is active, the dock they are laid out in,
//! what the panes share, the options rail, and the loads that fill a pane.
//!
//! A selection always loads into the active pane, captured as the load starts, so a pane switch
//! while it runs cannot redirect it. Each pane's viewport lives under an owner of its own, which
//! is disposed as the pane's tab closes: that cancels the pane's load and releases its meshes.
//!
//! Loads run off the UI thread with a job on the status bar. The first stage is shown as it lands
//! and the viewport runs the rest of the scene in the background.

use std::collections::BTreeMap;
use std::collections::HashMap;
use std::collections::HashSet;
use std::rc::Rc;
use std::sync::Arc;

use landaire_ui::DockRegion;
use landaire_ui::DockState;
use landaire_ui::DockTarget;
use landaire_ui::Edge;
use landaire_ui::GroupId;
use landaire_ui::PanelEntry;
use landaire_ui::PanelId;
use landaire_ui::PanelKind;
use landaire_ui::PanelRegistry;
use landaire_ui::SplitAxis;
use wows_replays::types::GameClock;
use wows_toolkit_armor::load_model::ModelLoadRequest;
use wows_toolkit_armor::load_model::ProblemReason;
use wows_toolkit_armor::load_model::SceneProblem;
use wows_toolkit_armor::load_model::load_model_scene;
use wows_toolkit_armor::load_ship;
use wows_toolkit_armor::load_ship::ShipLoadError;
use wows_toolkit_armor::model_refs::HardpointTarget;
use wows_toolkit_armor::model_refs::OpenTarget;
use wows_toolkit_armor::model_refs::ShipPartRef;
use wows_toolkit_armor::scene_load::FirstStage;
use wows_toolkit_armor::scene_load::LoadCancel;
use wows_toolkit_armor::viewport::renderer::HighlightDepth;
use wows_toolkit_config::queries::ArmorViewerDefaultsRow;
use wows_toolkit_config::queries::SavedLighting;
use wows_toolkit_replay_data::replay_render::armor::ArmorFollowed;
use wows_toolkit_replay_data::replay_render::armor::ShowArmor;
use wows_toolkit_viewmodel::armor::options_panel::OptionSection;
use wows_toolkit_viewmodel::armor::options_panel::OptionSectionsOpen;
use wows_toolkit_viewmodel::armor::options_panel::OptionsLayout;
use wows_toolkit_viewmodel::armor::options_panel::OptionsTab;
use wows_toolkit_viewmodel::armor::options_panel::TabMatches;
use wows_toolkit_viewmodel::armor::penetration::Ifhe;
use wows_toolkit_viewmodel::settings::XrayHighlight;
use wows_toolkit_viewmodel::settings::keys;
use wowsunpack::export::model_catalog::ModelPath;
use wowsunpack::game_types::GameParamId;
use wt_translations::t;
use zgui::reactive::LocalStorage;
use zgui::reactive::Owner;
use zgui::reactive::RwSignal;
use zgui::reactive::StoredValue;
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
use zgui::task::spawn_local;

use crate::long_job::JobError;
use crate::long_job::long_job;
use crate::services::Job;
use crate::services::Services;
use crate::tabs::armor_viewer::library::ArmorBundle;
use crate::tabs::armor_viewer::library::ArmorLibrary;
use crate::tabs::armor_viewer::library::FeedSource;
use crate::tabs::armor_viewer::library::PlaybackSeek;
use crate::tabs::armor_viewer::options::TextureFocus;
use crate::tabs::armor_viewer::panels::incoming::IncomingFire;
use crate::tabs::armor_viewer::panels::legend::LegendState;
use crate::tabs::armor_viewer::panels::pen::PenetrationState;
use crate::tabs::armor_viewer::sidebar::CommonPaneSettings;
use crate::tabs::armor_viewer::viewport::ArmorViewportState;
use crate::tabs::armor_viewer::viewport::CastShell;
use crate::tabs::armor_viewer::viewport::CopiedView;
use crate::tabs::armor_viewer::viewport::LoadGeneration;
use crate::tabs::armor_viewer::viewport::OpeningLayer;
use crate::tabs::armor_viewer::viewport::SceneSource;
use crate::tabs::armor_viewer::viewport::ViewportChange;

/// Names one pane for as long as it is open.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PaneId(u64);

impl PaneId {
    const PANEL_PREFIX: &str = "armor-pane-";

    /// The dock panel the pane is shown in.
    pub fn panel_id(self) -> PanelId {
        PanelId::new(format!("{}{}", Self::PANEL_PREFIX, self.0))
    }

    /// The pane shown in `panel`, if it is a pane's panel.
    pub fn from_panel(panel: &PanelId) -> Option<Self> {
        panel.as_str().strip_prefix(Self::PANEL_PREFIX)?.parse().ok().map(Self)
    }
}

/// Which side of the active pane a comparison split opens on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PaneSplit {
    /// Side by side, which compares two ships' beams.
    #[default]
    SideBySide,
    /// One above the other, which compares their lengths.
    Stacked,
}

impl PaneSplit {
    fn edge(self) -> Edge {
        match self {
            Self::SideBySide => Edge::Right,
            Self::Stacked => Edge::Bottom,
        }
    }

    fn axis(self) -> SplitAxis {
        match self {
            Self::SideBySide => SplitAxis::Horizontal,
            Self::Stacked => SplitAxis::Vertical,
        }
    }
}

/// Where a new pane opens, from the active pane.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanePlace {
    /// In a split of its own beside the active pane's group, on the side [`PaneSplit`] names.
    Split,
    /// As another tab of the active pane's group.
    Tab,
}

/// Where the active pane sits among the panes, as the reader counts them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PanePosition {
    /// From 1.
    pub number: usize,
    pub count: usize,
}

/// One pane: its viewport and the owner its viewport lives under.
#[derive(Clone)]
pub struct Pane {
    pub id: PaneId,
    pub viewport: ArmorViewportState,
    owner: Owner,
}

/// Which group each docked pane is in, and the pane each group shows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DockShown {
    groups: HashMap<PaneId, GroupId>,
    shown: BTreeMap<GroupId, PaneId>,
}

impl DockShown {
    /// Tracked.
    fn of(dock: DockState) -> Self {
        let mut groups = HashMap::new();
        let mut shown = BTreeMap::new();
        for entry in dock.panels() {
            let (Some(pane), Some(group)) = (PaneId::from_panel(&entry.id), dock.group_of(&entry.id)) else {
                continue;
            };
            groups.insert(pane, group);
            if let Some(showing) = dock.active_panel(group).as_ref().and_then(PaneId::from_panel) {
                shown.insert(group, showing);
            }
        }

        Self { groups, shown }
    }
}

/// A ship load started into one pane.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct StartedLoad {
    pane: PaneId,
    generation: LoadGeneration,
}

/// Hits a replay asked to see, held for the one load that will show them. Playback moving while it
/// runs replaces them, so the ship lands showing where playback has reached.
struct PendingHits {
    param_index: String,
    load: StartedLoad,
    hits: Vec<wows_replay_insights::timeline::PreExtractedHit>,
    health: Option<f32>,
}

/// The replay viewport a pane was shown from, whose playback moves that pane's hits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Following {
    source: FeedSource,
    pane: PaneId,
}

/// What decides the ship a trajectory cast fires and its shell, and how a burst's plates are
/// shaded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CastKey {
    firing_ship: Option<String>,
    firing_shell: Option<usize>,
    /// The first ship the checker holds, which fires when none is chosen.
    first_ship: Option<String>,
    ifhe: bool,
}

/// The tab's state, as one `Copy` handle.
#[derive(Clone, Copy)]
pub struct ArmorWorkspace {
    pub services: Services,
    pub library: ArmorLibrary,
    /// Where the panes are laid out, each a tab.
    pub dock: DockState,
    /// Every open pane, in the order they were opened.
    panes: RwSignal<Vec<Pane>, LocalStorage>,
    /// The tab's owner. Panes are its children whatever owner a compare or close runs under, so
    /// they are disposed with the tab and not with the control that asked for them.
    owner: StoredValue<Owner>,
    active: RwSignal<PaneId, LocalStorage>,
    next_pane: StoredValue<u64>,
    /// Which side of the active pane a comparison split opens on.
    pub split: RwSignal<PaneSplit, LocalStorage>,
    mirror_cameras: RwSignal<bool, LocalStorage>,
    sync_options: RwSignal<bool, LocalStorage>,
    /// What a model opened in a pane shows first. Persisted under `MODEL_VIEWER_SHOW_ARMOR`.
    pub opening_layer: RwSignal<OpeningLayer, LocalStorage>,
    /// Set once the reader picks the opening layer, which the saved setting read after must not undo.
    opening_layer_picked: StoredValue<bool>,
    /// When a part hovered in the view shows its highlight through what is in front of it.
    /// Persisted under `MODEL_VIEWER_XRAY_HIGHLIGHT`.
    pub xray_highlight: RwSignal<XrayHighlight, LocalStorage>,
    /// Set once the reader picks the x-ray mode, which the saved setting read after must not undo.
    xray_highlight_picked: StoredValue<bool>,
    /// Whose hardpoints are marked, as the sidebar's checkboxes left them.
    pub hardpoints: RwSignal<Rc<HashSet<HardpointTarget>>, LocalStorage>,
    /// Set once a ship has been shown, which the legend and the held-key modes wait for.
    pub ship_loaded: RwSignal<bool, LocalStorage>,
    pending_hits: StoredValue<Option<PendingHits>, LocalStorage>,
    /// The replay viewport whose playback the viewer shows, and the pane it is shown in. Another
    /// viewport's moves are not this ship's.
    following: StoredValue<Option<Following>, LocalStorage>,
    /// What was fired at the ship on screen. Empty for a ship opened from the catalogue.
    pub incoming: RwSignal<IncomingFire, LocalStorage>,
    /// Where the playback feeding the viewer has reached.
    pub playback_at: RwSignal<Option<GameClock>, LocalStorage>,
    /// Moves that playback.
    seek: StoredValue<Option<PlaybackSeek>, LocalStorage>,
    pub pen: RwSignal<PenetrationState, LocalStorage>,
    pub legend: RwSignal<LegendState, LocalStorage>,
    /// Whether the ships list is open, which the status bar toggles.
    pub sidebar_open: RwSignal<bool, LocalStorage>,
    /// Whether the options rail is open, which the status bar toggles.
    pub options_open: RwSignal<bool, LocalStorage>,
    /// The options tab the reader chose. A search shows another while this one holds no match.
    pub options_tab: RwSignal<OptionsTab, LocalStorage>,
    pub sections: RwSignal<OptionSectionsOpen, LocalStorage>,
    /// How many tools and sections a search kept in each tab, as the rail last built them. `None`
    /// while nothing is searched for.
    pub options_matches: RwSignal<Option<TabMatches>, LocalStorage>,
    /// Set once the reader picks a tab or folds a section, which the saved layout read after must
    /// not undo.
    options_layout_picked: StoredValue<bool>,
    pub options_filter: RwSignal<String, LocalStorage>,
    /// The pane and scene the options rail was last built for, held here rather than in the rail,
    /// which is let go while it is closed, so reopening it is not taken for a new scene.
    pub options_scene: StoredValue<Option<(PaneId, Option<usize>)>>,
    pub zone_filter: RwSignal<String, LocalStorage>,
    pub part_filter: RwSignal<String, LocalStorage>,
    /// The pen checker's ship search, held here so folding the section keeps it.
    pub pen_search: RwSignal<String, LocalStorage>,
    /// The mesh whose material the textures section shows open, as the viewport menu chose it.
    pub texture_focus: RwSignal<Option<TextureFocus>, LocalStorage>,
    /// The scenes whose textures are being read, by scene identity. A read ends by leaving it.
    pub texture_reads: RwSignal<HashSet<usize>, LocalStorage>,
}

impl ArmorWorkspace {
    /// The tab's state, with one empty pane. Called from the tab's body.
    pub fn new(services: Services, library: ArmorLibrary) -> Self {
        let workspace = Self {
            services,
            library,
            dock: DockState::new(PanelRegistry::new()),
            panes: RwSignal::new_local(Vec::new()),
            owner: StoredValue::new(Owner::current().expect("a component body runs under an owner")),
            active: RwSignal::new_local(PaneId(0)),
            next_pane: StoredValue::new(0),
            split: RwSignal::new_local(PaneSplit::default()),
            mirror_cameras: RwSignal::new_local(false),
            sync_options: RwSignal::new_local(false),
            opening_layer: RwSignal::new_local(OpeningLayer::default()),
            opening_layer_picked: StoredValue::new(false),
            xray_highlight: RwSignal::new_local(XrayHighlight::default()),
            xray_highlight_picked: StoredValue::new(false),
            hardpoints: RwSignal::new_local(Rc::new(HashSet::new())),
            ship_loaded: RwSignal::new_local(false),
            pending_hits: StoredValue::new_local(None),
            following: StoredValue::new_local(None),
            incoming: RwSignal::new_local(IncomingFire::default()),
            playback_at: RwSignal::new_local(None),
            seek: StoredValue::new_local(None),
            pen: RwSignal::new_local(PenetrationState::default()),
            legend: RwSignal::new_local(LegendState::default()),
            sidebar_open: RwSignal::new_local(true),
            options_open: RwSignal::new_local(true),
            options_tab: RwSignal::new_local(OptionsTab::default()),
            sections: RwSignal::new_local(OptionSectionsOpen::default()),
            options_matches: RwSignal::new_local(None),
            options_layout_picked: StoredValue::new(false),
            options_filter: RwSignal::new_local(String::new()),
            options_scene: StoredValue::new(None),
            zone_filter: RwSignal::new_local(String::new()),
            part_filter: RwSignal::new_local(String::new()),
            pen_search: RwSignal::new_local(String::new()),
            texture_focus: RwSignal::new_local(None),
            texture_reads: RwSignal::new_local(HashSet::new()),
        };
        super::dock::register(workspace);
        let first = workspace.fresh_pane();
        workspace.active.set(first.id);
        workspace.place_pane(first, DockTarget::Region(DockRegion::Center));

        workspace
    }

    /// Every pane, in the order they were opened. Tracked.
    pub fn panes(self) -> Vec<Pane> {
        self.panes.get()
    }

    pub fn active_id(self) -> PaneId {
        self.active.get()
    }

    /// The pane the options rail acts on and a selection loads into. Tracked.
    pub fn active(self) -> ArmorViewportState {
        let active = self.active.get();
        self.panes.with(|panes| pane_of(panes, active))
    }

    pub fn active_untracked(self) -> ArmorViewportState {
        let active = self.active.get_untracked();
        self.panes.with_untracked(|panes| pane_of(panes, active))
    }

    /// Where the active pane sits among the dock's tabs. Tracked.
    pub fn active_position(self) -> PanePosition {
        let active = self.active.get().panel_id();
        let panels = self.dock.panels();

        PanePosition {
            number: panels.iter().position(|entry| entry.id == active).map_or(1, |ix| ix + 1),
            count: panels.len(),
        }
    }

    fn viewports_untracked(self) -> Vec<ArmorViewportState> {
        self.panes.with_untracked(|panes| panes.iter().map(|pane| pane.viewport).collect())
    }

    pub(super) fn find_pane(self, id: PaneId) -> Option<Pane> {
        self.panes.with_untracked(|panes| panes.iter().find(|pane| pane.id == id).cloned())
    }

    /// Makes `id` the active pane: interacting with a pane is what makes it the target.
    pub fn activate(self, id: PaneId) {
        if self.active.get_untracked() == id {
            return;
        }
        if self.panes.with_untracked(|panes| panes.iter().any(|pane| pane.id == id)) {
            self.active.set(id);
        }
    }

    /// A new empty pane, wired to the tab, under an owner of its own.
    fn fresh_pane(self) -> Pane {
        let id = PaneId(self.next_pane.get_value());
        self.next_pane.update_value(|next| *next += 1);
        let owner = self.owner.with_value(Owner::child);
        let viewport = owner.with(ArmorViewportState::new);
        // A pane opened after the settings were read starts from the saved defaults, as the first
        // one did when they arrived.
        if let Some(defaults) = self.services.settings.read_untracked(|settings| settings.armor_defaults.clone()) {
            viewport.apply_armor_defaults(defaults.as_ref());
        }
        viewport.set_hardpoint_targets(self.hardpoints.get_untracked().as_ref().clone());
        // Menu callbacks must survive the control that opened the pane.
        owner.with(|| viewport.set_pane_menu(super::options::pane_menu(self, viewport)));
        viewport.on_change(move |change| self.on_viewport_change(viewport, change));

        Pane { id, viewport, owner }
    }

    /// Runs `work` in the tab's scope, so a load asked for from a row's menu is not cancelled as
    /// the menu closes.
    fn spawn(self, work: impl Future<Output = ()> + 'static) {
        let owner = self.owner.with_value(Clone::clone);
        owner.with(|| spawn_local(work));
    }

    /// Holds `pane` and docks it at `target`, showing it in its group. Held first, since the dock
    /// builds the pane's view from what the workspace holds.
    fn place_pane(self, pane: Pane, target: DockTarget) {
        let id = pane.id;
        self.panes.update(|panes| panes.push(pane));
        self.dock_pane(id, target);
    }

    fn dock_pane(self, id: PaneId, target: DockTarget) {
        let panel = PanelEntry::new(id.panel_id(), PanelKind::new(super::dock::PANE_KIND));
        if let Err(err) = self.dock.add_panel(target, panel) {
            tracing::error!("armor viewer: the pane was not docked: {err}");
        }
    }

    /// Follows a change to the dock from `before`, what it was when last followed: a pane whose
    /// tab was chosen becomes the active one, and closed panes are let go. Tracked, and returns
    /// what to follow the next change from.
    pub fn follow_dock(self, before: Option<&DockShown>) -> DockShown {
        let now = DockShown::of(self.dock);
        if let Some(chosen) = before.and_then(|before| chosen_pane(before, &now, self.active.get_untracked())) {
            self.activate(chosen);
        }
        self.release_closed();

        now
    }

    /// Lets go of the panes whose tabs have left the dock, which stops their loads and releases
    /// their meshes. With none left an empty pane takes their place, since a viewer with no
    /// viewport would draw nothing.
    fn release_closed(self) {
        let docked: Vec<PaneId> =
            self.dock.panels_untracked().iter().filter_map(|entry| PaneId::from_panel(&entry.id)).collect();
        if self.panes.with_untracked(|panes| panes.iter().all(|pane| docked.contains(&pane.id))) {
            return;
        }

        // Made before the closed panes go, so the workspace never holds none.
        let fresh = docked.is_empty().then(|| self.fresh_pane());
        let mut closed = Vec::new();
        self.panes.update(|panes| {
            let (kept, gone) = std::mem::take(panes).into_iter().partition(|pane| docked.contains(&pane.id));
            *panes = kept;
            panes.extend(fresh.clone());
            closed = gone;
        });
        for pane in closed {
            pane.owner.cleanup();
            // A replay followed in the closed pane has nowhere left to show its moves.
            if self.following.get_value().is_some_and(|following| following.pane == pane.id) {
                self.following.set_value(None);
            }
            self.pending_hits.update_value(|pending| {
                if pending.as_ref().is_some_and(|held| held.load.pane == pane.id) {
                    *pending = None;
                }
            });
        }

        match fresh {
            Some(fresh) => {
                self.active.set(fresh.id);
                self.ship_loaded.set(false);
                self.dock_pane(fresh.id, DockTarget::Region(DockRegion::Center));
            }
            None => {
                if !docked.contains(&self.active.get_untracked())
                    && let Some(first) = docked.first()
                {
                    self.active.set(*first);
                }
            }
        }
        self.push_cast_ship();
    }

    /// Adds a comparison pane in a split beside the active one, copying it, or opening `ship` when
    /// the compare was asked from a ship's own row. The new pane becomes the active one.
    pub fn compare(self, ship: Option<(String, String)>) {
        self.add_pane(PanePlace::Split, ship);
    }

    /// Adds a pane as another tab of the active pane's group, opening `ship` in it. The new pane
    /// becomes the active one.
    pub fn open_in_new_tab(self, param_index: String, display_name: String) {
        self.add_pane(PanePlace::Tab, Some((param_index, display_name)));
    }

    fn add_pane(self, place: PanePlace, ship: Option<(String, String)>) {
        let source = self.active_untracked();
        let fresh = self.fresh_pane();
        if let Some(armor) = source.shown() {
            let viewport = fresh.viewport;
            if let Some(scene_source) = source.scene_source() {
                viewport.set_scene_source(scene_source);
            }
            let view = CopiedView { camera: source.camera(), settings: source.synced_settings() };
            viewport.show_copy(armor, self.opening_layer.get_untracked(), view);
            // The copy holds the background stage too, so it runs on if the source closes first.
            if let Some(run) = source.scene_rest() {
                viewport.share_scene_rest(run);
            }
        }
        let target = match self.dock.group_of(&self.active.get_untracked().panel_id()) {
            Some(group) => match place {
                PanePlace::Split => DockTarget::Beside { group, edge: self.split.get_untracked().edge() },
                PanePlace::Tab => DockTarget::Group(group),
            },
            None => DockTarget::Region(DockRegion::Center),
        };
        let id = fresh.id;
        self.place_pane(fresh, target);
        self.active.set(id);

        if let Some((param_index, display_name)) = ship {
            self.forget_incoming();
            self.start_ship_load(param_index, display_name, None);
        }
        self.push_cast_ship();
    }

    /// What the panes share, as the sidebar's header reports it. Tracked.
    pub fn common(self) -> CommonPaneSettings {
        CommonPaneSettings {
            comparing: self.panes.with(|panes| panes.len() > 1),
            mirror_cameras: self.mirror_cameras.get(),
            sync_options: self.sync_options.get(),
            stack_panes: self.split.get() == PaneSplit::Stacked,
            opening_layer: self.opening_layer.get(),
            xray_highlight: self.xray_highlight.get(),
        }
    }

    /// Adopts what the sidebar's header changed.
    pub fn set_common(self, common: CommonPaneSettings) {
        self.set_mirror_cameras(common.mirror_cameras);
        self.set_sync_options(common.sync_options);
        if common.opening_layer != self.opening_layer.get_untracked() {
            self.opening_layer.set(common.opening_layer);
            self.opening_layer_picked.set_value(true);
            self.save_opening_layer();
        }
        if common.xray_highlight != self.xray_highlight.get_untracked() {
            self.xray_highlight.set(common.xray_highlight);
            self.xray_highlight_picked.set_value(true);
            self.save_xray_highlight();
        }
        let split = if common.stack_panes { PaneSplit::Stacked } else { PaneSplit::SideBySide };
        if self.split.get_untracked() != split {
            self.split.set(split);
            // The panes open now are the ones the switch is about: it is offered only while
            // comparing.
            self.dock.line_up(DockRegion::Center, split.axis());
        }
    }

    /// Keeps every pane's camera with whichever pane moves its own. Turning it on pushes the active
    /// pane's camera at once.
    pub fn set_mirror_cameras(self, on: bool) {
        if self.mirror_cameras.get_untracked() == on {
            return;
        }
        self.mirror_cameras.set(on);
        if on {
            self.push_camera_from(self.active_untracked());
        }
    }

    /// Keeps every pane's visibility, display, hull and lighting settings with whichever pane
    /// changes its own. Turning it on pushes the active pane's at once.
    pub fn set_sync_options(self, on: bool) {
        if self.sync_options.get_untracked() == on {
            return;
        }
        self.sync_options.set(on);
        if on {
            self.push_settings_from(self.active_untracked());
        }
    }

    fn on_viewport_change(self, source: ArmorViewportState, change: ViewportChange) {
        match change {
            ViewportChange::Camera if self.mirror_cameras.get_untracked() => self.push_camera_from(source),
            ViewportChange::Settings => {
                if self.sync_options.get_untracked() {
                    self.push_settings_from(source);
                }
                // The display settings are a preference, so they outlive the session.
                self.save_defaults_of(source);
            }
            ViewportChange::Synced if self.sync_options.get_untracked() => self.push_settings_from(source),
            _ => {}
        }
    }

    /// The setters used here are silent, which keeps a broadcast from echoing back.
    fn push_camera_from(self, source: ArmorViewportState) {
        let camera = source.camera();
        for viewport in self.viewports_untracked().into_iter().filter(|viewport| *viewport != source) {
            viewport.set_camera(camera.clone());
        }
    }

    fn push_settings_from(self, source: ArmorViewportState) {
        let Some(settings) = source.synced_settings() else { return };
        for viewport in self.viewports_untracked().into_iter().filter(|viewport| *viewport != source) {
            viewport.apply_synced(&settings);
        }
    }

    /// Seeds the legend and every pane's display settings from the saved defaults row, and what a
    /// model opens showing and the x-ray mode from their settings. A layer or mode the reader
    /// picked while the settings were read is kept, and saved in place of the one read.
    pub fn apply_defaults(
        self,
        defaults: Option<&ArmorViewerDefaultsRow>,
        show_armor: bool,
        xray_highlight: XrayHighlight,
    ) {
        self.legend.set(LegendState::from_defaults(defaults));
        for viewport in self.viewports_untracked() {
            viewport.apply_armor_defaults(defaults);
        }
        if self.opening_layer_picked.get_value() {
            self.save_opening_layer();
        } else {
            self.opening_layer.set(OpeningLayer::from_show_armor(show_armor));
        }
        if self.xray_highlight_picked.get_value() {
            self.save_xray_highlight();
        } else {
            self.xray_highlight.set(xray_highlight);
        }
    }

    fn save_xray_highlight(self) {
        let mode = self.xray_highlight.get_untracked();
        self.services.settings.edit(keys::MODEL_VIEWER_XRAY_HIGHLIGHT, |settings| {
            settings.model_xray_highlight = mode;
            settings.model_xray_highlight
        });
    }

    /// Shows every pane's hover highlight through what is in front of it as the x-ray mode and
    /// whether its key is held say.
    pub fn set_highlight_depth(self, key_held: bool) {
        let shows_through = self.xray_highlight.get().shows_through(key_held);
        let depth = if shows_through { HighlightDepth::XRay } else { HighlightDepth::Tested };
        for viewport in self.panes.with(|panes| panes.iter().map(|pane| pane.viewport).collect::<Vec<_>>()) {
            viewport.set_highlight_depth(depth);
        }
    }

    fn save_opening_layer(self) {
        let shows_armor = self.opening_layer.get_untracked().shows_armor();
        self.services.settings.edit(keys::MODEL_VIEWER_SHOW_ARMOR, |settings| {
            settings.model_show_armor = shows_armor;
            settings.model_show_armor
        });
    }

    /// Writes the active pane's display settings and the legend back to the defaults row. The row
    /// is one record covering both, so all of it is written.
    pub fn save_defaults(self) {
        self.save_defaults_of(self.active_untracked());
    }

    /// Writes `source`'s display settings and the legend back to the defaults row.
    fn save_defaults_of(self, source: ArmorViewportState) {
        let display = source.display_settings();
        let all_visible = source.all_visible();
        let legend = self.legend.get_untracked();
        let row = ArmorViewerDefaultsRow {
            show_plate_edges: display.show_plate_edges,
            show_waterline: display.show_waterline,
            show_zero_mm: display.show_zero_mm,
            armor_opacity: f64::from(display.armor_opacity),
            waterline_opacity: f64::from(display.waterline_opacity),
            hull_opaque: display.hull_opaque,
            hull_all_visible: all_visible.hull,
            armor_all_visible: all_visible.armor,
            show_splash_boxes: source.splash_state().boxes_shown,
            show_legend: legend.visible,
            legend_collapsed: legend.collapsed,
            legend_pos_x: Some(f64::from(legend.pos.x)),
            legend_pos_y: Some(f64::from(legend.pos.y)),
            lighting: Some(SavedLighting::from(&source.lighting())),
        };
        self.services.settings.save_armor_defaults(row);
    }

    /// Takes the options tab and open sections the reader left, unless they picked one while the
    /// settings were read: that pick is saved in its place.
    pub fn apply_options_layout(self, layout: OptionsLayout) {
        if self.options_layout_picked.get_value() {
            self.save_options_layout();
            return;
        }
        self.options_tab.set(layout.tab);
        self.sections.set(layout.sections);
    }

    fn save_options_layout(self) {
        let layout = OptionsLayout { tab: self.options_tab.get_untracked(), sections: self.sections.get_untracked() };
        self.services.settings.edit(keys::ARMOR_OPTIONS_LAYOUT, |settings| {
            settings.armor_options_layout = layout;
            layout
        });
    }

    /// Shows `tab` in the options rail, and saves it as the reader's choice.
    pub fn select_options_tab(self, tab: OptionsTab) {
        if self.options_tab.get_untracked() == tab {
            return;
        }
        self.clear_sidebar_hovers();
        self.options_tab.set(tab);
        self.options_layout_picked.set_value(true);
        self.save_options_layout();
    }

    /// Shows the options tab after or before the one shown, opening the rail if it is closed.
    /// During a search it moves among the tabs holding a match.
    pub fn cycle_options_tab(self, forward: bool) {
        let was_open = self.options_open.get_untracked();
        let searching = !self.options_filter.get_untracked().trim().is_empty();
        self.options_open.set(true);
        // The counts are the closed rail's last, which a pane or scene change since may have made
        // stale: the reopened rail counts again before a search moves between tabs.
        if !was_open && searching {
            return;
        }
        let matches = self.options_matches.get_untracked().filter(|_| searching);
        let chosen = self.options_tab.get_untracked();
        let next = chosen.cycled(forward, matches.as_ref());
        if next != chosen.shown(matches.as_ref()) {
            self.select_options_tab(next);
        }
    }

    /// Folds or unfolds `section`, and saves it.
    pub fn toggle_section(self, section: OptionSection) {
        self.sections.update(|sections| sections.toggle(section));
        self.options_layout_picked.set_value(true);
        self.save_options_layout();
    }

    /// Opens the rail on the tab holding `section`, with the section expanded.
    pub fn open_section(self, section: OptionSection) {
        self.options_open.set(true);
        self.options_tab.set(section.tab());
        self.sections.update(|sections| sections.open(section));
        self.options_layout_picked.set_value(true);
        self.save_options_layout();
    }

    /// Opens the textures section at the material `focus` names.
    pub fn show_textures(self, focus: TextureFocus) {
        self.texture_focus.set(Some(focus));
        self.open_section(OptionSection::Textures);
    }

    /// Shows or hides the options rail.
    pub fn toggle_options(self) {
        let open = !self.options_open.get_untracked();
        self.options_open.set(open);
        if !open {
            self.clear_sidebar_hovers();
        }
    }

    /// Clears every pane's tree-row highlight: the row hovered is leaving with its tab or the rail,
    /// so its pointer leave never comes.
    fn clear_sidebar_hovers(self) {
        for viewport in self.viewports_untracked() {
            viewport.clear_sidebar_hover();
        }
    }

    /// Marks or unmarks `target`'s hardpoints in every pane.
    pub fn set_hardpoints_visible(self, target: HardpointTarget, visible: bool) {
        let mut targets = self.hardpoints.get_untracked().as_ref().clone();
        let changed = if visible { targets.insert(target) } else { targets.remove(&target) };
        if !changed {
            return;
        }
        for viewport in self.viewports_untracked() {
            viewport.set_hardpoint_targets(targets.clone());
        }
        self.hardpoints.set(Rc::new(targets));
    }

    /// What the active pane shows, which the sidebar marks. Tracked.
    pub fn open_target(self) -> Option<OpenTarget> {
        self.active().open_target()
    }

    /// The ship a trajectory cast fires and its chosen shell: the selected ship, else the first.
    pub fn cast_shell_untracked(self) -> Option<CastShell> {
        self.pen.with_untracked(|pen| {
            let selected =
                pen.firing_ship.as_deref().and_then(|wanted| pen.ships.iter().find(|ship| ship.param_index == wanted));
            let shell_index = if selected.is_some() { pen.firing_shell } else { None };
            selected.or_else(|| pen.ships.first()).cloned().map(|ship| CastShell { ship, shell_index })
        })
    }

    /// What decides [`Self::cast_shell_untracked`], tracked.
    pub fn cast_key(self) -> CastKey {
        self.pen.with(|pen| CastKey {
            firing_ship: pen.firing_ship.clone(),
            firing_shell: pen.firing_shell,
            first_ship: pen.ships.first().map(|ship| ship.param_index.clone()),
            ifhe: pen.ifhe,
        })
    }

    /// Hands every pane the ship a trajectory cast fires, and whether a burst counts Inertia Fuse
    /// for HE Shells: the controls are the tab's, so whichever pane the reader casts in fires what
    /// they show.
    pub fn push_cast_ship(self) {
        let shell = self.cast_shell_untracked();
        let ifhe = Ifhe::from_enabled(self.pen.with_untracked(|pen| pen.ifhe));
        for viewport in self.viewports_untracked() {
            viewport.set_cast_shell(shell.clone());
            viewport.set_burst_ifhe(ifhe);
        }
    }

    /// Reads the plate under the pointer into the checker, so its verdicts follow it.
    pub fn follow_pointer_plate(self) {
        let found = self.active().last_plate().map(|(zone, thickness_mm)| {
            crate::tabs::armor_viewer::panels::pen::PlateUnderPointer {
                zone,
                thickness: wowsunpack::game_params::types::Millimeters::from(thickness_mm),
            }
        });
        if self.pen.with_untracked(|pen| pen.plate != found) {
            self.pen.update(|pen| pen.plate = found);
        }
    }

    /// Asks the playback feeding the viewer to move to `clock`.
    pub fn seek_to(self, clock: GameClock) {
        if let Some(seek) = self.seek.get_value() {
            seek(clock);
        }
    }

    /// Puts the incoming-fire log away: a ship opened from the catalogue is not the one the replay
    /// was firing at.
    fn forget_incoming(self) {
        if let Some(viewport) = self.following.get_value().and_then(|following| self.pane_untracked(following.pane)) {
            viewport.set_follows_replay(false);
        }
        self.incoming.set(IncomingFire::default());
        self.pending_hits.set_value(None);
        self.following.set_value(None);
    }

    /// Opens a ship in the active pane. A re-click on the ship already there keeps it, cancelling
    /// any load started since.
    pub fn open_ship(self, param_index: String, display_name: String) {
        let active = self.active_untracked();
        if active.loaded_param_index().as_deref() == Some(param_index.as_str()) {
            if active.cancel_load() {
                self.forget_incoming();
            }
            return;
        }
        self.forget_incoming();
        self.start_ship_load(param_index, display_name, None);
    }

    /// Opens one catalogued model in the active pane. A re-click on the model already shown keeps
    /// it, cancelling any load started since.
    pub fn open_model(self, model: ModelPath, from_ship: Option<ShipPartRef>) {
        let active = self.active_untracked();
        let wanted = OpenTarget::Model { model: model.clone(), from_ship: from_ship.clone() };
        if active.open_target().as_ref() == Some(&wanted) {
            if active.cancel_load() {
                self.forget_incoming();
            }
            return;
        }
        self.forget_incoming();
        self.start_model_load(ModelLoadRequest::new(model, from_ship));
    }

    /// Opens an armored building with its mounts in the active pane. One with no hull model says so
    /// in the pane.
    pub fn open_building(self, building: GameParamId) {
        let Some(models) = self.library.models_ready_untracked() else {
            tracing::warn!("model viewer: building selected before the model library finished loading");
            return;
        };
        let Some(entry) = models.buildings.building(building) else {
            tracing::error!("model viewer: building {building} is not in the armored building index");
            return;
        };
        let active = self.active_untracked();
        if active.open_target() == Some(OpenTarget::Building(building)) {
            if active.cancel_load() {
                self.forget_incoming();
            }
            return;
        }
        self.forget_incoming();

        let Some(hull) = entry.model().cloned() else {
            tracing::error!("model viewer: building {} names no hull model", entry.param().name());
            let problem = SceneProblem {
                subject: entry.param().name().to_string().into(),
                reason: ProblemReason::GeometryAbsent,
            };
            // A load still running would otherwise land over the message.
            active.cancel_load();
            active.fail_load(problem);
            return;
        };
        self.start_model_load(ModelLoadRequest::for_building(hull, building));
    }

    fn start_model_load(self, request: ModelLoadRequest) {
        let (Some(bundle), Some(models)) = (self.library.ready_untracked(), self.library.models_ready_untracked())
        else {
            tracing::warn!("model viewer: model selected before the model library finished loading");
            return;
        };
        let target = self.active_untracked();
        let display_name = request.path.stem().to_string();
        let opening = target.begin_load(display_name.clone());
        let generation = opening.generation;
        let cancel = opening.cancel;
        let services = self.services;

        self.spawn(async move {
            let _job = services.jobs.start(Job {
                name: t!("ui-armor-loading_named_ship", ship = display_name).into_owned(),
                progress: None,
            });
            let asked = request.clone();
            let assets = Arc::clone(&bundle.assets);
            let landed = long_job(move || {
                load_model_scene(&models, assets.metadata(), &asked, &cancel).map(|first| (first, models))
            })
            .flattened()
            .await;
            if !target.is_current_load(generation) {
                return;
            }
            let outcome = match landed {
                Ok((first, models)) => drawable_scene(first).map(|first| (first, models)),
                Err(err) => {
                    tracing::error!("model viewer: failed to load {display_name}: {err}");
                    Err(match err {
                        JobError::Failed(err) => err.problem(),
                        JobError::Panicked(_) => ProblemReason::ModelUnreadable,
                    })
                }
            };
            target.set_ship_loading(None);
            match outcome {
                Ok((FirstStage { scene, rest }, models)) => {
                    target.set_scene_source(SceneSource::Model { assets: Arc::clone(&bundle.assets), models, request });
                    let scene = Arc::new(scene);
                    target.show_armor(Arc::clone(&scene), self.opening_layer.get_untracked());
                    target.start_scene_rest(scene, rest);
                }
                Err(reason) => target.fail_load(SceneProblem { subject: display_name.into(), reason }),
            }
        });
    }

    /// Starts loading `param_index` into the active pane with `hull` fitted, at the pane's level of
    /// detail. `None` when the ship data is not ready, so nothing was started.
    fn start_ship_load(self, param_index: String, display_name: String, hull: Option<String>) -> Option<StartedLoad> {
        let Some(bundle) = self.library.ready_untracked() else {
            tracing::warn!("armor viewer: ship selected before ship assets finished loading");
            return None;
        };
        let pane = self.active.get_untracked();
        let target = self.active_untracked();
        let lod = target.hull_lod();
        let opening = target.begin_load(display_name.clone());
        let started = StartedLoad { pane, generation: opening.generation };
        let cancel = opening.cancel;
        let services = self.services;

        self.spawn(async move {
            let _job = services.jobs.start(Job {
                name: t!("ui-armor-loading_named_ship", ship = display_name).into_owned(),
                progress: None,
            });
            let assets = Arc::clone(&bundle.assets);
            let (asked, named) = (param_index.clone(), display_name.clone());
            let landed = long_job(move || load_ship_at(&assets, &asked, &named, lod, hull, &cancel)).flattened().await;
            if !target.is_current_load(started.generation) {
                // A newer selection in the same pane superseded this load.
                return;
            }
            let outcome = match landed {
                Ok(first) => drawable_scene(first),
                Err(err) => {
                    tracing::error!("armor viewer: failed to load {display_name}: {err}");
                    Err(ProblemReason::ShipUnreadable)
                }
            };
            self.land_ship(started, target, &bundle, param_index, display_name, outcome);
        });

        Some(started)
    }

    fn land_ship(
        self,
        started: StartedLoad,
        target: ArmorViewportState,
        bundle: &ArmorBundle,
        param_index: String,
        display_name: String,
        outcome: Result<FirstStage, ProblemReason>,
    ) {
        target.set_ship_loading(None);
        let FirstStage { scene, rest } = match outcome {
            Ok(first) => first,
            Err(reason) => {
                // No ship landed to show them on, and playback moving must not keep them waiting.
                self.pending_hits.update_value(|pending| drop(take_pending_hits(pending, &param_index, started)));
                target.fail_load(SceneProblem { subject: display_name.into(), reason });
                return;
            }
        };
        self.ship_loaded.set(true);
        let comparing = self.incoming.with_untracked(|incoming| incoming.is_about(&param_index));
        let held = self.pending_hits.try_update_value(|pending| take_pending_hits(pending, &param_index, started));
        // Set before `show_armor`, which resets the hull, LOD and module choice for the new ship.
        target.set_scene_source(SceneSource::Ship { assets: Arc::clone(&bundle.assets), param_index, display_name });
        let scene = Arc::new(scene);
        target.show_armor(Arc::clone(&scene), self.opening_layer.get_untracked());
        target.start_scene_rest(scene, rest);
        // After the armor, because showing it starts the ship again and would drop them.
        if let Some(Some(held)) = held {
            target.show_hits(held.hits);
            target.set_hit_health(held.health);
            target.set_follows_replay(true);
        }
        if comparing {
            self.incoming
                .with_untracked(|incoming| target.compare_incoming(&incoming.context.taken, &incoming.context.shells));
        }
    }

    /// Shows a ship with the hits it had taken, for the replay viewport `source`, which the viewer
    /// follows from then on. The hits are held until the load that will show them lands.
    pub fn show_with_hits(self, source: FeedSource, shown: ShowArmor, seek: Option<PlaybackSeek>) {
        let ShowArmor { target, hits, health, incoming } = shown;
        self.following.set_value(Some(Following { source, pane: self.active.get_untracked() }));
        self.seek.set_value(seek);
        self.playback_at.set(incoming.at);
        let param_index = target.param_index;
        self.incoming.set(IncomingFire::about(*incoming, param_index.clone()));
        let active = self.active_untracked();
        let same_hull = active.selected_hull() == target.hull_upgrade;
        if same_hull && active.loaded_param_index().as_deref() == Some(param_index.as_str()) {
            self.pending_hits.set_value(None);
            active.cancel_load();
            // Already showing it, so only what it has taken has changed.
            active.show_hits(hits);
            active.set_hit_health(health);
            active.set_follows_replay(true);
            self.incoming
                .with_untracked(|incoming| active.compare_incoming(&incoming.context.taken, &incoming.context.shells));
            return;
        }
        let started = self.start_ship_load(param_index.clone(), target.display_name, target.hull_upgrade);
        self.pending_hits.set_value(started.map(|load| PendingHits { param_index, load, hits, health }));
    }

    /// Takes the attackers' names from a bake of `source`'s battle that named its players again,
    /// leaving the ship, the pane and the filter as they are.
    pub fn rename_incoming(self, source: FeedSource, shown: ShowArmor) {
        if !self.following.get_value().is_some_and(|following| following.source == source) {
            return;
        }

        let param_index = shown.target.param_index;
        let attackers = shown.incoming.attackers;
        self.incoming.update(|incoming| {
            if incoming.is_about(&param_index) {
                incoming.context.attackers = attackers;
            }
        });
    }

    /// Updates the hits in the pane `source` was shown in as its playback moves. Nothing when that
    /// pane shows no ship and none is loading: loading one here would pull the reader into a tab
    /// they did not ask for.
    pub fn follow_hits(self, source: FeedSource, followed: ArmorFollowed) {
        let Some(following) = self.following.get_value().filter(|following| following.source == source) else {
            return;
        };

        let ArmorFollowed { hits, health, at } = followed;
        let loading = self.pending_hits.with_value(Option::is_some);
        if loading {
            self.playback_at.set(Some(at));
            self.pending_hits.update_value(|pending| {
                if let Some(pending) = pending {
                    if let Some(hits) = hits {
                        pending.hits = hits;
                    }
                    pending.health = health;
                }
            });
            return;
        }

        let Some(viewport) = self.pane_untracked(following.pane) else { return };
        if !viewport.scene_features().is_some_and(|features| features.ship) {
            return;
        }
        self.playback_at.set(Some(at));
        viewport.set_hit_health(health);
        viewport.set_follows_replay(true);
        if let Some(hits) = hits {
            viewport.follow_hits(hits);
        }
    }

    pub(super) fn pane_untracked(self, id: PaneId) -> Option<ArmorViewportState> {
        self.panes.with_untracked(|panes| panes.iter().find(|pane| pane.id == id).map(|pane| pane.viewport))
    }

    #[cfg(test)]
    pub fn hold_hits_for_test(self, source: FeedSource, param_index: &str, generation: LoadGeneration) {
        let pane = self.active.get_untracked();
        let load = StartedLoad { pane, generation };
        let held = PendingHits { param_index: param_index.to_owned(), load, hits: Vec::new(), health: None };
        self.following.set_value(Some(Following { source, pane }));
        self.pending_hits.set_value(Some(held));
    }

    #[cfg(test)]
    pub fn holds_hits_for_test(self) -> bool {
        self.pending_hits.with_value(Option::is_some)
    }

    /// The load the held replay hits wait on.
    #[cfg(test)]
    pub fn pending_load_for_test(self) -> Option<LoadGeneration> {
        self.pending_hits.with_value(|pending| pending.as_ref().map(|pending| pending.load.generation))
    }

    #[cfg(test)]
    pub fn land_ship_for_test(
        self,
        generation: LoadGeneration,
        bundle: &ArmorBundle,
        outcome: Result<FirstStage, wows_toolkit_armor::load_ship::ShipLoadError>,
    ) {
        let target = self.active_untracked();
        if !target.is_current_load(generation) {
            return;
        }
        let started = StartedLoad { pane: self.active.get_untracked(), generation };
        let outcome = outcome.map_err(|_| ProblemReason::ShipUnreadable).and_then(drawable_scene);
        self.land_ship(started, target, bundle, "PASB028".to_owned(), "Iowa".to_owned(), outcome);
    }
}

/// The pane a change to the dock from `before` to `now` makes active: one whose tab was chosen in
/// its group, or that was moved into a group, new or not, and shown there. A pane shown because the
/// tab before it closed only takes over from the active pane. A new group showing a new pane is
/// ignored, since the workspace activates the panes it places.
fn chosen_pane(before: &DockShown, now: &DockShown, active: PaneId) -> Option<PaneId> {
    now.shown.iter().find_map(|(group, &showing)| {
        let Some(&was) = before.shown.get(group) else {
            return before.groups.contains_key(&showing).then_some(showing);
        };
        if was == showing {
            return None;
        }
        let switched = now.groups.get(&was) == Some(group);
        let replaced_active = was == active && !now.groups.contains_key(&was);

        (switched || replaced_active).then_some(showing)
    })
}

fn pane_of(panes: &[Pane], id: PaneId) -> ArmorViewportState {
    panes
        .iter()
        .find(|pane| pane.id == id)
        .or_else(|| panes.first())
        .map(|pane| pane.viewport)
        .expect("the workspace always holds a pane")
}

/// `first` when its scene has something to draw, else why it has nothing. The background stage
/// adds no geometry, so the first stage decides.
fn drawable_scene(first: FirstStage) -> Result<FirstStage, ProblemReason> {
    match first.scene.emptiness() {
        None => Ok(first),
        Some(empty) => {
            tracing::warn!("armor viewer: {} has nothing to draw: {empty:?}", first.scene.display_name);
            Err(ProblemReason::Empty(empty))
        }
    }
}

/// Loads `param_index` with `hull` fitted at the level of detail `lod`, which the pane carries from
/// the ship before. A ship with fewer levels fails to build its hull at one it lacks, so that load
/// is made again at the highest detail.
fn load_ship_at(
    assets: &wowsunpack::export::ship::ShipAssets,
    param_index: &str,
    display_name: &str,
    lod: usize,
    hull: Option<String>,
    cancel: &LoadCancel,
) -> Result<FirstStage, ShipLoadError> {
    let load = |lod: usize| {
        let options = load_ship::build_reload_options(
            assets,
            param_index,
            display_name.to_owned(),
            lod,
            hull.clone(),
            HashMap::new(),
        )?;
        load_ship::load_ship_armor_with_options(assets, param_index, options, cancel)
    };

    match load(lod) {
        Err(ShipLoadError::HullMeshes(reason)) if lod != load_ship::DEFAULT_LOD => {
            tracing::warn!("armor viewer: {display_name} has no hull at level of detail {lod}: {reason}");
            load(load_ship::DEFAULT_LOD)
        }
        landed => landed,
    }
}

/// The hits held for `load` of `param_index`, if they are for it. Hits held for any other load
/// stay held.
fn take_pending_hits(pending: &mut Option<PendingHits>, param_index: &str, load: StartedLoad) -> Option<PendingHits> {
    if !pending.as_ref().is_some_and(|held| held.param_index == param_index && held.load == load) {
        return None;
    }

    pending.take()
}

#[cfg(test)]
mod tests {
    use landaire_ui::DockRegion;
    use landaire_ui::DockState;
    use landaire_ui::DockTarget;
    use landaire_ui::Edge;
    use landaire_ui::GroupId;
    use landaire_ui::PanelEntry;
    use landaire_ui::PanelFactory;
    use landaire_ui::PanelKind;
    use landaire_ui::PanelRegistry;
    use zgui::reactive::Owner;
    use zgui::view::AnyView;

    use super::DockShown;
    use super::LoadGeneration;
    use super::PaneId;
    use super::PendingHits;
    use super::StartedLoad;
    use super::chosen_pane;
    use super::take_pending_hits;

    const KIND: &str = "pane";

    fn dock() -> DockState {
        let mut registry = PanelRegistry::new();
        registry.register(PanelKind::new(KIND), PanelFactory::new(|_| String::new(), |_| AnyView::new(())));

        DockState::new(registry)
    }

    fn add(dock: DockState, target: DockTarget, pane: u64) -> GroupId {
        dock.add_panel(target, PanelEntry::new(PaneId(pane).panel_id(), PanelKind::new(KIND))).expect("a pane docks")
    }

    #[test]
    fn a_pane_names_its_panel() {
        assert_eq!(PaneId::from_panel(&PaneId(12).panel_id()), Some(PaneId(12)));
        assert_eq!(PaneId::from_panel(&landaire_ui::PanelId::new("armor-pane-x")), None);
        assert_eq!(PaneId::from_panel(&landaire_ui::PanelId::new("chart-3")), None);
    }

    #[test]
    fn a_tab_chosen_in_its_group_becomes_active() {
        Owner::new().with(|| {
            let dock = dock();
            let left = add(dock, DockTarget::Region(DockRegion::Center), 0);
            add(dock, DockTarget::Group(left), 1);
            add(dock, DockTarget::Beside { group: left, edge: Edge::Right }, 2);
            let before = DockShown::of(dock);

            dock.activate(&PaneId(0).panel_id()).expect("the tab is chosen");

            assert_eq!(chosen_pane(&before, &DockShown::of(dock), PaneId(2)), Some(PaneId(0)));
        });
    }

    #[test]
    fn a_closed_tab_hands_over_only_when_it_was_active() {
        Owner::new().with(|| {
            let dock = dock();
            let left = add(dock, DockTarget::Region(DockRegion::Center), 0);
            add(dock, DockTarget::Group(left), 1);
            add(dock, DockTarget::Beside { group: left, edge: Edge::Right }, 2);
            let before = DockShown::of(dock);

            dock.close(&PaneId(1).panel_id()).expect("the tab closes");
            let now = DockShown::of(dock);

            assert_eq!(chosen_pane(&before, &now, PaneId(2)), None, "the active pane is elsewhere");
            assert_eq!(chosen_pane(&before, &now, PaneId(1)), Some(PaneId(0)), "its neighbour takes over");
        });
    }

    #[test]
    fn a_moved_tab_is_active_where_it_lands() {
        Owner::new().with(|| {
            let dock = dock();
            let left = add(dock, DockTarget::Region(DockRegion::Center), 0);
            add(dock, DockTarget::Group(left), 1);
            let right = add(dock, DockTarget::Beside { group: left, edge: Edge::Right }, 2);
            let before = DockShown::of(dock);

            dock.remove(&PaneId(1).panel_id()).expect("the tab leaves its group");
            add(dock, DockTarget::Group(right), 1);

            assert_eq!(chosen_pane(&before, &DockShown::of(dock), PaneId(1)), Some(PaneId(1)));
            assert_eq!(chosen_pane(&before, &DockShown::of(dock), PaneId(2)), Some(PaneId(1)));
        });
    }

    #[test]
    fn held_hits_go_only_to_the_load_they_were_held_for() {
        let load = StartedLoad { pane: PaneId(0), generation: LoadGeneration::default() };
        let mut pending = Some(PendingHits { param_index: "PASC001".into(), load, hits: Vec::new(), health: None });

        let elsewhere = StartedLoad { pane: PaneId(1), ..load };
        assert!(take_pending_hits(&mut pending, "PASC001", elsewhere).is_none(), "another pane");
        assert!(take_pending_hits(&mut pending, "PASC002", load).is_none(), "another ship");
        assert!(pending.is_some(), "still held for its own load");

        assert!(take_pending_hits(&mut pending, "PASC001", load).is_some());
        assert!(pending.is_none());
    }
}

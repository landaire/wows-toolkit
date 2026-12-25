//! The Armor Viewer tab driven in the headless shell.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use landaire_ui::Appearance;
use landaire_ui::DockTarget;
use landaire_ui::Edge;
use landaire_ui::MARK_CLASS;
use landaire_ui::test_support::HeadlessOptions;
use landaire_ui::test_support::HeadlessWindow;
use wows_replay_insights::timeline::PreExtractedHit;
use wows_replays::analyzer::battle_controller::state::ResolvedShotHit;
use wows_replays::analyzer::decoder::HitType;
use wows_replays::analyzer::decoder::Recognized;
use wows_replays::analyzer::decoder::ShotHit;
use wows_replays::types::EntityId;
use wows_replays::types::GameClock;
use wows_replays::types::ShotId;
use wows_replays::types::WorldPos;
use wows_toolkit_armor::catalog::ShipCatalog;
use wows_toolkit_armor::hull_picking::HullMeshIndex;
use wows_toolkit_armor::load_model::ProblemReason;
use wows_toolkit_armor::load_model::SceneProblem;
use wows_toolkit_armor::load_model::fixtures;
use wows_toolkit_armor::load_ship::ArmorTriangleTooltip;
use wows_toolkit_armor::load_ship::ArmorZone;
use wows_toolkit_armor::load_ship::EmptyScene;
use wows_toolkit_armor::load_ship::LoadedShipArmor;
use wows_toolkit_armor::load_ship::PlateKey;
use wows_toolkit_armor::load_ship::SceneSubject;
use wows_toolkit_armor::load_ship::ShipLoadError;
use wows_toolkit_armor::load_ship::ShipSubject;
use wows_toolkit_armor::load_ship::ZonePart;
use wows_toolkit_armor::model_refs::HardpointTarget;
use wows_toolkit_armor::scene_load::FirstStage;
use wows_toolkit_armor::splash;
use wows_toolkit_armor::splash::ShipSplashData;
use wows_toolkit_armor::textures::LocatedTexture;
use wows_toolkit_armor::textures::PropertyTexture;
use wows_toolkit_armor::textures::SceneMaterial;
use wows_toolkit_armor::textures::SceneTextures;
use wows_toolkit_armor::textures::TextureLookup;
use wows_toolkit_armor::viewport::renderer::HighlightDepth;
use wows_toolkit_armor::visibility::SidebarHighlightKey;
use wows_toolkit_config::queries::ArmorViewerDefaultsRow;
use wows_toolkit_replay_data::replay_render::armor::ArmorFollowed;
use wows_toolkit_replay_data::replay_render::armor::ArmorTarget;
use wows_toolkit_replay_data::replay_render::armor::IncomingContext;
use wows_toolkit_replay_data::replay_render::armor::ShowArmor;
use wows_toolkit_services::dialog::Asked;
use wows_toolkit_viewmodel::armor::options_panel::OptionSection;
use wows_toolkit_viewmodel::armor::options_panel::OptionSectionsOpen;
use wows_toolkit_viewmodel::armor::options_panel::OptionsLayout;
use wows_toolkit_viewmodel::armor::options_panel::OptionsTab;
use wows_toolkit_viewmodel::armor::penetration::ComparisonShip;
use wows_toolkit_viewmodel::settings::XrayHighlight;
use wowsunpack::export::camo_textures::CamoSchemeId;
use wowsunpack::export::camo_textures::CamoSchemeInfo;
use wowsunpack::export::gltf_export::CamoOrigin;
use wowsunpack::export::hardpoint::Hardpoint;
use wowsunpack::export::hardpoint::HardpointKind;
use wowsunpack::export::hardpoint::HardpointName;
use wowsunpack::export::material_textures::PropertyName;
use wowsunpack::export::material_textures::TextureFile;
use wowsunpack::export::material_textures::TextureFiles;
use wowsunpack::export::material_textures::TextureSize;
use wowsunpack::export::model_catalog::ModelPath;
use wowsunpack::export::mount_armor::VehicleParamIndex;
use wowsunpack::export::ship::ShipAssets;
use wowsunpack::game_params::provider::GameMetadataProvider;
use wowsunpack::game_params::ttx::armor_material::ArmorMaterial;
use wowsunpack::game_params::types::AmmoType;
use wowsunpack::game_params::types::CameraTrajectory;
use wowsunpack::game_params::types::Km;
use wowsunpack::game_params::types::Millimeters;
use wowsunpack::game_params::types::ShellInfo;
use wowsunpack::game_params::types::Species;
use wowsunpack::game_types::Vec2;
use wowsunpack::game_types::Vec3;
use wowsunpack::models::geometry::SplashBox;
use wowsunpack::vfs::MemoryFS;
use wowsunpack::vfs::VfsPath;
use zgui::reactive::Owner;
use zgui::reactive::prelude::GetUntracked;
use zgui::reactive::prelude::Set;
use zgui::reactive::prelude::Update;
use zgui::vocab::Modifiers;
use zgui::vocab::NamedKey;
use zgui::vocab::Role;

use crate::interaction_tests::REVIEW_SIZE;
use crate::interaction_tests::open_shell;
use crate::interaction_tests::review_options;
use crate::interaction_tests::save_shot;
use crate::interaction_tests::settle_in_real_time;
use crate::tabs::armor_viewer::BUILT;
use crate::tabs::armor_viewer::library::ArmorBundle;
use crate::tabs::armor_viewer::library::FeedSource;
use crate::tabs::armor_viewer::library::ViewerFeed;
use crate::tabs::armor_viewer::options::TextureFocus;
use crate::tabs::armor_viewer::sidebar::art::SidebarArt;
use crate::tabs::armor_viewer::test_fixtures::add_cast_arc;
use crate::tabs::armor_viewer::test_fixtures::iowa_ap;
use crate::tabs::armor_viewer::test_fixtures::plated_scene;
use crate::tabs::armor_viewer::test_fixtures::salvo_on_plate;
use crate::tabs::armor_viewer::viewport::CastShell;
use crate::tabs::armor_viewer::viewport::OpeningLayer;
use crate::tabs::armor_viewer::viewport::SplashBoxName;
use crate::tabs::armor_viewer::workspace::ArmorWorkspace;
use crate::tabs::armor_viewer::workspace::PaneId;

/// The shell, open on the Armor Viewer tab.
struct ArmorWindow {
    window: HeadlessWindow,
    workspace: ArmorWorkspace,
}

impl ArmorWindow {
    fn open(options: HeadlessOptions) -> Self {
        let mut window = open_shell(options);
        let tab = window.by_test_id("armor-viewer").expect("the strip has an Armor Viewer tab");
        window.click(tab).expect("the tab can be pressed");
        settle_in_real_time(&mut window);
        let workspace = BUILT.with(std::cell::Cell::get).expect("the Armor Viewer tab was built");
        // The tests in this process share one settings database, so the layout another test saved
        // is put back to the one a first run opens with.
        workspace.options_tab.set(OptionsTab::default());
        workspace.sections.set(OptionSectionsOpen::default());
        window.advance(Duration::from_millis(400));

        Self { window, workspace }
    }

    /// Tall enough that an open tree is in view below the tools.
    fn open_tall() -> Self {
        let size = landaire_ui::test_support::WindowSize { width: 1600.0, height: 2400.0 };
        Self::open(HeadlessOptions::new(size))
    }

    fn settle(&mut self) {
        self.window.advance(Duration::from_millis(400));
    }

    fn shown(&self, test_id: &str) -> bool {
        self.window.by_test_id(test_id).is_some()
    }

    fn click(&mut self, test_id: &str) {
        let element = self.window.by_test_id(test_id).unwrap_or_else(|| panic!("{test_id} is shown"));
        self.window.click(element).unwrap_or_else(|err| panic!("{test_id} can be pressed: {err}"));
        self.settle();
    }

    fn type_into(&mut self, test_id: &str, text: &str) {
        self.click(test_id);
        self.window.type_text(text);
        self.settle();
    }

    fn erase(&mut self, typed: &str) {
        for _ in typed.chars() {
            self.window.press_key(NamedKey::Backspace, Modifiers::NONE);
        }
        self.settle();
    }

    fn marked(&self) -> Vec<String> {
        self.window.texts_by_class(MARK_CLASS)
    }

    /// Where pane `id` is drawn, as its left and top edges. `None` while it is not on screen.
    fn drawn_at(&self, id: PaneId) -> Option<(f32, f32)> {
        let element = self.window.by_attribute("data-panel", id.panel_id().as_str())?;
        let bounds = self.window.bounds(element)?;

        (bounds.size.width.0 > 0.0 && bounds.size.height.0 > 0.0).then_some((bounds.origin.x.0, bounds.origin.y.0))
    }

    /// Presses the close button of the tab named `name` that sits furthest right.
    fn close_rightmost(&mut self, name: &str) {
        let label = format!("Close {name}");
        let closes: Vec<_> = self
            .window
            .by_role(Role::Button)
            .into_iter()
            .filter(|button| self.window.a11y(*button).and_then(|state| state.label).as_deref() == Some(label.as_str()))
            .collect();
        let rightmost = closes
            .into_iter()
            .filter_map(|button| Some((button, self.window.bounds(button)?.origin.x.0)))
            .max_by(|(_, left), (_, right)| left.total_cmp(right))
            .map(|(button, _)| button)
            .unwrap_or_else(|| panic!("a tab named {name} has a close button"));
        self.window.click(rightmost).expect("the close button can be pressed");
        self.settle();
    }

    /// The tab named `name`.
    fn tab(&mut self, name: &str) -> landaire_ui::test_support::Element {
        self.window.by_role_and_label(Role::Tab, name).unwrap_or_else(|| panic!("a tab is named {name}"))
    }

    /// Lets loads run until `done`.
    fn settle_until(&mut self, done: impl Fn() -> bool) {
        for _ in 0..100 {
            if done() {
                return;
            }
            settle_in_real_time(&mut self.window);
        }
        assert!(done(), "the loads settle");
    }

    /// Closes pane `id`'s tab, as its close button does.
    fn close_tab(&mut self, id: PaneId) {
        self.workspace.dock.close(&id.panel_id()).expect("the pane's tab closes");
        self.settle();
    }

    /// Hands the active pane `scene`, as a finished load does, and leaves only `sections` open.
    fn install(&mut self, scene: LoadedShipArmor, sections: &[OptionSection]) {
        let workspace = self.workspace;
        workspace.active_untracked().show_armor(Arc::new(scene), workspace.opening_layer.get_untracked());
        workspace.sections.set(OptionSectionsOpen::closed());
        for section in sections {
            workspace.sections.update(|open| open.open(*section));
        }
        // The tab of the first section asked for, so its body is built.
        if let Some(section) = sections.first() {
            workspace.options_tab.set(section.tab());
        }
        self.settle();
    }

    /// Chooses `tab` on the options strip.
    fn show_tab(&mut self, tab: OptionsTab) {
        self.click(&format!("armor-options-tab-{}", tab.id()));
    }

    /// The accessible state of `tab` on the options strip.
    fn tab_state(&mut self, tab: OptionsTab) -> landaire_ui::test_support::A11yState {
        let id = format!("armor-options-tab-{}", tab.id());
        let element = self.window.by_test_id(&id).unwrap_or_else(|| panic!("{id} is shown"));
        self.window.a11y(element).unwrap_or_else(|| panic!("{id} has an accessible state"))
    }
}

fn group_of(workspace: ArmorWorkspace, id: PaneId) -> Option<landaire_ui::GroupId> {
    workspace.dock.group_of(&id.panel_id())
}

fn turret() -> ModelPath {
    ModelPath::parse("content/gameplay/usa/gun/main/AGM034/AGM034.model").expect("a model path")
}

/// Ship data over an empty store: a load result lands without reading it.
fn bundle() -> ArmorBundle {
    let vfs: VfsPath = MemoryFS::new().into();
    let metadata = GameMetadataProvider::from_params_no_specs(Vec::new()).expect("an empty provider builds");
    let assets = ShipAssets::from_parts(&vfs, Arc::new(metadata), Arc::new(Vec::new()));

    ArmorBundle {
        assets: Arc::new(assets),
        catalog: Arc::new(ShipCatalog { nations: Vec::new(), hidden: Vec::new() }),
        sidebar_art: Arc::new(SidebarArt::default()),
    }
}

/// A model with two armor zones and two hull part groups.
fn two_zone_scene() -> LoadedShipArmor {
    let part = |name: &str, plate: i32| ZonePart { name: name.to_string(), plates: vec![plate] };
    let mut scene = fixtures::armored_model_scene(turret());
    scene.zone_part_plates = vec![
        ArmorZone { name: "Bow".to_string(), parts: vec![part("Bow_Belt", 1000), part("Bow_Deck", 250)] },
        ArmorZone { name: "Stern".to_string(), parts: vec![part("Stern_Deck", 250)] },
    ];
    scene.hull_part_groups = vec![
        ("Hull".to_string(), vec!["Hull_Fore".to_string(), "Hull_Aft".to_string()]),
        ("Main Battery".to_string(), vec!["Turret_A".to_string()]),
    ];

    scene
}

/// A ship with one camera orbit, over the armored model fixture.
fn ship_scene() -> LoadedShipArmor {
    let mut scene = fixtures::armored_model_scene(turret());
    scene.subject =
        SceneSubject::Ship(ShipSubject { vehicle_param_index: VehicleParamIndex::new("PASB001"), parts: Vec::new() });
    let orbit = CameraTrajectory {
        pos_center: [Vec3::new(0.0, 2.0, 0.0), Vec3::new(0.0, 2.0, 0.0)],
        semi_axes: [Vec2::new(6.0, 9.0), Vec2::new(6.0, 9.0)],
        tags: String::new(),
        ignore_height_multiplier: true,
        outer: None,
    };
    scene.camera_trajectories = vec![("Default".to_string(), orbit)];

    scene
}

fn camo(id: usize, name: &str, origin: CamoOrigin) -> CamoSchemeInfo {
    CamoSchemeInfo {
        id: CamoSchemeId(id),
        display_name: name.to_string(),
        raw_name: name.to_lowercase(),
        color_scheme: None,
        is_alternate_color_scheme: false,
        origin,
        use_color_scheme: false,
        uv_transforms: HashMap::new(),
    }
}

/// A shell landing on the ship `seconds` into the battle.
fn landed_at(seconds: f32) -> PreExtractedHit {
    let victim = EntityId::from(3u32);
    PreExtractedHit {
        clock: GameClock(seconds),
        hit: ResolvedShotHit {
            clock: GameClock(seconds),
            hit: ShotHit {
                owner_id: victim,
                hit_type: HitType {
                    collision: Recognized::Unknown("0".to_string()),
                    shell_hit: Recognized::Unknown("0".to_string()),
                    raw: 0,
                },
                shot_id: ShotId::from(1u32),
                position: WorldPos::new(0.0, 0.0, 0.0),
                terminal_ballistics: None,
            },
            victim_entity_id: victim,
            salvo: None,
            fired_at: None,
            victim_pose: None,
        },
    }
}

/// Playback moved to the last of `hits`, with the ship at `health`.
fn followed(hits: &[f32], health: f32) -> ArmorFollowed {
    let at = GameClock(*hits.last().expect("playback has reached a hit"));
    ArmorFollowed { hits: Some(hits.iter().copied().map(landed_at).collect()), health: Some(health), at }
}

/// Pane menu actions belong to the pane, not to the temporary control that opened it.
#[test]
fn a_pane_menu_outlives_the_scope_that_opened_the_pane() {
    let mut armor = ArmorWindow::open(HeadlessOptions::new(REVIEW_SIZE));
    armor.install(two_zone_scene(), &[]);
    let workspace = armor.workspace;
    let first = workspace.active_id();
    let owner = Owner::new();
    owner.with(|| workspace.compare(None));
    owner.cleanup();
    let compared = workspace.active_id();
    assert_ne!(compared, first);
    armor.close_tab(first);
    assert_eq!(workspace.active_id(), compared);
    workspace.options_open.set(false);
    armor.settle();

    let items = armor.menu_of("armor-viewport");
    assert!(items.iter().any(|label| label == "Pen Check"), "{items:?}");
    assert!(items.iter().any(|label| label == "Export Ship Model"), "{items:?}");
    let pen_check = armor.window.by_role_and_label(Role::MenuItem, "Pen Check").expect("the pane offers Pen Check");
    armor.window.click(pen_check).expect("the quick action can be selected");
    armor.settle();
    assert!(workspace.options_open.get_untracked(), "the quick action opens the rail");
    assert_eq!(workspace.options_tab.get_untracked(), OptionsTab::Analysis);
    assert!(armor.shown("armor-pen-search"), "the quick action opens the pen check controls");

    armor.click("armor-viewport");
    armor.window.press_character('s', Modifiers::PRIMARY);
    armor.settle();
    assert!(!workspace.options_open.get_untracked(), "the pane shortcut closes the rail");
    assert!(!armor.shown("armor-options-panel"));

    armor.window.press_character('s', Modifiers::PRIMARY);
    armor.settle();
    assert!(workspace.options_open.get_untracked(), "the pane shortcut reopens the rail");
    assert!(armor.shown("armor-options-panel"));
}

/// The ships list and the options rail each have a toggle on the status bar, which puts the panel
/// away and brings it back.
#[test]
fn the_status_bar_toggles_the_ships_list_and_the_options_rail() {
    let mut armor = ArmorWindow::open(HeadlessOptions::new(REVIEW_SIZE));
    assert!(armor.shown("armor-options-panel"), "the rail opens up");

    armor.click("armor-options-toggle");
    assert!(!armor.workspace.options_open.get_untracked());
    armor.window.advance(Duration::from_millis(600));
    assert!(!armor.shown("armor-options-panel"), "the rail is put away");

    armor.click("armor-options-toggle");
    assert!(armor.workspace.options_open.get_untracked());

    armor.click("armor-ships-toggle");
    assert!(!armor.workspace.sidebar_open.get_untracked(), "the ships list is put away");
    armor.click("armor-ships-toggle");
    assert!(armor.workspace.sidebar_open.get_untracked());
}

/// Compare opens a copy of the active pane in a split of its own beside it, which becomes the
/// active pane. Stacking the panes lays the open ones one above another, and the next split opens
/// below. A press in a pane makes it active.
#[test]
fn compare_opens_a_split_beside_the_active_pane() {
    let mut armor = ArmorWindow::open(HeadlessOptions::new(REVIEW_SIZE));
    let workspace = armor.workspace;
    let first = workspace.active_id();
    workspace
        .active_untracked()
        .show_armor(Arc::new(fixtures::model_scene(turret(), Vec::new())), workspace.opening_layer.get_untracked());

    armor.click("armor-sidebar-compare");
    let compared = workspace.active_id();
    assert_ne!(compared, first, "the new pane is the active one");
    assert!(workspace.active_untracked().shown().is_some(), "and shows what the first one did");
    assert_ne!(group_of(workspace, compared), group_of(workspace, first), "in a group of its own");
    let (left, right) = (armor.drawn_at(first).expect("drawn"), armor.drawn_at(compared).expect("drawn"));
    assert!(left.1 == right.1 && left.0 < right.0, "side by side: {left:?} {right:?}");
    assert!(armor.shown("armor-options-target"), "the rail names the pane it acts on");

    armor.click("armor-sidebar-common");
    armor.click("armor-pane-stack");
    armor.window.press_key(NamedKey::Escape, Modifiers::NONE);
    armor.settle();
    assert!(workspace.common().stack_panes, "the switch stacks the panes");
    let (top, bottom) = (armor.drawn_at(first).expect("drawn"), armor.drawn_at(compared).expect("drawn"));
    assert!(top.0 == bottom.0 && top.1 < bottom.1, "the open panes are stacked: {top:?} {bottom:?}");
    armor.click("armor-sidebar-compare");
    let stacked = workspace.active_id();
    let below = armor.drawn_at(stacked).expect("drawn");
    let above = armor.drawn_at(compared).expect("drawn");
    assert!(below.0 == above.0 && below.1 > above.1, "below the active pane: {above:?} {below:?}");

    let pane = armor.window.by_attribute("data-panel", first.panel_id().as_str()).expect("the first pane is shown");
    armor.window.click(pane).expect("the pane can be pressed");
    armor.settle();
    assert_eq!(workspace.active_id(), first, "a press in a pane makes it active");
}

/// Each pane's tab closes it, by its close button or a middle click, which lets its viewport go;
/// closing the last leaves an empty pane in its place.
#[test]
fn a_pane_tab_closes_by_its_button_or_a_middle_click() {
    let mut armor = ArmorWindow::open(HeadlessOptions::new(REVIEW_SIZE));
    let workspace = armor.workspace;
    let first = workspace.active_id();
    let first_viewport = workspace.active_untracked();
    let scene = fixtures::model_scene(turret(), Vec::new());
    let name = scene.display_name.clone();
    first_viewport.show_armor(Arc::new(scene), workspace.opening_layer.get_untracked());
    workspace.compare(None);
    armor.settle();
    let compared_viewport = workspace.active_untracked();
    assert_eq!(workspace.panes().len(), 2);

    armor.close_rightmost(&name);
    assert_eq!(workspace.panes().len(), 1);
    assert_eq!(workspace.active_id(), first, "the pane left is the active one");
    assert!(compared_viewport.read_untracked(|_| ()).is_none(), "the closed pane's viewport is let go");

    let tab = armor.tab(&name);
    armor.window.middle_click(tab).expect("the tab takes a middle click");
    armor.settle();
    assert_eq!(workspace.panes().len(), 1, "an empty pane takes the last one's place");
    assert_ne!(workspace.active_id(), first);
    assert!(workspace.active_untracked().shown().is_none());
    assert!(first_viewport.read_untracked(|_| ()).is_none(), "the last pane's viewport is let go too");
    armor.tab(&wt_translations::t!("ui-armor-empty"));
}

/// A ship opened in a new tab joins the active pane's group and becomes the active pane. Choosing
/// the other tab makes its pane the active one, which is where the next ship opens.
#[test]
fn a_new_tab_joins_the_active_group_and_a_chosen_tab_takes_the_next_ship() {
    let mut armor = ArmorWindow::open(HeadlessOptions::new(REVIEW_SIZE));
    let workspace = armor.workspace;
    workspace.library.adopt_for_test(Arc::new(bundle()), None);
    let first = workspace.active_id();
    let first_viewport = workspace.active_untracked();
    let scene = fixtures::model_scene(turret(), Vec::new());
    let name = scene.display_name.clone();
    first_viewport.show_armor(Arc::new(scene), workspace.opening_layer.get_untracked());

    workspace.open_in_new_tab("PASB028".to_owned(), "Iowa".to_owned());
    armor.settle();
    let tabbed = workspace.active_id();
    let tabbed_viewport = workspace.active_untracked();
    assert_ne!(tabbed, first, "the new pane is the active one");
    assert_eq!(group_of(workspace, tabbed), group_of(workspace, first), "in the active pane's group");
    assert!(armor.drawn_at(tabbed).is_some() && armor.drawn_at(first).is_none(), "drawn in place of the first");
    // The store holds no ships, so the load fails in the new pane.
    armor.settle_until(|| tabbed_viewport.scene_problem().is_some());

    let tab = armor.tab(&name);
    armor.window.click(tab).expect("the tab can be chosen");
    armor.settle();
    assert_eq!(workspace.active_id(), first, "choosing its tab makes the pane active");
    assert!(armor.drawn_at(first).is_some());

    workspace.open_ship("PJSB018".to_owned(), "Yamato".to_owned());
    armor.settle_until(|| first_viewport.scene_problem().is_some());
    let subject = |viewport: crate::tabs::armor_viewer::viewport::ArmorViewportState| {
        viewport.scene_problem().map(|problem| problem.subject)
    };
    assert_eq!(subject(first_viewport), Some("Yamato".into()), "the ship opens in the chosen pane");
    assert_eq!(subject(tabbed_viewport), Some("Iowa".into()), "and not in the other");
}

/// A pane whose tab is dragged into a split of its own is shown there and becomes the active pane,
/// keeping its viewport.
#[test]
fn a_pane_dragged_into_a_new_split_becomes_active() {
    let mut armor = ArmorWindow::open(HeadlessOptions::new(REVIEW_SIZE));
    let workspace = armor.workspace;
    workspace.library.adopt_for_test(Arc::new(bundle()), None);
    let first = workspace.active_id();
    let first_viewport = workspace.active_untracked();
    first_viewport
        .show_armor(Arc::new(fixtures::model_scene(turret(), Vec::new())), workspace.opening_layer.get_untracked());
    workspace.open_in_new_tab("PASB028".to_owned(), "Iowa".to_owned());
    armor.settle();
    let tabbed = workspace.active_id();
    let group = group_of(workspace, first).expect("the first pane is docked");

    let target = DockTarget::Beside { group, edge: Edge::Right };
    workspace.dock.move_panel(&first.panel_id(), target).expect("the pane moves");
    armor.settle();

    assert_eq!(workspace.active_id(), first, "the moved pane is the active one");
    assert_ne!(group_of(workspace, first), group_of(workspace, tabbed), "in a group of its own");
    assert!(armor.drawn_at(first).is_some() && armor.drawn_at(tabbed).is_some(), "both are drawn");
    assert!(first_viewport.read_untracked(|_| ()).is_some(), "the moved pane keeps its viewport");
}

/// A ship that cannot be read says so in its pane, and the model shown before is not passed off as
/// the ship. A new load takes the reason down.
#[test]
fn a_ship_that_fails_to_load_says_so_in_its_pane() {
    let armor = ArmorWindow::open(HeadlessOptions::new(REVIEW_SIZE));
    let workspace = armor.workspace;
    let viewport = workspace.active_untracked();
    viewport.show_armor(Arc::new(fixtures::model_scene(turret(), Vec::new())), workspace.opening_layer.get_untracked());
    let opening = viewport.begin_load("Iowa".to_string());

    workspace.land_ship_for_test(opening.generation, &bundle(), Err(ShipLoadError::NoVehicle("PASB028".to_string())));

    assert!(viewport.shown().is_none(), "the model shown before is not passed off as the ship");
    assert!(viewport.open_target().is_none(), "the sidebar marks nothing");
    let expected = SceneProblem { subject: "Iowa".into(), reason: ProblemReason::ShipUnreadable };
    assert_eq!(viewport.scene_problem(), Some(expected));

    viewport.begin_load("Yamato".to_string());
    assert_eq!(viewport.scene_problem(), None, "a new load takes the reason down");
}

#[test]
fn a_ship_with_nothing_to_draw_says_so_in_its_pane() {
    let armor = ArmorWindow::open(HeadlessOptions::new(REVIEW_SIZE));
    let workspace = armor.workspace;
    let viewport = workspace.active_untracked();
    let opening = viewport.begin_load("Iowa".to_string());
    let path = ModelPath::parse("content/gameplay/usa/misc/AM001/AM001.model").expect("a model path");
    let scene = fixtures::hull_scene(path, Vec::new(), 1);

    workspace.land_ship_for_test(opening.generation, &bundle(), Ok(FirstStage { scene, rest: Vec::new() }));

    let reason = ProblemReason::Empty(EmptyScene::Meshless);
    assert_eq!(viewport.scene_problem(), Some(SceneProblem { subject: "Iowa".into(), reason }));
}

/// A second selection in a pane stops the first load, whose scene does not replace what is shown
/// when it lands anyway.
#[test]
fn a_superseded_load_is_cancelled_and_never_applied() {
    let armor = ArmorWindow::open(HeadlessOptions::new(REVIEW_SIZE));
    let workspace = armor.workspace;
    let viewport = workspace.active_untracked();
    viewport.show_armor(Arc::new(fixtures::model_scene(turret(), Vec::new())), workspace.opening_layer.get_untracked());
    let first = viewport.begin_load("Iowa".to_string());
    let second = viewport.begin_load("Yamato".to_string());
    assert!(first.cancel.is_cancelled(), "the first load stops");
    assert!(!second.cancel.is_cancelled(), "the second runs on");

    workspace.land_ship_for_test(first.generation, &bundle(), Ok(fixtures::model_first_stage(turret(), Vec::new())));

    assert_eq!(viewport.shown_ship_name(), None, "the superseded load's scene is not shown");
}

/// Clicking the model on screen while another loads keeps it on screen, and puts away replay hits
/// held for the cancelled load.
#[test]
fn a_click_on_the_shown_model_cancels_a_load_in_flight() {
    let armor = ArmorWindow::open(HeadlessOptions::new(REVIEW_SIZE));
    let workspace = armor.workspace;
    let viewport = workspace.active_untracked();
    viewport.show_armor(Arc::new(fixtures::model_scene(turret(), Vec::new())), workspace.opening_layer.get_untracked());
    let other = viewport.begin_load("AGM058".to_string());
    workspace.hold_hits_for_test(workspace.library.new_source(), "PASC001", other.generation);

    workspace.open_model(turret(), None);

    assert!(!workspace.holds_hits_for_test(), "the cancelled load's replay hits are put away");
    assert!(!viewport.is_current_load(other.generation), "the other load no longer lands");
    assert!(other.cancel.is_cancelled(), "and stops");
    assert!(!viewport.cancel_load(), "nothing is loading");
}

/// A replay viewport whose ship the viewer is not showing moves its playback. Its hits are another
/// ship's and must not replace the ones on screen, nor stop the shown replay's moves arriving.
#[test]
fn only_the_replay_the_viewer_shows_moves_its_hits() {
    let mut armor = ArmorWindow::open(HeadlessOptions::new(REVIEW_SIZE));
    let workspace = armor.workspace;
    let library = workspace.library;
    library.adopt_for_test(Arc::new(bundle()), None);
    let viewport = workspace.active_untracked();
    let (shown, other) = (library.new_source(), library.new_source());
    let opening = viewport.begin_load("Iowa".to_string());
    workspace.hold_hits_for_test(shown, "PASB028", opening.generation);
    workspace.land_ship_for_test(
        opening.generation,
        &bundle(),
        Ok(FirstStage { scene: ship_scene(), rest: Vec::new() }),
    );

    library.send(ViewerFeed::Followed { source: shown, followed: followed(&[1.0], 90.0) });
    armor.settle();
    assert_eq!(viewport.hits_drawn(), 1, "the shown replay's playback moves its hits");

    library.send(ViewerFeed::Followed { source: other, followed: followed(&[1.0, 2.0, 3.0], 40.0) });
    armor.settle();
    assert_eq!(viewport.hits_drawn(), 1, "another replay's playback leaves them");

    library.send(ViewerFeed::Followed { source: shown, followed: followed(&[1.0, 2.0], 80.0) });
    library.send(ViewerFeed::Followed { source: other, followed: followed(&[1.0, 2.0, 3.0, 4.0], 30.0) });
    armor.settle();
    assert_eq!(viewport.hits_drawn(), 2, "another replay's move does not take the place of the shown one's");
}

/// Playback moving while the ship it asked for loads is not lost: the ship lands showing where
/// playback has reached, not where it was when the viewer was asked.
#[test]
fn playback_moving_during_a_load_is_shown_when_the_ship_lands() {
    let armor = ArmorWindow::open(HeadlessOptions::new(REVIEW_SIZE));
    let workspace = armor.workspace;
    let source = workspace.library.new_source();
    let viewport = workspace.active_untracked();
    let opening = viewport.begin_load("Iowa".to_string());
    workspace.hold_hits_for_test(source, "PASB028", opening.generation);

    workspace.follow_hits(source, followed(&[1.0], 90.0));
    workspace.follow_hits(source, followed(&[1.0, 2.0, 3.0], 60.0));
    assert_eq!(viewport.hits_drawn(), 0, "nothing is drawn before the ship lands");

    workspace.land_ship_for_test(
        opening.generation,
        &bundle(),
        Ok(FirstStage { scene: ship_scene(), rest: Vec::new() }),
    );

    assert_eq!(viewport.hits_drawn(), 3, "the latest hits are shown");
    let readout = viewport.hit_readout().expect("the ship's health is shown");
    assert!(readout.contains("60"), "with the latest health: {readout}");
}

/// A replay opening the viewer puts the ship's health up as soon as the ship lands, not on the
/// first move of playback.
#[test]
fn the_health_is_shown_when_a_replay_opens_the_viewer() {
    let armor = ArmorWindow::open(HeadlessOptions::new(REVIEW_SIZE));
    let workspace = armor.workspace;
    workspace.library.adopt_for_test(Arc::new(bundle()), None);
    let source = workspace.library.new_source();
    let viewport = workspace.active_untracked();

    let target =
        ArmorTarget { param_index: "PASB028".to_string(), display_name: "Iowa".to_string(), hull_upgrade: None };
    let shown = ShowArmor {
        target,
        hits: vec![landed_at(1.0)],
        health: Some(75.0),
        incoming: Box::new(IncomingContext::default()),
    };
    workspace.show_with_hits(source, shown, None);
    let generation = workspace.pending_load_for_test().expect("the ship is loading");
    workspace.land_ship_for_test(generation, &bundle(), Ok(FirstStage { scene: ship_scene(), rest: Vec::new() }));

    let readout = viewport.hit_readout().expect("the ship's health is shown");
    assert!(readout.contains("75"), "with the health where playback is: {readout}");
}

/// A ship a replay opened is followed before anything has hit it or its health is known, and is
/// not once the reader opens something else.
#[test]
fn a_ship_a_replay_opened_is_followed_before_its_first_hit() {
    let armor = ArmorWindow::open(HeadlessOptions::new(REVIEW_SIZE));
    let workspace = armor.workspace;
    workspace.library.adopt_for_test(Arc::new(bundle()), None);
    let source = workspace.library.new_source();
    let viewport = workspace.active_untracked();

    let target =
        ArmorTarget { param_index: "PASB028".to_string(), display_name: "Iowa".to_string(), hull_upgrade: None };
    let shown = ShowArmor { target, hits: Vec::new(), health: None, incoming: Box::new(IncomingContext::default()) };
    workspace.show_with_hits(source, shown, None);
    let generation = workspace.pending_load_for_test().expect("the ship is loading");
    workspace.land_ship_for_test(generation, &bundle(), Ok(FirstStage { scene: ship_scene(), rest: Vec::new() }));
    assert!(viewport.follows_a_replay(), "the replay's ship is followed with nothing on it yet");

    workspace.open_model(turret(), None);
    assert!(!viewport.follows_a_replay(), "a model opened from the catalogue is not");
}

/// A replay's playback moves the hits of the pane it was shown in, whichever pane is active, and
/// none once that pane is closed.
#[test]
fn playback_moves_the_hits_of_the_pane_the_replay_was_shown_in() {
    let mut armor = ArmorWindow::open(HeadlessOptions::new(REVIEW_SIZE));
    let workspace = armor.workspace;
    let source = workspace.library.new_source();
    let shown_in = workspace.active_untracked();
    let first = workspace.active_id();
    let opening = shown_in.begin_load("Iowa".to_string());
    workspace.hold_hits_for_test(source, "PASB028", opening.generation);
    workspace.land_ship_for_test(
        opening.generation,
        &bundle(),
        Ok(FirstStage { scene: ship_scene(), rest: Vec::new() }),
    );
    workspace.compare(None);
    let compared = workspace.active_untracked();
    assert_ne!(workspace.active_id(), first, "the compare pane is the active one");

    workspace.follow_hits(source, followed(&[1.0, 2.0], 80.0));
    assert_eq!(shown_in.hits_drawn(), 2, "the pane the replay was shown in follows it");
    assert_eq!(compared.hits_drawn(), 0, "the active pane is left alone");

    armor.close_tab(first);
    workspace.follow_hits(source, followed(&[1.0, 2.0, 3.0], 70.0));
    assert_eq!(compared.hits_drawn(), 0, "with its pane closed, the replay moves nothing");
}

/// Shows Iowa in the active pane as a replay does, landed, with a salvo in its incoming fire log.
fn show_replay_ship(workspace: ArmorWorkspace, source: FeedSource) {
    let viewport = workspace.active_untracked();
    let opening = viewport.begin_load("Iowa".to_string());
    workspace.hold_hits_for_test(source, "PASB028", opening.generation);
    let mut fire = salvo_on_plate(wows_toolkit_armor::viewport::types::Vec3::zeros(), 2);
    fire.victim = Some("PASB028".to_string());
    workspace.active_replay_untracked().incoming.set(fire);
    workspace.land_ship_for_test(
        opening.generation,
        &bundle(),
        Ok(FirstStage { scene: ship_scene(), rest: Vec::new() }),
    );
}

/// A ship opened from a replay shows its health strip and salvo log at once, though the rail was
/// closed on another tab with a search typed and the section folded.
#[test]
fn opening_a_ship_from_a_replay_brings_its_incoming_fire_log_up() {
    let mut armor = ArmorWindow::open(HeadlessOptions::new(REVIEW_SIZE));
    let workspace = armor.workspace;
    workspace.library.adopt_for_test(Arc::new(bundle()), None);
    workspace.options_tab.set(OptionsTab::Display);
    workspace.sections.set(OptionSectionsOpen::closed());
    workspace.options_filter.set("lighting".to_string());
    workspace.options_open.set(false);
    armor.window.advance(Duration::from_millis(600));
    assert!(!armor.shown("armor-options-panel"), "the rail is closed");

    let fire = salvo_on_plate(wows_toolkit_armor::viewport::types::Vec3::zeros(), 2);
    let target =
        ArmorTarget { param_index: "PASB028".to_string(), display_name: "Iowa".to_string(), hull_upgrade: None };
    let shown = ShowArmor { target, hits: Vec::new(), health: None, incoming: Box::new(fire.context) };
    workspace.show_with_hits(workspace.library.new_source(), shown, None);
    armor.window.advance(Duration::from_millis(600));

    let bounds = |armor: &ArmorWindow, id: &str| {
        let element = armor.window.by_test_id(id).unwrap_or_else(|| panic!("{id} is shown"));
        armor.window.bounds(element).expect("it is laid out")
    };
    let rail = bounds(&armor, "armor-options-body");
    for id in ["armor-incoming-health", "armor-incoming-salvo-0"] {
        let part = bounds(&armor, id);
        assert!(part.top() >= rail.top() && part.bottom() <= rail.bottom(), "{id} at {part:?} is in view in {rail:?}");
    }
}

/// A ship compared beside a replay's has no incoming fire log of its own, and leaves the replay's
/// pane its log and its playback.
#[test]
fn a_ship_opened_in_another_pane_leaves_the_replays_pane_its_log() {
    let mut armor = ArmorWindow::open(HeadlessOptions::new(REVIEW_SIZE));
    let workspace = armor.workspace;
    workspace.library.adopt_for_test(Arc::new(bundle()), None);
    let source = workspace.library.new_source();
    show_replay_ship(workspace, source);
    let (first, first_viewport) = (workspace.active_id(), workspace.active_untracked());
    workspace.open_section(OptionSection::PenCheck);
    armor.settle();
    assert!(armor.shown("armor-incoming"));

    workspace.compare(Some(("PJSB018".to_owned(), "Yamato".to_owned())));
    let compared = workspace.active_untracked();
    armor.settle_until(|| compared.scene_problem().is_some());
    assert!(!armor.shown("armor-incoming"), "nothing was fired at the compared ship");
    workspace.open_ship("PASC020".to_owned(), "Des Moines".to_owned());
    armor.settle();

    assert!(first_viewport.follows_a_replay(), "the replay still follows its pane");
    workspace.follow_hits(source, followed(&[1.0, 2.0], 80.0));
    assert_eq!(first_viewport.hits_drawn(), 2, "and moves its hits");
    workspace.activate(first);
    armor.settle();
    assert!(armor.shown("armor-incoming-salvo-0"), "its log is there when the pane is chosen again");
}

/// Another ship opened in the pane a replay filled puts its log away and stops following playback.
#[test]
fn another_ship_in_the_replays_pane_puts_its_log_away() {
    let mut armor = ArmorWindow::open(HeadlessOptions::new(REVIEW_SIZE));
    let workspace = armor.workspace;
    workspace.library.adopt_for_test(Arc::new(bundle()), None);
    let source = workspace.library.new_source();
    show_replay_ship(workspace, source);
    let viewport = workspace.active_untracked();
    workspace.open_section(OptionSection::PenCheck);
    workspace.follow_hits(source, followed(&[1.0], 90.0));
    armor.settle();
    assert!(armor.shown("armor-incoming"));

    workspace.open_ship("PJSB018".to_owned(), "Yamato".to_owned());
    assert!(!viewport.follows_a_replay());
    workspace.follow_hits(source, followed(&[1.0, 2.0, 3.0], 60.0));
    assert_eq!(viewport.hits_drawn(), 1, "playback moves nothing in the pane any more");
    armor.settle();
    assert!(!armor.shown("armor-incoming"), "the log is gone");
}

/// Two ships of one battle opened in two panes both follow it: the hits the replay sends are the
/// second ship's, and the first ship's come from its own log.
#[test]
fn a_second_ship_of_the_battle_leaves_the_first_following_it() {
    let armor = ArmorWindow::open(HeadlessOptions::new(REVIEW_SIZE));
    let workspace = armor.workspace;
    let source = workspace.library.new_source();
    show_replay_ship(workspace, source);
    let first = workspace.active_untracked();
    workspace.compare(None);
    show_replay_ship(workspace, source);
    let second = workspace.active_untracked();

    // The log's two shells land at 60 and 61 seconds.
    workspace.follow_hits(source, followed(&[10.0, 20.0, 60.5], 10.0));
    assert_eq!(second.hits_drawn(), 3);
    assert_eq!(first.hits_drawn(), 1, "the first ship had taken one shell by then");
    let readout = first.hit_readout().expect("the first ship's health is shown");
    assert!(readout.contains("42500"), "with its own health: {readout}");

    workspace.follow_hits(source, followed(&[10.0], 90.0));
    assert_eq!(first.hits_drawn(), 0, "playback moved back before its first shell");
}

/// The plate tooltip says what each compared ship's shells do to the plate in the words of the pen
/// check section, and leaves the check out while no ship is compared.
#[test]
fn the_plate_tooltip_agrees_with_the_pen_check_section() {
    let mut armor = ArmorWindow::open(HeadlessOptions::new(REVIEW_SIZE));
    armor.install(plated_ship_scene(), &[OptionSection::PenCheck]);
    let workspace = armor.workspace;
    let plate = ArmorTriangleTooltip {
        material: ArmorMaterial::parse("Belt").expect("Belt is a table key"),
        zone: "Bow".to_string(),
        thickness_mm: 25.0,
        layers: vec![25.0],
        color: [0.5, 0.5, 0.5, 1.0],
    };
    let cursor = wows_toolkit_armor::viewport::types::Vec2::new(60.0, 60.0);
    workspace.active_untracked().hover_plate_for_test(plate, cursor);
    armor.settle();
    assert!(armor.shown("armor-plate-tooltip"), "the plate has its tooltip");
    assert!(!armor.shown("armor-plate-tooltip-verdicts"), "with nothing to check it against");

    let he = |penetration: f32| ShellInfo {
        ammo_type: AmmoType::HE,
        caliber: Millimeters::from(152.0),
        he_pen_mm: Some(penetration),
        ..iowa_ap()
    };
    let light_ap = ShellInfo { caliber: Millimeters::from(203.0), ..iowa_ap() };
    workspace.pen.update(|pen| {
        pen.add(ComparisonShip {
            param_index: "PASC020".to_string(),
            display_name: "Des Moines".to_string(),
            tier: 10,
            nation: "usa".to_string(),
            species: Species::Cruiser,
            shells: vec![he(30.0), he(20.0), iowa_ap(), light_ap],
        });
    });
    armor.settle();
    assert!(armor.shown("armor-plate-tooltip-ship-0") && armor.shown("armor-pen-ship-0"));
    assert!(!armor.shown("armor-plate-tooltip-ifhe"));

    // The section and the tooltip draw the same rows, one after the other.
    let both = |armor: &ArmorWindow, class: &str| -> (Vec<String>, Vec<String>) {
        let mut section = armor.window.texts_by_class(class);
        let tooltip = section.split_off(section.len() / 2);
        (section, tooltip)
    };
    let said = |keys: [&'static str; 4]| keys.map(|key| wt_translations::t!(key).into_owned());
    let expected = said([
        "ui-armor-pen-penetrates",
        "ui-armor-pen-shatters",
        "ui-armor-pen-overmatches",
        "ui-armor-pen-angle_dependent",
    ]);
    let (section, tooltip) = both(&armor, "wt-armor-pen__verdict");
    assert_eq!(section, expected);
    assert_eq!(tooltip, expected);

    workspace.pen.update(|pen| pen.ifhe = true);
    armor.settle();
    assert!(armor.shown("armor-plate-tooltip-ifhe"), "the tooltip says IFHE is counted");
    let (section, tooltip) = both(&armor, "wt-armor-pen__verdict");
    assert_eq!(tooltip[1], expected[0], "which takes the lighter shell through");
    assert_eq!(section, tooltip);
    let (section, tooltip) = both(&armor, "wt-armor-pen__shell-pen");
    assert_eq!(section, tooltip, "with the same figures");
}

/// The saved setting read at startup does not undo an opening layer the reader picked while it
/// was being read, and the pick is saved in its place.
#[test]
fn a_picked_opening_layer_outlasts_the_saved_one_read_after() {
    let armor = ArmorWindow::open(HeadlessOptions::new(REVIEW_SIZE));
    let workspace = armor.workspace;
    let mut common = workspace.common();
    common.opening_layer = OpeningLayer::Mesh;
    workspace.set_common(common);

    workspace.apply_defaults(None, true, XrayHighlight::Always);

    assert_eq!(workspace.opening_layer.get_untracked(), OpeningLayer::Mesh);
    let saved = workspace.services.settings.read_untracked(|settings| settings.model_show_armor);
    assert_eq!(saved, Some(false), "the pick is what is saved");
}

/// The saved x-ray mode is adopted, a mode picked while it was being read outlasts it, and the
/// pick is saved in its place.
#[test]
fn the_xray_mode_is_restored_and_a_pick_outlasts_the_saved_one() {
    let armor = ArmorWindow::open(HeadlessOptions::new(REVIEW_SIZE));
    let workspace = armor.workspace;
    workspace.apply_defaults(None, true, XrayHighlight::Off);
    assert_eq!(workspace.xray_highlight.get_untracked(), XrayHighlight::Off, "restored from the settings");

    let mut common = workspace.common();
    common.xray_highlight = XrayHighlight::WhileHeld;
    workspace.set_common(common);
    workspace.apply_defaults(None, true, XrayHighlight::Always);

    assert_eq!(workspace.xray_highlight.get_untracked(), XrayHighlight::WhileHeld);
    let saved = workspace.services.settings.read_untracked(|settings| settings.model_xray_highlight);
    assert_eq!(saved, Some(XrayHighlight::WhileHeld), "the pick is what is saved");
}

/// A saved defaults row, as the database holds one.
fn saved_row() -> ArmorViewerDefaultsRow {
    ArmorViewerDefaultsRow {
        show_plate_edges: true,
        show_waterline: false,
        show_zero_mm: false,
        armor_opacity: 1.0,
        waterline_opacity: 0.6,
        hull_opaque: false,
        hull_all_visible: false,
        armor_all_visible: true,
        show_splash_boxes: false,
        show_legend: true,
        legend_collapsed: false,
        legend_pos_x: None,
        legend_pos_y: None,
        lighting: None,
    }
}

/// The saved lighting reaches the pane, a row with none leaves the lighting alone, and a lighting
/// change saves it back.
#[test]
fn the_saved_lighting_is_restored_and_a_change_saves_it() {
    let armor = ArmorWindow::open(HeadlessOptions::new(REVIEW_SIZE));
    let workspace = armor.workspace;
    let studio = wows_toolkit_armor::viewport::types::LightingSettings::studio();
    let row = ArmorViewerDefaultsRow { lighting: Some((&studio).into()), ..saved_row() };
    workspace.apply_defaults(Some(&row), true, XrayHighlight::Always);
    assert_eq!(workspace.active_untracked().lighting(), studio);

    workspace.apply_defaults(Some(&saved_row()), true, XrayHighlight::Always);
    assert_eq!(workspace.active_untracked().lighting(), studio, "a row with no lighting leaves it as it was");

    workspace.active_untracked().mutate_lighting(|lighting| lighting.shininess = 10.0);
    let saved = workspace.services.settings.read_untracked(|settings| settings.armor_defaults.clone()).flatten();
    let saved = saved.and_then(|row| row.lighting).expect("the change saved the lighting");
    assert_eq!(saved.shininess, 10.0);
}

/// A settings change in a non-active pane persists that pane's settings, not the active pane's.
#[test]
fn a_non_active_pane_saves_its_own_defaults() {
    let armor = ArmorWindow::open(HeadlessOptions::new(REVIEW_SIZE));
    let workspace = armor.workspace;
    let first = workspace.active_untracked();
    workspace.compare(None);
    let second = workspace.active_untracked();
    assert!(first != second, "the second pane is active");

    first.mutate_lighting(|lighting| lighting.shininess = 17.0);
    let saved = workspace.services.settings.read_untracked(|settings| settings.armor_defaults.clone()).flatten();
    let saved = saved.and_then(|row| row.lighting).expect("the change saved the lighting");
    assert_eq!(saved.shininess, 17.0, "the non-active pane's setting was saved");
}

/// The saved water reaches the open pane and a pane opened later, and the toggle saves it back.
/// Tall, so the water rows at the foot of the display section are in view.
#[test]
fn the_saved_waterline_reaches_every_pane_and_its_toggle_saves_it() {
    let mut armor = ArmorWindow::open_tall();
    let workspace = armor.workspace;
    let row = saved_row();
    workspace.services.settings.save_armor_defaults(row.clone());
    workspace.apply_defaults(Some(&row), true, XrayHighlight::Always);

    let display = workspace.active_untracked().display_settings();
    assert!(!display.show_waterline);
    assert_eq!(display.waterline_opacity, 0.6);
    workspace.compare(None);
    let later = workspace.active_untracked().display_settings();
    assert!(!later.show_waterline, "a pane opened later starts from the saved defaults");
    assert_eq!(later.waterline_opacity, 0.6);

    armor.install(ship_scene(), &[OptionSection::Display]);
    armor.click("armor-display-waterline");
    let saved = workspace.services.settings.read_untracked(|settings| settings.armor_defaults.clone()).flatten();
    let saved = saved.expect("the toggle saved the defaults");
    assert!(saved.show_waterline, "the toggle is saved");
    assert_eq!(saved.waterline_opacity, f64::from(0.6_f32), "the opacity is kept");
}

/// The saved splash-box outlines reach the open pane and a pane opened later, and turning them off
/// saves that back.
#[test]
fn the_saved_splash_boxes_reach_every_pane_and_their_toggle_saves_them() {
    let armor = ArmorWindow::open(HeadlessOptions::new(REVIEW_SIZE));
    let workspace = armor.workspace;
    let row = ArmorViewerDefaultsRow { show_splash_boxes: true, ..saved_row() };
    workspace.services.settings.save_armor_defaults(row.clone());
    workspace.apply_defaults(Some(&row), true, XrayHighlight::Always);

    assert!(workspace.active_untracked().splash_state().boxes_shown);
    workspace.compare(None);
    assert!(
        workspace.active_untracked().splash_state().boxes_shown,
        "a pane opened later starts from the saved defaults"
    );

    // As the rail's splash-box button does.
    workspace.active_untracked().set_show_splash_boxes(false);
    let saved = workspace.services.settings.read_untracked(|settings| settings.armor_defaults.clone()).flatten();
    assert!(!saved.expect("the toggle saved the defaults").show_splash_boxes, "the toggle is saved");
}

/// Choosing a mode in the common settings menu saves it.
#[test]
fn choosing_an_xray_mode_in_the_menu_saves_it() {
    let mut armor = ArmorWindow::open(HeadlessOptions::new(REVIEW_SIZE));
    armor.click("armor-sidebar-common");
    armor.click("armor-pane-xray-highlight-off");

    assert_eq!(armor.workspace.xray_highlight.get_untracked(), XrayHighlight::Off);
    let saved = armor.workspace.services.settings.read_untracked(|settings| settings.model_xray_highlight);
    assert_eq!(saved, Some(XrayHighlight::Off));
}

/// Each mode chooses whether a hover in the view shows through what is in front of it, and in
/// the while-held mode pressing and letting go of the key flips it with no pointer move between.
#[test]
fn the_xray_mode_and_the_held_key_choose_the_highlight_depth() {
    let mut armor = ArmorWindow::open(HeadlessOptions::new(REVIEW_SIZE));
    let workspace = armor.workspace;
    let cases = [
        (XrayHighlight::Always, HighlightDepth::XRay, HighlightDepth::XRay),
        (XrayHighlight::WhileHeld, HighlightDepth::Tested, HighlightDepth::XRay),
        (XrayHighlight::Off, HighlightDepth::Tested, HighlightDepth::Tested),
    ];
    for (mode, released, held) in cases {
        let mut common = workspace.common();
        common.xray_highlight = mode;
        workspace.set_common(common);
        for (key_held, expected) in [(false, released), (true, held), (false, released)] {
            let modifiers = if key_held { Modifiers::PRIMARY } else { Modifiers::NONE };
            armor.window.press_key(NamedKey::Control, modifiers);
            armor.settle();

            let depth = workspace.active_untracked().highlight_depth();
            assert_eq!(depth, expected, "{mode:?}, key held: {key_held}");
        }
    }
}

/// A compare split copies the pane it splits from: the plates hidden there stay hidden and the
/// camera stays where it was, though the copy's scene uploads only once its own view has a device.
#[test]
fn a_compare_split_keeps_the_hidden_plates_and_the_camera() {
    let mut armor = ArmorWindow::open(HeadlessOptions::new(REVIEW_SIZE));
    let workspace = armor.workspace;
    armor.install(ship_scene(), &[]);
    let source = workspace.active_untracked();
    let plate = PlateKey { zone: "Turret".to_string(), material_name: "Cit_Belt".to_string(), thickness_tenths: 0 };
    source.toggle_plate(plate);
    let mut camera = source.camera();
    camera.azimuth += 1.0;
    camera.distance *= 0.5;
    source.set_camera(camera.clone());
    armor.settle();
    let settings = source.synced_settings();

    workspace.compare(None);
    armor.settle();
    let copy = workspace.active_untracked();
    assert!(copy != source, "the split is a pane of its own");
    // Without a device here the copy's scene is held for upload, which keeps the view to put back.
    assert!(!copy.has_armor());

    assert_eq!(copy.synced_settings(), settings, "the hidden plate and the rest of the view are copied");
    let copied = copy.camera();
    assert_eq!((copied.azimuth, copied.distance), (camera.azimuth, camera.distance), "and so is the camera");
}

/// Closing a pane stops the load running into it.
#[test]
fn closing_a_pane_cancels_its_load() {
    let mut armor = ArmorWindow::open(HeadlessOptions::new(REVIEW_SIZE));
    let workspace = armor.workspace;
    workspace.compare(None);
    armor.settle();
    let closing = workspace.active_id();
    let opening = workspace.active_untracked().begin_load("Iowa".to_string());

    armor.close_tab(closing);

    assert!(opening.cancel.is_cancelled());
}

/// Ticking a model's hardpoints in the sidebar marks them in the pane showing it, and unticking
/// takes the markers away again.
#[test]
fn a_hardpoint_toggle_marks_and_unmarks_the_open_model() {
    let armor = ArmorWindow::open(HeadlessOptions::new(REVIEW_SIZE));
    let workspace = armor.workspace;
    let transform = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 2.0, 0.0, 1.0];
    let hardpoint = Hardpoint { name: HardpointName::new("HP_Muzzle"), kind: HardpointKind::Mount, transform };
    let viewport = workspace.active_untracked();
    viewport.show_armor(
        Arc::new(fixtures::model_scene(turret(), vec![hardpoint])),
        workspace.opening_layer.get_untracked(),
    );
    assert_eq!(viewport.hardpoint_labels().len(), 0, "nothing is marked yet");

    workspace.set_hardpoints_visible(HardpointTarget::Model(turret()), true);
    assert_eq!(viewport.hardpoint_labels().len(), 1, "the model's one hardpoint is marked");

    workspace.set_hardpoints_visible(HardpointTarget::Model(turret()), false);
    assert_eq!(viewport.hardpoint_labels().len(), 0, "and unmarked again");
}

#[test]
fn a_model_without_armor_keeps_only_the_mesh_and_display_sections() {
    let mut armor = ArmorWindow::open(HeadlessOptions::new(REVIEW_SIZE));
    armor.install(fixtures::model_scene(turret(), Vec::new()), &[OptionSection::Display]);
    assert!(armor.shown("armor-options-section-Display"), "Display stays");

    armor.show_tab(OptionsTab::Analysis);
    for gone in ["Trajectory", "PenCheck"] {
        assert!(!armor.shown(&format!("armor-options-section-{gone}")), "{gone} has nothing to act on");
    }
    assert!(!armor.shown("armor-splash-button"), "splash is a ship's");
    assert!(armor.shown("armor-options-tab-empty"), "the tab says it has nothing for the model");

    armor.show_tab(OptionsTab::Layers);
    assert!(!armor.shown("armor-options-section-Visibility"), "a model without armor has no zones");
    assert!(armor.shown("armor-options-section-HullParts"), "its meshes stay");
    for gone in ["armor-show-hidden-button", "armor-show-gaps-button", "armor-splash-boxes-button"] {
        assert!(!armor.shown(gone), "{gone} is for armor or a ship");
    }

    armor.show_tab(OptionsTab::Ship);
    assert!(armor.shown("armor-options-section-Configuration"));
    assert!(armor.shown("armor-export-trigger"), "a model still exports");
}

/// A model with nothing for the tab the rail is on opens on a tab that has something, rather than
/// on a blank rail.
#[test]
fn a_model_opens_on_a_tab_with_something_for_it() {
    let mut armor = ArmorWindow::open(HeadlessOptions::new(REVIEW_SIZE));
    armor.workspace.options_tab.set(OptionsTab::Analysis);
    armor.install(fixtures::model_scene(turret(), Vec::new()), &[]);

    assert_ne!(armor.workspace.options_tab.get_untracked(), OptionsTab::Analysis);
    assert!(!armor.shown("armor-options-tab-empty"), "the rail is not blank");
}

#[test]
fn a_model_with_armor_keeps_the_armor_sections_but_not_the_ship_tools() {
    let mut armor = ArmorWindow::open(HeadlessOptions::new(REVIEW_SIZE));
    armor.install(fixtures::armored_model_scene(turret()), &[]);

    armor.show_tab(OptionsTab::Analysis);
    for kept in ["Trajectory", "PenCheck"] {
        assert!(armor.shown(&format!("armor-options-section-{kept}")), "{kept} reads the model's plates");
    }
    assert!(!armor.shown("armor-splash-button"), "splash is a ship's");

    armor.show_tab(OptionsTab::Layers);
    assert!(armor.shown("armor-options-section-Visibility"), "the zones read the model's plates");
    assert!(armor.shown("armor-show-hidden-button"), "plate tools stay");
    assert!(!armor.shown("armor-splash-boxes-button"), "splash boxes are a ship's");
}

/// The ship tab holds the hull configuration, camouflage before the LOD row, and the part tree is
/// on the layers tab.
#[test]
fn the_hull_configuration_and_part_tree_sit_in_their_tabs() {
    let mut armor = ArmorWindow::open_tall();
    let mut scene = fixtures::hull_scene(turret(), vec![fixtures::hull_mesh()], 2);
    scene.camo_scheme_infos = vec![camo(0, "Default", CamoOrigin::ShipSpecific)].into();
    armor.install(scene, &[OptionSection::Configuration, OptionSection::HullParts]);

    let bounds = |armor: &ArmorWindow, id: &str| {
        let element = armor.window.by_test_id(id).unwrap_or_else(|| panic!("{id} is shown"));
        armor.window.bounds(element).expect("it is laid out")
    };
    let (camo, lod) = (bounds(&armor, "armor-camo-picker"), bounds(&armor, "armor-hull-lod-0"));
    assert!(camo.bottom() <= lod.top(), "the camo picker at {camo:?} is above the LOD row at {lod:?}");
    assert!(!armor.shown("armor-hull-visibility-tree"), "the part tree is on another tab");

    armor.show_tab(OptionsTab::Layers);
    assert!(armor.shown("armor-hull-visibility-tree"));
    assert!(!armor.shown("armor-camo-picker"), "the camo picker is on the ship tab");
}

/// Each section head is a band across its section's whole width.
#[test]
fn each_folding_head_spans_its_column() {
    let mut armor = ArmorWindow::open_tall();
    let scene = fixtures::hull_scene(turret(), vec![fixtures::hull_mesh()], 1);
    armor.install(scene, &[OptionSection::Display, OptionSection::Lighting]);

    let bounds = |id: &str| {
        let element = armor.window.by_test_id(id).unwrap_or_else(|| panic!("{id} is shown"));
        armor.window.bounds(element).expect("it is laid out")
    };
    for which in ["Display", "Lighting"] {
        let head = bounds(&format!("armor-options-section-{which}"));
        let body = bounds(&format!("armor-options-body-{which}"));
        assert!(
            head.left() <= body.left() && head.right() >= body.right(),
            "{which}'s head at {head:?} spans {body:?}"
        );
    }
}

/// The zone tree's field keeps the parts it matches, each under its zone opened to show it, counts
/// them, and says when nothing matched; clearing it brings back the zones open as they were left.
#[test]
fn the_zone_filter_shows_matches_under_their_zones_and_clearing_restores_the_tree() {
    let mut armor = ArmorWindow::open_tall();
    armor.install(two_zone_scene(), &[OptionSection::Visibility]);
    armor.workspace.active_untracked().toggle_zone_expanded("Stern".to_string());
    armor.settle();
    let (bow, stern) = ("armor-vis-zone-row-Bow", "armor-vis-zone-row-Stern");
    let belt = "armor-vis-part-row-Bow-Bow_Belt";
    let bow_deck = "armor-vis-part-row-Bow-Bow_Deck";
    let stern_deck = "armor-vis-part-row-Stern-Stern_Deck";
    assert!(!armor.shown(bow_deck), "Bow starts collapsed");
    assert!(armor.shown(stern_deck), "Stern was opened");

    armor.type_into("armor-zone-filter", "deck");
    assert!(armor.shown(bow_deck), "a match in a collapsed zone is shown");
    assert!(armor.shown(stern_deck));
    assert!(!armor.shown(belt), "the belt does not match");
    assert!(armor.shown(bow) && armor.shown(stern), "each match keeps its zone");
    assert!(armor.marked().iter().any(|marked| marked.eq_ignore_ascii_case("deck")), "the match is marked");
    assert!(armor.shown("armor-zone-filter-count"));

    armor.window.type_text("zzz");
    armor.settle();
    assert!(!armor.shown(bow) && !armor.shown(stern), "nothing is left");

    armor.erase("deckzzz");
    assert!(!armor.shown("armor-zone-filter-count"), "no count without a query");
    assert!(!armor.shown(bow_deck), "Bow is collapsed again");
    assert!(armor.shown(stern_deck), "Stern is still open");
}

/// The part tree's field keeps the meshes it matches under their group, drops groups with none,
/// and clearing it closes the groups again.
#[test]
fn the_part_filter_shows_matches_under_their_groups_and_clearing_restores_the_tree() {
    let mut armor = ArmorWindow::open_tall();
    armor.install(two_zone_scene(), &[OptionSection::HullParts]);
    let (hull, battery) = ("armor-hull-vis-group-row-Hull", "armor-hull-vis-group-row-Main Battery");
    let (fore, aft) = ("armor-hull-vis-mesh-row-Hull_Fore", "armor-hull-vis-mesh-row-Hull_Aft");
    assert!(!armor.shown(aft), "groups start collapsed");

    armor.type_into("armor-part-filter", "aft");
    assert!(armor.shown(hull) && armor.shown(aft), "the match under its group");
    assert!(!armor.shown(fore) && !armor.shown(battery), "the rest is dropped");

    armor.erase("aft");
    assert!(!armor.shown(aft), "the group is collapsed again");
    assert!(armor.shown(battery), "every group is back");
}

/// The rail's own filter narrows a tree together with the tree's field.
#[test]
fn the_rail_filter_and_a_tree_field_narrow_together() {
    let mut armor = ArmorWindow::open_tall();
    armor.install(two_zone_scene(), &[OptionSection::Visibility]);

    armor.type_into("armor-options-filter", "stern");
    armor.type_into("armor-zone-filter", "deck");

    assert!(armor.shown("armor-vis-part-row-Stern-Stern_Deck"));
    assert!(!armor.shown("armor-vis-zone-row-Bow"), "Bow does not match the rail's filter");
}

/// The rail's filter finds a camouflage, a zone and a slider, each in a collapsed section of
/// another tab, which it shows opened; Escape clears the filter and puts the chosen tab and every
/// section back as they were.
#[test]
fn the_rail_filter_opens_the_section_holding_a_match_and_escape_restores_the_rail() {
    let mut armor = ArmorWindow::open_tall();
    let mut scene = two_zone_scene();
    scene.camo_scheme_infos =
        vec![camo(0, "Default", CamoOrigin::ShipSpecific), camo(1, "Ocean Wave", CamoOrigin::Universal)].into();
    armor.install(scene, &[]);
    armor.show_tab(OptionsTab::Analysis);
    let bodies = ["Visibility", "Configuration", "Display"].map(|which| format!("armor-options-body-{which}"));

    let find = |armor: &mut ArmorWindow, query: &str, check: &dyn Fn(&ArmorWindow)| {
        armor.type_into("armor-options-filter", query);
        check(armor);
        armor.window.press_key(NamedKey::Escape, Modifiers::NONE);
        armor.settle();
        assert!(armor.shown("armor-options-page-Analysis"), "Escape after {query:?} shows the chosen tab again");
        assert!(bodies.iter().all(|body| !armor.shown(body)), "Escape after {query:?} leaves the sections closed");
    };
    find(&mut armor, "ocean wave", &|armor| {
        assert!(armor.shown("armor-options-page-Ship"), "the ship tab holds the match");
        assert!(armor.shown("armor-options-body-Configuration"), "the configuration section opens");
        assert!(!armor.marked().is_empty(), "the camouflage is drawn marked");
    });
    find(&mut armor, "stern", &|armor| {
        assert!(armor.shown("armor-options-page-Layers"), "the layers tab holds the match");
        assert!(armor.shown("armor-options-body-Visibility"), "the armor section opens");
        assert!(armor.shown("armor-vis-zone-row-Stern"));
        assert!(!armor.shown("armor-vis-zone-row-Bow"));
    });
    let roll = wt_translations::t!("ui-armor-roll").into_owned();
    find(&mut armor, &roll, &|armor| {
        assert!(armor.shown("armor-options-body-Display"), "the display section opens");
    });
    assert_eq!(armor.workspace.options_tab.get_untracked(), OptionsTab::Analysis, "a search does not choose a tab");
}

/// A search marks each tab holding a match with how many tools and sections it kept, dims and
/// refuses a tab with none, and keeps the chosen tab while it holds one.
#[test]
fn a_search_counts_the_matches_on_each_tab_and_dims_the_rest() {
    let mut armor = ArmorWindow::open_tall();
    let mut scene = two_zone_scene();
    scene.camo_scheme_infos =
        vec![camo(0, "Default", CamoOrigin::ShipSpecific), camo(1, "Ocean Wave", CamoOrigin::Universal)].into();
    armor.install(scene, &[]);
    armor.show_tab(OptionsTab::Layers);

    armor.type_into("armor-options-filter", "ocean wave");
    let badge = |armor: &ArmorWindow, tab: OptionsTab| armor.shown(&format!("armor-options-tab-count-{}", tab.id()));
    let counted = |tab: &str, count: usize| {
        wt_translations::t!("ui-armor-option_tabs-tab_matches", tab = tab, count = count).into_owned()
    };
    assert!(badge(&armor, OptionsTab::Ship), "the configuration section holds it");
    assert_eq!(armor.tab_state(OptionsTab::Ship).label, Some(counted("Ship", 1)), "the count is read with the tab");
    assert!(!badge(&armor, OptionsTab::Layers), "no count on a tab without a match");
    assert!(armor.tab_state(OptionsTab::Layers).disabled, "a tab without a match is dimmed and refused");
    assert!(!armor.tab_state(OptionsTab::Ship).disabled);
    assert_eq!(armor.tab_state(OptionsTab::Ship).selected, Some(true), "the strip shows the tab holding it");
    assert_eq!(armor.window.texts_by_class("wt-armor-tab__count"), ["1"], "one tab holds a match");

    armor.erase("ocean wave");
    armor.type_into("armor-options-filter", "stern");
    assert!(armor.shown("armor-options-page-Layers"), "the chosen tab holds a match, so it stays");
    assert_eq!(armor.tab_state(OptionsTab::Layers).label, Some(counted("Layers", 1)));

    armor.erase("stern");
    assert!(OptionsTab::ALL.iter().all(|tab| !badge(&armor, *tab)), "no counts without a search");
    assert!(OptionsTab::ALL.iter().all(|tab| !armor.tab_state(*tab).disabled), "every tab can be chosen again");
}

/// During a search Ctrl+Tab moves among the tabs holding a match, from the one shown, and leaves
/// a lone match where it is.
#[test]
fn ctrl_tab_during_a_search_skips_the_dimmed_tabs() {
    let mut armor = ArmorWindow::open_tall();
    let workspace = armor.workspace;
    armor.install(tabbed_ship_scene(), &[]);
    armor.show_tab(OptionsTab::Analysis);
    armor.type_into("armor-options-filter", "hull");
    assert!(armor.shown("armor-options-page-Ship"), "Ship holds the first match");
    let ctrl_tab = |armor: &mut ArmorWindow| {
        armor.window.press_key(NamedKey::Tab, Modifiers::PRIMARY);
        armor.settle();
    };

    armor.click("armor-viewport");
    ctrl_tab(&mut armor);
    assert_eq!(workspace.options_tab.get_untracked(), OptionsTab::Layers, "the next tab holding a match");
    ctrl_tab(&mut armor);
    assert_eq!(workspace.options_tab.get_untracked(), OptionsTab::Display, "past Analysis");
    ctrl_tab(&mut armor);
    assert_eq!(workspace.options_tab.get_untracked(), OptionsTab::Ship, "wrapping to the first");

    // A closed rail's counts can be stale, so Ctrl+Tab only reopens it during a search.
    workspace.toggle_options();
    armor.settle();
    armor.click("armor-viewport");
    ctrl_tab(&mut armor);
    assert!(workspace.options_open.get_untracked(), "Ctrl+Tab reopens the rail");
    assert_eq!(workspace.options_tab.get_untracked(), OptionsTab::Ship, "without moving off the tab");

    armor.erase("hull");
    armor.show_tab(OptionsTab::Layers);
    armor.type_into("armor-options-filter", "stern");
    armor.click("armor-viewport");
    ctrl_tab(&mut armor);
    assert_eq!(workspace.options_tab.get_untracked(), OptionsTab::Layers, "a lone match keeps its tab");
}

/// "hull" finds the hull configuration.
#[test]
fn a_search_for_hull_finds_the_configuration_section() {
    let mut armor = ArmorWindow::open_tall();
    let mut scene = two_zone_scene();
    scene.camo_scheme_infos =
        vec![camo(0, "Default", CamoOrigin::ShipSpecific), camo(1, "Ocean Wave", CamoOrigin::Universal)].into();
    armor.install(scene, &[]);
    armor.show_tab(OptionsTab::Layers);

    let hull = wt_translations::t!("ui-armor-hull_toggle").into_owned();
    armor.type_into("armor-options-filter", &hull);
    armor.show_tab(OptionsTab::Ship);

    assert!(armor.shown("armor-options-body-Configuration"), "the configuration section is kept and open");
    assert!(!armor.tab_state(OptionsTab::Ship).disabled, "the ship tab holds a match");
}

/// The ship search keeps its text while its section is folded.
#[test]
fn the_pen_ship_search_survives_a_fold() {
    let mut armor = ArmorWindow::open_tall();
    armor.install(two_zone_scene(), &[OptionSection::Ships]);
    let typed = |armor: &mut ArmorWindow| {
        let search = armor.window.by_test_id("armor-pen-search").expect("the search is shown");
        armor.window.a11y(search).and_then(|state| state.value).unwrap_or_default()
    };
    armor.type_into("armor-pen-search", "mont");

    armor.click("armor-options-section-Ships");
    assert!(!armor.shown("armor-pen-search"), "the section folds");
    armor.click("armor-options-section-Ships");

    assert_eq!(typed(&mut armor), "mont");
}

/// An export asked for from a ship row starts from the pane's hull and camo only when the pane
/// shows that ship.
#[test]
fn an_export_from_a_ship_row_seeds_the_hull_and_camo_of_that_ship_only() {
    let mut armor = ArmorWindow::open_tall();
    let mut scene = plated_ship_scene();
    scene.loaded_hull = Some("PASB001_B_Hull".to_owned());
    let chosen = camo(0, "Ocean Wave", CamoOrigin::Universal);
    let expected_key = chosen.key();
    scene.camo_scheme_infos = vec![chosen].into();
    armor.install(scene, &[]);
    let viewport = armor.workspace.active_untracked();
    viewport.select_camo(Some(CamoSchemeId(0)));

    let seed = super::export_ship_seed(viewport, &VehicleParamIndex::new("PASB001"));
    assert_eq!(seed.hull, Some("PASB001_B_Hull".to_owned()), "the ship shown starts from its hull");
    assert_eq!(
        seed.camo,
        super::panels::export::CamoSeed::Scheme(expected_key),
        "the ship shown starts from its selected camo"
    );

    let other = super::export_ship_seed(viewport, &VehicleParamIndex::new("PJSB018"));
    assert_eq!(other, super::panels::export::ShipExportSeed::default(), "another ship does not");
}

/// The armor zone tree keeps where it was scrolled when a rail search builds it again.
#[test]
fn the_zone_tree_keeps_its_scroll_across_a_search() {
    let mut armor = ArmorWindow::open_tall();
    let mut scene = two_zone_scene();
    scene.zone_part_plates = (0..40)
        .map(|index| ArmorZone {
            name: format!("Zone {index:02}"),
            parts: vec![ZonePart { name: format!("Zone_{index:02}_Deck"), plates: vec![250] }],
        })
        .collect();
    armor.install(scene, &[OptionSection::Visibility]);
    let first_row_offset = |armor: &ArmorWindow| {
        let port = armor.window.by_test_id("armor-visibility-tree-scroll").expect("the tree is shown");
        let row = armor.window.by_test_id("armor-vis-zone-row-Zone 00").expect("the first zone is built");
        let (port, row) = (armor.window.bounds(port).expect("a box"), armor.window.bounds(row).expect("a box"));
        row.origin.y.0 - port.origin.y.0
    };
    let unscrolled = first_row_offset(&armor);

    let port = armor.window.by_test_id("armor-visibility-tree-scroll").expect("the tree is shown");
    armor.window.wheel(port, 200.0).expect("the tree takes the wheel");
    armor.settle();
    let scrolled = first_row_offset(&armor);
    assert!(scrolled < unscrolled, "the tree scrolled: {unscrolled} then {scrolled}");

    armor.type_into("armor-options-filter", "zone");
    assert!((first_row_offset(&armor) - scrolled).abs() < 1.0, "the search keeps the scroll");
}

/// A tab is chosen by a click, by the arrow keys on the strip, and by Ctrl+Tab from the viewer, and
/// the choice is saved.
#[test]
fn the_tabs_switch_by_click_and_keyboard_and_the_choice_is_saved() {
    let mut armor = ArmorWindow::open(HeadlessOptions::new(REVIEW_SIZE));
    let workspace = armor.workspace;
    let saved_layout = || {
        crate::services::saved_for_test()
            .into_iter()
            .rev()
            .find(|(key, _)| *key == wows_toolkit_viewmodel::settings::keys::ARMOR_OPTIONS_LAYOUT)
            .map(|(_, json)| serde_json::from_str::<OptionsLayout>(&json).expect("the saved layout parses"))
    };

    armor.show_tab(OptionsTab::Ship);
    assert!(armor.shown("armor-options-page-Ship"));
    assert_eq!(saved_layout().map(|layout| layout.tab), Some(OptionsTab::Ship));

    armor.window.press_key(NamedKey::ArrowDown, Modifiers::NONE);
    armor.settle();
    assert_eq!(workspace.options_tab.get_untracked(), OptionsTab::Layers, "the arrows move along the strip");
    assert!(armor.shown("armor-options-page-Layers"));
    armor.window.press_key(NamedKey::ArrowUp, Modifiers::NONE);
    armor.window.press_key(NamedKey::ArrowUp, Modifiers::NONE);
    armor.settle();
    assert_eq!(workspace.options_tab.get_untracked(), OptionsTab::Display, "the strip wraps");

    workspace.toggle_options();
    armor.settle();
    // The keys reach the viewer from the viewport, where the reader's focus is when the rail is shut.
    armor.click("armor-viewport");
    armor.window.press_key(NamedKey::Tab, Modifiers::PRIMARY);
    armor.settle();
    assert!(workspace.options_open.get_untracked(), "Ctrl+Tab opens the rail");
    assert_eq!(workspace.options_tab.get_untracked(), OptionsTab::Ship, "Ctrl+Tab moves to the next tab");
    armor.window.press_key(NamedKey::Tab, Modifiers::PRIMARY | Modifiers::SHIFT);
    armor.settle();
    assert_eq!(workspace.options_tab.get_untracked(), OptionsTab::Display, "Ctrl+Shift+Tab moves back");
    assert_eq!(saved_layout().map(|layout| layout.tab), Some(OptionsTab::Display));
}

/// The saved tab and open sections are restored; folding a section saves it.
#[test]
fn the_saved_layout_is_restored_and_a_fold_saves_it() {
    let mut armor = ArmorWindow::open(HeadlessOptions::new(REVIEW_SIZE));
    let workspace = armor.workspace;
    armor.install(fixtures::armored_model_scene(turret()), &[]);
    let mut sections = OptionSectionsOpen::closed();
    sections.open(OptionSection::Visibility);
    workspace.apply_options_layout(OptionsLayout { tab: OptionsTab::Layers, sections });
    armor.settle();
    assert!(armor.shown("armor-options-page-Layers"), "the saved tab is shown");
    assert!(armor.shown("armor-options-body-Visibility"), "the saved open section is open");
    assert!(!armor.shown("armor-options-body-HullParts"), "the saved closed section is closed");

    armor.click("armor-options-section-HullParts");
    let saved = workspace.services.settings.read_untracked(|settings| settings.armor_options_layout);
    let saved = saved.expect("the settings are loaded");
    assert!(saved.sections.hull_parts && saved.sections.visibility, "the fold is saved with the rest");
    assert_eq!(saved.tab, OptionsTab::Layers);

    let other = OptionsLayout { tab: OptionsTab::Display, sections: OptionSectionsOpen::closed() };
    workspace.apply_options_layout(other);
    assert_eq!(
        workspace.options_tab.get_untracked(),
        OptionsTab::Layers,
        "a layout read after a pick does not undo it"
    );
}

/// A filter that matches nothing in the rail says so.
#[test]
fn a_rail_filter_matching_nothing_says_so() {
    let mut armor = ArmorWindow::open(HeadlessOptions::new(REVIEW_SIZE));
    armor.type_into("armor-options-filter", "qqqqzzzz");
    assert!(armor.shown("armor-options-no-match"));
}

/// The clear button beside the rail's filter shows only while something is typed, and empties it.
#[test]
fn the_rail_filter_clear_button_empties_the_filter() {
    let mut armor = ArmorWindow::open(HeadlessOptions::new(REVIEW_SIZE));
    assert!(!armor.shown("armor-options-filter-clear"), "nothing to clear");
    armor.type_into("armor-options-filter", "qqqqzzzz");
    armor.click("armor-options-filter-clear");

    assert!(armor.workspace.options_filter.get_untracked().is_empty());
    assert!(!armor.shown("armor-options-no-match"), "the rail is back");
    assert!(!armor.shown("armor-options-filter-clear"));
}

/// A zone's box clicked with Ctrl/Cmd held shows that zone alone, every time it is clicked so; a
/// plain click only turns the zone on or off. The key is read off the click itself, as when it was
/// pressed while another window had focus.
#[test]
fn a_primary_click_on_a_zone_box_solos_the_zone() {
    let mut armor = ArmorWindow::open_tall();
    armor.install(two_zone_scene(), &[OptionSection::Visibility]);
    let viewport = armor.workspace.active_untracked();
    viewport.adopt_for_test(Arc::new(two_zone_scene()));
    let shown = |zone: &str, part: &str| {
        viewport
            .read_untracked(|model| model.part_visibility.get(&(zone.to_owned(), part.to_owned())).copied())
            .flatten()
            .unwrap_or(true)
    };
    let click = |armor: &mut ArmorWindow, zone: &str, modifiers: Modifiers| {
        let id = format!("armor-vis-zone-{zone}");
        let element = armor.window.by_test_id(&id).unwrap_or_else(|| panic!("{id} is shown"));
        armor.window.click_with(element, modifiers).expect("the box can be pressed");
        armor.settle();
    };

    click(&mut armor, "Bow", Modifiers::PRIMARY);
    assert!(shown("Bow", "Bow_Belt") && shown("Bow", "Bow_Deck"), "the zone is on");
    assert!(!shown("Stern", "Stern_Deck"), "every other zone is off");

    click(&mut armor, "Bow", Modifiers::PRIMARY);
    assert!(shown("Bow", "Bow_Belt") && !shown("Stern", "Stern_Deck"), "a second solo click solos again");

    click(&mut armor, "Stern", Modifiers::NONE);
    assert!(shown("Stern", "Stern_Deck") && shown("Bow", "Bow_Belt"), "a plain click only turns its zone on");

    click(&mut armor, "Stern", Modifiers::PRIMARY);
    assert!(shown("Stern", "Stern_Deck") && !shown("Bow", "Bow_Belt"), "solo moves to the clicked zone");
}

/// The viewer's chords work from a rail control, not only from the viewport.
#[test]
fn undo_and_redo_reach_the_active_pane_from_a_rail_control() {
    let mut armor = ArmorWindow::open_tall();
    armor.install(two_zone_scene(), &[OptionSection::Visibility]);
    let viewport = armor.workspace.active_untracked();
    viewport.adopt_for_test(Arc::new(two_zone_scene()));
    let bow_shown = || {
        viewport
            .read_untracked(|model| model.part_visibility.get(&("Bow".to_owned(), "Bow_Belt".to_owned())).copied())
            .flatten()
            .unwrap_or(true)
    };

    armor.click("armor-vis-zone-Bow");
    assert!(!bow_shown(), "the box turns the zone off");

    armor.window.press_character('z', Modifiers::PRIMARY);
    armor.settle();
    assert!(bow_shown(), "Ctrl+Z on the focused box undoes the change");

    armor.window.press_character('z', Modifiers::PRIMARY | Modifiers::SHIFT);
    armor.settle();
    assert!(!bow_shown(), "Ctrl+Shift+Z redoes it");
}

/// Ctrl+Z in a text field is the field's own: it does not undo a visibility change.
#[test]
fn undo_in_the_rail_filter_leaves_the_visibility_alone() {
    let mut armor = ArmorWindow::open_tall();
    armor.install(two_zone_scene(), &[OptionSection::Visibility]);
    let viewport = armor.workspace.active_untracked();
    viewport.adopt_for_test(Arc::new(two_zone_scene()));
    let bow_shown = || {
        viewport
            .read_untracked(|model| model.part_visibility.get(&("Bow".to_owned(), "Bow_Belt".to_owned())).copied())
            .flatten()
            .unwrap_or(true)
    };
    armor.click("armor-vis-zone-Bow");
    assert!(!bow_shown(), "the box turns the zone off");

    armor.type_into("armor-options-filter", "bow");
    armor.window.press_character('z', Modifiers::PRIMARY);
    armor.settle();
    assert!(!bow_shown(), "the zone stays off");
}

/// Ctrl+S opens and closes the rail from a rail control as from the viewport, once per press.
#[test]
fn ctrl_s_toggles_the_rail_from_a_rail_control_and_from_the_viewport() {
    let mut armor = ArmorWindow::open_tall();
    let workspace = armor.workspace;
    armor.install(two_zone_scene(), &[OptionSection::Visibility]);
    workspace.active_untracked().adopt_for_test(Arc::new(two_zone_scene()));
    assert!(workspace.options_open.get_untracked(), "the rail opens up");

    armor.click("armor-vis-zone-Bow");
    armor.window.press_character('s', Modifiers::PRIMARY);
    armor.settle();
    assert!(!workspace.options_open.get_untracked(), "Ctrl+S on a rail control closes the rail");

    armor.click("armor-viewport");
    armor.window.press_character('s', Modifiers::PRIMARY);
    armor.settle();
    assert!(workspace.options_open.get_untracked(), "Ctrl+S on the viewport opens the rail once");
}

/// A row under a switch that is off is no match for the rail's filter, so the group holding it is
/// dropped; turning the switch on while the filter stands finds it.
#[test]
fn a_rail_filter_finds_a_row_under_a_switch_only_while_it_is_on() {
    let mut armor = ArmorWindow::open_tall();
    armor.install(ship_scene(), &[]);
    armor.type_into("armor-options-filter", "max fov");
    assert!(
        !armor.shown("armor-options-section-CameraRings"),
        "the zoom path is off, so nothing in the section matched"
    );

    let viewport = armor.workspace.active_untracked();
    let mut rings = viewport.camera_rings();
    rings.zoom_path = true;
    viewport.set_camera_rings(rings);
    armor.settle();
    assert!(armor.shown("armor-options-section-CameraRings"), "with the zoom path on its choice matches");
    assert!(armor.shown("armor-camera-zoom-path-max"));
}

/// Each tool label stays inside its button and the rail at twice the text size.
#[test]
fn the_tool_labels_stay_inside_the_rail() {
    let zoom = zgui::prelude::Zoom::new(2.0).expect("twice the size is a zoom");
    let options = HeadlessOptions { zoom, ..HeadlessOptions::new(REVIEW_SIZE) };
    let mut armor = ArmorWindow::open(options);
    let bounds = |armor: &ArmorWindow, id: &str| {
        let element = armor.window.by_test_id(id).unwrap_or_else(|| panic!("{id} is shown"));
        armor.window.bounds(element).expect("it is laid out")
    };
    let rail = bounds(&armor, "armor-options-panel");
    let inside = |inner: zgui::geom::Rect<zgui::geom::DevicePx, zgui::geom::Device>| {
        inner.left() >= rail.left() && inner.right() <= rail.right()
    };
    let tabs = [
        (OptionsTab::Layers, &["armor-show-hidden-button", "armor-show-gaps-button"][..]),
        (OptionsTab::Analysis, &["armor-splash-button"][..]),
        (OptionsTab::Ship, &["armor-export-trigger"][..]),
    ];
    for (tab, tools) in tabs {
        armor.show_tab(tab);
        for tool in tools {
            assert!(inside(bounds(&armor, tool)), "{tool} is inside the rail");
        }
    }
}

/// The Analysis tab opens on the ships its tools fire, above the sections that read them.
#[test]
fn the_ships_head_the_analysis_sections() {
    let armor = ArmorWindow::open(HeadlessOptions::new(REVIEW_SIZE));
    let top = |id: &str| {
        let element = armor.window.by_test_id(id).unwrap_or_else(|| panic!("{id} is shown"));
        armor.window.bounds(element).expect("it is laid out").origin.y.0
    };

    assert!(armor.shown("armor-pen-search"), "the Ships section is open by default");
    assert!(top("armor-options-section-Ships") < top("armor-options-section-Trajectory"));
    assert!(top("armor-options-section-Trajectory") < top("armor-options-section-PenCheck"));
}

/// The tool buttons fill an even two-column grid.
#[test]
fn the_rail_tools_fill_two_even_columns() {
    let mut armor = ArmorWindow::open(HeadlessOptions::new(REVIEW_SIZE));
    let bounds = |armor: &ArmorWindow, id: &str| {
        let element = armor.window.by_test_id(id).unwrap_or_else(|| panic!("{id} is shown"));
        armor.window.bounds(element).expect("it is laid out")
    };

    armor.show_tab(OptionsTab::Layers);
    let grid = bounds(&armor, "armor-options-tools");
    let [hidden, gaps, boxes] = ["armor-show-hidden-button", "armor-show-gaps-button", "armor-splash-boxes-button"]
        .map(|id| bounds(&armor, id));
    for button in [hidden, gaps, boxes] {
        assert!((button.size.width.0 - hidden.size.width.0).abs() < 1.0, "{button:?} is as wide as {hidden:?}");
        assert!(button.size.width.0 > grid.size.width.0 * 0.45, "{button:?} fills half of {grid:?}");
    }
    assert!((hidden.origin.x.0 - grid.origin.x.0).abs() < 1.0, "{hidden:?} starts the row");
    assert!((gaps.right().0 - grid.right().0).abs() < 1.0, "{gaps:?} ends the row");
}

/// The tab with two real ships compared side by side, then a third opened as a tab beside the
/// second, drawn in both appearances: the ships list, the panes, the options rail and the legend.
/// Needs a game install named by `WT_WOWS_DIR`.
#[test]
#[ignore = "needs a game install in WT_WOWS_DIR and draws on the graphics device"]
fn the_tab_renders_a_real_ship_in_dark_and_light() {
    let wows_dir = std::env::var("WT_WOWS_DIR").expect("set WT_WOWS_DIR to a WoWs install directory");
    for (appearance, name) in [(Appearance::Dark, "armor-viewer-dark"), (Appearance::Light, "armor-viewer-light")] {
        let mut armor = ArmorWindow::open(review_options(appearance));
        let workspace = armor.workspace;
        workspace.services.game_data.adopt(crate::services::GameDataRequest {
            wows_dir: Some(std::path::PathBuf::from(&wows_dir)),
            cache_dir: String::new(),
            locale: None,
            auto_dump: false,
        });
        let library = workspace.library;
        for _ in 0..600 {
            settle_in_real_time(&mut armor.window);
            if library.ready_untracked().is_some() {
                break;
            }
        }
        let bundle = library.ready_untracked().expect("the ship data loads");
        let ship_named = |name: &str| {
            let ship = bundle
                .catalog
                .ships()
                .find(|ship| ship.display_name == name)
                .unwrap_or_else(|| panic!("{name} is in the catalogue"));
            (ship.param_index.clone(), ship.display_name.clone())
        };
        let (param_index, display_name) = ship_named("Yamato");
        workspace.open_ship(param_index, display_name);
        wait_until_shown(&mut armor, "Yamato");
        workspace.compare(Some(ship_named("Montana")));
        wait_until_shown(&mut armor, "Montana");
        assert_eq!(workspace.panes().len(), 2, "the two ships are compared");
        settle_in_real_time(&mut armor.window);
        assert!(armor.shown("armor-sidebar-tree"), "the ships list is loaded");
        let path = save_shot(&mut armor.window, name);
        println!("{}", path.display());

        let (param_index, display_name) = ship_named("Iowa");
        workspace.open_in_new_tab(param_index, display_name);
        wait_until_shown(&mut armor, "Iowa");
        settle_in_real_time(&mut armor.window);
        let path = save_shot(&mut armor.window, &format!("{name}-tabs"));
        println!("{}", path.display());
    }
}

/// Lets the active pane's load run until it shows the ship called `name`.
fn wait_until_shown(armor: &mut ArmorWindow, name: &str) {
    let shown = |armor: &ArmorWindow| armor.workspace.active_untracked().shown_ship_name().as_deref() == Some(name);
    for _ in 0..300 {
        settle_in_real_time(&mut armor.window);
        if shown(armor) {
            break;
        }
    }
    assert!(shown(armor), "{name} is shown");
}

const HULL_ALBEDO: &str = "content/gameplay/usa/gun/main/textures/AGM034_a.dds";
const HULL_MATERIAL: &str = "content/gameplay/usa/gun/main/textures/AGM034.mfm";

/// The turret mesh drawn with one material, which references an albedo stored in two files and a
/// path the path store lacks.
fn textured_scene() -> LoadedShipArmor {
    scene_with_material(HULL_MATERIAL)
}

/// [`textured_scene`] with its material read from `material`.
fn scene_with_material(material: &str) -> LoadedShipArmor {
    let mut mesh = fixtures::hull_mesh();
    mesh.mfm_path = Some(material.to_string());
    let scene = fixtures::hull_scene(turret(), vec![mesh], 1);
    let file = |path: &str, edge: u32, bytes: u64| TextureFile {
        path: path.to_string(),
        size: TextureSize { width: edge, height: edge },
        bytes,
    };
    let albedo = LocatedTexture {
        path: HULL_ALBEDO.to_string(),
        files: Ok(TextureFiles {
            format: None,
            mip_count: 10,
            files: vec![
                file("content/gameplay/usa/gun/main/textures/AGM034_a.dd0", 1024, 699_192),
                file(HULL_ALBEDO, 512, 174_904),
            ],
        }),
    };
    let material = SceneMaterial {
        mfm_path: Some(material.to_string()),
        meshes: vec![HullMeshIndex::new(0)],
        mesh_names: vec!["Turret".to_string()],
        properties: Some(vec![
            PropertyTexture { property: PropertyName::Known("diffuseMap"), texture: TextureLookup::Found(albedo) },
            PropertyTexture { property: PropertyName::Known("normalMap"), texture: TextureLookup::Unresolved(7) },
        ]),
        name_matched_albedo: None,
    };
    let inventory = SceneTextures::from_materials(vec![material]);
    assert!(scene.texture_inventory.set(inventory).is_ok(), "a fresh scene has no inventory");

    scene
}

impl ArmorWindow {
    /// The labels of the menu `test_id` opens on a secondary click.
    fn menu_of(&mut self, test_id: &str) -> Vec<String> {
        let element = self.window.by_test_id(test_id).unwrap_or_else(|| panic!("{test_id} is shown"));
        self.window.right_click(element).expect("the row takes a secondary click");
        self.settle();
        let items = self.window.by_role(Role::MenuItem);

        items.into_iter().filter_map(|item| self.window.a11y(item).and_then(|state| state.label)).collect()
    }

    fn toasts(&self) -> String {
        self.window.texts_by_class("lui-toasts").concat()
    }
}

#[test]
fn the_textures_section_lists_each_material_with_its_textures() {
    let mut armor = ArmorWindow::open_tall();
    armor.install(textured_scene(), &[OptionSection::Textures]);

    let summary = armor.window.texts_by_class("wt-armor-textures__dim").concat();
    assert!(summary.contains("1 material, 1 texture"), "the summary counts what was read: {summary:?}");
    assert!(!armor.shown("armor-textures-texture-0-0"), "materials start closed");

    armor.click("armor-textures-expand-0");
    assert!(armor.shown("armor-textures-texture-0-0"), "the albedo is listed");
    assert!(armor.shown("armor-textures-texture-0-1"), "the unresolved normal map is listed");
    let roles = armor.window.texts_by_class("wt-armor-textures__role");
    assert_eq!(roles, ["Albedo (diffuseMap)", "Normal (normalMap)"]);
    let details = armor.window.texts_by_class("wt-armor-textures__dim").concat();
    assert!(details.contains("Unrecognized format, 1024x1024, 2 files, 853.6 KiB"), "{details:?}");
    assert!(details.contains("The path is not in assets.bin"), "{details:?}");
}

/// A material name wider than the rail is cut to one line, so its row is as tall as its count.
#[test]
fn a_long_material_name_keeps_its_row_one_line_tall() {
    let mut armor = ArmorWindow::open(HeadlessOptions::new(REVIEW_SIZE));
    armor.install(
        scene_with_material("content/gameplay/france/gun/main/textures/FGM055_305mm_45_Tourelle_skinned_extended.mfm"),
        &[OptionSection::Textures, OptionSection::Display],
    );
    armor.click("armor-textures-expand-0");
    let bounds = |class: &str| {
        let element = armor.window.by_class(class).unwrap_or_else(|| panic!("{class} is shown"));
        armor.window.bounds(element).expect("it is laid out")
    };
    let (head, count) = (bounds("wt-armor-textures__head"), bounds("wt-armor-textures__count"));
    assert!(
        head.size.height.0 < 2.0 * count.size.height.0,
        "the row at {head:?} is one line, as its count at {count:?} is"
    );
}

#[test]
fn a_texture_row_offers_the_override_actions() {
    let mut armor = ArmorWindow::open_tall();
    armor.install(textured_scene(), &[OptionSection::Textures]);
    armor.click("armor-textures-expand-0");

    assert_eq!(
        armor.menu_of("armor-textures-texture-0-0"),
        ["Copy Path", "Copy 2 res_mods Paths", "Show in Resource Unpacker", "Extract Files..."]
    );
    armor.click("armor-textures-copy-path");
    assert!(armor.toasts().contains(HULL_ALBEDO), "the message names the path: {:?}", armor.toasts());
}

#[test]
fn an_unresolved_texture_offers_only_its_path_id() {
    let mut armor = ArmorWindow::open_tall();
    armor.install(textured_scene(), &[OptionSection::Textures]);
    armor.click("armor-textures-expand-0");

    assert!(armor.menu_of("armor-textures-texture-0-1").is_empty(), "nothing is in the packages to act on");
}

#[test]
fn copying_override_paths_without_game_data_says_why() {
    let mut armor = ArmorWindow::open_tall();
    armor.install(textured_scene(), &[OptionSection::Textures]);
    armor.click("armor-textures-expand-0");

    armor.menu_of("armor-textures-texture-0-0");
    armor.click("armor-textures-copy-override");

    assert!(!armor.toasts().is_empty(), "a message says the mod folder is not known");
    assert!(!armor.toasts().contains(HULL_ALBEDO), "no path was copied: {:?}", armor.toasts());
}

#[test]
fn extracting_texture_files_asks_for_a_folder() {
    let mut armor = ArmorWindow::open_tall();
    armor.workspace.library.adopt_for_test(Arc::new(bundle()), None);
    armor.install(textured_scene(), &[OptionSection::Textures]);
    armor.click("armor-textures-expand-0");
    wows_toolkit_services::dialog::take_asked();

    armor.menu_of("armor-textures-texture-0-0");
    armor.click("armor-textures-extract");

    assert_eq!(wows_toolkit_services::dialog::take_asked(), vec![Asked::Folder]);
}

#[test]
fn showing_a_texture_in_the_unpacker_switches_to_it() {
    let mut armor = ArmorWindow::open_tall();
    armor.install(textured_scene(), &[OptionSection::Textures]);
    armor.click("armor-textures-expand-0");

    armor.menu_of("armor-textures-texture-0-0");
    armor.click("armor-textures-show-in-unpacker");
    settle_in_real_time(&mut armor.window);

    assert!(armor.shown("unpacker-tab"), "the Resource Unpacker is shown");
}

#[test]
fn the_viewport_menu_opens_the_section_at_the_material_of_a_mesh() {
    let mut armor = ArmorWindow::open_tall();
    armor.install(textured_scene(), &[]);
    let viewport = armor.workspace.active_untracked();
    let scene = viewport.scene_key().expect("a scene is shown");

    armor.workspace.show_textures(TextureFocus { viewport, scene, mesh: HullMeshIndex::new(0) });
    armor.settle();

    assert!(armor.shown("armor-options-body-Textures"), "the section is opened");
    assert!(armor.shown("armor-textures-texture-0-0"), "the mesh's material is opened");
}

#[test]
fn the_rail_filter_finds_a_texture_by_its_file_name() {
    let mut armor = ArmorWindow::open_tall();
    armor.install(textured_scene(), &[]);

    armor.type_into("armor-options-filter", "agm034_a");

    assert!(armor.shown("armor-textures-texture-0-0"), "the albedo matches");
    assert!(!armor.shown("armor-textures-texture-0-1"), "the normal map does not");
    assert!(armor.marked().iter().any(|mark| mark.eq_ignore_ascii_case("agm034_a")), "{:?}", armor.marked());
}

/// A real ship's textures, read through the model library, with the material under a mesh opened
/// and drawn for review. Needs a game install named by `WT_WOWS_DIR`.
#[test]
#[ignore = "needs a game install in WT_WOWS_DIR and draws on the graphics device"]
fn a_real_ship_lists_its_textures() {
    let wows_dir = std::env::var("WT_WOWS_DIR").expect("set WT_WOWS_DIR to a WoWs install directory");
    let mut armor = ArmorWindow::open(review_options(Appearance::Dark));
    let workspace = armor.workspace;
    workspace.services.game_data.adopt(crate::services::GameDataRequest {
        wows_dir: Some(std::path::PathBuf::from(&wows_dir)),
        cache_dir: String::new(),
        locale: None,
        auto_dump: false,
    });
    let library = workspace.library;
    for _ in 0..600 {
        settle_in_real_time(&mut armor.window);
        if library.ready_untracked().is_some() {
            break;
        }
    }
    let bundle = library.ready_untracked().expect("the ship data loads");
    let ship = bundle.catalog.ships().find(|ship| ship.display_name == "Yamato").expect("Yamato is in the catalogue");
    workspace.open_ship(ship.param_index.clone(), ship.display_name.clone());
    wait_until_shown(&mut armor, "Yamato");
    // A filter typed before the section is opened reads the textures to match against.
    workspace.options_filter.set("_a.dds".to_string());
    for _ in 0..600 {
        settle_in_real_time(&mut armor.window);
        if armor.shown("armor-textures-summary") {
            break;
        }
    }
    assert!(armor.shown("armor-textures-summary"), "the filter finds the albedos");
    workspace.options_filter.set(String::new());
    workspace.open_section(OptionSection::Textures);
    settle_in_real_time(&mut armor.window);
    assert!(armor.shown("armor-textures-summary"), "the textures are read");

    let viewport = workspace.active_untracked();
    let scene = viewport.scene_key().expect("a scene is shown");
    workspace.show_textures(TextureFocus { viewport, scene, mesh: HullMeshIndex::new(0) });
    settle_in_real_time(&mut armor.window);
    let details = armor.window.texts_by_class("wt-armor-textures__dim").concat();
    assert!(details.contains("BC"), "a block-compressed format is named: {details:?}");

    let path = save_shot(&mut armor.window, "armor-textures-real");
    println!("{}", path.display());
}

/// A ship with armor zones, hull parts, camouflage and a camera orbit, for the options tabs.
fn tabbed_ship_scene() -> LoadedShipArmor {
    let mut scene = ship_scene();
    let two_zones = two_zone_scene();
    scene.zone_part_plates = two_zones.zone_part_plates;
    scene.hull_part_groups = two_zones.hull_part_groups;
    scene.camo_scheme_infos =
        vec![camo(0, "Default", CamoOrigin::ShipSpecific), camo(1, "Ocean Wave", CamoOrigin::Universal)].into();

    scene
}

/// Each options tab, and a search that holds matches in two tabs, drawn in both appearances.
#[test]
#[ignore = "draws on the graphics device"]
fn the_options_tabs_render_in_dark_and_light() {
    for (appearance, suffix) in [(Appearance::Dark, "dark"), (Appearance::Light, "light")] {
        let mut armor = ArmorWindow::open(review_options(appearance));
        let mut sections = vec![OptionSection::Configuration, OptionSection::Visibility, OptionSection::HullParts];
        sections.extend([
            OptionSection::Ships,
            OptionSection::Trajectory,
            OptionSection::Display,
            OptionSection::Lighting,
        ]);
        armor.install(tabbed_ship_scene(), &sections);
        settle_in_real_time(&mut armor.window);

        for tab in OptionsTab::ALL {
            armor.show_tab(tab);
            settle_in_real_time(&mut armor.window);
            let path = save_shot(&mut armor.window, &format!("armor-options-tab-{}-{suffix}", tab.id().to_lowercase()));
            println!("{}", path.display());
        }

        armor.show_tab(OptionsTab::Analysis);
        armor.type_into("armor-options-filter", "hull");
        settle_in_real_time(&mut armor.window);
        let path = save_shot(&mut armor.window, &format!("armor-options-search-{suffix}"));
        println!("{}", path.display());
    }
}

/// A ship over the armored model fixture with five splash boxes: one at the bow, two citadel
/// boxes and two turret boxes.
fn splash_zone_scene() -> LoadedShipArmor {
    let mut scene = ship_scene();
    let shape = |name: &str, min: [f32; 3], max: [f32; 3]| SplashBox { name: name.to_string(), min, max };
    let boxes = vec![
        shape("CM_SB_bow_1", [0.0, 0.0, 4.5], [1.2, 1.8, 6.0]),
        shape("CM_SB_cit_1", [0.4, 0.0, 1.0], [2.6, 0.9, 2.6]),
        shape("CM_SB_cit_2", [0.2, 0.0, 2.6], [1.8, 1.1, 4.2]),
        shape("CM_SB_gk_1_1", [1.4, 0.6, 1.2], [2.4, 1.6, 2.2]),
        shape("CM_SB_gk_2_1", [0.4, 1.0, 3.2], [1.4, 2.0, 4.2]),
    ];
    scene.splash_box_groups = splash::build_splash_box_groups(&boxes);
    scene.splash_data = Some(ShipSplashData { boxes, box_to_zone: HashMap::new() });

    scene
}

fn box_names(names: &[&str]) -> Vec<SplashBoxName> {
    names.iter().map(|name| SplashBoxName::new(*name)).collect()
}

/// A ship with splash boxes lists them in a section of their own under the armor section, one row
/// per group with its box count, each folding open to its boxes. A ship without them has no such
/// section.
#[test]
fn the_splash_zone_section_lists_each_group_with_its_box_count() {
    let mut armor = ArmorWindow::open_tall();
    armor.install(ship_scene(), &[OptionSection::SplashZones]);
    assert!(!armor.shown("armor-options-section-SplashZones"), "a hull without splash boxes lists none");

    armor.install(splash_zone_scene(), &[OptionSection::SplashZones]);
    let bounds = |armor: &ArmorWindow, id: &str| {
        let element = armor.window.by_test_id(id).unwrap_or_else(|| panic!("{id} is shown"));
        armor.window.bounds(element).expect("it is laid out")
    };
    let (armor_head, splash_head) =
        (bounds(&armor, "armor-options-section-Visibility"), bounds(&armor, "armor-options-section-SplashZones"));
    assert!(armor_head.bottom() <= splash_head.top(), "the section follows the armor section");
    for group in ["Bow", "Citadel", "Turret"] {
        assert!(armor.shown(&format!("armor-splash-zone-group-{group}")), "{group} has a row");
    }
    assert_eq!(armor.window.texts_by_class("wt-armor-splash__count"), ["(1)", "(2)", "(2)"]);
    assert!(!armor.shown("armor-splash-zone-box-CM_SB_cit_1"), "groups start folded");

    armor.click("armor-splash-zone-group-expand-Citadel");
    assert!(armor.shown("armor-splash-zone-box-CM_SB_cit_1") && armor.shown("armor-splash-zone-box-CM_SB_cit_2"));
    let labels = armor.window.texts_by_class("wt-armor-check__label");
    assert_eq!(labels, ["Citadel 1", "Citadel 2"], "each box is named as the reader reads it");
    assert!(!armor.shown("armor-splash-zone-box-CM_SB_gk_1_1"), "Turret stays folded");
}

/// All draws every box and None none, each switching the outlines with them; a group or box box
/// draws its boxes, and the outlines go off with the last box unticked.
#[test]
fn the_splash_zone_toggles_choose_the_boxes_drawn() {
    let mut armor = ArmorWindow::open_tall();
    armor.install(splash_zone_scene(), &[OptionSection::SplashZones]);
    let viewport = armor.workspace.active_untracked();
    let every = box_names(&["CM_SB_bow_1", "CM_SB_cit_1", "CM_SB_cit_2", "CM_SB_gk_1_1", "CM_SB_gk_2_1"]);
    assert!(viewport.drawn_splash_boxes().is_empty(), "the outlines start off");

    armor.click("armor-splash-zones-all");
    assert_eq!(viewport.drawn_splash_boxes(), every);
    assert!(viewport.splash_state().boxes_shown);

    armor.click("armor-splash-zones-none");
    assert!(viewport.drawn_splash_boxes().is_empty());
    assert!(!viewport.splash_state().boxes_shown, "None turns the outlines off");

    armor.click("armor-splash-zone-group-check-Citadel");
    assert_eq!(viewport.drawn_splash_boxes(), box_names(&["CM_SB_cit_1", "CM_SB_cit_2"]));
    assert!(viewport.splash_state().boxes_shown, "a ticked group turns the outlines on");

    armor.click("armor-splash-zone-group-expand-Citadel");
    armor.click("armor-splash-zone-box-check-CM_SB_cit_1");
    assert_eq!(viewport.drawn_splash_boxes(), box_names(&["CM_SB_cit_2"]));
    armor.click("armor-splash-zone-box-check-CM_SB_cit_2-label");
    assert!(viewport.drawn_splash_boxes().is_empty());
    assert!(!viewport.splash_state().boxes_shown, "the outlines go off with the last box");

    // As the rail's splash-box button does: with nothing ticked, it ticks every box.
    viewport.set_show_splash_boxes(true);
    assert_eq!(viewport.drawn_splash_boxes(), every);
}

/// The rail's filter keeps the groups and boxes it matches by name; a match on a group keeps every
/// box in it. A search typed on another tab finds the list on Layers.
#[test]
fn the_rail_filter_narrows_the_splash_zone_list() {
    let mut armor = ArmorWindow::open_tall();
    armor.install(splash_zone_scene(), &[]);
    armor.show_tab(OptionsTab::Analysis);

    armor.type_into("armor-options-filter", "citadel");
    assert!(armor.shown("armor-options-tab-count-Layers"), "Layers counts the match");
    assert!(armor.shown("armor-options-page-Layers"), "and is shown in place of the chosen tab");
    assert!(armor.shown("armor-options-body-SplashZones"), "the section opens on a match");
    assert!(armor.shown("armor-splash-zone-box-CM_SB_cit_1") && armor.shown("armor-splash-zone-box-CM_SB_cit_2"));
    assert!(!armor.shown("armor-splash-zone-group-Bow") && !armor.shown("armor-splash-zone-group-Turret"));
    assert!(!armor.shown("armor-splash-zones-all"), "the bulk switches are put away");
    armor.erase("citadel");

    armor.type_into("armor-options-filter", "turret 21");
    assert!(armor.shown("armor-splash-zone-group-Turret"), "a box match keeps its group");
    assert!(armor.shown("armor-splash-zone-box-CM_SB_gk_2_1"));
    assert!(!armor.shown("armor-splash-zone-box-CM_SB_gk_1_1"), "the other turret box does not match");

    // The group box acts only on the boxes the filter kept.
    armor.click("armor-splash-zone-group-check-Turret");
    assert_eq!(armor.workspace.active_untracked().drawn_splash_boxes(), box_names(&["CM_SB_gk_2_1"]));
}

/// Hovering a group or box row highlights its boxes on the hull, and leaving the row clears it.
#[test]
fn hovering_a_splash_zone_row_highlights_its_boxes() {
    let mut armor = ArmorWindow::open_tall();
    armor.install(splash_zone_scene(), &[OptionSection::SplashZones]);
    let viewport = armor.workspace.active_untracked();
    armor.click("armor-splash-zone-group-expand-Citadel");
    let hover = |armor: &mut ArmorWindow, id: &str| {
        let element = armor.window.by_test_id(id).unwrap_or_else(|| panic!("{id} is shown"));
        armor.window.hover(element).expect("the row can be hovered");
        armor.settle();
    };

    hover(&mut armor, "armor-splash-zone-box-CM_SB_cit_1");
    let one = SidebarHighlightKey::SplashBoxes(vec!["CM_SB_cit_1".to_string()]);
    assert_eq!(viewport.sidebar_highlight_key(), Some(one));

    hover(&mut armor, "armor-splash-zone-group-Citadel");
    let group = SidebarHighlightKey::SplashBoxes(vec!["CM_SB_cit_1".to_string(), "CM_SB_cit_2".to_string()]);
    assert_eq!(viewport.sidebar_highlight_key(), Some(group));

    hover(&mut armor, "armor-options-filter");
    assert_eq!(viewport.sidebar_highlight_key(), None, "leaving the rows clears the highlight");

    // Ctrl+Tab takes the hovered row away without its pointer leaving it.
    hover(&mut armor, "armor-splash-zone-group-Citadel");
    armor.workspace.cycle_options_tab(true);
    armor.settle();
    assert!(!armor.shown("armor-splash-zone-group-Citadel"));
    assert_eq!(viewport.sidebar_highlight_key(), None, "a tab change clears the highlight of the row it hides");
}

/// A ship opened while the outlines are on draws every box, whatever was ticked on the ship
/// before.
#[test]
fn loading_a_ship_with_the_splash_zones_on_ticks_every_box() {
    let mut armor = ArmorWindow::open_tall();
    let workspace = armor.workspace;
    let row = ArmorViewerDefaultsRow { show_splash_boxes: true, ..saved_row() };
    workspace.apply_defaults(Some(&row), true, XrayHighlight::Always);

    armor.install(splash_zone_scene(), &[OptionSection::SplashZones]);
    let viewport = workspace.active_untracked();
    assert_eq!(viewport.drawn_splash_boxes().len(), 5, "every box is ticked");

    viewport.set_splash_boxes_checked(box_names(&["CM_SB_bow_1"]), false);
    assert_eq!(viewport.drawn_splash_boxes().len(), 4);
    armor.install(splash_zone_scene(), &[OptionSection::SplashZones]);
    assert_eq!(viewport.drawn_splash_boxes().len(), 5, "the next ship starts with every box ticked");
}

/// The splash zone list with every box outlined on the hull and one box row hovered, in dark and
/// light.
#[test]
#[ignore = "draws on the graphics device; run by hand to review the splash zone list"]
fn the_splash_zone_list_renders_in_dark_and_light() {
    for (appearance, name) in
        [(Appearance::Dark, "armor-splash-zones-dark"), (Appearance::Light, "armor-splash-zones-light")]
    {
        let mut armor = ArmorWindow::open(review_options(appearance));
        armor.install(splash_zone_scene(), &[OptionSection::SplashZones]);
        let viewport = armor.workspace.active_untracked();
        armor.settle_until(|| viewport.read_untracked(|model| model.current_armor.is_some()).unwrap_or(false));
        armor.click("armor-splash-zones-all");
        armor.click("armor-splash-zone-group-expand-Citadel");
        armor.click("armor-splash-zone-group-expand-Turret");
        let row = armor.window.by_test_id("armor-splash-zone-box-CM_SB_cit_2").expect("the box row is shown");
        armor.window.hover(row).expect("the row can be hovered");
        settle_in_real_time(&mut armor.window);

        let path = save_shot(&mut armor.window, name);
        println!("{}", path.display());
    }
}

/// [`plated_scene`] as a ship, which is what the trajectory and penetration sections are for.
fn plated_ship_scene() -> LoadedShipArmor {
    let mut scene = plated_scene();
    scene.subject =
        SceneSubject::Ship(ShipSubject { vehicle_param_index: VehicleParamIndex::new("PASB001"), parts: Vec::new() });

    scene
}

/// The tab, tall enough that the options rail shows the whole of its Analysis tab, drawn on the
/// graphics device in `appearance`.
fn tall_review_window(appearance: Appearance) -> ArmorWindow {
    let size = landaire_ui::test_support::WindowSize { width: 1280.0, height: 1400.0 };
    ArmorWindow::open(HeadlessOptions { size, ..review_options(appearance) })
}

/// A cast arc's editor with its plate list unfolded, in dark and light.
#[test]
#[ignore = "draws on the graphics device; run by hand to review the trajectory detail"]
fn the_trajectory_detail_renders_in_dark_and_light() {
    for (appearance, name) in
        [(Appearance::Dark, "armor-trajectory-detail-dark"), (Appearance::Light, "armor-trajectory-detail-light")]
    {
        let mut armor = tall_review_window(appearance);
        armor.install(plated_ship_scene(), &[OptionSection::Trajectory]);
        let viewport = armor.workspace.active_untracked();
        armor.settle_until(|| viewport.read_untracked(|model| model.current_armor.is_some()).unwrap_or(false));
        let ship = ComparisonShip {
            param_index: "PJSB018".to_string(),
            display_name: "Yamato".to_string(),
            tier: 10,
            nation: "japan".to_string(),
            species: Species::Battleship,
            shells: vec![iowa_ap()],
        };
        viewport.set_cast_shell(Some(CastShell { ship, shell_index: Some(0) }));
        add_cast_arc(viewport, Km::new(12.0)).expect("the viewport takes an arc");
        armor.settle();
        armor.click("armor-arc-plates-toggle");
        assert!(armor.shown("armor-plate-2"), "the plate list is unfolded");
        settle_in_real_time(&mut armor.window);

        let path = save_shot(&mut armor.window, name);
        println!("{}", path.display());
    }
}

/// A shell picked in the incoming fire log, its path drawn over the hull and its plates listed, in
/// dark and light.
#[test]
#[ignore = "draws on the graphics device; run by hand to review the incoming shell detail"]
fn the_incoming_detail_renders_in_dark_and_light() {
    for (appearance, name) in
        [(Appearance::Dark, "armor-incoming-detail-dark"), (Appearance::Light, "armor-incoming-detail-light")]
    {
        let mut armor = tall_review_window(appearance);
        armor.install(plated_ship_scene(), &[OptionSection::PenCheck]);
        let viewport = armor.workspace.active_untracked();
        armor.settle_until(|| viewport.read_untracked(|model| model.current_armor.is_some()).unwrap_or(false));
        let center = viewport
            .read_untracked(|model| model.current_armor.as_ref().map(|armor| armor.center()))
            .flatten()
            .expect("the scene is uploaded");
        let fire = salvo_on_plate(center, 2);
        viewport.compare_incoming(&fire.context.taken, &fire.context.shells);
        armor.workspace.active_replay_untracked().incoming.set(fire);
        armor.settle();
        armor.click("armor-incoming-salvo-0");
        armor.click("armor-incoming-shell-0-0");
        assert!(armor.shown("armor-incoming-detail"), "the picked shell's detail is shown");
        settle_in_real_time(&mut armor.window);

        let path = save_shot(&mut armor.window, name);
        println!("{}", path.display());
    }
}

/// A replay's ship with the incoming fire log beside it: the compass over the hull, the health
/// strip with its ends labelled, and each salvo headed by its shell and range, in dark and light.
#[test]
#[ignore = "draws on the graphics device; run by hand to review the incoming fire log"]
fn the_incoming_log_renders_in_dark_and_light() {
    for (appearance, name) in
        [(Appearance::Dark, "armor-incoming-log-dark"), (Appearance::Light, "armor-incoming-log-light")]
    {
        let mut armor = tall_review_window(appearance);
        armor.install(plated_ship_scene(), &[OptionSection::PenCheck]);
        let viewport = armor.workspace.active_untracked();
        armor.settle_until(|| viewport.read_untracked(|model| model.current_armor.is_some()).unwrap_or(false));
        let center = viewport
            .read_untracked(|model| model.current_armor.as_ref().map(|armor| armor.center()))
            .flatten()
            .expect("the scene is uploaded");
        let mut fire = salvo_on_plate(center, 2);
        let shells: Vec<_> = fire.context.shells.keys().copied().collect();
        for shell in shells {
            fire.context.shell_names.insert(shell, "AP Mk8".to_owned());
        }
        viewport.set_hit_health(Some(42_000.0));
        viewport.compare_incoming(&fire.context.taken, &fire.context.shells);
        let replay = armor.workspace.active_replay_untracked();
        replay.incoming.set(fire);
        replay.playback_at.set(Some(GameClock(300.0)));
        armor.settle();
        assert!(armor.shown("armor-incoming-fired-0"), "the salvo names its shell");
        settle_in_real_time(&mut armor.window);

        let path = save_shot(&mut armor.window, name);
        println!("{}", path.display());
    }
}

//! The Armor Viewer tab: the ships list beside the viewport dock, with the options rail on the
//! right and the thickness legend floating over the viewports.
//!
//! [`workspace::ArmorWorkspace`] holds the panes, each a tab of the dock, and the loads that fill
//! them. The ship data comes from [`library::ArmorLibrary`], which the shell holds so the palette
//! lists the ships from any tab. A ship opened from the palette or from a replay viewport is opened
//! in the active pane once the ship data has loaded.

mod dock;
pub mod library;
pub mod options;
mod pane_replay;
pub mod panels;
mod shortcut;
pub mod sidebar;
#[cfg(test)]
mod test_fixtures;
#[cfg(test)]
mod tests;
pub mod viewport;
pub mod workspace;

use std::sync::Arc;

use landaire_ui::PanelSide;
use landaire_ui::PanelWidth;
use landaire_ui::SideEdge;
use landaire_ui::SidePanel;
use landaire_ui::SideSplitProps;
use landaire_ui::WidthRange;
use wows_toolkit_armor::load_ship::SceneSubject;
use wows_toolkit_armor::model_refs::VehicleParamIndex;
use wows_toolkit_config::queries::ArmorViewerDefaultsRow;
use wows_toolkit_viewmodel::armor::options_panel::OptionsLayout;
use wows_toolkit_viewmodel::settings::XrayHighlight;
use wt_translations::t;
use zgui::component;
use zgui::css;
use zgui::reactive::LocalStorage;
use zgui::reactive::Memo;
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
use zgui::reactive::prelude::UpdateValue;
use zgui::view;
use zgui::view::EventCx;
use zgui::view::IntoView;
use zgui::view::ShowProps;
use zgui::view::events;
use zgui::view::install_stylesheet;
use zgui::vocab::Key;
use zgui::vocab::NamedKey;

use crate::services::Services;
use crate::shell::Shell;
use crate::shell::palette::TabRequest;
use crate::shell::tabs::AppTab;
use crate::shell::tabs::ModeHint;
use crate::shell::tabs::ModifierKey;
use crate::shell::tabs::PanelToggle;
use crate::shell::tabs::TabChrome;
use crate::tabs::armor_viewer::dock::ArmorDockProps;
use crate::tabs::armor_viewer::library::ModelsState;
use crate::tabs::armor_viewer::library::ViewerFeed;
use crate::tabs::armor_viewer::options::OptionsRailProps;
use crate::tabs::armor_viewer::panels::export::ExportRequest;
use crate::tabs::armor_viewer::panels::export::ShipExportSeed;
use crate::tabs::armor_viewer::panels::legend::ArmorLegendProps;
use crate::tabs::armor_viewer::shortcut::take_viewer_shortcut;
use crate::tabs::armor_viewer::sidebar::ArmorSidebarProps;
use crate::tabs::armor_viewer::sidebar::ModelsSource;
use crate::tabs::armor_viewer::sidebar::SidebarCatalog;
use crate::tabs::armor_viewer::sidebar::SidebarEvent;
use crate::tabs::armor_viewer::viewport::ArmorViewportState;
use crate::tabs::armor_viewer::viewport::OpeningLayer;
use crate::tabs::armor_viewer::viewport::XRAY_KEY;
use crate::tabs::armor_viewer::workspace::ArmorWorkspace;

const SHEET: &str = "wt-armor-viewer";

const CSS: &str = css!(
    ".wt-armor { position: relative; display: flex; flex-direction: column; flex: 1 1 auto; min-width: 0; min-height: 0; }
    .wt-armor__main { position: relative; display: flex; flex: 1 1 auto; min-width: 0; min-height: 0; overflow: hidden; }"
);

/// The ships list's width, as the replays listing's, and how far it may be dragged.
const SIDEBAR_WIDTH: PanelWidth = PanelWidth(240.0);
const SIDEBAR_RANGE: WidthRange = WidthRange { min: PanelWidth(180.0), max: PanelWidth(480.0) };

/// The rail is fixed: its sections are their own widths, so a drag could only overflow or pad them.
/// It holds the tab strip beside a 300 px column of sections.
const OPTIONS_WIDTH: PanelWidth = PanelWidth(330.0);
const OPTIONS_RANGE: WidthRange = WidthRange::fixed(OPTIONS_WIDTH);

#[cfg(test)]
thread_local! {
    /// The workspace the tab last made, for a test to drive.
    pub static BUILT: std::cell::Cell<Option<ArmorWorkspace>> = const { std::cell::Cell::new(None) };
}

#[component]
pub fn ArmorViewerTab() -> impl IntoView {
    install_stylesheet(SHEET, CSS);
    let shell = Shell::current();
    let services = Services::current();
    let library = shell.armor;
    library.want();
    let workspace = ArmorWorkspace::new(services, library);
    #[cfg(test)]
    BUILT.with(|built| built.set(Some(workspace)));

    adopt_defaults(workspace);
    take_requests(shell, workspace);
    follow_panes(workspace);
    follow_dock(workspace);
    publish_chrome(shell, workspace);
    follow_xray_key(shell, workspace);

    let catalog: Signal<Option<Arc<SidebarCatalog>>, LocalStorage> = {
        let built = Memo::new(move |_| library.ready().map(|bundle| Arc::as_ptr(&bundle) as usize));
        // A memo read with `track` before it was ever computed follows nothing, so it is read.
        Signal::derive_local(move || {
            built.get()?;
            library.ready_untracked().map(|bundle| {
                Arc::new(SidebarCatalog {
                    assets: Arc::clone(&bundle.assets),
                    catalog: Arc::clone(&bundle.catalog),
                    art: Arc::clone(&bundle.sidebar_art),
                })
            })
        })
    };
    let models = Signal::derive_local(move || match library.models() {
        ModelsState::NotStarted | ModelsState::Loading => ModelsSource::Loading,
        ModelsState::Failed => ModelsSource::Unavailable,
        ModelsState::Ready(models) => ModelsSource::Ready(Arc::clone(&models.library)),
    });
    let common = Signal::derive_local(move || workspace.common());
    let open = Signal::derive_local(move || workspace.open_target());
    let hardpoints = Signal::derive_local(move || workspace.hardpoints.get());
    let on_event = UnsyncCallback::new(move |event: SidebarEvent| on_sidebar_event(shell, workspace, event));

    let sidebar_width = RwSignal::new_local(SIDEBAR_WIDTH);
    let options_width = RwSignal::new_local(OPTIONS_WIDTH);
    let on_legend_change = UnsyncCallback::new(move |()| workspace.save_defaults());
    let legend_shown = move || {
        let active = workspace.active();
        let armor = active.scene_features().map(|features| features.armor);
        workspace.legend.get().visible
            && active.scene_problem().is_none()
            && armor.unwrap_or_else(|| workspace.ship_loaded.get())
    };

    view! {
        column(
            class = "wt-armor",
            attr:data-testid = "armor-viewer-tab",
            on:key_down = move |ev| {
                cycle_options_tab(workspace, ev);
                take_viewer_shortcut(workspace, ev);
            }
        ) {
            SideSplit(
                open = workspace.sidebar_open,
                width = sidebar_width,
                range = SIDEBAR_RANGE,
                resize_label = t!("ui-armor-ships").into_owned(),
                keep_mounted = true,
                attr:data-testid = "armor-viewer-ships"
            ) {
                SidePanel(slot) {
                    ArmorSidebar(
                        catalog = catalog,
                        models = models,
                        common = common,
                        open = open,
                        hardpoints = hardpoints,
                        on_event = on_event
                    )
                }
                SideSplit(
                    open = workspace.options_open,
                    width = options_width,
                    range = OPTIONS_RANGE,
                    edge = SideEdge::Right,
                    resize_label = t!("ui-armor-options").into_owned(),
                    attr:data-testid = "armor-viewer-options"
                ) {
                    SidePanel(slot) {
                        OptionsRail(workspace = workspace)
                    }
                    box(class = "wt-armor__main") {
                        ArmorDock(workspace = workspace)
                    }
                }
            }
            Show(when = legend_shown) {
                ArmorLegend(state = workspace.legend, on_saved_change = Some(on_legend_change))
            }
        }
    }
}

/// Seeds the panes, the legend, what a model opens showing and the options panel from the saved
/// settings, once they are read.
fn adopt_defaults(workspace: ArmorWorkspace) {
    let settings = workspace.services.settings;
    let adopted = StoredValue::new(false);
    let adopting = RenderEffect::new(move |_| {
        if adopted.get_value() {
            return;
        }
        let Some(saved) = settings.read(|settings| SavedArmorSettings {
            defaults: settings.armor_defaults.clone(),
            show_armor: settings.model_show_armor,
            xray_highlight: settings.model_xray_highlight,
            layout: settings.armor_options_layout,
        }) else {
            return;
        };
        adopted.set_value(true);
        workspace.apply_defaults(saved.defaults.as_ref(), saved.show_armor, saved.xray_highlight);
        workspace.apply_options_layout(saved.layout);
    });
    on_cleanup_local(move || drop(adopting));

    // Once adopted, what a model opens showing and the x-ray mode follow their settings, which the
    // settings drawer writes too.
    let following = RenderEffect::new(move |_| {
        let Some((show_armor, xray_highlight)) =
            settings.read(|settings| (settings.model_show_armor, settings.model_xray_highlight))
        else {
            return;
        };
        if !adopted.get_value() {
            return;
        }

        let layer = OpeningLayer::from_show_armor(show_armor);
        if workspace.opening_layer.get_untracked() != layer {
            workspace.opening_layer.set(layer);
        }
        if workspace.xray_highlight.get_untracked() != xray_highlight {
            workspace.xray_highlight.set(xray_highlight);
        }
    });
    on_cleanup_local(move || drop(following));
}

/// What the tab takes from the saved settings.
struct SavedArmorSettings {
    defaults: Option<ArmorViewerDefaultsRow>,
    show_armor: bool,
    xray_highlight: XrayHighlight,
    layout: OptionsLayout,
}

/// Ctrl+Tab and Ctrl+Shift+Tab move to the next and previous options tab from anywhere in the
/// viewer, opening the rail if it is closed.
fn cycle_options_tab(workspace: ArmorWorkspace, ev: &mut EventCx<'_, events::KeyDown>) {
    if ev.key != Key::Named(NamedKey::Tab) || !ev.modifiers.primary() {
        return;
    }

    workspace.cycle_options_tab(!ev.modifiers.shift());
    ev.prevent_default();
    ev.stop_propagation();
}

/// Opens what the palette and replay viewports ask for, once the ship data has loaded: a ship
/// asked for before that waits rather than being dropped. Once the data has failed to load nothing
/// can be opened, so what waits is dropped.
fn take_requests(shell: Shell, workspace: ArmorWorkspace) {
    let library = workspace.library;
    let waiting = StoredValue::new_local(Vec::<Waiting>::new());
    let requests = RenderEffect::new(move |_| {
        let taken: Vec<Waiting> = shell
            .palette
            .take_requests(AppTab::ArmorViewer)
            .into_iter()
            .map(|request| match request {
                TabRequest::ViewArmor { param_index, display_name } => Waiting::Open(param_index.0, display_name),
                TabRequest::Search(_)
                | TabRequest::ShowStats(_)
                | TabRequest::ShowSessionOverview
                | TabRequest::RevealInUnpacker { .. } => Waiting::Nothing,
            })
            .chain(library.take_feed().into_iter().map(Waiting::Feed))
            .collect();
        if library.failed() {
            if !taken.is_empty() {
                tracing::warn!("armor viewer: the ship data failed to load, so {} requests are dropped", taken.len());
            }
            waiting.set_value(Vec::new());
            return;
        }
        if !taken.is_empty() {
            waiting.update_value(|waiting| {
                for asked in taken {
                    match asked {
                        Waiting::Feed(feed) => push_waiting_feed(waiting, feed),
                        asked => waiting.push(asked),
                    }
                }
            });
        }
        if library.ready().is_none() {
            return;
        }
        let ready = waiting.try_update_value(std::mem::take).unwrap_or_default();
        for asked in ready {
            match asked {
                Waiting::Open(param_index, display_name) => workspace.open_ship(param_index, display_name),
                Waiting::Feed(ViewerFeed::Show { source, shown, seek }) => {
                    workspace.show_with_hits(source, *shown, seek)
                }
                Waiting::Feed(ViewerFeed::Followed { source, followed }) => workspace.follow_hits(source, followed),
                Waiting::Feed(ViewerFeed::Renamed { source, shown }) => workspace.rename_incoming(source, *shown),
                Waiting::Nothing => {}
            }
        }
    });
    on_cleanup_local(move || drop(requests));
}

/// A request held until the ship data has loaded.
enum Waiting {
    Open(String, String),
    Feed(ViewerFeed),
    Nothing,
}

/// Holds `feed` after the rest, keeping only each viewport's latest position as the library does.
fn push_waiting_feed(waiting: &mut Vec<Waiting>, mut feed: ViewerFeed) {
    if let ViewerFeed::Followed { source, followed } = &mut feed
        && let Some(at) =
            waiting.iter().rposition(|held| matches!(held, Waiting::Feed(held) if held.moves_hits_of(*source)))
        && matches!(waiting[at], Waiting::Feed(ViewerFeed::Followed { .. }))
        && let Waiting::Feed(ViewerFeed::Followed { followed: earlier, .. }) = waiting.remove(at)
    {
        followed.supersede(earlier);
    }
    waiting.push(Waiting::Feed(feed));
}

/// Keeps every pane firing the checker's ship, and the checker reading the plate under the pointer.
fn follow_panes(workspace: ArmorWorkspace) {
    let cast = Memo::new(move |_| workspace.cast_key());
    let casting = RenderEffect::new(move |_| {
        let _ = cast.get();
        let _ = workspace.panes();
        workspace.push_cast_ship();
    });
    let plate = RenderEffect::new(move |_| workspace.follow_pointer_plate());
    on_cleanup_local(move || {
        drop(casting);
        drop(plate);
    });
}

/// Makes a pane whose tab is chosen the active one, and lets go of panes whose tabs close.
fn follow_dock(workspace: ArmorWorkspace) {
    let following = RenderEffect::new(move |before| workspace.follow_dock(before.as_ref()));
    on_cleanup_local(move || drop(following));
}

/// Puts the ships list and options rail toggles on the status bar, and names what a held key
/// changes: Ctrl makes a zone's checkbox show that zone alone, and Shift makes a click on the hull
/// cast a shell. Neither does anything before a ship is shown.
fn publish_chrome(shell: Shell, workspace: ArmorWorkspace) {
    let Some(chrome) = TabChrome::current() else { return };
    let locale = workspace.services.locale;
    let toggles = RenderEffect::new(move |_| {
        locale.track();
        chrome.set_toggles(vec![
            PanelToggle {
                test_id: "armor-ships-toggle",
                name: t!("ui-armor-ships").into_owned(),
                side: PanelSide::Left,
                open: workspace.sidebar_open,
            },
            PanelToggle {
                test_id: "armor-options-toggle",
                name: t!("ui-armor-options").into_owned(),
                side: PanelSide::Right,
                open: workspace.options_open,
            },
        ]);
    });
    let mode = RenderEffect::new(move |_| {
        let mode = workspace.ship_loaded.get().then(|| {
            if ModifierKey::Primary.is_down(shell.held_modifiers()) {
                ModeHint { key: ModifierKey::Primary, name_key: "ui-armor-mode_solo_zone" }
            } else {
                ModeHint { key: ModifierKey::Shift, name_key: "ui-armor-mode_cast_trajectory" }
            }
        });
        chrome.set_mode(mode);
    });
    on_cleanup_local(move || {
        drop(toggles);
        drop(mode);
        chrome.set_mode(None);
    });
}

/// Keeps every pane's hover highlight with the x-ray mode and its key, so pressing or letting go
/// of the key takes effect without a pointer move.
fn follow_xray_key(shell: Shell, workspace: ArmorWorkspace) {
    let depth = RenderEffect::new(move |_| {
        workspace.set_highlight_depth(XRAY_KEY.is_down(shell.held_modifiers()));
    });
    on_cleanup_local(move || drop(depth));
}

/// The hull, modules, and camo `viewport` shows `ship` with, which the export starts from.
/// Empty when it shows another ship or none, whose selections would not belong to `ship`.
fn export_ship_seed(viewport: ArmorViewportState, ship: &VehicleParamIndex) -> ShipExportSeed {
    let Some(armor) = viewport.shown_untracked() else {
        return ShipExportSeed::default();
    };
    let SceneSubject::Ship(shown) = &armor.subject else {
        return ShipExportSeed::default();
    };
    if shown.vehicle_param_index != *ship {
        return ShipExportSeed::default();
    }

    viewport.ship_export_seed()
}

fn on_sidebar_event(shell: Shell, workspace: ArmorWorkspace, event: SidebarEvent) {
    match event {
        SidebarEvent::OpenShip(ship) => workspace.open_ship(ship.param_index.as_str().to_owned(), ship.display_name),
        SidebarEvent::OpenModel { model, from_ship } => workspace.open_model(model, from_ship),
        SidebarEvent::OpenBuilding(building) => workspace.open_building(building),
        SidebarEvent::CompareSplit(ship) => {
            workspace.compare(ship.map(|ship| (ship.param_index.as_str().to_owned(), ship.display_name)));
        }
        SidebarEvent::OpenInNewTab(ship) => {
            workspace.open_in_new_tab(ship.param_index.as_str().to_owned(), ship.display_name);
        }
        SidebarEvent::ExportShip(ship) => {
            let Some(bundle) = workspace.library.ready_untracked() else {
                tracing::warn!("armor viewer: export requested before ship assets finished loading");
                return;
            };
            let seed = export_ship_seed(workspace.active_untracked(), &ship.param_index);
            let request = ExportRequest::Ship {
                param_index: ship.param_index.as_str().to_owned(),
                display_name: ship.display_name,
                seed,
            };
            panels::export::open_export_dialog(shell, request, Arc::clone(&bundle.assets));
        }
        SidebarEvent::ExportModel { model, from_ship } => {
            let (Some(bundle), Some(models)) =
                (workspace.library.ready_untracked(), workspace.library.models_ready_untracked())
            else {
                tracing::warn!("model viewer: export requested before the model library finished loading");
                return;
            };
            let request = wows_toolkit_armor::load_model::ModelLoadRequest::new(model, from_ship);
            panels::export::open_export_dialog(
                shell,
                ExportRequest::Model { request, models },
                Arc::clone(&bundle.assets),
            );
        }
        SidebarEvent::Hardpoints { target, visible } => workspace.set_hardpoints_visible(target, visible),
        SidebarEvent::Common(common) => workspace.set_common(common),
    }
}

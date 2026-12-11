//! The options rail's Ships section: the ships the Analysis tab fires. Splash readouts, trajectory
//! casts and the pen check all read this one list, so it heads the tab.

use landaire_ui::TooltipContentProps;
use landaire_ui::TooltipProps;
use landaire_ui::TooltipTriggerProps;
use wows_toolkit_icons::Glyph;
use wows_toolkit_viewmodel::armor::penetration::ComparisonShip;
use wowsunpack::game_params::types::tier_roman;
use wt_translations::t;
use zgui::component;
use zgui::css;
use zgui::reactive::LocalStorage;
use zgui::reactive::RwSignal;
use zgui::reactive::Signal;
use zgui::reactive::prelude::Update;
use zgui::reactive::prelude::With;
use zgui::view;
use zgui::view::AnyView;
use zgui::view::IntoView;
use zgui::view::NodeRef;
use zgui::view::install_stylesheet;
use zgui_ui::ButtonProps;
use zgui_ui::ButtonSize;
use zgui_ui::ButtonVariant;
use zgui_ui::CheckboxProps;
use zgui_ui::Checked;
use zgui_ui::LabelProps;
use zgui_ui::ToggleProps;
use zgui_ui::ToggleSize;
use zgui_ui_primitives::Binding;

use crate::icons::AppIconProps;
use crate::services::Services;
use crate::tabs::armor_viewer::panels::pen::PenetrationState;
use crate::tabs::armor_viewer::panels::pen::ShipSearchInputs;
use crate::tabs::armor_viewer::panels::pen::ShipSearchProps;

const SHEET: &str = "wt-armor-ships";

const CSS: &str = css!(
    ".wt-armor-ships { display: flex; flex-direction: column; gap: 8px; min-width: 0; }
    .wt-armor-ships__check { display: flex; align-items: center; gap: 6px; font-size: 12px; }
    .wt-armor-ships__slot { display: flex; flex-direction: column; }
    .wt-armor-ships__list { display: flex; flex-direction: column; gap: 2px; }
    .wt-armor-ships__row { display: flex; align-items: center; gap: 4px; }
    .wt-armor-ships__name { flex: 1; min-width: 0; font-size: 12px; font-weight: 700; overflow: hidden;
        white-space: nowrap; text-overflow: ellipsis; }"
);

/// The section body: the IFHE skill, the search, and a row per ship with which one casts fire.
#[component]
pub fn ShipsPanel(pen: RwSignal<PenetrationState, LocalStorage>, search: ShipSearchInputs) -> impl IntoView {
    install_stylesheet(SHEET, CSS);
    let locale = Services::current().locale;
    let ifhe = Signal::derive_local(move || if pen.with(|pen| pen.ifhe) { Checked::Yes } else { Checked::No });
    let ifhe_box = NodeRef::new();
    let ifhe_name = NodeRef::new();

    let rows = move || {
        let (ships, firing) = pen.with(|pen| (pen.ships.clone(), pen.firing_ship.clone()));
        if ships.is_empty() {
            return None;
        }
        let blocks: Vec<AnyView> = ships
            .into_iter()
            .enumerate()
            .map(|(index, ship)| {
                let firing = firing.as_deref() == Some(ship.param_index.as_str());
                ship_row(pen, index, ship, firing)
            })
            .collect();
        Some(view! {
            column(class = "wt-armor-ships__list", attr:data-testid = "armor-ships-list") {
                {blocks}
                Button(
                    variant = ButtonVariant::Outline,
                    size = ButtonSize::Sm,
                    attr:data-testid = "armor-pen-clear",
                    on:click = move |_| pen.update(PenetrationState::clear)
                ) {
                    {locale.text("ui-armor-pen-clear_all")}
                }
            }
        })
    };

    view! {
        column(class = "wt-armor-ships", attr:data-testid = "armor-ships") {
            ShipSearch(pen = pen, inputs = search)
            column(class = "wt-armor-ships__slot") {
                {rows}
            }
            Tooltip {
                TooltipTrigger {
                    row(class = "wt-armor-ships__check") {
                        Checkbox(
                            checked = Binding::controlled(ifhe, move |checked: Checked| {
                                pen.update(|pen| pen.ifhe = checked == Checked::Yes)
                            }),
                            node_ref = ifhe_box,
                            labelled_by = ifhe_name,
                            attr:data-testid = "armor-pen-ifhe"
                        )
                        Label(node_ref = ifhe_name, control = ifhe_box) {{locale.text("ui-armor-pen-ifhe")}}
                    }
                }
                TooltipContent {{locale.text("ui-armor-pen-ifhe_tooltip")}}
            }
        }
    }
}

/// One ship in the list: its name, whether casts fire it, and a way to drop it.
fn ship_row(
    pen: RwSignal<PenetrationState, LocalStorage>,
    index: usize,
    ship: ComparisonShip,
    firing: bool,
) -> AnyView {
    let name = format!("{} {}", tier_roman(ship.tier), ship.display_name);
    let param_index = ship.param_index;
    let use_label = t!("ui-armor-pen-use_for_trajectory").into_owned();
    let remove_label = t!("ui-armor-pen-remove").into_owned();
    let remove_tip = remove_label.clone();

    AnyView::new(view! {
        row(class = "wt-armor-ships__row", attr:data-testid = format!("armor-ships-row-{index}")) {
            text(class = "wt-armor-ships__name") {{name}}
            Tooltip {
                TooltipTrigger {
                    Toggle(
                        size = ToggleSize::Sm,
                        pressed = Binding::controlled(Signal::stored_local(firing), move |_: bool| {
                            pen.update(|pen| pen.set_firing_ship(&param_index))
                        }),
                        label = use_label.clone(),
                        attr:data-testid = format!("armor-pen-firing-{index}")
                    ) {
                        {use_label.clone()}
                    }
                }
                TooltipContent {{t!("ui-armor-pen-firing_ship_tooltip").into_owned()}}
            }
            Tooltip {
                TooltipTrigger {
                    Button(
                        variant = ButtonVariant::Ghost,
                        size = ButtonSize::IconSm,
                        a11y:label = remove_label.clone(),
                        attr:data-testid = format!("armor-pen-remove-{index}"),
                        on:click = move |_| pen.update(|pen| pen.remove(index))
                    ) {
                        AppIcon(glyph = Glyph::X)
                    }
                }
                TooltipContent {{remove_tip.clone()}}
            }
        }
    })
}

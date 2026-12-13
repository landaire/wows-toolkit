//! The pin control on the hovered and pinned roster rows, which keeps a ship in focus until the
//! reader lets it go.

use landaire_ui::TooltipContentProps;
use landaire_ui::TooltipProps;
use landaire_ui::TooltipTriggerProps;
use wows_replays::types::EntityId;
use wows_toolkit_icons::Glyph;
use wows_toolkit_replay_data::replay_render::roster_focus::RosterPinAt;
use wt_translations::t;
use zgui::component;
use zgui::css;
use zgui::reactive::prelude::Get;
use zgui::reactive::prelude::With;
use zgui::view;
use zgui::view::ForProps;
use zgui::view::IntoView;
use zgui::view::install_stylesheet;

use crate::icons::AppIconProps;
use crate::windows::renderer::session::RendererSession;

const SHEET: &str = "wt-renderer-pin";

const CSS: &str = css!(
    ".wt-renderer-pin { position: absolute; }
    .wt-renderer-pin .lui-tooltip-trigger { width: 100%; height: 100%; }
    .wt-renderer-pin__control {
        display: flex;
        align-items: center;
        justify-content: center;
        width: 100%;
        height: 100%;
        border-radius: var(--lui-radius);
        color: var(--wt-color-text-dim);
    }
    .wt-renderer-pin__control:hover { color: var(--lui-color-text); }
    .wt-renderer-pin[data-pinned] .wt-renderer-pin__control { color: var(--lui-color-accent); }"
);

/// A pin control over each roster row the frame on screen kept room for one on.
#[component]
pub fn RosterPins(session: RendererSession) -> impl IntoView {
    install_stylesheet(SHEET, CSS);

    view! {
        for pin in move || session.roster_pins.get(), key = |pin: &RosterPinAt| pin.entity_id {
            RosterPin(session = session, entity_id = pin.entity_id)
        }
    }
}

/// One row's pin control, placed where the newest frame kept room for it. Its clicks are its own:
/// none reaches the row under it, which would open the row's card.
#[component]
fn RosterPin(session: RendererSession, entity_id: EntityId) -> impl IntoView {
    let place = move || {
        let rect =
            session.roster_pins.with(|pins| pins.iter().find(|pin| pin.entity_id == entity_id).map(|pin| pin.rect))?;
        session.map.with(|map| map.element_rect(rect))
    };
    let pinned = move || session.pinned.get() == Some(entity_id);
    let px = |value: f32| format!("{value}px");
    let control = move || {
        let label_key = if pinned() { "ui-renderer-pin-unpin" } else { "ui-renderer-pin-pin" };
        let label = t!(label_key).into_owned();
        let named = label.clone();
        view! {
            Tooltip {
                TooltipTrigger {
                    control(
                        class = "wt-renderer-pin__control",
                        attr:data-testid = format!("replay-renderer-pin-{entity_id}"),
                        a11y:label = label,
                        on:click = move |_| session.toggle_pin(entity_id)
                    ) {
                        AppIcon(glyph = Glyph::Pin)
                    }
                }
                TooltipContent {{named.clone()}}
            }
        }
    };

    view! {
        box(
            class = "wt-renderer-pin",
            attr:data-pinned = move || pinned().then(|| "true".to_owned()),
            style:left = move || place().map(|rect| px(rect.left)),
            style:top = move || place().map(|rect| px(rect.top)),
            style:width = move || place().map(|rect| px(rect.width)),
            style:height = move || place().map(|rect| px(rect.height)),
            on:pointer_down = move |ev| ev.stop_propagation(),
            on:click = move |ev| ev.stop_propagation(),
            on:double_click = move |ev| ev.stop_propagation()
        ) {
            {control}
        }
    }
}

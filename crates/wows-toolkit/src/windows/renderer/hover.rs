//! What a pointer resting on the frame reads: a roster's consumable icon, a support badge on a
//! roster or on the map, the advantage label, or the card of the ship under it or pinned.

use landaire_ui::TooltipContentProps;
use landaire_ui::TooltipProps;
use landaire_ui::TooltipTriggerProps;
use wows_minimap_renderer::draw_command::ConsumableAvailability;
use wows_toolkit_replay_data::replay_render::hover::AimReading;
use wows_toolkit_replay_data::replay_render::hover::ConsumableSlotReading;
use wows_toolkit_replay_data::replay_render::hover::SupportReading;
use wows_toolkit_replay_data::replay_render::hover::advantage_hover;
use wows_toolkit_replay_data::replay_render::playback::Playback;
use wows_toolkit_replay_data::replay_render::view::ElementPoint;
use wows_toolkit_replay_data::replay_render::view::HudStrip;
use zgui::component;
use zgui::css;
use zgui::reactive::RenderEffect;
use zgui::reactive::on_cleanup_local;
use zgui::reactive::prelude::Get;
use zgui::reactive::prelude::With;
use zgui::view;
use zgui::view::AnyView;
use zgui::view::ForProps;
use zgui::view::IntoView;
use zgui::view::install_stylesheet;
use zgui_ui::SeparatorProps;

use crate::game_art::ArtKey;
use crate::game_art::GameArt;
use crate::windows::renderer::session::HoveredConsumable;
use crate::windows::renderer::session::RendererSession;
use crate::windows::renderer::session::ShipCard;

const SHEET: &str = "wt-renderer-hover";

const CSS: &str = css!(
    ".wt-renderer-hover__strip { position: absolute; }
    .wt-renderer-hover__strip .lui-tooltip-trigger, .wt-renderer-hover__fill { width: 100%; height: 100%; }
    .wt-renderer-hover__lines { display: flex; flex-direction: column; font-size: 11px; }
    .wt-renderer-hover__reading {
        position: absolute;
        display: flex;
        flex-direction: column;
        gap: 2px;
        width: 280px;
        padding: 8px;
        border-radius: var(--lui-radius);
        border: 1px solid var(--lui-color-border);
        background-color: var(--lui-color-surface);
        font-size: 11px;
        pointer-events: none;
    }
    .wt-renderer-hover__name { font-size: 13px; font-weight: 700; }
    .wt-renderer-hover__description { display: flex; flex-direction: column; gap: 4px; color: var(--wt-color-text-dim); }
    .wt-renderer-hover__supports { gap: 8px; }
    .wt-renderer-hover__support { display: flex; flex-direction: row; gap: 8px; align-items: flex-start; }
    .wt-renderer-hover__support-icon { flex: none; display: flex; align-items: center; justify-content: center; width: 24px; height: 24px; border-radius: 12px; }
    .wt-renderer-hover__support-text { display: flex; flex-direction: column; gap: 2px; min-width: 0; flex: 1; }
    .wt-renderer-hover__support-head { display: flex; flex-direction: row; justify-content: space-between; gap: 8px; }
    .wt-renderer-hover__dim { color: var(--wt-color-text-dim); }
    .wt-renderer-hover__slots { display: flex; flex-direction: row; flex-wrap: wrap; gap: 4px; padding-top: 4px; }
    .wt-renderer-hover__slot { position: relative; width: 28px; height: 28px; }
    .wt-renderer-hover__slot[data-spent] { opacity: 0.4; }
    .wt-renderer-hover__slot-label { position: absolute; right: 0; bottom: 0; font-size: 9px; font-weight: 700; }"
);

/// How wide a consumable reading is, which keeps it inside the viewport.
const READING_WIDTH: f32 = 280.0;

/// How far a reading sits from the pointer, and from the viewport's edges.
const READING_GAP: f32 = 16.0;
const EDGE_MARGIN: f32 = 8.0;

/// How big a support's icon is in a reading, in logical pixels.
const SUPPORT_ICON_SIZE: f32 = 20.0;

/// How big a consumable's icon is in a ship card, in logical pixels.
const SLOT_ICON_SIZE: f32 = 28.0;

/// Where a reading anchored at the pointer `at` goes in a viewport `width` by `height`: beside
/// the pointer where there is room, against the far edge where there is not, and above the
/// pointer in the lower half. Left, then top or bottom.
fn reading_place(at: ElementPoint, width: f32, height: f32) -> (f32, Option<String>, Option<String>) {
    let left = (at.x + READING_GAP).min(width - READING_WIDTH - EDGE_MARGIN).max(EDGE_MARGIN);
    let (top, bottom) = if at.y > height / 2.0 {
        (None, Some(format!("{}px", height - at.y + READING_GAP)))
    } else {
        (Some(format!("{}px", at.y + READING_GAP)), None)
    };

    (left, top, bottom)
}

/// The advantage strip and the consumable reading over the map.
#[component]
pub fn HoverReadings(session: RendererSession) -> impl IntoView {
    install_stylesheet(SHEET, CSS);

    view! {
        AdvantageStrip(session = session)
        ConsumableReading(session = session)
        SupportsReading(session = session)
        ShipCardView(session = session)
    }
}

/// The strip above the map that the advantage label is drawn in, which holds the label's
/// breakdown as a hover: the label is in the frame's pixels, with no element of its own to rest on.
#[component]
fn AdvantageStrip(session: RendererSession) -> impl IntoView {
    let lines = move || {
        if !session.layers.with(|layers| layers.options.show_score && layers.options.show_advantage) {
            return None;
        }

        let track = session.track()?;
        let at = session.playback.with(Playback::at);
        advantage_hover(track.commands(at)?)
    };
    let strip = move || session.map.with(|map| map.hud_strip());

    move || {
        let HudStrip { left, top, height } = strip()?;
        lines()?;
        Some(view! {
            box(
                class = "wt-renderer-hover__strip",
                attr:data-testid = "replay-renderer-advantage-hover",
                style:left = format!("{left}px"),
                style:right = format!("{left}px"),
                style:top = format!("{top}px"),
                style:height = format!("{height}px")
            ) {
                Tooltip {
                    TooltipTrigger {
                        box(class = "wt-renderer-hover__fill")
                    }
                    TooltipContent {
                        column(class = "wt-renderer-hover__lines", attr:data-testid = "replay-renderer-advantage-lines") {
                            for line in move || lines().unwrap_or_default().into_iter().enumerate().collect::<Vec<_>>(), key = |line: &(usize, String)| line.clone() {
                                text {{line.1}}
                            }
                        }
                    }
                }
            }
        }.into_view())
    }
}

/// What the consumable icon under the pointer reads.
///
/// Anchored at the pointer rather than at the icon: a roster row's icons are a few pixels apart,
/// and a reading over the row would cover the ones beside the one being read.
#[component]
fn ConsumableReading(session: RendererSession) -> impl IntoView {
    let size = move || {
        session.map.with(|map| map.placement().map(|placement| (placement.bounds.width, placement.bounds.height)))
    };

    move || {
        let Reading { name, charges, timing, active, description, player, at } =
            session.hovered.with(|hovered| hovered.as_ref().map(Reading::of))?;
        let (width, height) = size()?;
        let (left, top, bottom) = reading_place(at, width, height);

        Some(
            view! {
                column(
                    class = "wt-renderer-hover__reading",
                    attr:data-testid = "replay-renderer-consumable-reading",
                    style:left = format!("{left}px"),
                    style:top = top,
                    style:bottom = bottom
                ) {
                    text(class = "wt-renderer-hover__name") {{name}}
                    text {{player}}
                    text {{charges}}
                    {timing.map(|line| view! { text {{line}} }.into_view())}
                    {active.map(|line| view! { text {{line}} }.into_view())}
                    {(!description.is_empty()).then(|| view! {
                        column(class = "wt-renderer-hover__description") {
                            Separator()
                            text {{description}}
                        }
                    }.into_view())}
                }
            }
            .into_view(),
        )
    }
}

/// What a consumable reading shows, copied out of the hover so the view owns it.
struct Reading {
    name: String,
    charges: String,
    timing: Option<String>,
    active: Option<String>,
    description: String,
    player: String,
    at: ElementPoint,
}

impl Reading {
    fn of(hovered: &HoveredConsumable) -> Self {
        let lines = &hovered.hover.lines;
        Self {
            name: lines.name.clone(),
            charges: lines.charges.clone(),
            timing: lines.timing.clone(),
            active: lines.active.clone(),
            description: lines.description.clone(),
            player: hovered.hover.player.clone(),
            at: hovered.at,
        }
    }
}

/// The ship under the pointer, on the map or by its roster row: where it is aiming and at whom,
/// and its consumables. Gives way to a consumable or support reading, which the pointer is more
/// precisely on, and to the ship menu, which it would otherwise show behind.
#[component]
fn ShipCardView(session: RendererSession) -> impl IntoView {
    let art = GameArt::new();
    let size = move || {
        session.map.with(|map| map.placement().map(|placement| (placement.bounds.width, placement.bounds.height)))
    };
    // Read off the frame as drawn at playback's clock, so charges and timers follow playback.
    let slots = move || {
        let entity_id = session.ship_card.with(|card| card.as_ref().map(|card| card.entity_id))?;
        session.ship_consumables_at(entity_id).filter(|slots| !slots.is_empty())
    };
    // The icons the slots name, read from the build the battle was played on.
    let wanting = RenderEffect::new(move |_| {
        let keys: Vec<ArtKey> =
            slots().unwrap_or_default().into_iter().map(|slot| ArtKey::Consumable(slot.icon_key)).collect();
        if let Some(build) = session.loaded_build() {
            art.want([&*build], keys);
        }
    });
    on_cleanup_local(move || drop(wanting));

    move || {
        if session.hovered.with(Option::is_some)
            || session.hovered_supports.with(Option::is_some)
            || session.menu.with(Option::is_some)
        {
            return None;
        }
        let ShipCard { aim, at, .. } = session.ship_card.get()?;
        let slots = slots();
        if aim.is_none() && slots.is_none() {
            return None;
        }
        let (width, height) = size()?;
        let (left, top, bottom) = reading_place(at, width, height);
        let (title, locked, estimated, distance) = match aim {
            Some(AimReading { title, locked, estimated, distance }) => (Some(title), locked, estimated, Some(distance)),
            None => (None, None, None, None),
        };

        Some(
            view! {
                column(
                    class = "wt-renderer-hover__reading",
                    attr:data-testid = "replay-renderer-aim-reading",
                    style:left = format!("{left}px"),
                    style:top = top,
                    style:bottom = bottom
                ) {
                    {title.map(|line| view! { text(class = "wt-renderer-hover__name") {{line}} }.into_view())}
                    {locked.map(|line| view! { text {{line}} }.into_view())}
                    {estimated.map(|line| view! { text(class = "wt-renderer-hover__dim") {{line}} }.into_view())}
                    {distance.map(|line| view! { text {{line}} }.into_view())}
                    {slots.map(|slots| view! {
                        row(class = "wt-renderer-hover__slots", attr:data-testid = "replay-renderer-aim-consumables") {
                            for slot in move || slots.clone().into_iter().enumerate().collect::<Vec<_>>(),
                                key = |slot: &(usize, ConsumableSlotReading)| (slot.0, slot.1.icon_key.clone(), slot.1.label.clone(), slot.1.running, slot.1.spent) {
                                ConsumableSlot(index = slot.0, reading = slot.1, art = art)
                            }
                        }
                    }.into_view())}
                }
            }
            .into_view(),
        )
    }
}

/// One consumable in a ship card: its icon, dimmed when no charge can be used, with its charges
/// left or, while it runs, its time left in the roster's colors.
#[component]
fn ConsumableSlot(index: usize, reading: ConsumableSlotReading, art: GameArt) -> impl IntoView {
    let ConsumableSlotReading { icon_key, label, running, spent } = reading;
    let icon = ArtKey::Consumable(icon_key);
    let edge = format!("{SLOT_ICON_SIZE}px");
    let availability = if running { ConsumableAvailability::Active } else { ConsumableAvailability::Ready };
    let [red, green, blue] = availability.charge_count_rgb();

    view! {
        box(
            class = "wt-renderer-hover__slot",
            attr:data-testid = format!("replay-renderer-aim-consumable-{index}"),
            attr:data-spent = move || spent.then(|| "true".to_owned())
        ) {
            {move || art.get(&icon).and_then(|art| art.url()).map(|src| AnyView::new(view! {
                image(src = src, style:width = edge.clone(), style:height = edge.clone(), a11y:hidden = true)
            }))}
            {label.map(|label| view! {
                text(class = "wt-renderer-hover__slot-label", style:color = format!("rgb({red}, {green}, {blue})")) {{label}}
            }.into_view())}
        }
    }
}

/// Every support working on the ship whose support badge is under the pointer, one row each,
/// soonest-ending first. Read off the frame as drawn at playback's clock, so it counts down with
/// the badges as the battle plays and follows a seek while paused.
#[component]
fn SupportsReading(session: RendererSession) -> impl IntoView {
    let art = GameArt::new();
    let size = move || {
        session.map.with(|map| map.placement().map(|placement| (placement.bounds.width, placement.bounds.height)))
    };
    let readings = move || {
        let entity_id = session.hovered_supports.with(|hovered| hovered.map(|hovered| hovered.entity_id))?;
        let readings = session.ship_supports_at(entity_id);
        (!readings.is_empty()).then_some(readings)
    };
    // The icons the readings name, read from the build the battle was played on.
    let wanting = RenderEffect::new(move |_| {
        let keys: Vec<ArtKey> =
            readings().unwrap_or_default().into_iter().map(|reading| ArtKey::Consumable(reading.icon_key)).collect();
        if let Some(build) = session.loaded_build() {
            art.want([&*build], keys);
        }
    });
    on_cleanup_local(move || drop(wanting));

    move || {
        let at = session.hovered_supports.with(|hovered| hovered.map(|hovered| hovered.at))?;
        let readings = readings()?;
        let (width, height) = size()?;
        let (left, top, bottom) = reading_place(at, width, height);

        Some(
            view! {
                column(
                    class = "wt-renderer-hover__reading wt-renderer-hover__supports",
                    attr:data-testid = "replay-renderer-support-reading",
                    style:left = format!("{left}px"),
                    style:top = top,
                    style:bottom = bottom
                ) {
                    for entry in move || readings.clone().into_iter().enumerate().collect::<Vec<_>>(),
                        key = |entry: &(usize, SupportReading)| (entry.0, entry.1.name.clone(), entry.1.from.clone(), entry.1.remaining.clone()) {
                        SupportRow(index = entry.0, reading = entry.1, art = art)
                    }
                }
            }
            .into_view(),
        )
    }
}

/// One support: its icon on the caster's color, its name and time left, who sent it, and what
/// it does.
#[component]
fn SupportRow(index: usize, reading: SupportReading, art: GameArt) -> impl IntoView {
    let SupportReading { icon_key, name, from, color, remaining, description } = reading;
    let [red, green, blue] = color;
    let icon = ArtKey::Consumable(icon_key);
    let edge = format!("{SUPPORT_ICON_SIZE}px");

    view! {
        row(class = "wt-renderer-hover__support", attr:data-testid = format!("replay-renderer-support-row-{index}")) {
            box(
                class = "wt-renderer-hover__support-icon",
                style:background-color = format!("rgb({red}, {green}, {blue})")
            ) {
                {move || art.get(&icon).and_then(|art| art.url()).map(|src| AnyView::new(view! {
                    image(src = src, style:width = edge.clone(), style:height = edge.clone(), a11y:hidden = true)
                }))}
            }
            column(class = "wt-renderer-hover__support-text") {
                row(class = "wt-renderer-hover__support-head") {
                    text(class = "wt-renderer-hover__name") {{name}}
                    text(class = "wt-renderer-hover__remaining") {{remaining}}
                }
                text(class = "wt-renderer-hover__dim") {{from}}
                {(!description.is_empty()).then(|| view! {
                    text(class = "wt-renderer-hover__dim") {{description}}
                }.into_view())}
            }
        }
    }
}

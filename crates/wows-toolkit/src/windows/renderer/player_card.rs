//! The card an opened roster row shows beside it: that player's events, oldest first, each a
//! click away from playback moving to it.

use landaire_ui::LoadingLineProps;
use landaire_ui::TooltipContentProps;
use landaire_ui::TooltipProps;
use landaire_ui::TooltipTriggerProps;
use wows_replays::types::EntityId;
use wows_toolkit_icons::Glyph;
use wows_toolkit_replay_data::replay_render::playback::mmss;
use wows_toolkit_replay_data::replay_render::roster_focus::CardSide;
use wows_toolkit_replay_data::replay_render::timeline::PlayerEventMark;
use wows_toolkit_replay_data::replay_render::timeline::PlayerEventRow;
use wows_toolkit_replay_data::replay_render::view::ElementRect;
use wt_translations::t;
use zgui::component;
use zgui::css;
use zgui::reactive::Memo;
use zgui::reactive::RenderEffect;
use zgui::reactive::StoredValue;
use zgui::reactive::on_cleanup_local;
use zgui::reactive::prelude::Get;
use zgui::reactive::prelude::GetValue;
use zgui::reactive::prelude::With;
use zgui::view;
use zgui::view::AnyView;
use zgui::view::ForProps;
use zgui::view::IntoView;
use zgui::view::install_stylesheet;
use zgui_ui::ButtonProps;
use zgui_ui::ButtonSize;
use zgui_ui::ButtonVariant;

use crate::game_art::ArtKey;
use crate::game_art::GameArt;
use crate::icons::AppIconProps;
use crate::windows::renderer::session::RendererSession;
use crate::windows::renderer::timeline::CSS as TIMELINE_CSS;
use crate::windows::renderer::timeline::SHEET as TIMELINE_SHEET;

const SHEET: &str = "wt-renderer-card";

const CSS: &str = css!(
    ".wt-renderer-card {
        position: absolute;
        display: flex;
        flex-direction: column;
        gap: 4px;
        padding: 8px;
        border-radius: var(--lui-radius);
        border: 1px solid var(--lui-color-border);
        background-color: var(--lui-color-surface);
    }
    .wt-renderer-card__header { display: flex; flex-direction: row; align-items: center; justify-content: space-between; gap: 8px; }
    .wt-renderer-card__names { display: flex; flex-direction: column; min-width: 0; }
    .wt-renderer-card__ship { font-size: 13px; font-weight: 700; }
    .wt-renderer-card__player { font-size: 11px; color: var(--wt-color-text-dim); }
    .wt-renderer-card__list { display: flex; flex-direction: column; overflow-y: auto; min-height: 0; }
    .wt-renderer-card__mark { flex: none; display: flex; align-items: center; justify-content: center; width: 16px; height: 16px; color: var(--wt-color-text-dim); }
    .wt-renderer-card__mark[data-mark=kill] { color: var(--wt-color-win); }
    .wt-renderer-card__mark[data-mark=death], .wt-renderer-card__mark[data-mark=damage] { color: var(--wt-color-loss); }"
);

/// How wide a card is, which is what places it beside its row.
const CARD_WIDTH: f32 = 320.0;

/// How far a card sits from its row, and from the viewport's edges.
const CARD_GAP: f32 = 8.0;

/// How much of the viewport's height a card's list may take before it scrolls.
const CARD_HEIGHT_SHARE: f32 = 0.6;

/// How big a mark is, in logical pixels.
const MARK_SIZE: f32 = 16.0;

/// Where a card goes inside the viewport element.
struct CardPlace {
    left: f32,
    top: Option<f32>,
    bottom: Option<f32>,
    max_height: f32,
}

impl CardPlace {
    /// Beside `row`, toward the map, kept inside a viewport `width` by `height`: level with the
    /// row's top in the upper half, level with its bottom in the lower half.
    fn beside(row: ElementRect, side: CardSide, width: f32, height: f32) -> Self {
        let left = match side {
            CardSide::Right => row.left + row.width + CARD_GAP,
            CardSide::Left => row.left - CARD_GAP - CARD_WIDTH,
        };
        let left = left.min(width - CARD_WIDTH - CARD_GAP).max(CARD_GAP);
        let (top, bottom) = if row.top + row.height / 2.0 > height / 2.0 {
            (None, Some((height - row.top - row.height).max(CARD_GAP)))
        } else {
            (Some(row.top.max(CARD_GAP)), None)
        };

        Self { left, top, bottom, max_height: height * CARD_HEIGHT_SHARE }
    }
}

/// The open roster row's card, over the map beside its row. Built again only when another row
/// opens: the row moving as ships sink only moves the card.
#[component]
pub fn PlayerCardView(session: RendererSession) -> impl IntoView {
    install_stylesheet(SHEET, CSS);
    install_stylesheet(TIMELINE_SHEET, TIMELINE_CSS);
    let art = GameArt::new();
    let opened = Memo::new(move |_| {
        session
            .card
            .with(|card| card.as_ref().map(|card| (card.entity_id, card.ship_name.clone(), card.player_name.clone())))
    });

    move || {
        let (entity_id, ship_name, player_name) = opened.get()?;
        Some(
            view! {
                CardBody(session = session, entity_id = entity_id, ship_name = ship_name, player_name = player_name, art = art)
            }
            .into_view(),
        )
    }
}

/// One player's card, placed beside the open row.
#[component]
fn CardBody(
    session: RendererSession,
    entity_id: EntityId,
    ship_name: String,
    player_name: String,
    art: GameArt,
) -> impl IntoView {
    let place = move || {
        let row = session.card.with(|card| card.as_ref().map(|card| card.row))?;
        let canvas_width = session.frame_size.with(|size| size.map(|size| size.width as f32))?;
        session.map.with(|map| {
            let placement = map.placement()?;
            let rect = map.element_rect(row)?;
            Some(CardPlace::beside(
                rect,
                CardSide::of(row, canvas_width),
                placement.bounds.width,
                placement.bounds.height,
            ))
        })
    };
    let px = |value: f32| format!("{value}px");
    let close = t!("ui-renderer-player_card-close").into_owned();

    view! {
        column(
            class = "wt-renderer-card",
            attr:data-testid = "replay-renderer-player-card",
            style:width = px(CARD_WIDTH),
            style:left = move || place().map(|place| px(place.left)),
            style:top = move || place().and_then(|place| place.top).map(px),
            style:bottom = move || place().and_then(|place| place.bottom).map(px),
            style:max-height = move || place().map(|place| px(place.max_height)),
            on:pointer_down = move |ev| ev.stop_propagation(),
            on:pointer_move = move |ev| ev.stop_propagation(),
            on:click = move |ev| ev.stop_propagation(),
            on:double_click = move |ev| ev.stop_propagation(),
            on:wheel = move |ev| ev.stop_propagation()
        ) {
            row(class = "wt-renderer-card__header") {
                column(class = "wt-renderer-card__names") {
                    text(class = "wt-renderer-card__ship") {{ship_name}}
                    text(class = "wt-renderer-card__player") {{player_name}}
                }
                Button(
                    variant = ButtonVariant::Ghost,
                    size = ButtonSize::IconXs,
                    attr:data-testid = "replay-renderer-player-card-close",
                    a11y:label = close,
                    on:click = move |_| session.close_card()
                ) {
                    AppIcon(glyph = Glyph::X)
                }
            }
            CardRows(session = session, entity_id = entity_id, art = art)
        }
    }
}

/// What the card says while there is no list to show.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Listing {
    /// The walk of the replay that reads the events has not finished.
    Reading,
    /// Nothing worth listing happened to this player.
    Nothing,
    Rows,
}

/// The player's events, or what to say instead of them.
#[component]
fn CardRows(session: RendererSession, entity_id: EntityId, art: GameArt) -> impl IntoView {
    let events = session.events;
    let rows = move || events.with(|events| events.player_rows(entity_id));
    let listing = move || {
        events.with(|events| {
            if !events.is_read() {
                Listing::Reading
            } else if events.player_rows(entity_id).is_empty() {
                Listing::Nothing
            } else {
                Listing::Rows
            }
        })
    };
    // The icons the rows name, read from the build the battle was played on.
    let wanting = RenderEffect::new(move |_| {
        let keys: Vec<ArtKey> = events.with(|events| {
            events
                .player_rows(entity_id)
                .into_iter()
                .filter_map(|row| match row.mark {
                    PlayerEventMark::Consumable { icon_key: Some(key) } => Some(ArtKey::Consumable(key)),
                    _ => None,
                })
                .collect()
        });
        if let Some(build) = session.loaded_build() {
            art.want([&*build], keys);
        }
    });
    on_cleanup_local(move || drop(wanting));

    move || match listing() {
        Listing::Reading => AnyView::new(view! {
            LoadingLine(label = t!("ui-replay-timeline_parsing").into_owned(), class = "wt-renderer-timeline__said")
        }),
        Listing::Nothing => AnyView::new(view! {
            text(class = "wt-renderer-timeline__said") {{t!("ui-renderer-player_card-empty").into_owned()}}
        }),
        Listing::Rows => AnyView::new(view! {
            column(class = "wt-renderer-card__list", attr:data-testid = "replay-renderer-player-card-list") {
                for entry in move || rows().into_iter().enumerate().collect::<Vec<_>>(),
                    key = |entry: &(usize, PlayerEventRow)| (entry.0, entry.1.label.clone(), entry.1.at.to_bits()) {
                    CardEntry(session = session, index = entry.0, row = entry.1, art = art)
                }
            }
        }),
    }
}

/// One event: when, its mark, what; a click moves playback to it.
#[component]
fn CardEntry(session: RendererSession, index: usize, row: PlayerEventRow, art: GameArt) -> impl IntoView {
    let PlayerEventRow { at, mark, label, hover } = row;
    let entry = view! {
        row(
            class = "wt-renderer-timeline__row",
            attr:data-testid = format!("replay-renderer-player-card-row-{index}"),
            on:click = move |_| session.go_to_elapsed(at)
        ) {
            text(class = "wt-renderer-timeline__at") {{mmss(at)}}
            {mark_view(mark, art)}
            text(class = "wt-renderer-timeline__label") {{label}}
        }
    };
    if hover.is_empty() {
        return AnyView::new(entry);
    }

    let lines = StoredValue::new_local(hover.split('\n').map(str::to_owned).enumerate().collect::<Vec<_>>());
    AnyView::new(view! {
        Tooltip {
            TooltipTrigger {
                {entry}
            }
            TooltipContent {
                column(class = "wt-renderer-timeline__hover") {
                    for line in move || lines.get_value(), key = |line: &(usize, String)| line.0 {
                        text {{line.1}}
                    }
                }
            }
        }
    })
}

/// The consumable's icon once it is read, else a glyph for the kind of event.
fn mark_view(mark: PlayerEventMark, art: GameArt) -> AnyView {
    let (name, glyph) = match &mark {
        PlayerEventMark::Consumable { .. } => ("consumable", Glyph::Circle),
        PlayerEventMark::Kill => ("kill", Glyph::Crosshair),
        PlayerEventMark::Death => ("death", Glyph::CircleX),
        PlayerEventMark::Damage => ("damage", Glyph::Flame),
        PlayerEventMark::Capture => ("capture", Glyph::Castle),
    };
    let icon = match mark {
        PlayerEventMark::Consumable { icon_key: Some(key) } => Some(ArtKey::Consumable(key)),
        _ => None,
    };
    let edge = format!("{MARK_SIZE}px");

    AnyView::new(view! {
        box(class = "wt-renderer-card__mark", attr:data-mark = name) {
            {move || match icon.as_ref().and_then(|key| art.get(key)?.url()) {
                Some(src) => AnyView::new(view! {
                    image(src = src, style:width = edge.clone(), style:height = edge.clone(), a11y:hidden = true)
                }),
                None => AnyView::new(view! { AppIcon(glyph = glyph) }),
            }}
        }
    })
}

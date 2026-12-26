//! The game's own icons as the app draws them: on their backdrop at a size, and larger in a tooltip.

use landaire_ui::TooltipContentProps;
use landaire_ui::TooltipProps;
use landaire_ui::TooltipTriggerProps;
use zgui::css;
use zgui::view;
use zgui::view::AnyView;
use zgui::view::install_stylesheet;

use crate::game_art::ArtKey;
use crate::game_art::GameArt;

const SHEET: &str = "wt-game-icon";

const TILE_PADDING: f32 = 2.0;

const CSS: &str = css!(
    ".wt-game-icon { flex: none; object-fit: contain; }
    .wt-game-icon--dim { opacity: 0.35; }
    .wt-game-icon-tile {
        display: flex;
        flex: none;
        align-items: center;
        justify-content: center;
        border-radius: 4px;
        background-color: #2a2d33;
    }
    .wt-icon-tip { display: flex; flex-direction: column; align-items: center; gap: 4px; max-width: 300px; }
    .wt-icon-tip__name { font-weight: 600; }
    .wt-icon-tip__text { text-align: center; white-space: pre-wrap; }"
);

/// The styles every view here is drawn with.
pub fn install() {
    install_stylesheet(SHEET, CSS);
}

/// What a game icon is drawn on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Backdrop {
    /// Icons with their own colours and shape, such as flags and ribbons.
    Bare,
    /// White glyph icons, drawn for the game's dark interface, on a dark tile in every theme.
    DarkTile,
}

/// A game icon as one place draws it.
#[derive(Clone, Debug)]
pub struct Icon {
    key: ArtKey,
    /// The edge of the box the icon is fitted within, in CSS pixels.
    size: f32,
    backdrop: Backdrop,
}

impl Icon {
    pub const fn new(key: ArtKey, size: f32, backdrop: Backdrop) -> Self {
        Self { key, size, backdrop }
    }

    /// The icon from `art`, or `None` until it is read or where the build has none. Reactive.
    pub fn view(&self, art: GameArt, dimmed: bool) -> Option<AnyView> {
        let src = art.get(&self.key)?.url()?;
        Some(icon_image(src, self.size, self.backdrop, dimmed))
    }

    /// The icon as its tooltip draws it: twice its size, but never smaller than 64px.
    fn preview(&self) -> Self {
        const MIN_SIZE: f32 = 64.0;
        Self { size: (self.size * 2.0).max(MIN_SIZE), ..self.clone() }
    }
}

fn icon_image(src: String, size: f32, backdrop: Backdrop, dimmed: bool) -> AnyView {
    let edge = format!("{size}px");
    let class = if dimmed { "wt-game-icon wt-game-icon--dim" } else { "wt-game-icon" };
    match backdrop {
        // As tall as its own proportions at the box's width, so a wide ribbon leaves no gap
        // above its count.
        Backdrop::Bare => AnyView::new(view! {
            image(
                class = class,
                src = src,
                style:width = edge.clone(),
                style:height = "auto",
                style:max-height = edge,
                a11y:hidden = true
            )
        }),
        Backdrop::DarkTile => {
            let tile = format!("{}px", size + 2.0 * TILE_PADDING);
            AnyView::new(view! {
                box(class = "wt-game-icon-tile", style:width = tile.clone(), style:height = tile) {
                    image(class = class, src = src, style:width = edge.clone(), style:height = edge, a11y:hidden = true)
                }
            })
        }
    }
}

/// What a game icon's tooltip says: the icon drawn larger once it is read, its name in bold, and
/// its description.
pub fn icon_tip(
    name: String,
    description: Option<&str>,
    icon: Option<(GameArt, Icon)>,
) -> impl Fn() -> AnyView + 'static {
    let description = description.filter(|text| !text.trim().is_empty()).map(str::to_owned);
    move || {
        let name = name.clone();
        let description = description.clone();
        let preview = icon.clone().map(|(art, icon)| {
            let preview = icon.preview();
            AnyView::new(move || preview.view(art, false))
        });
        AnyView::new(view! {
            column(class = "wt-icon-tip") {
                {preview}
                text(class = "wt-icon-tip__name") {{name}}
                {description.map(|text| view! { text(class = "wt-icon-tip__text") {{text}} })}
            }
        })
    }
}

/// `content` with the view `tip` builds shown on hover.
pub fn with_tip(content: AnyView, tip: impl Fn() -> AnyView + 'static) -> AnyView {
    AnyView::new(view! {
        Tooltip {
            TooltipTrigger {{content}}
            TooltipContent {{tip()}}
        }
    })
}

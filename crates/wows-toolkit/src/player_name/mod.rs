//! A player's name as every view draws it: the reader's nickname in its place, the mark of the
//! reader's note, and a right-click menu that sets both.

mod dialog;
#[cfg(test)]
mod tests;

use std::rc::Rc;

use landaire_ui::MarkedTextProps;
use landaire_ui::TooltipContentProps;
use landaire_ui::TooltipProps;
use landaire_ui::TooltipTriggerProps;
use wows_replays::types::AccountId;
use wows_toolkit_icons::Glyph;
use wows_toolkit_viewmodel::player_tracker::annotations::AnnotationEdit;
use wows_toolkit_viewmodel::player_tracker::annotations::PlayerAnnotation;
use wows_toolkit_viewmodel::player_tracker::annotations::PlayerIdentity;
use wt_translations::t;
use zgui::component;
use zgui::css;
use zgui::elements::Focus;
use zgui::geom::CssPx;
use zgui::geom::Point;
use zgui::reactive::StoredValue;
use zgui::reactive::UnsyncCallback;
use zgui::reactive::prelude::GetValue;
use zgui::reactive::prelude::WithValue;
use zgui::reactive::use_local_context;
use zgui::view;
use zgui::view::AnyView;
use zgui::view::Attrs;
use zgui::view::Children;
use zgui::view::Classes;
use zgui::view::EventCx;
use zgui::view::IntoView;
use zgui::view::NodeRef;
use zgui::view::events;
use zgui::view::install_stylesheet;
use zgui::vocab::Key;
use zgui::vocab::Modifiers;
use zgui::vocab::NamedKey;
use zgui_ui::ContextMenuContentProps;
use zgui_ui::ContextMenuPlace;
use zgui_ui::ContextMenuProps;
use zgui_ui::ContextMenuTriggerProps;
use zgui_ui::MenuItemProps;
use zgui_ui::MenuLabelProps;
use zgui_ui::MenuSeparatorProps;

use crate::icons::AppIconProps;
use crate::player_name::dialog::AnnotationField;
use crate::player_name::dialog::open_annotation_dialog;
use crate::services::PlayerAnnotations;
use crate::services::Services;
use crate::shell::Shell;
use crate::text_marks::Marks;

const SHEET: &str = "wt-player-name";

const CSS: &str = css!(
    ".wt-player-name__area { flex: 0 1 auto; min-width: 0; }
    .wt-player-name { display: flex; flex-direction: row; align-items: center; gap: 4px; flex: 0 1 auto; min-width: 0; }
    .wt-player-name__trigger { display: flex; flex-direction: row; align-items: center; gap: 4px; min-width: 0; }
    .wt-player-name__text { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; user-select: text; }
    .wt-player-name__real { color: var(--wt-color-text-dim); }
    .wt-player-name__note { display: flex; flex: none; }
    .wt-player-name__hover { display: flex; flex-direction: column; gap: 4px; }
    .wt-player-name__note-text { white-space: pre-wrap; }
    .wt-player-name__item-icon { display: flex; flex: none; }"
);

/// What a name's hover shows beneath the name itself, built each time the hover opens.
pub type HoverBody = Rc<dyn Fn() -> AnyView>;

/// What the name is drawn with, kept for each time the reader's annotation changes it.
#[derive(Clone)]
struct NameLook {
    name: String,
    marks: Option<Marks>,
    hover: Option<HoverBody>,
    beside: bool,
    test_id: Option<String>,
    class: Classes,
    attrs: Attrs,
}

/// A player's name, or the reader's nickname for them with the in-game name in its hover, then the
/// mark of the reader's note with the note as its hover. A right-click, the menu key or Shift+F10
/// opens a menu that sets the nickname and the note.
///
/// Under pseudonyms the name stands alone: they are for showing a view to others, and a nickname
/// usually says who the player is. The menu waits for the stored annotations, so a note not yet
/// read is never typed over, and is left out in a window with no dialog host.
#[allow(clippy::too_many_arguments, reason = "each prop is a named field of the props builder")]
#[component]
pub fn PlayerName(
    /// The name drawn when the reader set no nickname, as the name display gives it.
    #[prop(into)]
    name: String,
    /// The account the nickname and note are kept against. `None` draws the name alone: bots share
    /// account 0, and some views know no account for a name. Account 0 is treated as `None`, since
    /// replays from before 0.10.7 carry no account ids and report every player as 0.
    account: Option<AccountId>,
    /// The player's bare clan tag, which names the tracker row a first annotation creates.
    #[prop(into, optional)]
    clan: Option<String>,
    /// Drawn in the name's hover beneath what the name says of itself.
    #[prop(optional)]
    hover: Option<HoverBody>,
    /// Byte ranges of `name` to mark, such as the letters a filter matched.
    #[prop(optional)]
    marks: Option<Marks>,
    /// Draws the in-game name dimmed after a nickname rather than in the hover, for a view that is
    /// searched by the in-game name.
    #[prop(optional)]
    beside: bool,
    /// Leaves the right-click to an enclosing menu that offers the same items.
    #[prop(optional)]
    no_menu: bool,
    /// Names the name's text for a test. Its note mark is `{test_id}-note`, and an in-game name
    /// drawn beside a nickname is `{test_id}-real`.
    #[prop(into, optional)]
    test_id: Option<String>,
    /// Classes merged onto the name's text.
    #[prop(into, optional)]
    class: Classes,
    /// Anything else the caller forwarded, which lands on the name's text.
    #[prop(attrs)]
    attrs: Attrs,
) -> impl IntoView {
    install_stylesheet(SHEET, CSS);
    let services = Services::current();
    let annotations = services.annotations;
    let settings = services.settings;
    let shell = use_local_context::<Shell>().filter(|_| !no_menu);
    let identity = PlayerIdentity {
        name: name.clone(),
        // An empty tag is how the identity writes a player outside any clan.
        clan: clan.unwrap_or_default(),
    };
    let identity = StoredValue::new(identity);
    let look = StoredValue::new_local(NameLook { name, marks, hover, beside, test_id, class, attrs });

    move || {
        let account = account.filter(|account| account.raw() != 0).filter(|_| !settings.name_display().is_pseudonym());
        let drawn = move || {
            let annotation = account.and_then(|account| annotations.annotation(account));
            look.with_value(|look| drawn_name(look, annotation))
        };
        let Some((account, shell)) = account.zip(shell).filter(|_| annotations.is_read()) else {
            return AnyView::new(view! { row(class = "wt-player-name") {{drawn}} });
        };

        AnyView::new(view! {
            ContextMenu {
                ContextMenuTrigger(class = "wt-player-name__area") {
                    MenuRow {{drawn}}
                }
                ContextMenuContent(attr:data-testid = "player-name-menu") {
                    {identity.with_value(|identity| name_menu_items(account, identity, shell, annotations))}
                }
            }
        })
    }
}

/// The name's row inside its menu's region, which opens the menu from the keyboard below itself.
#[component]
fn MenuRow(children: Children) -> impl IntoView {
    let place = ContextMenuPlace::current();
    let node = NodeRef::new();
    let open = move |ev: &mut EventCx<'_, events::KeyDown>| {
        let (true, Some(place), Some(bounds)) = (opens_menu(&ev.key, ev.modifiers), place, node.window_bounds()) else {
            return;
        };

        ev.prevent_default();
        ev.stop_propagation();
        let scale = node.scale();
        place.open_at(Point::new(
            CssPx(bounds.origin.x.0 / scale),
            CssPx((bounds.origin.y.0 + bounds.size.height.0) / scale),
        ));
    };

    view! {
        row(class = "wt-player-name", node_ref = node, tabindex = Focus::Sequential, on:key_down = open) {
            {children.into_view_once()}
        }
    }
}

/// Whether a key press asks for a context menu: the menu key, or Shift and F10.
fn opens_menu(key: &Key, modifiers: Modifiers) -> bool {
    match key {
        Key::Named(NamedKey::ContextMenu) => true,
        Key::Named(NamedKey::F10) => modifiers.shift(),
        _ => false,
    }
}

/// One run of a name's text: selectable, or with the marked ranges drawn when there are some.
fn name_text(text: String, marks: Option<Marks>, class: Classes, test_id: Option<String>, attrs: Attrs) -> AnyView {
    match marks {
        Some(ranges) => AnyView::new(view! {
            MarkedText(text = text, ranges = ranges, class = class, attr:data-testid = test_id, {..attrs})
        }),
        None => AnyView::new(view! {
            field(attr:data-testid = test_id, tabindex = Focus::Programmatic, state:read_only, {..attrs}, class = class) {{text}}
        }),
    }
}

/// The name or nickname with its hover, then the note mark.
fn drawn_name(look: &NameLook, annotation: Option<PlayerAnnotation>) -> AnyView {
    let (nickname, note) = annotation.map_or((None, None), |annotation| (annotation.nickname, annotation.note));
    let real = look.name.clone();
    let real_line = (nickname.is_some() && !look.beside)
        .then(|| t!("ui-player_tracker-real_name_hover", name = real.as_str()).into_owned());
    let beside = nickname.is_some() && look.beside;
    let class = Classes::from("wt-player-name__text").merged(&look.class);
    let text = match nickname {
        Some(nickname) => name_text(nickname, None, class.clone(), look.test_id.clone(), look.attrs.clone()),
        None => name_text(real.clone(), look.marks.clone(), class.clone(), look.test_id.clone(), look.attrs.clone()),
    };
    let real = beside.then(|| {
        let test_id = look.test_id.as_ref().map(|id| format!("{id}-real"));
        name_text(real, look.marks.clone(), class.merged("wt-player-name__real"), test_id, Attrs::new())
    });
    let named = match (real_line, look.hover.clone()) {
        (None, None) => AnyView::new(view! { {text} {real} }),
        (real_line, hover) => {
            let real_line = StoredValue::new(real_line);
            let lines = move || {
                let real_line = real_line.get_value().map(|line| AnyView::new(view! { text {{line}} }));
                let hover = hover.as_ref().map(|hover| hover());
                AnyView::new(view! { {real_line} {hover} })
            };
            AnyView::new(view! {
                Tooltip {
                    TooltipTrigger(class = "wt-player-name__trigger") { {text} {real} }
                    TooltipContent {
                        box(class = "wt-player-name__hover") {{lines()}}
                    }
                }
            })
        }
    };
    let note = note.map(|note| {
        let note = StoredValue::new(note);
        let test_id = look.test_id.as_ref().map(|id| format!("{id}-note"));
        AnyView::new(view! {
            Tooltip {
                TooltipTrigger(class = "wt-player-name__note") {
                    AppIcon(glyph = Glyph::NotebookPen, label = note.get_value(), attr:data-testid = test_id)
                }
                TooltipContent {
                    text(class = "wt-player-name__note-text") {{note.get_value()}}
                }
            }
        })
    });

    AnyView::new(view! { {named} {note} })
}

/// The name's own menu: who it is about, then the annotation items.
fn name_menu_items(
    account: AccountId,
    identity: &PlayerIdentity,
    shell: Shell,
    annotations: PlayerAnnotations,
) -> AnyView {
    let heading = identity.name.clone();
    let mut items = vec![AnyView::new(view! { MenuLabel {{heading}} }), AnyView::new(view! { MenuSeparator() })];
    items.extend(annotation_items(account, identity.clone(), shell, annotations));

    AnyView::new(view! { {items} })
}

/// The bare tag of a clan tag drawn in brackets, `[TAG]`. `None` for text in no brackets.
pub fn unbracketed(tag: &str) -> Option<&str> {
    tag.strip_prefix('[')?.strip_suffix(']')
}

/// The items that set, clear and open the reader's nickname and note for `account`. `identity`
/// names the tracker row a first annotation creates.
pub fn annotation_items(
    account: AccountId,
    identity: PlayerIdentity,
    shell: Shell,
    annotations: PlayerAnnotations,
) -> Vec<AnyView> {
    let (has_nickname, has_note) = annotations.with_untracked(|annotations| {
        annotations
            .get(&account)
            .map_or((false, false), |annotation| (annotation.nickname.is_some(), annotation.note.is_some()))
    });
    let open = |field: AnnotationField| {
        let identity = identity.clone();
        UnsyncCallback::new(move |()| {
            open_annotation_dialog(shell, annotations, account, identity.clone(), field);
        })
    };

    let nickname_caption = if has_nickname {
        t!("ui-player_tracker-change_nickname").into_owned()
    } else {
        t!("ui-player_tracker-set_nickname").into_owned()
    };
    let note_caption = if has_note {
        t!("ui-player_tracker-edit_note").into_owned()
    } else {
        t!("ui-player_tracker-add_note").into_owned()
    };
    let set_nickname = open(AnnotationField::Nickname);
    let edit_note = open(AnnotationField::Note);

    let mut items = vec![AnyView::new(view! {
        MenuItem(on_select = set_nickname, attr:data-testid = "player-menu-nickname") {
            box(class = "wt-player-name__item-icon") { AppIcon(glyph = Glyph::VenetianMask) }
            {nickname_caption.clone()}
        }
    })];
    if has_nickname {
        let clear = UnsyncCallback::new(move |()| {
            annotations.edit(account, identity.clone(), AnnotationEdit::Nickname(None));
        });
        items.push(AnyView::new(view! {
            MenuItem(on_select = clear, attr:data-testid = "player-menu-clear-nickname") {
                box(class = "wt-player-name__item-icon") { AppIcon(glyph = Glyph::Eraser) }
                {t!("ui-player_tracker-clear_nickname").into_owned()}
            }
        }));
    }
    items.push(AnyView::new(view! {
        MenuItem(on_select = edit_note, attr:data-testid = "player-menu-note") {
            box(class = "wt-player-name__item-icon") { AppIcon(glyph = Glyph::NotebookPen) }
            {note_caption.clone()}
        }
    }));

    items
}

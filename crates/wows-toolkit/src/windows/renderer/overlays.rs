//! What is drawn over the frame for the drawing tools and a collab session: the shortcut sheet,
//! peers' cursors and pings, the rotation handle, the field a new text is typed in and the picked
//! shape's edit popup.
//!
//! Elements rather than part of the frame: none of it is part of the battle, it moves between
//! rasters, and it stays out of an exported video.

use wows_toolkit_replay_data::replay_render::annotate::ANNOTATION_ACTIONS;
use wows_toolkit_replay_data::replay_render::annotate::HANDLE_RADIUS;
use wows_toolkit_replay_data::replay_render::annotate::TOOLS;
use wows_toolkit_replay_data::replay_render::collab::cursor_opacity;
use wows_toolkit_replay_data::replay_render::collab::ping_ring;
use wows_toolkit_replay_data::replay_render::view::ElementPoint;
use wows_toolkit_replay_data::replay_render::view::MapView;
use wows_toolkit_services::collab::CollabLink;
use wt_collab_client::protocol::CursorScope;
use wt_translations::t;
use zgui::component;
use zgui::css;
use zgui::reactive::LocalStorage;
use zgui::reactive::Memo;
use zgui::reactive::RenderEffect;
use zgui::reactive::Signal;
use zgui::reactive::on_cleanup_local;
use zgui::reactive::prelude::Get;
use zgui::reactive::prelude::Update;
use zgui::reactive::prelude::With;
use zgui::view;
use zgui::view::AnyView;
use zgui::view::IntoView;
use zgui::view::NodeRef;
use zgui::view::ShowProps;
use zgui::view::install_stylesheet;
use zgui::vocab::Key;
use zgui::vocab::NamedKey;
use zgui_ui::InputProps;
use zgui_ui_primitives::Binding;

use crate::windows::renderer::session::RendererSession;
use crate::windows::renderer::shape_edit::ShapeEditPopupProps;

const SHEET: &str = "wt-renderer-annotations";

/// How wide the field a new text is typed in is, and half its height, in element pixels. The
/// field is centred on where the text goes, as the text is.
const TEXT_FIELD_WIDTH: f32 = 160.0;
const TEXT_FIELD_HALF_HEIGHT: f32 = 14.0;

const CSS: &str = css!(
    ".wt-renderer-annotations {
        position: absolute;
        left: 0;
        top: 0;
        right: 0;
        bottom: 0;
        pointer-events: none;
    }
    .wt-renderer-annotations__cursor {
        position: absolute;
        display: flex;
        align-items: center;
        gap: 4px;
        white-space: nowrap;
    }
    .wt-renderer-annotations__dot { flex: none; width: 8px; height: 8px; border-radius: 50%; }
    .wt-renderer-annotations__name { font-size: 12px; }
    .wt-renderer-annotations__ping { position: absolute; border-radius: 50%; border-width: 2px; border-style: solid; }
    .wt-renderer-annotations__handle { position: absolute; }
    .wt-renderer-annotations__knob { border-radius: 50%; background-color: #ffff64; }
    .wt-renderer-annotations__stem { position: absolute; width: 1px; background-color: #ffff64; }
    .wt-renderer-annotations__entry { position: absolute; pointer-events: auto; }
    .wt-renderer-annotations__corner {
        position: absolute;
        left: 0;
        top: 0;
        right: 0;
        bottom: 0;
        display: flex;
        justify-content: flex-end;
        align-items: flex-end;
        padding: 8px;
    }
    .wt-renderer-annotations__sheet {
        display: flex;
        flex-direction: column;
        gap: 4px;
        padding: 8px;
        border-radius: 6px;
        border: 1px solid var(--lui-color-border);
        background-color: var(--lui-color-panel);
        font-size: 12px;
    }
    .wt-renderer-annotations__heading { color: var(--lui-color-text-dim); }
    .wt-renderer-annotations__chord { display: flex; justify-content: space-between; gap: 8px; }
    .wt-renderer-annotations__does { color: var(--lui-color-text-dim); }"
);

/// Everything drawn over the frame, over the whole map element. `root` is the renderer's own
/// element, which has the keyboard back once a text is placed or abandoned.
#[component]
pub fn AnnotationOverlay(session: RendererSession, root: NodeRef) -> impl IntoView {
    install_stylesheet(SHEET, CSS);

    view! {
        box(class = "wt-renderer-annotations") {
            RotationHandle(session = session)
            TextEntry(session = session, root = root)
            ShapeEditPopup(session = session)
            PeerMarks(
                map = session.map,
                origin = session.map_origin,
                link = session.collab,
                shown = Signal::derive_local(move || session.cursor_scope()),
                tick = session.collab_frame
            )
            Show(when = move || session.ctrl_held.get()) {
                ShortcutSheet()
            }
        }
    }
}

/// The peers' pointers and pings alone over a frame, for a view with no drawing tools of its own.
#[component]
pub(super) fn PeerOverlay(
    #[prop(into)] map: Signal<MapView, LocalStorage>,
    #[prop(into)] origin: Signal<(f32, f32), LocalStorage>,
    #[prop(into)] link: Signal<CollabLink, LocalStorage>,
    #[prop(into)] shown: Signal<Option<CursorScope>, LocalStorage>,
    #[prop(into)] tick: Signal<u64, LocalStorage>,
) -> impl IntoView {
    install_stylesheet(SHEET, CSS);

    view! {
        box(class = "wt-renderer-annotations") {
            PeerMarks(map = map, origin = origin, link = link, shown = shown, tick = tick)
        }
    }
}

/// The handle a single picked shape is turned by: a control rather than something drawn on the
/// map, so it keeps its size at every zoom.
#[component]
fn RotationHandle(session: RendererSession) -> impl IntoView {
    let handle = move || {
        // A peer's change can move or remove the picked shape.
        let _ = session.collab_frame.get();
        let origin = session.map_origin.get();
        let handle = session.annotator.with(|annotator| {
            session.map.with(|map| session.collab.with(|link| annotator.rotation_handle(link, map, origin)))
        })?;
        let diameter = format!("{}px", HANDLE_RADIUS * 2.0);

        Some(view! {
            box(
                class = "wt-renderer-annotations__handle",
                attr:data-testid = "replay-renderer-rotation-handle",
                style:left = format!("{}px", handle.handle.x - HANDLE_RADIUS),
                style:top = format!("{}px", handle.handle.y - HANDLE_RADIUS)
            ) {
                box(class = "wt-renderer-annotations__knob", style:width = diameter.clone(), style:height = diameter)
                // The stem back to the shape, so the handle reads as belonging to it.
                box(
                    class = "wt-renderer-annotations__stem",
                    style:left = format!("{HANDLE_RADIUS}px"),
                    style:top = format!("{HANDLE_RADIUS}px"),
                    style:height = format!("{}px", handle.anchor.y - handle.handle.y)
                )
            }
        })
    };

    view! {
        box {
            {handle}
        }
    }
}

/// The field a new text's words are typed in, while there is one and where it goes is on screen.
#[component]
fn TextEntry(session: RendererSession, root: NodeRef) -> impl IntoView {
    let point = Memo::new(move |_| {
        let origin = session.map_origin.get();
        session.annotator.with(|annotator| session.map.with(|map| annotator.pending_text_point(map, origin)))
    });

    view! {
        Show(when = move || point.with(Option::is_some)) {
            TextField(session = session, root = root, point = point)
        }
    }
}

/// The field itself, focused as it opens, over the map at `point`. Enter places the words and
/// Escape abandons them. A control rather than part of the map: a press in it is kept from the
/// map, and every key typed in it stays with it, so none of the renderer's chords act on the words.
#[component]
fn TextField(session: RendererSession, root: NodeRef, point: Memo<Option<ElementPoint>>) -> impl IntoView {
    let field = NodeRef::new();
    let focusing = RenderEffect::new(move |focused: Option<bool>| {
        if focused == Some(true) || field.get().is_none() {
            return false;
        }
        field.focus();
        true
    });
    on_cleanup_local(move || drop(focusing));
    let words = Signal::derive_local(move || {
        // Empty only as the field closes, when nothing reads it.
        session
            .annotator
            .with(|annotator| annotator.pending_text().map(|pending| pending.words.clone()))
            .unwrap_or_default()
    });
    let typed = move |words: String| {
        session.annotator.update(|annotator| {
            annotator.set_pending_words(words);
        });
    };
    let left = move || point.with(|at| at.map(|at| format!("{}px", at.x - TEXT_FIELD_WIDTH / 2.0)));
    let top = move || point.with(|at| at.map(|at| format!("{}px", at.y - TEXT_FIELD_HALF_HEIGHT)));
    let hint = t!("ui-renderer-annotations-text_hint").into_owned();

    view! {
        box(
            class = "wt-renderer-annotations__entry",
            style:left = left,
            style:top = top,
            style:width = format!("{TEXT_FIELD_WIDTH}px"),
            on:pointer_down = move |ev| ev.stop_propagation(),
            on:click = move |ev| ev.stop_propagation(),
            on:double_click = move |ev| ev.stop_propagation(),
            on:wheel = move |ev| ev.stop_propagation(),
            on:key_down = move |ev| {
                let closed = match ev.key {
                    Key::Named(NamedKey::Enter) => session.annotate(|annotator, link| annotator.place_text(link)).is_some(),
                    Key::Named(NamedKey::Escape) => session.annotate(|annotator, _| annotator.abandon_text()).is_some(),
                    _ => false,
                };
                if closed {
                    root.focus();
                    ev.prevent_default();
                }
                ev.stop_propagation();
            }
        ) {
            Input(
                value = Binding::controlled(words, typed),
                node_ref = field,
                placeholder = hint.clone(),
                label = hint,
                attr:data-testid = "replay-renderer-text-entry"
            )
        }
    }
}

/// Where the peers' pointers over `shown` are and the pings dropped, this end's own included, on
/// `map`, read again each time `tick` moves. `origin` is where the map's corner sits in the frame.
/// `shown` is `None` for a view the session does not list, which no peer can point at.
#[component]
fn PeerMarks(
    #[prop(into)] map: Signal<MapView, LocalStorage>,
    #[prop(into)] origin: Signal<(f32, f32), LocalStorage>,
    #[prop(into)] link: Signal<CollabLink, LocalStorage>,
    #[prop(into)] shown: Signal<Option<CursorScope>, LocalStorage>,
    #[prop(into)] tick: Signal<u64, LocalStorage>,
) -> impl IntoView {
    let marks = move || {
        let _ = tick.get();
        let origin = origin.get();
        let shown = shown.get();
        let (cursors, pings) = link.with(|link| {
            let cursors = shown.map(|shown| link.peer_cursors(shown)).unwrap_or_default();
            (cursors, link.pings())
        });

        map.with(|map| {
            let mut marks: Vec<AnyView> = Vec::new();
            for cursor in cursors {
                let Some([x, y]) = cursor.pos else { continue };
                let Some(opacity) = cursor_opacity(cursor.last_update.elapsed()) else { continue };
                let Some(at) = map.element_point((x, y), origin) else { continue };
                let [red, green, blue] = cursor.color;
                let color = format!("#{red:02x}{green:02x}{blue:02x}");
                let name = cursor.name;
                marks.push(AnyView::new(view! {
                    row(
                        class = "wt-renderer-annotations__cursor",
                        attr:data-testid = format!("replay-renderer-peer-cursor-{}", cursor.user_id),
                        style:left = format!("{}px", at.x),
                        style:top = format!("{}px", at.y),
                        style:opacity = opacity.to_string()
                    ) {
                        box(class = "wt-renderer-annotations__dot", style:background-color = color.clone())
                        text(class = "wt-renderer-annotations__name", style:color = color) {{name}}
                    }
                }));
            }
            for ping in pings {
                let Some(at) = map.element_point((ping.pos[0], ping.pos[1]), origin) else { continue };
                let Some(ring) = ping_ring(ping.time.elapsed()) else { continue };
                let [red, green, blue] = ping.color;
                let alpha = (ring.opacity.clamp(0.0, 1.0) * 255.0).round() as u8;
                let diameter = format!("{}px", ring.radius * 2.0);
                let test_id = match ping.by {
                    Some(user) => format!("replay-renderer-peer-ping-{}", user.raw()),
                    None => "replay-renderer-ping-alone".to_owned(),
                };
                marks.push(AnyView::new(view! {
                    box(
                        class = "wt-renderer-annotations__ping",
                        attr:data-testid = test_id,
                        style:left = format!("{}px", at.x - ring.radius),
                        style:top = format!("{}px", at.y - ring.radius),
                        style:width = diameter.clone(),
                        style:height = diameter,
                        style:border-color = format!("#{red:02x}{green:02x}{blue:02x}{alpha:02x}")
                    )
                }));
            }

            marks
        })
    };

    view! {
        box {
            {marks}
        }
    }
}

/// What the keys do, in the corner while the primary modifier is held. None of the chords appear
/// anywhere else, so this is how a reader finds them.
#[component]
fn ShortcutSheet() -> impl IntoView {
    let chord = |chord: &'static str, does: String| {
        AnyView::new(view! {
            row(class = "wt-renderer-annotations__chord") {
                text {{chord}}
                text(class = "wt-renderer-annotations__does") {{does}}
            }
        })
    };
    let tools: Vec<AnyView> = TOOLS
        .iter()
        .filter_map(|button| button.chord.map(|keys| chord(keys, t!(button.label_key).into_owned())))
        .collect();
    let actions: Vec<AnyView> =
        ANNOTATION_ACTIONS.iter().map(|(keys, label_key)| chord(keys, t!(*label_key).into_owned())).collect();

    view! {
        box(class = "wt-renderer-annotations__corner") {
            column(class = "wt-renderer-annotations__sheet", attr:data-testid = "replay-renderer-shortcuts") {
                text {{t!("ui-renderer-annotations-shortcuts_title").into_owned()}}
                text(class = "wt-renderer-annotations__heading") {{t!("ui-renderer-annotations-shortcuts_tools").into_owned()}}
                {tools}
                text(class = "wt-renderer-annotations__heading") {{t!("ui-renderer-annotations-shortcuts_actions").into_owned()}}
                {actions}
            }
        }
    }
}

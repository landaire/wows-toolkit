//! The drawing tools, the shortcut sheet and a session's marks, driven through the renderer's own
//! controls.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use landaire_ui::test_support::HeadlessOptions;
use landaire_ui::test_support::HeadlessWindow;
use landaire_ui::test_support::WindowSize;
use wows_minimap_renderer::HUD_HEIGHT;
use wows_minimap_renderer::MINIMAP_SIZE;
use wows_replays::types::GameClock;
use wows_toolkit_replay_data::drawing_style::MAX_NIB;
use wows_toolkit_replay_data::replay_render::annotate::HANDLE_RADIUS;
use wows_toolkit_replay_data::replay_render::annotate::PointerLook;
use wows_toolkit_replay_data::replay_render::track::DEFAULT_MAP_ORIGIN;
use wows_toolkit_replay_data::replay_render::track::Track;
use wows_toolkit_replay_data::replay_render::view::FrameSize;
use wows_toolkit_services::collab::CollabLink;
use wows_toolkit_services::collab::push_ping_aged;
use wowsunpack::data::Version;
use wt_collab_client::AnnotationSyncState;
use wt_collab_client::UserCursor;
use wt_collab_client::drawing::Stroke;
use wt_collab_client::drawing::Tool;
use wt_collab_client::protocol::CursorScope;
use wt_collab_client::types::Annotation;
use wt_translations::t;
use zgui::component;
use zgui::geom::Device;
use zgui::geom::DevicePx;
use zgui::geom::Point;
use zgui::geom::Rect;
use zgui::platform::CursorStyle;
use zgui::reactive::prelude::GetUntracked;
use zgui::reactive::prelude::Set;
use zgui::reactive::prelude::WithUntracked;
use zgui::view;
use zgui::view::IntoView;
use zgui::vocab::Modifiers;
use zgui::vocab::NamedKey;
use zgui::vocab::Toggled;

use crate::services::Services;
use crate::shell::settings::tests::test_settings;
use crate::windows::renderer::session::RendererSession;
use crate::windows::renderer::view::ReplayRendererProps;

/// A renderer over an empty two-frame battle, with the services a window has. With `pinned` the
/// settings are loaded, with the drawing tools pinned or not; without, none are and the tools
/// are pinned as the fallback.
#[component]
fn Mounted(opened: Rc<Cell<Option<(RendererSession, Services)>>>, pinned: Option<bool>, width: f32) -> impl IntoView {
    let services = Services::provide(None);
    if let Some(pinned) = pinned {
        let mut adopted = test_settings();
        adopted.replay.drawing_tools_pinned = pinned;
        services.settings.adopt_unsaved(adopted);
    }
    let track = Track {
        frames: vec![Vec::new(); 2],
        clocks: vec![GameClock(0.0), GameClock(30.0)],
        battle_start: GameClock(0.0),
        battle_end: None,
        replay_end: GameClock(30.0),
        space_size: 1400.0,
        version: Version::base(99, 0, 0),
        space: String::new(),
        video_stem: String::new(),
        trails: Default::default(),
        builds: Default::default(),
        map_origin: DEFAULT_MAP_ORIGIN,
    };
    let session = RendererSession::ready_for_test(track);
    opened.set(Some((session, services)));

    // A tab gives the renderer the room it fills.
    view! {
        column(style:width = format!("{width}px"), style:height = "900px") {
            ReplayRenderer(session = session)
        }
    }
}

/// Opens the renderer wide enough that the whole transport is on screen, with a frame placed on
/// the map as a draw would place one.
fn open() -> (HeadlessWindow, RendererSession) {
    let (window, session, _services) = open_with(None);

    (window, session)
}

/// [`open`], with the settings loaded and the drawing tools pinned or not when `pinned` says.
fn open_with(pinned: Option<bool>) -> (HeadlessWindow, RendererSession, Services) {
    open_in(1400.0, pinned)
}

/// [`open_with`] in a window `width` wide, as a docked panel can be.
fn open_in(width: f32, pinned: Option<bool>) -> (HeadlessWindow, RendererSession, Services) {
    let opened = Rc::new(Cell::new(None));
    let mounted = Rc::clone(&opened);
    let mut window = HeadlessWindow::open(HeadlessOptions::new(WindowSize { width, height: 900.0 }), move || {
        view! { Mounted(opened = Rc::clone(&mounted), pinned = pinned, width = width) }
    })
    .expect("the renderer opens headlessly");
    let (session, services) = opened.get().expect("the renderer was built");
    session.frame_size.set(Some(FrameSize { width: MINIMAP_SIZE, height: MINIMAP_SIZE + HUD_HEIGHT }));
    settle(&mut window);

    (window, session, services)
}

/// Opens the renderer with the drawing tools put away in the transport's popover.
fn open_unpinned() -> (HeadlessWindow, RendererSession) {
    let (window, session, _services) = open_with(Some(false));

    (window, session)
}

fn settle(window: &mut HeadlessWindow) {
    window.advance(Duration::from_millis(300));
}

fn click(window: &mut HeadlessWindow, id: &str) {
    let element = window.by_test_id(id).unwrap_or_else(|| panic!("{id} is drawn"));
    window.click(element).unwrap_or_else(|err| panic!("{id} takes a click: {err:?}"));
    settle(window);
}

fn tool(session: RendererSession) -> Tool {
    session.annotator.with_untracked(|annotator| annotator.drawing().tool().clone())
}

/// Where a map point lands in the window, in device pixels, through the placement the map element
/// recorded.
fn window_point(session: RendererSession, at: (f32, f32)) -> Point<DevicePx, Device> {
    let origin = session.map_origin.get_untracked();
    let window = session.map.with_untracked(|map| {
        let element = map.element_point(at, origin).expect("the point is on the map");
        map.to_window(element).expect("the map was placed")
    });

    Point::new(DevicePx(window.x), DevicePx(window.y))
}

/// Where an element's top-left corner is, in device pixels.
fn corner(window: &HeadlessWindow, id: &str) -> (f32, f32) {
    let element = window.by_test_id(id).unwrap_or_else(|| panic!("{id} is drawn"));
    let bounds = window.bounds(element).unwrap_or_else(|| panic!("{id} has a box"));

    (bounds.origin.x.0, bounds.origin.y.0)
}

/// With nobody connected the tools are still offered, pinned above the map, a line dragged on the
/// map is kept, and undo takes it back.
#[test]
fn the_tools_draw_and_undo_without_a_session() {
    let (mut window, session) = open();
    let drawn = || session.collab.with_untracked(CollabLink::annotation_count);
    assert!(!session.collab.with_untracked(CollabLink::is_active), "nobody is connected");
    assert!(window.by_test_id("replay-renderer-tools-bar").is_some(), "the tools are pinned");
    assert!(window.by_test_id("replay-renderer-tools-toggle").is_none(), "so the transport does not offer them");
    let line = window.by_test_id("replay-renderer-tool-line").expect("the line is offered");
    assert_eq!(window.a11y(line).map(|state| state.disabled), Some(false), "offered with no session");

    click(&mut window, "replay-renderer-tool-line");
    window.drag_from(window_point(session, (200.0, 200.0)), window_point(session, (320.0, 260.0)), 4);
    settle(&mut window);
    assert_eq!(drawn(), 1, "the line is kept on this end");

    let undo = window.by_test_id("replay-renderer-annotations-undo").expect("undo is drawn");
    assert_eq!(window.a11y(undo).map(|state| state.disabled), Some(false), "the line can be taken back");
    click(&mut window, "replay-renderer-annotations-undo");
    assert_eq!(drawn(), 0, "and it was");
}

/// Unpinned, the tools open and close on the transport's popover, and what is chosen there is in
/// hand.
#[test]
fn the_popover_offers_the_tools_when_unpinned() {
    let (mut window, session) = open_unpinned();
    assert!(window.by_test_id("replay-renderer-tools-bar").is_none(), "nothing is pinned above the map");
    let toggle = window.by_test_id("replay-renderer-tools-toggle").expect("the tools control is drawn");
    assert_eq!(window.a11y(toggle).map(|state| state.disabled), Some(false), "offered with no session");

    click(&mut window, "replay-renderer-tools-toggle");
    assert!(window.by_test_id("replay-renderer-tools").is_some(), "the tools open");
    click(&mut window, "replay-renderer-tool-line");
    assert_eq!(tool(session), Tool::Line);
    click(&mut window, "replay-renderer-tools-toggle");
    assert!(window.by_test_id("replay-renderer-tools").is_none(), "and close again");
}

/// The pin moves the tools between the bar above the map and the transport's popover, and the
/// choice is the stored replay setting.
#[test]
fn the_pin_moves_the_tools_between_the_bar_and_the_popover() {
    let (mut window, _session, services) = open_with(Some(true));
    let stored = || services.settings.read_untracked(|settings| settings.replay.drawing_tools_pinned);
    let pin = window.by_test_id("replay-renderer-tools-pin").expect("the bar has a pin");
    assert_eq!(window.a11y(pin).and_then(|state| state.label), Some(t!("ui-renderer-annotations-unpin").into_owned()));

    click(&mut window, "replay-renderer-tools-pin");
    assert_eq!(stored(), Some(false), "unpinning is stored");
    assert!(window.by_test_id("replay-renderer-tools-bar").is_none(), "the bar is put away");
    assert!(window.by_test_id("replay-renderer-tools-toggle").is_some(), "to the transport");

    click(&mut window, "replay-renderer-tools-toggle");
    let pin = window.by_test_id("replay-renderer-tools-pin").expect("the popover has a pin");
    assert_eq!(window.a11y(pin).and_then(|state| state.label), Some(t!("ui-renderer-annotations-pin").into_owned()));
    click(&mut window, "replay-renderer-tools-pin");
    assert_eq!(stored(), Some(true), "pinning is stored");
    assert!(window.by_test_id("replay-renderer-tools-bar").is_some(), "the bar is back");
    assert!(window.by_test_id("replay-renderer-tools-toggle").is_none());
    assert!(window.by_test_id("replay-renderer-tools").is_none(), "and the popover went with its button");
}

/// The bar sits above the map, between the renderer's top and the map's.
#[test]
fn the_bar_is_pinned_above_the_map() {
    let (window, _session) = open();
    let bar = window.by_test_id("replay-renderer-tools-bar").expect("the bar is drawn");
    let map = window.by_test_id("replay-renderer-viewport").expect("the map is drawn");
    let (bar, map) = (window.bounds(bar).expect("a box"), window.bounds(map).expect("a box"));
    assert!(bar.origin.y.0 + bar.size.height.0 <= map.origin.y.0 + 0.5, "above the map: {bar:?} then {map:?}");
}

/// A tool, a ship to place and an ink chosen on the bar are what is in hand.
#[test]
fn choosing_on_the_bar_puts_it_in_hand() {
    let (mut window, session) = open();
    let state = Arc::default();
    let (link, _sent) = CollabLink::for_test(Arc::clone(&state));
    session.set_collab(link);
    settle(&mut window);

    click(&mut window, "replay-renderer-tool-arrow");
    assert_eq!(tool(session), Tool::Arrow);

    click(&mut window, "replay-renderer-tool-rectangle");
    assert_eq!(tool(session), Tool::Rectangle { filled: false });

    click(&mut window, "replay-renderer-place-enemy-DD");
    assert!(
        matches!(tool(session), Tool::Ship { ref species, friendly: false, .. } if species == "Destroyer"),
        "an enemy destroyer is in hand: {:?}",
        tool(session)
    );

    click(&mut window, "replay-renderer-tool-select");
    assert_eq!(tool(session), Tool::None, "the selector puts the tool down");

    // The renderer opens on a yellow that is none of the presets, so no swatch reads as chosen.
    assert!(window.by_attribute("data-chosen", "true").is_none(), "no swatch is outlined at first");
    click(&mut window, "replay-renderer-ink-red");
    let ink = session.annotator.with_untracked(|annotator| annotator.drawing().color());
    assert_eq!(ink, [230, 50, 50, 255]);
    let red = window.by_test_id("replay-renderer-ink-red").expect("the swatch is drawn");
    assert!(window.by_attribute("data-chosen", "true") == Some(red), "the chosen ink is outlined");
}

/// The popover lays out the selector, then the tools, then the preset inks, in their fixed order.
/// Its rows wrap, so the order is read row by row.
#[test]
fn the_popover_follows_the_egui_order() {
    let (mut window, _session) = open_unpinned();
    click(&mut window, "replay-renderer-tools-toggle");
    let reading_order = |names: &[&str], prefix: &str| -> Vec<String> {
        let mut placed: Vec<((f32, f32), String)> = names
            .iter()
            .map(|name| {
                let (x, y) = corner(&window, &format!("{prefix}{name}"));
                ((y, x), (*name).to_owned())
            })
            .collect();
        placed.sort_by(|a, b| a.0.partial_cmp(&b.0).expect("laid-out positions are numbers"));
        placed.into_iter().map(|(_, name)| name).collect()
    };

    let tools = ["select", "arrow", "freehand", "line", "circle", "rectangle", "triangle", "measure", "text", "eraser"];
    assert_eq!(reading_order(&tools, "replay-renderer-tool-"), tools, "the tools read as egui's do");

    let inks = ["white", "gray", "red", "orange", "yellow", "green", "blue", "purple", "pink"];
    assert_eq!(reading_order(&inks, "replay-renderer-ink-"), inks, "the inks read as egui's presets do");
}

/// Every control on the bar, in egui's order: the selector, the ships for either side, the drawing
/// tools with the eraser last, the inks, the nib, undo and Clear All, then the pin.
fn bar_controls() -> Vec<String> {
    let mut order: Vec<String> = vec!["replay-renderer-tool-select".to_owned()];
    for side in ["friendly", "enemy"] {
        order.extend(["DD", "CA", "BB", "CV", "SS"].map(|short| format!("replay-renderer-place-{side}-{short}")));
    }
    order.extend(
        ["arrow", "freehand", "line", "circle", "rectangle", "triangle", "measure", "text", "eraser"]
            .map(|name| format!("replay-renderer-tool-{name}")),
    );
    order.push("replay-renderer-ink-custom".to_owned());
    order.extend(
        ["white", "gray", "red", "orange", "yellow", "green", "blue", "purple", "pink"]
            .map(|name| format!("replay-renderer-ink-{name}")),
    );
    order.extend(
        [
            "replay-renderer-nib-thinner",
            "replay-renderer-nib-thicker",
            "replay-renderer-annotations-undo",
            "replay-renderer-annotations-clear",
            "replay-renderer-tools-pin",
        ]
        .map(str::to_owned),
    );

    order
}

/// The bar reads as egui's toolbar did. Its line wraps, so each control is after the one before it
/// on the same line or on a later one.
#[test]
fn the_bar_follows_the_egui_order() {
    let (window, _session) = open();
    let middle = |id: &str| {
        let element = window.by_test_id(id).unwrap_or_else(|| panic!("{id} is drawn"));
        let bounds = window.bounds(element).unwrap_or_else(|| panic!("{id} has a box"));
        (bounds.origin.x.0, bounds.origin.y.0 + bounds.size.height.0 / 2.0)
    };

    for pair in bar_controls().windows(2) {
        let ((left_x, left_y), (right_x, right_y)) = (middle(&pair[0]), middle(&pair[1]));
        let same_line = (left_y - right_y).abs() < 4.0;
        assert!(
            (same_line && left_x < right_x) || right_y > left_y + 4.0,
            "{} reads after {}: {right_x},{right_y} against {left_x},{left_y}",
            pair[1],
            pair[0]
        );
    }
}

/// In a panel docked narrower than a group of tools, the groups wrap within themselves: every
/// control stays inside the bar.
#[test]
fn a_narrow_bar_wraps_without_overflowing() {
    let (window, _session, _services) = open_in(240.0, None);
    let bar = window.by_test_id("replay-renderer-tools-bar").expect("the bar is drawn");
    let bar = window.bounds(bar).expect("the bar has a box");
    let (bar_right, bar_bottom) = (bar.origin.x.0 + bar.size.width.0, bar.origin.y.0 + bar.size.height.0);
    for id in bar_controls() {
        let element = window.by_test_id(&id).unwrap_or_else(|| panic!("{id} is drawn"));
        let bounds = window.bounds(element).unwrap_or_else(|| panic!("{id} has a box"));
        let right = bounds.origin.x.0 + bounds.size.width.0;
        let bottom = bounds.origin.y.0 + bounds.size.height.0;
        assert!(
            bounds.origin.x.0 >= bar.origin.x.0 - 0.5 && right <= bar_right + 0.5,
            "{id} overflows: {bounds:?} in {bar:?}"
        );
        assert!(bottom <= bar_bottom + 0.5, "{id} is below the bar: {bounds:?} in {bar:?}");
    }
}

/// Besides the swatches, any ink can be chosen on the popover's picker, which opens over the
/// popover without closing it.
#[test]
fn a_custom_ink_is_chosen_on_the_picker() {
    let (mut window, session) = open_unpinned();
    click(&mut window, "replay-renderer-tools-toggle");
    click(&mut window, "replay-renderer-ink-custom");
    assert!(window.by_test_id("replay-renderer-tools").is_some(), "the tools stay open under the picker");

    let hex = window.by_label("Hex").expect("the picker takes a hex color");
    window.click(hex).expect("the hex field has a box");
    window.press_character('a', Modifiers::PRIMARY);
    window.type_text("#123456");
    window.press_key(NamedKey::Enter, Modifiers::NONE);
    settle(&mut window);
    let ink = session.annotator.with_untracked(|annotator| annotator.drawing().color());
    assert_eq!(ink, [0x12, 0x34, 0x56, 0xff], "the typed ink is in hand, opaque");
    assert!(window.by_attribute("data-chosen", "true").is_none(), "and no swatch is outlined");
}

/// The circle's button pressed again fills the circle and stays chosen; the next press empties it.
#[test]
fn a_second_press_of_a_shape_button_fills_it() {
    let (mut window, session) = open();

    click(&mut window, "replay-renderer-tool-circle");
    assert_eq!(tool(session), Tool::Circle { filled: false });
    click(&mut window, "replay-renderer-tool-circle");
    assert_eq!(tool(session), Tool::Circle { filled: true }, "the second press fills it");
    let circle = window.by_test_id("replay-renderer-tool-circle").expect("the circle is drawn");
    assert_eq!(window.a11y(circle).and_then(|state| state.checked), Some(Toggled::True), "and it stays chosen");

    click(&mut window, "replay-renderer-tool-circle");
    assert_eq!(tool(session), Tool::Circle { filled: false }, "the third empties it");
}

/// Clear All is refused with nothing drawn, takes everything off once there is, and one undo puts
/// it all back.
#[test]
fn clear_all_takes_everything_and_undo_puts_it_back() {
    let (mut window, session) = open();
    let drawn = || session.collab.with_untracked(CollabLink::annotation_count);
    let clear = window.by_test_id("replay-renderer-annotations-clear").expect("Clear All is drawn");
    assert_eq!(window.a11y(clear).map(|state| state.disabled), Some(true), "nothing to clear yet");

    session.drawing().annotate(|annotator, link| {
        annotator.take_up(Tool::Line);
        for y in [100.0, 200.0] {
            annotator.stroke(link, Stroke::Began { at: [100.0, y] });
            annotator.stroke(link, Stroke::Ended { at: [200.0, y] });
        }
    });
    settle(&mut window);
    click(&mut window, "replay-renderer-annotations-clear");
    assert_eq!(drawn(), 0, "everything went");

    click(&mut window, "replay-renderer-annotations-undo");
    assert_eq!(drawn(), 2, "and one undo put it all back");
}

/// The nib steps one at a time and stops at the thickest the board offers, where the step that
/// would go past it is refused.
#[test]
fn the_nib_steps_within_its_range() {
    let (mut window, session) = open();
    let state = Arc::default();
    let (link, _sent) = CollabLink::for_test(Arc::clone(&state));
    session.set_collab(link);
    settle(&mut window);

    let opened_at = session.annotator.with_untracked(|annotator| annotator.drawing().width());
    click(&mut window, "replay-renderer-nib-thicker");
    let width = session.annotator.with_untracked(|annotator| annotator.drawing().width());
    assert_eq!(width, opened_at + 1.0);
    let shown = window.by_test_id("replay-renderer-nib").expect("the nib is shown");
    assert_eq!(window.a11y(shown).and_then(|state| state.label), Some(format!("{width:.0}")));

    while session.annotator.with_untracked(|annotator| annotator.drawing().width()) < MAX_NIB {
        click(&mut window, "replay-renderer-nib-thicker");
    }
    let thicker = window.by_test_id("replay-renderer-nib-thicker").expect("the step is drawn");
    assert_eq!(window.a11y(thicker).map(|state| state.disabled), Some(true), "nothing thicker to step to");
}

/// Undo is refused until something was drawn, and takes back what was.
#[test]
fn undo_takes_back_what_was_drawn() {
    let (mut window, session) = open();
    let state = Arc::default();
    let (link, _sent) = CollabLink::for_test(Arc::clone(&state));
    session.set_collab(link);
    settle(&mut window);

    let undo = window.by_test_id("replay-renderer-annotations-undo").expect("undo is drawn");
    assert_eq!(window.a11y(undo).map(|state| state.disabled), Some(true), "nothing to undo yet");

    session.drawing().annotate(|annotator, link| {
        annotator.take_up(Tool::Line);
        annotator.stroke(link, Stroke::Began { at: [100.0, 100.0] });
        annotator.stroke(link, Stroke::Ended { at: [200.0, 100.0] });
    });
    settle(&mut window);
    let undo = window.by_test_id("replay-renderer-annotations-undo").expect("undo is drawn");
    assert_eq!(window.a11y(undo).map(|state| state.disabled), Some(false), "the line can be taken back");

    click(&mut window, "replay-renderer-annotations-undo");
    assert!(!session.annotator.with_untracked(|annotator| annotator.can_undo()), "and it was");
    assert!(state.lock().current_annotation_sync.as_ref().is_none_or(|sync| sync.annotations.is_empty()));
}

/// The primary modifier and Z takes back what was drawn, as the shortcut sheet says.
#[test]
fn the_undo_chord_takes_back_what_was_drawn() {
    let (mut window, session) = open();
    let state = Arc::default();
    let (link, _sent) = CollabLink::for_test(Arc::clone(&state));
    session.set_collab(link);
    settle(&mut window);
    session.drawing().annotate(|annotator, link| {
        annotator.take_up(Tool::Line);
        annotator.stroke(link, Stroke::Began { at: [100.0, 100.0] });
        annotator.stroke(link, Stroke::Ended { at: [200.0, 100.0] });
        annotator.take_up(Tool::None);
    });
    click(&mut window, "replay-renderer-viewport");

    window.press_character('z', Modifiers::PRIMARY);
    settle(&mut window);
    assert!(!session.annotator.with_untracked(|annotator| annotator.can_undo()), "the line was taken back");
    assert!(state.lock().current_annotation_sync.as_ref().is_none_or(|sync| sync.annotations.is_empty()));
}

/// Escape puts down the tool in hand, and with no tool in hand puts down what is picked out.
#[test]
fn escape_puts_the_tool_down_then_the_pick() {
    let (mut window, session) = open();
    session.collab.with_untracked(|link| {
        link.add_annotation(Annotation::Circle {
            center: [300.0, 400.0],
            radius: 20.0,
            color: [255; 4],
            width: 2.0,
            filled: false,
        });
    });
    let picked = || session.annotator.with_untracked(|annotator| annotator.picked().picked().to_vec());
    window.click_at(window_point(session, (320.0, 400.0)));
    settle(&mut window);
    assert_eq!(picked(), [0], "the circle is picked");

    session.drawing().take_up(Tool::Line);
    window.press_key(NamedKey::Escape, Modifiers::NONE);
    settle(&mut window);
    assert_eq!(tool(session), Tool::None, "the first Escape puts the tool down");
    assert_eq!(picked(), [0], "and leaves the pick");

    window.press_key(NamedKey::Escape, Modifiers::NONE);
    settle(&mut window);
    assert!(picked().is_empty(), "the second puts down the pick");
    assert!(window.by_test_id("replay-renderer-shape-edit").is_none(), "and its popup with it");
}

/// The pointer over the map says what a press would do: a crosshair with a tool in hand, an open
/// hand over a pick it would move, and a closed one while it moves it.
#[test]
fn the_pointer_shows_what_a_press_would_do() {
    let (mut window, session) = open();
    session.collab.with_untracked(|link| {
        link.add_annotation(Annotation::Circle {
            center: [300.0, 400.0],
            radius: 20.0,
            color: [255; 4],
            width: 2.0,
            filled: false,
        });
    });
    let on_circle = window_point(session, (320.0, 400.0));
    window.hover_at(on_circle);
    settle(&mut window);
    assert_ne!(window.cursor(), Some(CursorStyle::Crosshair), "nothing in hand, nothing picked");
    assert_ne!(window.cursor(), Some(CursorStyle::Grab));

    session.drawing().take_up(Tool::Line);
    settle(&mut window);
    assert_eq!(window.cursor(), Some(CursorStyle::Crosshair), "a tool in hand aims");

    session.drawing().take_up(Tool::None);
    window.click_at(on_circle);
    settle(&mut window);
    assert_eq!(window.cursor(), Some(CursorStyle::Grab), "a pick can be taken hold of");

    window.press_at(on_circle);
    // Down and to the left, clear of the edit popup on the circle's right.
    window.hover_at(window_point(session, (300.0, 420.0)));
    settle(&mut window);
    assert_eq!(window.cursor(), Some(CursorStyle::Grabbing), "and is held while it moves");
    window.release();
    settle(&mut window);
    assert_eq!(window.cursor(), Some(CursorStyle::Grab), "and let go after");
}

/// A drag of the picked shape let go over its own edit popup ends there: the shape moves and is
/// no longer held.
#[test]
fn a_move_let_go_over_the_edit_popup_ends() {
    let (mut window, session) = open();
    session.collab.with_untracked(|link| {
        link.add_annotation(Annotation::Circle {
            center: [300.0, 400.0],
            radius: 20.0,
            color: [255; 4],
            width: 2.0,
            filled: false,
        });
    });
    let on_circle = window_point(session, (320.0, 400.0));
    window.click_at(on_circle);
    settle(&mut window);
    let popup = window.by_test_id("replay-renderer-shape-edit").expect("the edit popup is up");
    let bounds = window.bounds(popup).expect("the popup has a box");
    let over_popup = Point::new(
        DevicePx(bounds.origin.x.0 + bounds.size.width.0 / 2.0),
        DevicePx(bounds.origin.y.0 + bounds.size.height.0 / 2.0),
    );

    window.press_at(on_circle);
    window.hover_at(over_popup);
    settle(&mut window);
    window.release();
    settle(&mut window);
    let circle = session.collab.with_untracked(|link| link.annotation_at(0));
    assert!(
        matches!(circle, Some(Annotation::Circle { center: [x, _], .. }) if x > 300.5),
        "the circle moved toward the popup: {circle:?}"
    );
    let look = session
        .collab
        .with_untracked(|link| session.annotator.with_untracked(|annotator| annotator.pointer_look(link)));
    assert_eq!(look, PointerLook::Grab, "and is no longer held");
}

/// A right-click with a tool in hand puts it down and drops the shape half-drawn with it.
#[test]
fn a_right_click_puts_the_tool_down() {
    let (mut window, session) = open();
    session.drawing().take_up(Tool::Line);
    window.press_at(window_point(session, (200.0, 200.0)));
    window.hover_at(window_point(session, (320.0, 260.0)));
    settle(&mut window);

    let viewport = window.by_test_id("replay-renderer-viewport").expect("the map is drawn");
    window.right_click(viewport).expect("the map has a box");
    window.release();
    settle(&mut window);
    assert_eq!(tool(session), Tool::None, "the tool is put down");
    assert_eq!(session.collab.with_untracked(CollabLink::annotation_count), 0, "and the line was not kept");
}

/// The wheel turns a ship being placed rather than zooming the map, and zooms again once the ship
/// is put down.
#[test]
fn the_wheel_turns_a_ship_being_placed() {
    let (mut window, session) = open();
    let whole_map = || session.map.with_untracked(|map| map.view().is_whole_map());
    let viewport = window.by_test_id("replay-renderer-viewport").expect("the map is drawn");
    session.drawing().take_up(Tool::Ship { species: "Cruiser".to_owned(), friendly: true, yaw: 0.0 });

    window.wheel(viewport, 100.0).expect("the map has a box");
    settle(&mut window);
    let Tool::Ship { yaw, .. } = tool(session) else { panic!("the ship is still in hand: {:?}", tool(session)) };
    assert!((yaw + 0.5).abs() < 1e-4, "a hundred pixels toward the reader turn it half a radian back: {yaw}");
    assert!(whole_map(), "and the map did not zoom");

    session.drawing().take_up(Tool::None);
    window.wheel(viewport, -100.0).expect("the map has a box");
    settle(&mut window);
    assert!(!whole_map(), "with no ship in hand the wheel zooms");
}

/// Keys typed into a search on the renderer's popovers stay with the search: the undo chord does
/// not take back a drawing, and a space does not start playback.
#[test]
fn typing_in_a_search_keeps_the_keys() {
    let (mut window, session) = open();
    let state = Arc::default();
    let (link, _sent) = CollabLink::for_test(Arc::clone(&state));
    session.set_collab(link);
    settle(&mut window);
    session.drawing().annotate(|annotator, link| {
        annotator.take_up(Tool::Line);
        annotator.stroke(link, Stroke::Began { at: [100.0, 100.0] });
        annotator.stroke(link, Stroke::Ended { at: [200.0, 100.0] });
        annotator.take_up(Tool::None);
    });
    click(&mut window, "replay-renderer-timeline-toggle");
    click(&mut window, "replay-renderer-timeline-search");

    window.type_text("a b");
    settle(&mut window);
    let typed = session.events.with_untracked(|events| events.filter().search.clone());
    assert_eq!(typed, "a b", "the search has the keyboard");
    assert!(!session.playback.with_untracked(|playback| playback.is_playing()), "playback did not start");

    window.press_character('z', Modifiers::PRIMARY);
    settle(&mut window);
    assert!(session.annotator.with_untracked(|annotator| annotator.can_undo()), "the drawing stands");
}

/// Holding the primary modifier puts the shortcut sheet up in the corner, listing every tool's
/// chord, and letting go takes it down.
#[test]
fn the_primary_modifier_shows_the_shortcut_sheet() {
    let (mut window, _session) = open();
    assert!(window.by_test_id("replay-renderer-shortcuts").is_none(), "down until the key is held");

    click(&mut window, "replay-renderer-viewport");
    window.press_key(NamedKey::Control, Modifiers::PRIMARY);
    settle(&mut window);
    let sheet = window.by_test_id("replay-renderer-shortcuts").expect("the sheet is up while the key is held");

    let viewport = window.by_test_id("replay-renderer-viewport").expect("the map is drawn");
    let (sheet, viewport) = (window.bounds(sheet).expect("a box"), window.bounds(viewport).expect("a box"));
    let right = |rect: &Rect<DevicePx, Device>| rect.origin.x.0 + rect.size.width.0;
    let bottom = |rect: &Rect<DevicePx, Device>| rect.origin.y.0 + rect.size.height.0;
    assert!(right(&viewport) - right(&sheet) < 16.0, "in the right-hand corner: {sheet:?} in {viewport:?}");
    assert!(bottom(&viewport) - bottom(&sheet) < 16.0, "at the bottom: {sheet:?} in {viewport:?}");
    assert!(window.by_label(&t!("ui-renderer-annotations-tool_measurement")).is_some(), "the tools are listed");

    window.press_key(NamedKey::Escape, Modifiers::NONE);
    settle(&mut window);
    assert!(window.by_test_id("replay-renderer-shortcuts").is_none(), "down once the key is let go");
}

/// A peer's cursor is drawn where they point on this playback, follows them as the session
/// redraws, is not drawn while over another window, and is taken down once it has stood still too
/// long; a fresh ping is drawn and one whose ripple has run out is not.
#[test]
fn a_peer_cursor_appears_where_it_points() {
    let (mut window, session) = open();
    let state = Arc::default();
    push_ping_aged(&state, [200.0, 200.0], Duration::ZERO);
    let (link, _sent) = CollabLink::for_test(Arc::clone(&state));
    session.set_collab(link);
    settle(&mut window);
    assert!(window.by_test_id("replay-renderer-peer-ping-7").is_some(), "a fresh ping is drawn");

    let cursor = |at: [f32; 2]| UserCursor {
        pos: Some(at),
        scope: session.cursor_scope(),
        ..UserCursor::new(9, "Peer".to_owned(), [0, 200, 255])
    };
    state.lock().cursors.push(cursor([300.0, 400.0]));
    settle(&mut window);
    let expected = window_point(session, (300.0, 400.0));
    let (left, top) = corner(&window, "replay-renderer-peer-cursor-9");
    assert!((left - expected.x.0).abs() < 1.5 && (top - expected.y.0).abs() < 1.5, "at {expected:?}, got {left},{top}");

    state.lock().cursors[0] = cursor([500.0, 100.0]);
    settle(&mut window);
    let expected = window_point(session, (500.0, 100.0));
    let (left, top) = corner(&window, "replay-renderer-peer-cursor-9");
    assert!((left - expected.x.0).abs() < 1.5 && (top - expected.y.0).abs() < 1.5, "follows to {expected:?}");

    state.lock().cursors[0].scope = Some(CursorScope::Board(1));
    settle(&mut window);
    assert!(window.by_test_id("replay-renderer-peer-cursor-9").is_none(), "a pointer over a board is not drawn here");

    state.lock().cursors[0] = cursor([500.0, 100.0]);
    state.lock().cursors[0].last_update = std::time::Instant::now() - Duration::from_secs(6);
    settle(&mut window);
    assert!(window.by_test_id("replay-renderer-peer-cursor-9").is_none(), "a pointer still for six seconds is gone");

    state.lock().pings.clear();
    push_ping_aged(&state, [200.0, 200.0], Duration::from_secs(5));
    settle(&mut window);
    assert!(window.by_test_id("replay-renderer-peer-ping-7").is_none(), "a finished ripple is not drawn");
}

/// Sets a link on `session` with one enemy cruiser placed at (300, 400), for a test to pick.
fn link_with_a_ship(session: RendererSession) {
    let state = Arc::default();
    let (link, _sent) = CollabLink::for_test(Arc::clone(&state));
    state.lock().current_annotation_sync = Some(AnnotationSyncState {
        annotations: vec![Annotation::Ship {
            pos: [300.0, 400.0],
            yaw: 0.5,
            species: "Cruiser".to_owned(),
            friendly: false,
            config: None,
        }],
        ids: vec![11],
        owners: vec![3],
    });
    session.set_collab(link);
}

/// Picking a placed ship out on the map puts its rotation handle above it and the chooser that
/// names it under the bar, over the map rather than pushing it down. Escape in its search empties
/// it, and in the empty search puts the pick down.
#[test]
fn a_picked_ship_gets_a_handle_and_a_chooser() {
    let (mut window, session) = open();
    link_with_a_ship(session);
    settle(&mut window);
    assert!(window.by_test_id("replay-renderer-ship-chooser").is_none(), "nothing to name until a ship is picked");
    assert!(window.by_test_id("replay-renderer-rotation-handle").is_none());
    let map_box = |window: &HeadlessWindow| {
        let map = window.by_test_id("replay-renderer-viewport").expect("the map is drawn");
        window.bounds(map).expect("the map has a box")
    };
    let map_before = map_box(&window);

    // Picked as a click on the map picks; the map's own click handling is the view's to test.
    session.drawing().annotate(|annotator, link| annotator.pick_at(link, [300.0, 400.0], false));
    settle(&mut window);
    assert!(window.by_test_id("replay-renderer-rotation-handle").is_some(), "the picked ship can be turned");
    let ship = window_point(session, (300.0, 400.0));
    let (left, top) = corner(&window, "replay-renderer-rotation-handle");
    assert!(top < ship.y.0, "the handle sits above the ship: {top} against {}", ship.y.0);
    assert!((left + HANDLE_RADIUS - ship.x.0).abs() < 2.0, "over its middle: {left} against {}", ship.x.0);

    assert!(window.by_test_id("replay-renderer-ship-chooser").is_some(), "the chooser is up");
    assert!(window.by_label(&t!("ui-renderer-annotations-no_ship")).is_some(), "saying no ship is chosen yet");
    assert!(window.by_label(&t!("ui-renderer-annotations-ship_hint")).is_some(), "with a search to find one by");
    assert_eq!(map_box(&window), map_before, "the chooser leaves the map where it was");
    let bar = window.by_test_id("replay-renderer-tools-bar").expect("the bar is drawn");
    let bar = window.bounds(bar).expect("the bar has a box");
    let (_, chooser_top) = corner(&window, "replay-renderer-ship-chooser");
    assert!(chooser_top >= bar.origin.y.0 + bar.size.height.0 - 0.5, "under the bar: {chooser_top} against {bar:?}");

    let search = window.by_test_id("replay-renderer-ship-search").expect("the search is drawn");
    let typed = |window: &mut HeadlessWindow| window.a11y(search).and_then(|state| state.value).unwrap_or_default();
    click(&mut window, "replay-renderer-ship-search");
    window.type_text("yam");
    settle(&mut window);
    assert_eq!(typed(&mut window), "yam");
    window.press_key(NamedKey::Escape, Modifiers::NONE);
    settle(&mut window);
    assert_eq!(typed(&mut window), "", "Escape empties the search");
    assert!(window.by_test_id("replay-renderer-ship-chooser").is_some(), "and leaves the pick");
    window.press_key(NamedKey::Escape, Modifiers::NONE);
    settle(&mut window);
    assert!(window.by_test_id("replay-renderer-ship-chooser").is_none(), "Escape in the empty search puts it down");
}

/// Unpinned, the chooser is on the popover: Escape in its search empties it and leaves the
/// popover open, and in the empty search closes it.
#[test]
fn the_popover_chooser_empties_before_it_closes() {
    let (mut window, session) = open_unpinned();
    link_with_a_ship(session);
    session.drawing().annotate(|annotator, link| annotator.pick_at(link, [300.0, 400.0], false));
    settle(&mut window);
    click(&mut window, "replay-renderer-tools-toggle");
    assert!(window.by_test_id("replay-renderer-ship-chooser").is_some(), "the chooser is up");

    let search = window.by_test_id("replay-renderer-ship-search").expect("the search is drawn");
    let typed = |window: &mut HeadlessWindow| window.a11y(search).and_then(|state| state.value).unwrap_or_default();
    click(&mut window, "replay-renderer-ship-search");
    window.type_text("yam");
    settle(&mut window);
    window.press_key(NamedKey::Escape, Modifiers::NONE);
    settle(&mut window);
    assert_eq!(typed(&mut window), "", "Escape empties the search");
    assert!(window.by_test_id("replay-renderer-tools").is_some(), "and leaves the tools open");
    window.press_key(NamedKey::Escape, Modifiers::NONE);
    settle(&mut window);
    assert!(window.by_test_id("replay-renderer-tools").is_none(), "Escape in the empty search closes them");
}

/// Keys typed into the bar's ship search stay with it, although the bar is inside the renderer:
/// a space does not start playback and the undo chord does not take back a drawing.
#[test]
fn typing_in_the_bar_ship_search_keeps_the_keys() {
    let (mut window, session) = open();
    link_with_a_ship(session);
    session.drawing().annotate(|annotator, link| {
        annotator.take_up(Tool::Line);
        annotator.stroke(link, Stroke::Began { at: [100.0, 100.0] });
        annotator.stroke(link, Stroke::Ended { at: [200.0, 100.0] });
        annotator.take_up(Tool::None);
        annotator.pick_at(link, [300.0, 400.0], false);
    });
    settle(&mut window);
    click(&mut window, "replay-renderer-ship-search");

    window.type_text("a b");
    settle(&mut window);
    let search = window.by_test_id("replay-renderer-ship-search").expect("the search is drawn");
    assert_eq!(
        window.a11y(search).and_then(|state| state.value),
        Some("a b".to_owned()),
        "the search has the keyboard"
    );
    assert!(!session.playback.with_untracked(|playback| playback.is_playing()), "playback did not start");

    window.press_character('z', Modifiers::PRIMARY);
    settle(&mut window);
    assert!(session.annotator.with_untracked(|annotator| annotator.can_undo()), "the drawing stands");
}

/// What is typed in the ship search stays as the pin moves the tools to the popover, and is
/// emptied once the pick is put down and a ship picked again.
#[test]
fn the_ship_search_survives_the_pin_but_not_a_new_pick() {
    let (mut window, session, _services) = open_with(Some(true));
    link_with_a_ship(session);
    session.drawing().annotate(|annotator, link| annotator.pick_at(link, [300.0, 400.0], false));
    settle(&mut window);
    click(&mut window, "replay-renderer-ship-search");
    window.type_text("yam");
    settle(&mut window);
    let typed = |window: &mut HeadlessWindow| {
        let search = window.by_test_id("replay-renderer-ship-search").expect("the search is drawn");
        window.a11y(search).and_then(|state| state.value).unwrap_or_default()
    };

    click(&mut window, "replay-renderer-tools-pin");
    click(&mut window, "replay-renderer-tools-toggle");
    assert_eq!(typed(&mut window), "yam", "the popover's search holds what was typed on the bar");

    session.drawing().annotate(|annotator, _| annotator.escape());
    settle(&mut window);
    session.drawing().annotate(|annotator, link| annotator.pick_at(link, [300.0, 400.0], false));
    settle(&mut window);
    assert_eq!(typed(&mut window), "", "a fresh pick starts with an empty search");
}

/// A custom ink picker open as the host locks what is drawn closes.
#[test]
fn locking_closes_an_open_ink_picker() {
    let (mut window, session) = open();
    let state = Arc::default();
    let (link, _sent) = CollabLink::for_test(Arc::clone(&state));
    session.set_collab(link);
    settle(&mut window);
    click(&mut window, "replay-renderer-ink-custom");
    assert!(window.by_label("Hex").is_some(), "the picker is open");

    state.lock().permissions.annotations_locked = true;
    settle(&mut window);
    assert!(window.by_label("Hex").is_none(), "the lock closes it");
}

/// A click with the primary modifier held adds to what is picked, as the shortcut sheet says; a
/// click with Shift held picks afresh.
#[test]
fn the_primary_modifier_adds_to_the_picked() {
    let (mut window, session) = open();
    let state = Arc::default();
    let (link, _sent) = CollabLink::for_test(Arc::clone(&state));
    let ship =
        |pos: [f32; 2]| Annotation::Ship { pos, yaw: 0.0, species: "Cruiser".to_owned(), friendly: true, config: None };
    state.lock().current_annotation_sync = Some(AnnotationSyncState {
        annotations: vec![ship([300.0, 400.0]), ship([600.0, 400.0])],
        ids: vec![11, 12],
        owners: vec![3, 3],
    });
    session.set_collab(link);
    settle(&mut window);
    let picked = || session.annotator.with_untracked(|annotator| annotator.picked().picked().to_vec());

    window.click_at(window_point(session, (300.0, 400.0)));
    settle(&mut window);
    assert_eq!(picked(), [0], "a plain click picks one");

    window.click_at_with(window_point(session, (600.0, 400.0)), Modifiers::SHIFT);
    settle(&mut window);
    assert_eq!(picked(), [1], "Shift picks afresh rather than adding");

    window.click_at_with(window_point(session, (300.0, 400.0)), Modifiers::PRIMARY);
    settle(&mut window);
    assert_eq!(picked(), [1, 0], "the primary modifier adds");
}

/// A picked circle gets the edit popup beside it. Its fill and size are changed there without the
/// press reaching the map, its button erases it, and undo puts it back.
#[test]
fn the_edit_popup_changes_the_picked_shape() {
    let (mut window, session) = open();
    let first = || session.collab.with_untracked(|link| link.annotation_at(0));
    session.collab.with_untracked(|link| {
        link.add_annotation(Annotation::Circle {
            center: [300.0, 400.0],
            radius: 20.0,
            color: [255; 4],
            width: 2.0,
            filled: false,
        });
    });
    settle(&mut window);
    assert!(window.by_test_id("replay-renderer-shape-edit").is_none(), "nothing is picked");

    window.click_at(window_point(session, (320.0, 400.0)));
    settle(&mut window);
    let (left, _) = corner(&window, "replay-renderer-shape-edit");
    assert!(left > window_point(session, (320.0, 400.0)).x.0, "beside the circle's right-hand side");
    assert!(window.by_test_id("replay-renderer-shape-color").is_some(), "its ink is offered");
    assert!(window.by_test_id("replay-renderer-shape-side").is_none(), "but no side, which only a ship has");

    click(&mut window, "replay-renderer-shape-filled");
    assert!(matches!(first(), Some(Annotation::Circle { filled: true, .. })), "filled: {:?}", first());
    assert_eq!(session.annotator.with_untracked(|annotator| annotator.picked().picked().to_vec()), [0], "still picked");

    let bigger = window.by_label("Increase").expect("the size steps");
    window.click(bigger).expect("the step has a box");
    settle(&mut window);
    assert!(
        matches!(first(), Some(Annotation::Circle { radius, .. }) if radius > 20.5),
        "a tenth of a kilometre bigger: {:?}",
        first()
    );

    click(&mut window, "replay-renderer-shape-delete");
    assert_eq!(first(), None, "erased");
    assert!(window.by_test_id("replay-renderer-shape-edit").is_none(), "and the popup went with it");
    session.drawing().annotate(|annotator, link| annotator.undo(link));
    assert!(matches!(first(), Some(Annotation::Circle { .. })), "undo puts it back");
}

/// A placed ship's popup offers its side rather than an ink, and a press moves it to the other.
#[test]
fn the_edit_popup_moves_a_ship_to_the_other_side() {
    let (mut window, session) = open();
    session.collab.with_untracked(|link| {
        link.add_annotation(Annotation::Ship {
            pos: [300.0, 400.0],
            yaw: 0.0,
            species: "Cruiser".to_owned(),
            friendly: true,
            config: None,
        });
    });
    session.drawing().annotate(|annotator, link| annotator.pick_at(link, [300.0, 400.0], false));
    settle(&mut window);
    assert!(window.by_test_id("replay-renderer-shape-color").is_none(), "a ship is tinted by its side");
    assert!(window.by_test_id("replay-renderer-shape-size").is_none());

    click(&mut window, "replay-renderer-shape-side");
    let side = session.collab.with_untracked(|link| link.annotation_at(0));
    assert!(matches!(side, Some(Annotation::Ship { friendly: false, .. })), "moved to the enemy: {side:?}");
}

/// While the host has locked the drawing the bar stays, its tools refused, with a lock saying why,
/// and a drag with a tool in hand draws nothing. Unpinned, the popover's button shows the lock and
/// still opens, on the tools refused and the pin offered, so the tools can be pinned again.
#[test]
fn locked_annotations_refuse_the_tools() {
    let (mut window, session, _services) = open_with(Some(true));
    let state = Arc::default();
    let (link, _sent) = CollabLink::for_test(Arc::clone(&state));
    state.lock().permissions.annotations_locked = true;
    session.set_collab(link);
    session.drawing().take_up(Tool::Line);
    settle(&mut window);

    assert!(window.by_test_id("replay-renderer-tools-bar").is_some(), "the bar stays");
    let lock = window.by_test_id("replay-renderer-tools-locked").expect("the bar shows the lock");
    assert_eq!(
        window.a11y(lock).and_then(|state| state.label),
        Some(t!("ui-renderer-annotations-locked").into_owned())
    );
    for refused in [
        "replay-renderer-tool-select",
        "replay-renderer-tool-line",
        "replay-renderer-place-friendly-DD",
        "replay-renderer-ink-custom",
        "replay-renderer-ink-red",
        "replay-renderer-nib-thicker",
        "replay-renderer-annotations-undo",
        "replay-renderer-annotations-clear",
    ] {
        let control = window.by_test_id(refused).unwrap_or_else(|| panic!("{refused} is drawn"));
        assert_eq!(window.a11y(control).map(|state| state.disabled), Some(true), "{refused} is refused");
    }
    let ink = session.annotator.with_untracked(|annotator| annotator.drawing().color());
    click(&mut window, "replay-renderer-ink-red");
    assert_eq!(session.annotator.with_untracked(|annotator| annotator.drawing().color()), ink, "the ink stays");

    window.drag_from(window_point(session, (200.0, 200.0)), window_point(session, (320.0, 260.0)), 4);
    settle(&mut window);
    assert_eq!(session.collab.with_untracked(CollabLink::annotation_count), 0, "nothing was drawn");

    click(&mut window, "replay-renderer-tools-pin");
    let toggle = window.by_test_id("replay-renderer-tools-toggle").expect("the tools control is drawn");
    let shown = window.a11y(toggle).expect("the control is described");
    assert!(!shown.disabled, "the popover still opens while locked");
    assert_eq!(shown.label, Some(t!("ui-renderer-annotations-locked").into_owned()), "and says why");

    click(&mut window, "replay-renderer-tools-toggle");
    let line = window.by_test_id("replay-renderer-tool-line").expect("the popover holds the tools");
    assert_eq!(window.a11y(line).map(|state| state.disabled), Some(true), "refused inside");
    let pin = window.by_test_id("replay-renderer-tools-pin").expect("the popover has the pin");
    assert_eq!(window.a11y(pin).map(|state| state.disabled), Some(false), "which is offered");
    click(&mut window, "replay-renderer-tools-pin");
    assert!(window.by_test_id("replay-renderer-tools-bar").is_some(), "and pins the tools again");
}

/// While annotations are locked, keyboard tool shortcuts and size brackets are refused.
#[test]
fn locked_annotations_refuse_keyboard_tools_and_nib_steps() {
    let (mut window, session) = open();
    let state = Arc::default();
    let (link, _sent) = CollabLink::for_test(Arc::clone(&state));
    session.set_collab(link);
    session.drawing().take_up(Tool::Line);
    let nib_before = session.annotator.with_untracked(|annotator| annotator.drawing().width());
    settle(&mut window);

    state.lock().permissions.annotations_locked = true;
    session.drawing().take_up(Tool::None);
    settle(&mut window);

    window.press_character('1', Modifiers::PRIMARY);
    window.press_character('m', Modifiers::PRIMARY);
    window.press_character('t', Modifiers::PRIMARY);
    settle(&mut window);
    assert_eq!(tool(session), Tool::None, "locked session refuses keyboard tool chords");

    window.press_character(']', Modifiers::NONE);
    settle(&mut window);
    assert_eq!(
        session.annotator.with_untracked(|annotator| annotator.drawing().width()),
        nib_before,
        "locked session refuses nib steps"
    );
}

/// With the text tool in hand a click on the map opens a field there, focused; the words typed in
/// it reach none of the renderer's keys, and Enter places them as one text and keeps the tool.
/// Escape abandons the next words.
#[test]
fn the_text_tool_places_what_is_typed() {
    let (mut window, session) = open();
    let texts = || {
        session.collab.with_untracked(|link| {
            link.annotations()
                .into_iter()
                .filter(|annotation| matches!(annotation, Annotation::Text { .. }))
                .collect::<Vec<_>>()
        })
    };
    click(&mut window, "replay-renderer-tool-text");
    assert_eq!(tool(session), Tool::Text);
    assert!(window.by_test_id("replay-renderer-text-entry").is_none(), "no field until the map is clicked");

    window.click_at(window_point(session, (300.0, 300.0)));
    settle(&mut window);
    assert!(window.by_test_id("replay-renderer-text-entry").is_some(), "the click opens the field");
    window.type_text("Push A");
    settle(&mut window);
    assert!(!session.playback.with_untracked(|playback| playback.is_playing()), "the space stays with the field");
    window.press_key(NamedKey::Enter, Modifiers::NONE);
    settle(&mut window);
    assert!(window.by_test_id("replay-renderer-text-entry").is_none(), "Enter closes the field");
    let placed = texts();
    let [Annotation::Text { text, pos, .. }] = &placed[..] else { panic!("one text is placed: {placed:?}") };
    assert_eq!(text, "Push A");
    assert!((pos[0] - 300.0).abs() < 2.0 && (pos[1] - 300.0).abs() < 2.0, "where the click was: {pos:?}");
    assert_eq!(tool(session), Tool::Text, "the tool stays in hand");

    window.click_at(window_point(session, (500.0, 400.0)));
    settle(&mut window);
    window.type_text("Hold");
    window.press_key(NamedKey::Escape, Modifiers::NONE);
    settle(&mut window);
    assert!(window.by_test_id("replay-renderer-text-entry").is_none(), "Escape closes the field");
    assert_eq!(texts().len(), 1, "and places nothing");
    assert_eq!(tool(session), Tool::Text, "the tool is still in hand");
}

/// A picked text's popup offers its words and its size. Words typed there replace the old ones on
/// Enter, and the keys that erase them do not erase the text; the larger step makes the next text
/// as large.
#[test]
fn the_edit_popup_rewords_a_picked_text() {
    let (mut window, session) = open();
    let first = || session.collab.with_untracked(|link| link.annotation_at(0));
    session.collab.with_untracked(|link| {
        link.add_annotation(Annotation::Text {
            pos: [300.0, 400.0],
            text: "Hold".to_owned(),
            color: [255; 4],
            size: 14.0,
        });
    });
    settle(&mut window);
    window.click_at(window_point(session, (300.0, 400.0)));
    settle(&mut window);
    assert!(window.by_test_id("replay-renderer-shape-color").is_some(), "its ink is offered");

    click(&mut window, "replay-renderer-shape-words");
    window.press_key(NamedKey::End, Modifiers::NONE);
    for _ in 0..4 {
        window.press_key(NamedKey::Backspace, Modifiers::NONE);
    }
    window.type_text("Go");
    window.press_key(NamedKey::Enter, Modifiers::NONE);
    settle(&mut window);
    assert!(matches!(first(), Some(Annotation::Text { ref text, .. }) if text == "Go"), "reworded: {:?}", first());

    let larger = window.by_label(&t!("ui-renderer-annotations-larger_text")).expect("the size steps");
    window.click(larger).expect("the step has a box");
    settle(&mut window);
    assert!(matches!(first(), Some(Annotation::Text { size, .. }) if size == 16.0), "one step larger: {:?}", first());
    assert_eq!(
        session.annotator.with_untracked(|annotator| annotator.drawing().text_size()),
        16.0,
        "as the next text is"
    );
    assert_eq!(session.annotator.with_untracked(|annotator| annotator.undo_depth()), 2, "one step per change");
}

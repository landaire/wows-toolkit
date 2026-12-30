//! Tooltips that wait half a second, show one at a time per window and stand at the pointer, and
//! a surface that stands beside a pointer its caller follows.

use core::time::Duration;
use std::rc::Rc;

use zgui::component;
use zgui::css;
use zgui::geom::Css;
use zgui::geom::CssPx;
use zgui::geom::Device;
use zgui::geom::DevicePx;
use zgui::geom::Point;
use zgui::geom::Size;
use zgui::prelude::try_use_window;
use zgui::reactive::LocalStorage;
use zgui::reactive::RenderEffect;
use zgui::reactive::RwSignal;
use zgui::reactive::Signal;
use zgui::reactive::StoredValue;
use zgui::reactive::UnsyncCallback;
use zgui::reactive::on_cleanup_local;
use zgui::reactive::prelude::Get;
use zgui::reactive::prelude::GetValue;
use zgui::reactive::prelude::Set;
use zgui::reactive::prelude::SetValue;
use zgui::reactive::provide_local_context;
use zgui::reactive::use_local_context;
use zgui::view;
use zgui::view::A11yBinding;
use zgui::view::AnyView;
use zgui::view::AttrName;
use zgui::view::Attrs;
use zgui::view::Children;
use zgui::view::ChildrenFn;
use zgui::view::ClassName;
use zgui::view::Classes;
use zgui::view::EventCx;
use zgui::view::IntoView;
use zgui::view::NodeRef;
use zgui::view::OverlayLayer;
use zgui::view::PortalProps;
use zgui::view::events;
use zgui::view::install_stylesheet;
use zgui::vocab::FocusCause;
use zgui::vocab::Key;
use zgui::vocab::NamedKey;
use zgui::vocab::PointerEvent;
use zgui::vocab::Role;
use zgui_ui::overlay::ElevatedProps;
use zgui_ui::overlay::Handoff;
use zgui_ui::overlay::HoverIntent;
use zgui_ui::overlay::OverlayState;
use zgui_ui::overlay::OverlaySurfaceProps;
use zgui_ui::overlay::SurfaceElevation;
use zgui_ui::tooltip::TooltipDelays;
use zgui_ui::tooltip::TooltipStyle;
use zgui_ui_primitives::Binding;
use zgui_ui_primitives::PresenceProps;

/// What the tooltip rules are installed under.
const SHEET: &str = "landaire-ui-tooltip";

/// What zgui-ui installs the tooltip's own look under, so the two installs are one.
const ZUI_SHEET: &str = "zui-tooltip";

/// How long the pointer has to rest on a trigger before its tooltip appears.
pub const TOOLTIP_DELAY: Duration = Duration::from_millis(500);

/// How far a tooltip's corner stands from the pointer on each axis, in CSS pixels.
const POINTER_GAP: f32 = 1.0;

const CSS: &str = css!(
    ".lui-tooltip-trigger {
        display: inline-flex;
        align-items: center;
    }
    .zui-overlay-depth.lui-tooltip-layer {
        pointer-events: none;
    }
    .lui-tooltip-positioner {
        position: fixed;
        left: 0px;
        top: 0px;
    }"
);

/// Sets up a window's tooltips: [`TOOLTIP_DELAY`] before one opens, none before it closes, one
/// showing at a time, and the trigger rules installed before any application sheet, so a class an
/// application gives a trigger lays it out.
///
/// [`ThemeRoot`](crate::ThemeRoot) calls this, so every tooltip in a window shares it.
pub(crate) fn install_tooltips() {
    install_stylesheet(SHEET, CSS);
    TooltipDelays::new(TOOLTIP_DELAY, Duration::ZERO).provide();
    Handoff::new().provide();
}

/// Where a shown tooltip is placed against: the pointer, and the window it has to stay inside.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Spot {
    /// Where the pointer was when the tooltip appeared, in window CSS pixels.
    pointer: Point<CssPx, Css>,
    /// The window's size in CSS pixels.
    window: Size<CssPx, Css>,
}

/// Where the tooltip of one [`Tooltip`] goes.
#[derive(Clone, Copy)]
struct TooltipPlace {
    /// The trigger's element.
    area: NodeRef,
    /// Where the pointer is while it is over the trigger, in window CSS pixels.
    pointer: StoredValue<Option<Point<CssPx, Css>>, LocalStorage>,
    /// Whether a press on the trigger took the tooltip away. It stays away until the pointer
    /// leaves the trigger, as a native tooltip does.
    dismissed: StoredValue<bool, LocalStorage>,
    /// Where the showing tooltip is placed against.
    spot: RwSignal<Option<Spot>, LocalStorage>,
}

impl TooltipPlace {
    fn new() -> Self {
        Self {
            area: NodeRef::new(),
            pointer: StoredValue::new_local(None),
            dismissed: StoredValue::new_local(false),
            spot: RwSignal::new_local(None),
        }
    }

    /// Takes the spot from the pointer, or from below the trigger when the keyboard opened it.
    fn take_spot(self) {
        let Some(bounds) = self.area.window_bounds() else {
            return;
        };
        let Some(window) = self.area.window_root().and_then(|root| root.window_bounds()) else {
            return;
        };

        // Boxes are in device pixels and the pointer is in CSS pixels.
        let scale = self.area.scale();
        let pointer = self.pointer.get_value().unwrap_or_else(|| {
            Point::new(CssPx(bounds.origin.x.0 / scale), CssPx((bounds.origin.y.0 + bounds.size.height.0) / scale))
        });
        let window = Size::new(CssPx(window.size.width.0 / scale), CssPx(window.size.height.0 / scale));
        self.spot.set(Some(Spot { pointer, window }));
    }
}

/// One [`Tooltip`], as the tooltips nested inside its trigger reach it.
#[derive(Clone)]
struct TooltipLink {
    intent: HoverIntent,
    place: TooltipPlace,
    /// The tooltip whose trigger this one's trigger is inside.
    outer: Option<Rc<TooltipLink>>,
}

impl TooltipLink {
    fn current() -> Option<Self> {
        use_local_context::<Self>()
    }

    /// The pointer reached a trigger inside this one's: this one and those around it wait until it
    /// comes back.
    fn yield_to_inner(&self) {
        let mut link = Some(self);
        while let Some(current) = link {
            current.intent.close_now();
            link = current.outer.as_deref();
        }
    }

    /// The pointer came back from a trigger inside this one's, and waits for this one again. An
    /// outer tooltip already disposed, as when the pointer leaves a trigger that was removed, waits
    /// for nothing, and one a press took away waits for the pointer to leave.
    fn resume(&self) {
        let over = self.place.pointer.try_get_value().flatten().is_some();
        if over && self.place.dismissed.try_get_value() == Some(false) {
            self.intent.enter();
        }
    }
}

/// A label shown beside the pointer after it rests on a control.
///
/// Opens after [`TOOLTIP_DELAY`] and closes as soon as the pointer leaves, a button is pressed or
/// the wheel turns. After a press it does not open again until the pointer leaves the trigger. A
/// finger, which cannot rest on a control, never opens it. One shows at a time in a window. The
/// label stands one pixel right of and below the pointer, and on the other side of it on an axis
/// where the window's edge leaves no room. A tooltip whose trigger is inside another's takes over
/// from it while the pointer is on it.
#[component]
pub fn Tooltip(
    /// Whether it is showing, when the caller holds it.
    #[prop(into, optional)]
    open: Binding<bool>,
    /// Told whenever it appears or goes.
    #[prop(optional)]
    on_open_change: Option<UnsyncCallback<bool>>,
    /// A [`TooltipTrigger`] and a [`TooltipContent`].
    children: Children,
) -> impl IntoView {
    let delays = TooltipDelays::current();
    let open_after = delays.map_or(TOOLTIP_DELAY, TooltipDelays::open);
    let close_after = delays.map_or(Duration::ZERO, TooltipDelays::close);

    let outer = TooltipLink::current().map(Rc::new);
    let place = TooltipPlace::new();
    // Reached through the link only. Published as context, they would be what a menu or popover
    // trigger inside the trigger binds to, and its click would open this rather than its menu.
    let state = OverlayState::new(open, false, on_open_change).anchored_to(place.area);
    let intent = HoverIntent::new(state, open_after, close_after).in_handoff(Handoff::current());
    provide_local_context(TooltipLink { intent, place, outer });

    // Placed as it opens, whoever opened it, and before the surface is laid out.
    let open = state.open_signal();
    let placing = RenderEffect::new(move |_| {
        if open.get() {
            place.take_spot();
        }
    });
    on_cleanup_local(move || drop(placing));

    view! { {children.into_view_once()} }
}

/// Whether `event` comes from a pointer that can rest on a control. A finger also arrives on and
/// leaves the controls it touches, but it does not rest on them.
fn hovers(event: &PointerEvent) -> bool {
    event.kind.can_hover()
}

/// What a [`Tooltip`] is about. A wrapper around the control it names.
#[component]
pub fn TooltipTrigger(
    /// Classes merged after its own.
    #[prop(into, optional)]
    class: Classes,
    /// Anything else the caller forwarded.
    #[prop(attrs)]
    attrs: Attrs,
    /// What the tooltip is about.
    children: Children,
) -> impl IntoView {
    install_stylesheet(SHEET, CSS);
    let Some(link) = TooltipLink::current() else {
        return AnyView::new(
            view! { box(class = "lui-tooltip-trigger", {..attrs}, class = class) {{children.into_view_once()}} },
        );
    };
    let TooltipLink { intent, place, outer } = link;
    let state = intent.state();

    let own = Attrs::new()
        .attribute(AttrName::new("data-state"), move || Some(state.state_name().to_owned()))
        .a11y_from(A11yBinding::unspecified().described_by(state.content()));

    let entered = intent.clone();
    let entering = outer.clone();
    let on_enter = move |ev: &mut EventCx<'_, events::PointerEnter>| {
        if !hovers(ev) {
            return;
        }
        place.pointer.set_value(Some(ev.position));
        if let Some(outer) = &entering {
            outer.yield_to_inner();
        }
        if !place.dismissed.get_value() {
            entered.enter();
        }
    };
    // Followed until it opens: the label stands where the pointer was when it appeared.
    let on_move = move |ev: &mut EventCx<'_, events::PointerMove>| {
        if hovers(ev) && !state.is_open_untracked() {
            place.pointer.set_value(Some(ev.position));
        }
    };
    let departed = intent.clone();
    // Any pointer's leave counts: a finger and the mouse share one hover, so a finger can be what
    // takes the pointer off a trigger the mouse opened.
    let on_leave = move |_: &mut EventCx<'_, events::PointerLeave>| {
        place.pointer.set_value(None);
        place.dismissed.set_value(false);
        departed.leave();
        if let Some(outer) = &outer {
            outer.resume();
        }
    };
    // On the way down, so a control that keeps the press to itself still takes the label away. A
    // finger's press closes it too, but holds nothing back: no hover of that finger ends it.
    let pressed = intent.clone();
    let on_press = move |ev: &mut EventCx<'_, events::PointerDown>| {
        if hovers(ev) {
            place.dismissed.set_value(true);
        }
        pressed.close_now();
    };
    let scrolled = intent.clone();
    let on_wheel = move |_: &mut EventCx<'_, events::Wheel>| scrolled.close_now();
    // A keyboard user reached the control on purpose, so the label shows at once.
    let focused = intent.clone();
    let on_focus = move |ev: &mut EventCx<'_, events::FocusIn>| {
        if ev.cause == FocusCause::Keyboard {
            focused.open_now();
        }
    };
    let blurred = intent.clone();
    let on_blur = move |_: &mut EventCx<'_, events::FocusOut>| blurred.close_now();
    let on_key_down = move |ev: &mut EventCx<'_, events::KeyDown>| {
        // Only while it shows, so a dialog around it still closes on Escape.
        if ev.key == Key::Named(NamedKey::Escape) && intent.state().is_open_untracked() {
            ev.stop_propagation();
            intent.close_now();
        }
    };

    AnyView::new(view! {
        box(
            class = "lui-tooltip-trigger",
            node_ref = {place.area},
            on:pointer_enter = on_enter,
            on:pointer_move = on_move,
            on:pointer_leave = on_leave,
            on:pointer_down:capture = on_press,
            on:wheel:capture:passive = on_wheel,
            on:focus_in = on_focus,
            on:focus_out = on_blur,
            on:key_down = on_key_down,
            {..own},
            {..attrs},
            class = class
        ) {
            {children.into_view_once()}
        }
    })
}

/// What a [`Tooltip`] says. It takes no pointer, so the control under it stays hovered.
#[component]
pub fn TooltipContent(
    /// Classes merged after the tooltip's own.
    #[prop(into, optional)]
    class: Classes,
    /// Anything else the caller forwarded, which lands on the label.
    #[prop(attrs)]
    attrs: Attrs,
    /// What it says.
    children: ChildrenFn,
) -> impl IntoView {
    install_stylesheet(SHEET, CSS);
    install_stylesheet(ZUI_SHEET, TooltipStyle::CSS);
    let Some(TooltipLink { intent, place, .. }) = TooltipLink::current() else {
        return AnyView::new(());
    };
    let state = intent.state();
    let instant = intent.instant();
    let open = state.open_signal();

    // Read before it is published: a tooltip inside a dialog rises above the dialog.
    let at = SurfaceElevation::raise(OverlayLayer::Popover);
    at.publish();

    // Hidden until its size is known, so it is drawn where it belongs the first time.
    let positioner = NodeRef::new();
    let size = positioner.observe_border_size_while(move || open.get());
    let origin: Signal<Option<Point<CssPx, Css>>, LocalStorage> =
        Signal::derive_local(move || corner(place.spot.get()?, size.get()?, positioner.scale(), TipClearance::TIGHT));
    let left = move || origin.get().map(|corner| format!("{}px", corner.x.0));
    let top = move || origin.get().map(|corner| format!("{}px", corner.y.0));
    let visibility = move || origin.get().is_none().then(|| "hidden".to_owned());

    // Held rather than moved: the surface is built again every time it opens.
    let class = StoredValue::new_local(class);
    let attrs = StoredValue::new_local(attrs);
    let children = StoredValue::new_local(children);
    let own = move || {
        Attrs::new()
            .class_toggle(ClassName::new(TooltipStyle::CLASS), true)
            .class_toggle(ClassName::new("zui-tooltip"), true)
            .class_toggle(ClassName::new("lui-tooltip"), true)
            // Set on a tooltip taken down to show the next one, which then goes with no exit.
            .attribute(AttrName::new("data-instant"), move || instant.get().then(String::new))
    };

    AnyView::new(view! {
        Portal(layer = {at.layer()}) {
            Elevated(at = at, class = "lui-tooltip-layer") {
                Presence(present = open, surface = {state.content()}) {
                    box(
                        class = "lui-tooltip-positioner",
                        node_ref = positioner,
                        style:left = left,
                        style:top = top,
                        style:visibility = visibility
                    ) {
                        OverlaySurface(
                            state = state,
                            role = {Role::Tooltip},
                            {..own()},
                            {..attrs.get_value()},
                            class = {class.get_value()}
                        ) {
                            {children.get_value().view()}
                        }
                    }
                }
            }
        }
    })
}

/// A [`Tooltip`] that says `tip` about its children, for a control that shows only a symbol.
#[component]
pub fn Tipped(
    /// What the tooltip says.
    #[prop(into)]
    tip: Signal<String, LocalStorage>,
    /// Classes merged after the trigger's own, on the box that wraps the children.
    #[prop(into, optional)]
    class: Classes,
    /// What the tooltip is about.
    children: Children,
) -> impl IntoView {
    view! {
        Tooltip {
            TooltipTrigger(class = class) {{children.into_view_once()}}
            TooltipContent {{move || tip.get()}}
        }
    }
}

/// How far a [`PointerTip`] stands from its pointer, and how far it keeps inside the window, in CSS
/// pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TipClearance {
    pub gap: f32,
    pub margin: f32,
}

impl TipClearance {
    /// Just past the pointer, as a [`Tooltip`]'s label stands, and up to the window's edge.
    pub const TIGHT: Self = Self { gap: POINTER_GAP, margin: 0.0 };
}

impl Default for TipClearance {
    fn default() -> Self {
        Self::TIGHT
    }
}

/// A surface that stands beside a pointer its caller follows, placed as a [`Tooltip`]'s label is,
/// and moves with it. It shows while `pointer` holds a position and takes no pointer itself.
#[component]
pub fn PointerTip(
    /// Where the pointer is, in window CSS pixels. `None` hides it.
    #[prop(into)]
    pointer: Signal<Option<Point<CssPx, Css>>, LocalStorage>,
    /// How far it stands from the pointer and the window's edge. [`TipClearance::TIGHT`] when
    /// not given.
    #[prop(optional)]
    clearance: TipClearance,
    /// What stands beside the pointer.
    children: ChildrenFn,
) -> impl IntoView {
    install_stylesheet(SHEET, CSS);
    let at = SurfaceElevation::raise(OverlayLayer::Popover);
    at.publish();

    // Followed, so a resize under a still pointer places it again.
    let window = try_use_window().map(|window| window.size());
    // Hidden until its size is known, so it is drawn where it belongs the first time.
    let positioner = NodeRef::new();
    let size = positioner.observe_border_size_while(move || pointer.get().is_some());
    let origin: Signal<Option<Point<CssPx, Css>>, LocalStorage> = Signal::derive_local(move || {
        let spot = Spot { pointer: pointer.get()?, window: window?.get() };
        corner(spot, size.get()?, positioner.scale(), clearance)
    });
    let left = move || origin.get().map(|corner| format!("{}px", corner.x.0));
    let top = move || origin.get().map(|corner| format!("{}px", corner.y.0));
    let visibility = move || origin.get().is_none().then(|| "hidden".to_owned());
    // Held rather than moved: the portal builds its content from a function.
    let children = StoredValue::new_local(children);

    view! {
        Portal(layer = {at.layer()}) {
            Elevated(at = at, class = "lui-tooltip-layer") {
                box(
                    class = "lui-tooltip-positioner",
                    node_ref = positioner,
                    style:left = left,
                    style:top = top,
                    style:visibility = visibility
                ) {
                    {children.get_value().view()}
                }
            }
        }
    }
}

/// The corner, in CSS pixels, of a surface measured at `size` device pixels beside `spot`'s
/// pointer on a surface of `scale` device pixels to the CSS pixel. On whole device pixels, so its
/// edges and text are sharp. `None` while it has no size yet.
fn corner(spot: Spot, size: Size<DevicePx, Device>, scale: f32, clearance: TipClearance) -> Option<Point<CssPx, Css>> {
    if size.width.0 <= 0.0 && size.height.0 <= 0.0 {
        return None;
    }

    let size = Size::new(CssPx(size.width.0 / scale), CssPx(size.height.0 / scale));
    let corner = beside_pointer(spot.pointer, size, spot.window, clearance);

    Some(Point::new(CssPx((corner.x.0 * scale).round() / scale), CssPx((corner.y.0 * scale).round() / scale)))
}

/// The corner of a tooltip of `size` for the pointer at `pointer`: `clearance.gap` right of and
/// below it, or left of or above it on an axis where the window has no room, or against the
/// window's start where neither side has room. It keeps `clearance.margin` inside the window.
fn beside_pointer(
    pointer: Point<CssPx, Css>,
    size: Size<CssPx, Css>,
    window: Size<CssPx, Css>,
    clearance: TipClearance,
) -> Point<CssPx, Css> {
    Point::new(
        CssPx(beside(pointer.x.0, size.width.0, window.width.0, clearance)),
        CssPx(beside(pointer.y.0, size.height.0, window.height.0, clearance)),
    )
}

/// Where a span of `length` starts on one axis, beside a pointer at `at` in a window of `room`.
fn beside(at: f32, length: f32, room: f32, clearance: TipClearance) -> f32 {
    let TipClearance { gap, margin } = clearance;
    let after = at + gap;
    if after + length <= room - margin {
        return after;
    }

    let before = at - gap - length;
    if before >= margin { before } else { (room - margin - length).max(0.0) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn point(x: f32, y: f32) -> Point<CssPx, Css> {
        Point::new(CssPx(x), CssPx(y))
    }

    fn size(width: f32, height: f32) -> Size<CssPx, Css> {
        Size::new(CssPx(width), CssPx(height))
    }

    fn tight(pointer: Point<CssPx, Css>, tip: Size<CssPx, Css>, window: Size<CssPx, Css>) -> Point<CssPx, Css> {
        beside_pointer(pointer, tip, window, TipClearance::TIGHT)
    }

    #[test]
    fn a_tooltip_with_room_stands_right_of_and_below_the_pointer() {
        assert_eq!(tight(point(100.0, 50.0), size(80.0, 20.0), size(400.0, 300.0)), point(101.0, 51.0));
    }

    #[test]
    fn a_tooltip_crosses_the_pointer_on_each_axis_without_room() {
        let window = size(400.0, 300.0);

        assert_eq!(tight(point(380.0, 50.0), size(80.0, 20.0), window), point(299.0, 51.0));
        assert_eq!(tight(point(100.0, 290.0), size(80.0, 20.0), window), point(101.0, 269.0));
        assert_eq!(tight(point(380.0, 290.0), size(80.0, 20.0), window), point(299.0, 269.0));
    }

    #[test]
    fn a_tooltip_with_no_room_either_side_keeps_inside_the_window() {
        assert_eq!(tight(point(50.0, 10.0), size(90.0, 20.0), size(100.0, 300.0)), point(10.0, 11.0));
        assert_eq!(tight(point(50.0, 10.0), size(150.0, 20.0), size(100.0, 300.0)), point(0.0, 11.0));
    }

    /// A wider clearance stands the tip off the cursor glyph and keeps it off the window's edge.
    #[test]
    fn a_clearance_stands_the_tip_off_the_pointer_and_the_edge() {
        let clear = TipClearance { gap: 16.0, margin: 8.0 };
        let window = size(400.0, 300.0);

        assert_eq!(beside_pointer(point(100.0, 50.0), size(80.0, 20.0), window, clear), point(116.0, 66.0));
        // 316 + 80 runs past 392, so it stands left of the pointer instead.
        assert_eq!(beside_pointer(point(300.0, 50.0), size(80.0, 20.0), window, clear), point(204.0, 66.0));
    }

    #[test]
    fn a_zoomed_corner_is_measured_in_css_pixels_and_lands_on_a_device_pixel() {
        let window = size(400.0, 300.0);
        let measured = Size::new(DevicePx(120.0), DevicePx(30.0));
        let corner = |spot, measured| corner(spot, measured, 1.5, TipClearance::TIGHT);

        // 101 CSS pixels is 151.5 device pixels, taken to 152.
        let spot = Spot { pointer: point(100.0, 49.0), window };
        assert_eq!(corner(spot, measured), Some(point(152.0 / 1.5, 50.0)));
        // 80 CSS pixels wide does not fit right of a pointer 391 CSS pixels along.
        let edge = Spot { pointer: point(391.0, 49.0), window };
        assert_eq!(corner(edge, measured), Some(point(310.0, 50.0)));
        assert_eq!(corner(spot, Size::new(DevicePx(0.0), DevicePx(0.0))), None);
    }
}

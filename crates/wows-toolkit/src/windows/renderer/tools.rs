//! The drawing tools: pinned as a bar above the map, or kept in a popover on the transport.

use std::rc::Rc;

use landaire_ui::ColorPickerProps;
use landaire_ui::EscapeClears;
use landaire_ui::MarkedTextProps;
use landaire_ui::Rgb;
use landaire_ui::TooltipContentProps;
use landaire_ui::TooltipProps;
use landaire_ui::TooltipTriggerProps;
use wows_toolkit_icons::Glyph;
use wows_toolkit_replay_data::drawing_style::INKS;
use wows_toolkit_replay_data::drawing_style::Ink;
use wows_toolkit_replay_data::drawing_style::MAX_NIB;
use wows_toolkit_replay_data::drawing_style::MIN_NIB;
use wows_toolkit_replay_data::replay_render::annotate::Annotator;
use wows_toolkit_replay_data::replay_render::annotate::SPECIES;
use wows_toolkit_replay_data::replay_render::annotate::TOOLS;
use wows_toolkit_replay_data::replay_render::annotate::ToolButton;
use wows_toolkit_replay_data::replay_render::annotate::is_fillable;
use wows_toolkit_replay_data::replay_render::annotate::places_ship;
use wows_toolkit_replay_data::replay_render::annotate::same_tool;
use wows_toolkit_replay_data::replay_render::annotate::ship_tool;
use wows_toolkit_replay_data::ship_list::ShipChoice;
use wows_toolkit_replay_data::ship_list::ShipList;
use wows_toolkit_services::collab::CollabLink;
use wows_toolkit_viewmodel::text_filter::FilterQuery;
use wt_collab_client::drawing::TEXT_SIZE_STEP;
use wt_collab_client::geometry::ENEMY_COLOR;
use wt_collab_client::geometry::FRIENDLY_COLOR;
use wt_collab_client::protocol::MAX_TEXT_SIZE;
use wt_collab_client::protocol::MIN_TEXT_SIZE;
use wt_translations::t;
use zgui::component;
use zgui::css;
use zgui::reactive::LocalStorage;
use zgui::reactive::Memo;
use zgui::reactive::RenderEffect;
use zgui::reactive::RwSignal;
use zgui::reactive::Signal;
use zgui::reactive::StoredValue;
use zgui::reactive::on_cleanup_local;
use zgui::reactive::prelude::Get;
use zgui::reactive::prelude::GetUntracked;
use zgui::reactive::prelude::Set;
use zgui::reactive::prelude::UpdateValue;
use zgui::reactive::prelude::With;
use zgui::reactive::prelude::WithValue;
use zgui::view;
use zgui::view::AnyView;
use zgui::view::IntoView;
use zgui::view::install_stylesheet;
use zgui::vocab::Key;
use zgui::vocab::NamedKey;
use zgui_ui::ButtonProps;
use zgui_ui::ButtonSize;
use zgui_ui::ButtonVariant;
use zgui_ui::InputProps;
use zgui_ui::PopoverContentProps;
use zgui_ui::PopoverProps;
use zgui_ui::PopoverTriggerProps;
use zgui_ui::SeparatorProps;
use zgui_ui::ToggleProps;
use zgui_ui::ToggleSize;
use zgui_ui_primitives::Binding;

use crate::icons::AppIconProps;
use crate::services::Services;
use crate::text_marks::marks_within;
use crate::windows::renderer::session::RendererSession;

const SHEET: &str = "wt-renderer-tools";

const CSS: &str = css!(
    ".wt-renderer-tools { display: flex; flex-direction: column; gap: 8px; width: 250px; padding: 8px; }
    .wt-renderer-tools--bar {
        flex: none;
        gap: 4px;
        width: auto;
        padding: 4px 8px;
        background-color: var(--lui-color-surface);
        border-bottom: 1px solid var(--lui-color-border);
    }
    .wt-renderer-tools__head { display: flex; align-items: center; gap: 4px; }
    .wt-renderer-tools__strip { display: flex; flex-wrap: wrap; align-items: center; gap: 4px 6px; }
    .wt-renderer-tools__row { display: flex; flex-wrap: wrap; align-items: center; gap: 4px; }
    .wt-renderer-tools--bar .wt-renderer-tools__row { flex: 0 1 auto; min-width: 0; }
    .wt-renderer-tools__rule { flex: none; width: 1px; height: 20px; background-color: var(--lui-color-border); }
    .wt-renderer-tools__spacer { flex: 1; }
    .wt-renderer-tools__lock { display: flex; align-items: center; gap: 4px; font-size: 12px; color: var(--wt-color-warn); }
    .wt-renderer-tools__chooser { display: flex; flex-direction: column; gap: 4px; }
    .wt-renderer-tools--overlay {
        position: absolute;
        top: 4px;
        left: 8px;
        width: 300px;
        max-width: calc(100% - 16px);
        border-radius: var(--lui-radius);
        border: 1px solid var(--lui-color-border);
        background-color: var(--lui-color-surface);
    }
    .wt-renderer-tools--overlay .wt-renderer-tools__chooser-rule { display: none; }
    .wt-renderer-tools__matches { display: flex; flex-direction: column; max-height: 240px; overflow-y: auto; }
    .wt-renderer-tools__dim { flex: 1; font-size: 12px; color: var(--lui-color-text-dim); }
    .wt-renderer-tools__nib { width: 16px; font-size: 12px; }
    .wt-renderer-tools__ink { width: 18px; height: 18px; border-radius: 3px; cursor: pointer; }
    .wt-renderer-tools__ink[data-chosen] { border: 2px solid #ffffff; }
    .wt-renderer-tools[data-locked] .wt-renderer-tools__ink { opacity: 0.5; cursor: default; }
    .wt-renderer-tools__clear.wt-renderer-tools__clear { color: var(--lui-color-danger); }
    .wt-renderer-tools__toggle[data-locked] { color: var(--wt-color-warn); }"
);

/// The ship chooser's catalogue and search, held by the renderer so the bar and the popover share
/// them: the catalogue is read once rather than each time either shows a chooser, and what is
/// typed survives the tools moving between the two.
#[derive(Clone, Copy)]
pub(super) struct ChooserState {
    catalog: StoredValue<Option<Rc<ShipList>>, LocalStorage>,
    query: RwSignal<String, LocalStorage>,
    escape: EscapeClears,
}

impl ChooserState {
    /// Empties the search whenever another ship is picked out, or the picked one is renamed: what
    /// was typed was for the ship before.
    pub(super) fn new(session: RendererSession) -> Self {
        let query = RwSignal::new_local(String::new());
        let following = RenderEffect::new(move |before: Option<Option<(usize, Option<String>)>>| {
            let _ = session.collab_frame.get();
            let picked = session.collab.with(|link| {
                session.annotator.with(|annotator| Some((annotator.picked().single()?, annotator.picked_ship(link)?)))
            });
            if before.is_some_and(|before| before != picked) {
                query.set(String::new());
            }
            picked
        });
        on_cleanup_local(move || drop(following));

        Self { catalog: StoredValue::new_local(None), query, escape: EscapeClears::new(query) }
    }
}

/// Whether the drawing tools are pinned above the map, the stored replay setting. Pinned until
/// the settings say otherwise, as the tools always were before they could be put away.
pub(super) fn tools_pinned() -> Signal<bool, LocalStorage> {
    let settings = Services::current().settings;
    Signal::derive_local(move || settings.read(|settings| settings.replay.drawing_tools_pinned).unwrap_or(true))
}

/// Whether the session's host has locked what is drawn. The host's permissions change under the
/// session, so they are read again as it redraws.
fn annotations_locked(session: RendererSession) -> Signal<bool, LocalStorage> {
    Signal::derive_local(move || {
        let _ = session.collab_frame.get();
        session.collab.with(CollabLink::annotations_locked)
    })
}

/// How the tools are laid out.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Host {
    /// A column in the transport's popover.
    Popover,
    /// A wrapping row pinned above the map, in the egui toolbar's order.
    Bar,
}

/// The drawing tools pinned above the map. Offered alone as in a session: a reader draws on their
/// own replay whether or not anyone else sees it. While the session's host has locked what is
/// drawn the bar stays, refused, with a lock saying why.
#[component]
pub fn ToolsBar(session: RendererSession, chooser: ChooserState) -> impl IntoView {
    install_stylesheet(SHEET, CSS);
    let locked = annotations_locked(session);

    view! {
        ToolsBody(session = session, chooser = chooser, locked = locked, host = Host::Bar)
    }
}

/// The drawing tools, on the transport beside the gear, while they are not pinned. While the
/// session's host has locked what is drawn the button shows a lock, and opens on the tools refused
/// with the pin still offered.
#[component]
pub fn ToolsPopover(session: RendererSession, chooser: ChooserState) -> impl IntoView {
    install_stylesheet(SHEET, CSS);
    let locked = annotations_locked(session);
    let named = move || {
        let key = if locked.get() { "ui-renderer-annotations-locked" } else { "ui-renderer-annotations-title" };
        t!(key).into_owned()
    };
    let glyph = move || {
        let glyph = if locked.get() { Glyph::Lock } else { Glyph::NotebookPen };
        view! { AppIcon(glyph = glyph) }
    };

    view! {
        Tooltip {
            TooltipTrigger {
                Popover {
                    PopoverTrigger(
                        variant = ButtonVariant::Outline,
                        size = ButtonSize::IconXs,
                        class = "wt-renderer-tools__toggle",
                        attr:data-testid = "replay-renderer-tools-toggle",
                        attr:data-locked = move || locked.get().then(String::new),
                        a11y:label = named
                    ) {
                        {glyph}
                    }
                    // Escape in the ship search empties it before it closes the popover.
                    PopoverContent(dismiss_on_escape = chooser.escape.dismiss_on_escape(), attr:data-testid = "replay-renderer-tools") {
                        ToolsBody(session = session, chooser = chooser, locked = locked, host = Host::Popover)
                    }
                }
            }
            TooltipContent {{named}}
        }
    }
}

/// What either host holds, laid out for it.
#[component]
fn ToolsBody(
    session: RendererSession,
    chooser: ChooserState,
    locked: Signal<bool, LocalStorage>,
    host: Host,
) -> impl IntoView {
    let undo_refused = Signal::derive_local(move || locked.get() || !session.annotator.with(Annotator::can_undo));
    // A peer can draw or erase, so the count is read again as the session redraws.
    let nothing_drawn = Signal::derive_local(move || {
        let _ = session.collab_frame.get();
        session.annotator.with(|_| ());
        locked.get() || session.collab.with(CollabLink::annotation_count) == 0
    });
    let toggle = |button| AnyView::new(view! { ToolToggle(session = session, button = button, locked = locked) });
    let (select, drawing) = TOOLS.split_first().expect("the selector leads the tools");
    let select = toggle(select);
    let drawing: Vec<AnyView> = drawing.iter().map(toggle).collect();
    // The custom ink leads the swatches.
    let custom = AnyView::new(view! { CustomInk(session = session, locked = locked) });
    let inks: Vec<AnyView> = std::iter::once(custom)
        .chain(INKS.iter().map(|&ink| AnyView::new(view! { InkSwatch(session = session, ink = ink, locked = locked) })))
        .collect();
    // The bar keeps to one line where it can, so its actions are icons named by their tooltips.
    let worded = host == Host::Popover;
    let undo = view! {
        ActionButton(
            glyph = Glyph::RotateCcw,
            label_key = "ui-renderer-annotations-undo",
            test_id = "replay-renderer-annotations-undo",
            disabled = undo_refused,
            worded = worded,
            on_press = Rc::new(move || {
                session.annotate(|annotator, link| annotator.undo(link));
            })
        )
    };
    let clear = view! {
        ActionButton(
            glyph = Glyph::Trash,
            label_key = "ui-renderer-annotations-clear_all",
            test_id = "replay-renderer-annotations-clear",
            class = "wt-renderer-tools__clear",
            disabled = nothing_drawn,
            worded = worded,
            on_press = Rc::new(move || {
                session.annotate(|annotator, link| annotator.clear_all(link));
            })
        )
    };
    let data_locked = move || locked.get().then(String::new);

    match host {
        Host::Popover => {
            let ship_chooser = picked_ship_chooser(session, chooser, locked);
            AnyView::new(view! {
            column(class = "wt-renderer-tools", attr:data-locked = data_locked) {
                row(class = "wt-renderer-tools__head") {
                    text(class = "wt-renderer-tools__dim") {{t!("ui-renderer-annotations-title").into_owned()}}
                    PinToggle()
                }
                row(class = "wt-renderer-tools__row") {
                    {select}
                    {drawing}
                }
                {ship_chooser}
                Separator()
                SpeciesRow(session = session, friendly = true, locked = locked)
                SpeciesRow(session = session, friendly = false, locked = locked)
                Separator()
                row(class = "wt-renderer-tools__row") {
                    {undo}
                    {clear}
                }
                Separator()
                NibRow(session = session, locked = locked)
                row(class = "wt-renderer-tools__row") {
                    {inks}
                }
            }
            })
        }
        Host::Bar => {
            let lock = move || {
                locked.get().then(|| {
                    let named = t!("ui-renderer-annotations-locked").into_owned();
                    AnyView::new(view! {
                        row(class = "wt-renderer-tools__lock", attr:data-testid = "replay-renderer-tools-locked", a11y:label = named.clone()) {
                            AppIcon(glyph = Glyph::Lock)
                            text {{named}}
                        }
                    })
                })
            };
            AnyView::new(view! {
                column(
                    class = "wt-renderer-tools wt-renderer-tools--bar",
                    attr:data-testid = "replay-renderer-tools-bar",
                    attr:data-locked = data_locked
                ) {
                    row(class = "wt-renderer-tools__strip") {
                        {select}
                        box(class = "wt-renderer-tools__rule")
                        SpeciesRow(session = session, friendly = true, locked = locked)
                        SpeciesRow(session = session, friendly = false, locked = locked)
                        box(class = "wt-renderer-tools__rule")
                        row(class = "wt-renderer-tools__row") {
                            {drawing}
                        }
                        box(class = "wt-renderer-tools__rule")
                        row(class = "wt-renderer-tools__row") {
                            {inks}
                        }
                        box(class = "wt-renderer-tools__rule")
                        NibRow(session = session, locked = locked)
                        box(class = "wt-renderer-tools__rule")
                        row(class = "wt-renderer-tools__row") {
                            {undo}
                            {clear}
                        }
                        {lock}
                        box(class = "wt-renderer-tools__spacer")
                        PinToggle()
                    }
                }
            })
        }
    }
}

/// The chooser for a picked ship while the tools are pinned: over the top corner of the map, under
/// the bar, so the map keeps its size as a ship is picked and its matches come and go.
#[component]
pub fn PinnedShipChooser(session: RendererSession, chooser: ChooserState) -> impl IntoView {
    install_stylesheet(SHEET, CSS);
    let locked = annotations_locked(session);
    let ship_chooser = picked_ship_chooser(session, chooser, locked);

    move || {
        let shown = ship_chooser()?;
        Some(AnyView::new(view! {
            box(class = "wt-renderer-tools wt-renderer-tools--overlay") {
                {shown}
            }
        }))
    }
}

/// The ship chooser, while a placed ship is picked out. A peer's change can rename or remove the
/// picked ship, so it is read again as the session redraws; the memo keeps the chooser, and what
/// is typed in it, until the answer changes.
fn picked_ship_chooser(
    session: RendererSession,
    chooser: ChooserState,
    locked: Signal<bool, LocalStorage>,
) -> impl Fn() -> Option<AnyView> + Copy + 'static {
    let picked_ship = Memo::new(move |_| {
        let _ = session.collab_frame.get();
        session.collab.with(|link| session.annotator.with(|annotator| annotator.picked_ship(link)))
    });

    move || {
        let named = picked_ship.get()?;
        Some(AnyView::new(view! { ShipChooser(session = session, named = named, chooser = chooser, locked = locked) }))
    }
}

/// Pins the tools above the map, or puts them away to the transport's popover. The choice is the
/// stored replay setting.
#[component]
fn PinToggle() -> impl IntoView {
    let settings = Services::current().settings;
    let pinned = tools_pinned();
    let named = move || {
        let key = if pinned.get() { "ui-renderer-annotations-unpin" } else { "ui-renderer-annotations-pin" };
        t!(key).into_owned()
    };

    view! {
        Tooltip {
            TooltipTrigger {
                Toggle(
                    size = ToggleSize::Sm,
                    pressed = Binding::controlled(pinned, move |_: bool| {
                        settings.edit_replay(|replay| replay.drawing_tools_pinned = !replay.drawing_tools_pinned);
                    }),
                    a11y:label = named,
                    attr:data-testid = "replay-renderer-tools-pin"
                ) {
                    AppIcon(glyph = Glyph::Pin)
                }
            }
            TooltipContent {{named}}
        }
    }
}

/// One tool, chosen while it is the one in hand. Pressed again, a shape's button fills the shape
/// or empties it.
#[component]
fn ToolToggle(
    session: RendererSession,
    button: &'static ToolButton,
    locked: Signal<bool, LocalStorage>,
) -> impl IntoView {
    let make = button.tool;
    let on = Signal::derive_local(move || {
        session.annotator.with(|annotator| same_tool(annotator.drawing().tool(), &make()))
    });
    let named = match button.chord {
        Some(chord) => format!("{} ({chord})", t!(button.label_key)),
        None => t!(button.label_key).into_owned(),
    };
    let label = named.clone();
    let fillable = is_fillable(&make());
    let tip = move || {
        if fillable && on.get() {
            format!("{named} - {}", t!("ui-renderer-annotations-toggle_fill"))
        } else {
            named.clone()
        }
    };

    view! {
        Tooltip {
            TooltipTrigger {
                Toggle(
                    size = ToggleSize::Sm,
                    pressed = Binding::controlled(on, move |_: bool| {
                        session.annotate(|annotator, _| annotator.choose(make()));
                    }),
                    disabled = locked,
                    label = label.clone(),
                    attr:data-testid = button.id
                ) {
                    AppIcon(glyph = button.glyph)
                }
            }
            TooltipContent {{tip.clone()}}
        }
    }
}

/// A row of ships to place, for one side, tinted by it.
#[component]
fn SpeciesRow(session: RendererSession, friendly: bool, locked: Signal<bool, LocalStorage>) -> impl IntoView {
    let [red, green, blue] = if friendly { FRIENDLY_COLOR } else { ENEMY_COLOR };
    let tint = format!("#{red:02x}{green:02x}{blue:02x}");
    let side = if friendly { "friendly" } else { "enemy" };
    let ships: Vec<AnyView> = SPECIES
        .iter()
        .map(|(short, species)| {
            let on = Signal::derive_local(move || {
                session.annotator.with(|annotator| places_ship(annotator.drawing().tool(), species, friendly))
            });
            let tint = tint.clone();
            AnyView::new(view! {
                Toggle(
                    size = ToggleSize::Sm,
                    pressed = Binding::controlled(on, move |_: bool| session.take_up(ship_tool(species, friendly))),
                    disabled = locked,
                    attr:data-testid = format!("replay-renderer-place-{side}-{short}"),
                    style:color = move || Some(tint.clone())
                ) {
                    {*short}
                }
            })
        })
        .collect();

    view! {
        row(class = "wt-renderer-tools__row") {
            {ships}
        }
    }
}

/// How thick what is drawn is, or with the text tool in hand how tall the next text is, and the
/// two steps either way. The bracket keys move the same value.
#[component]
fn NibRow(session: RendererSession, locked: Signal<bool, LocalStorage>) -> impl IntoView {
    let writes_text = Memo::new(move |_| session.annotator.with(Annotator::writes_text));
    let row = move || {
        if writes_text.get() {
            AnyView::new(view! { TextSizeRow(session = session, locked = locked) })
        } else {
            AnyView::new(view! { StrokeRow(session = session, locked = locked) })
        }
    };

    view! {
        box {
            {row}
        }
    }
}

/// How thick what is drawn is.
#[component]
fn StrokeRow(session: RendererSession, locked: Signal<bool, LocalStorage>) -> impl IntoView {
    let nib = move || session.annotator.with(|annotator| annotator.drawing().width());
    let step = move |by: f32| {
        session.annotate(|annotator, _| annotator.step_nib(by));
    };
    let shown = move || format!("{:.0}", nib());

    view! {
        row(class = "wt-renderer-tools__row") {
            text(class = "wt-renderer-tools__dim") {{t!("ui-renderer-annotations-nib").into_owned()}}
            NibStep(
                label_key = "ui-renderer-annotations-thinner",
                test_id = "replay-renderer-nib-thinner",
                glyph = "-",
                disabled = Signal::derive_local(move || locked.get() || nib() <= MIN_NIB),
                on_press = Rc::new(move || step(-1.0))
            )
            text(class = "wt-renderer-tools__nib", attr:data-testid = "replay-renderer-nib", a11y:label = shown) {{shown}}
            NibStep(
                label_key = "ui-renderer-annotations-thicker",
                test_id = "replay-renderer-nib-thicker",
                glyph = "+",
                disabled = Signal::derive_local(move || locked.get() || nib() >= MAX_NIB),
                on_press = Rc::new(move || step(1.0))
            )
        }
    }
}

/// How tall the next text is.
#[component]
fn TextSizeRow(session: RendererSession, locked: Signal<bool, LocalStorage>) -> impl IntoView {
    let size = move || session.annotator.with(|annotator| annotator.drawing().text_size());
    let step = move |by: f32| {
        session.annotate(|annotator, _| annotator.step_text_size(by));
    };
    let shown = move || format!("{:.0}", size());

    view! {
        row(class = "wt-renderer-tools__row") {
            text(class = "wt-renderer-tools__dim") {{t!("ui-renderer-annotations-text_size").into_owned()}}
            NibStep(
                label_key = "ui-renderer-annotations-smaller_text",
                test_id = "replay-renderer-text-smaller",
                glyph = "-",
                disabled = Signal::derive_local(move || locked.get() || size() <= MIN_TEXT_SIZE),
                on_press = Rc::new(move || step(-TEXT_SIZE_STEP))
            )
            text(class = "wt-renderer-tools__nib", attr:data-testid = "replay-renderer-text-size", a11y:label = shown) {{shown}}
            NibStep(
                label_key = "ui-renderer-annotations-larger_text",
                test_id = "replay-renderer-text-larger",
                glyph = "+",
                disabled = Signal::derive_local(move || locked.get() || size() >= MAX_TEXT_SIZE),
                on_press = Rc::new(move || step(TEXT_SIZE_STEP))
            )
        }
    }
}

/// Undo or Clear All: worded in the popover, and on the bar an icon named by its tooltip.
#[component]
fn ActionButton(
    glyph: Glyph,
    label_key: &'static str,
    test_id: &'static str,
    #[prop(optional)] class: &'static str,
    disabled: Signal<bool, LocalStorage>,
    worded: bool,
    on_press: Rc<dyn Fn()>,
) -> impl IntoView {
    let named = t!(label_key).into_owned();
    if worded {
        return AnyView::new(view! {
            Button(
                variant = ButtonVariant::Ghost,
                size = ButtonSize::Sm,
                class = class,
                disabled = disabled,
                attr:data-testid = test_id,
                on:click = move |_| on_press()
            ) {
                AppIcon(glyph = glyph)
                text {{named}}
            }
        });
    }
    let label = named.clone();

    AnyView::new(view! {
        Tooltip {
            TooltipTrigger {
                Button(
                    variant = ButtonVariant::Ghost,
                    size = ButtonSize::IconSm,
                    class = class,
                    disabled = disabled,
                    attr:data-testid = test_id,
                    a11y:label = label.clone(),
                    on:click = move |_| on_press()
                ) {
                    AppIcon(glyph = glyph)
                }
            }
            TooltipContent {{named.clone()}}
        }
    })
}

/// One step of the nib, named by its tooltip.
#[component]
fn NibStep(
    label_key: &'static str,
    test_id: &'static str,
    glyph: &'static str,
    disabled: Signal<bool, LocalStorage>,
    on_press: Rc<dyn Fn()>,
) -> impl IntoView {
    let named = t!(label_key).into_owned();
    let label = named.clone();

    view! {
        Tooltip {
            TooltipTrigger {
                Button(
                    variant = ButtonVariant::Ghost,
                    size = ButtonSize::IconSm,
                    disabled = disabled,
                    attr:data-testid = test_id,
                    a11y:label = label.clone(),
                    on:click = move |_| on_press()
                ) {
                    {glyph}
                }
            }
            TooltipContent {{named.clone()}}
        }
    }
}

/// One ink a tool can draw with, outlined while it is the one in use.
#[component]
fn InkSwatch(session: RendererSession, ink: Ink, locked: Signal<bool, LocalStorage>) -> impl IntoView {
    let [red, green, blue, _] = ink.rgba;
    let chosen =
        move || session.annotator.with(|annotator| annotator.drawing().color() == ink.rgba).then(|| "true".to_owned());

    view! {
        box(
            class = "wt-renderer-tools__ink",
            attr:data-testid = format!("replay-renderer-ink-{}", ink.name),
            attr:data-chosen = chosen,
            a11y:label = t!(ink.label_key).into_owned(),
            a11y:disabled = move || locked.get(),
            style:background-color = format!("#{red:02x}{green:02x}{blue:02x}"),
            on:click = move |_| {
                if !locked.get_untracked() {
                    session.annotate(|annotator, _| annotator.set_ink(ink.rgba));
                }
            }
        )
    }
}

/// Any ink besides the swatches, showing the one in use. Opaque.
#[component]
fn CustomInk(session: RendererSession, locked: Signal<bool, LocalStorage>) -> impl IntoView {
    let ink = Signal::derive_local(move || {
        let [red, green, blue, _] = session.annotator.with(|annotator| annotator.drawing().color());
        Rgb::from_channels(red, green, blue)
    });
    // A picker left open as the host locks what is drawn is closed with the rest of the tools.
    let open = RwSignal::new_local(false);
    let closing = RenderEffect::new(move |_| {
        if locked.get() {
            open.set(false);
        }
    });
    on_cleanup_local(move || drop(closing));

    view! {
        ColorPicker(
            value = Binding::controlled(ink, move |chosen: Rgb| {
                if locked.get_untracked() {
                    return;
                }
                let ink = [chosen.red(), chosen.green(), chosen.blue(), u8::MAX];
                session.annotate(|annotator, _| annotator.set_ink(ink));
            }),
            open = open,
            label = t!("ui-renderer-annotations-custom_ink").into_owned(),
            state:disabled = move || locked.get(),
            a11y:disabled = move || locked.get(),
            attr:data-testid = "replay-renderer-ink-custom"
        )
    }
}

/// Where a placed ship is given an identity, shown only while one is picked out: a ship's ranges
/// are read from its own game data, so until one is chosen there is nothing to read.
#[component]
fn ShipChooser(
    session: RendererSession,
    named: Option<String>,
    chooser: ChooserState,
    locked: Signal<bool, LocalStorage>,
) -> impl IntoView {
    let ChooserState { catalog, query, escape } = chooser;
    // Built the first time something is typed, and again after that only while no build is loaded.
    let ships = move || -> Option<Rc<ShipList>> {
        if let Some(built) = catalog.with_value(Option::clone) {
            return Some(built);
        }
        let built = Rc::new(ShipList::from_game_data(&session.game_data()?)?);
        catalog.update_value(|held| *held = Some(Rc::clone(&built)));

        Some(built)
    };
    let choose = move |ship: &ShipChoice| {
        let Some(game_data) = session.game_data() else { return };
        let (species, param_index, display_name) = (ship.species, ship.param_index.clone(), ship.display_name.clone());
        session.annotate(|annotator, link| {
            annotator.name_picked_ship(link, &game_data, species, &param_index, display_name)
        });
        query.set(String::new());
    };
    let matches = move || {
        let typed = FilterQuery::new(&query.get());
        let Some(ships) = ships() else { return Vec::new() };
        ships
            .matching(&typed)
            .into_iter()
            .map(|ship| {
                let test_id = format!("replay-renderer-ship-{}", ship.param_index);
                let label = ship.label();
                let marks = marks_within(&typed, &label, &ship.display_name);
                AnyView::new(view! {
                    Button(
                        variant = ButtonVariant::Ghost,
                        size = ButtonSize::Sm,
                        disabled = locked,
                        a11y:label = label.clone(),
                        attr:data-testid = test_id,
                        on:click = move |_| choose(&ship)
                    ) {
                        MarkedText(text = label, ranges = marks)
                    }
                })
            })
            .collect::<Vec<_>>()
    };
    let named = named.unwrap_or_else(|| t!("ui-renderer-annotations-no_ship").into_owned());

    view! {
        column(class = "wt-renderer-tools__chooser", attr:data-testid = "replay-renderer-ship-chooser") {
            Separator(class = "wt-renderer-tools__chooser-rule")
            text(class = "wt-renderer-tools__dim", attr:data-testid = "replay-renderer-ship-named") {{named}}
            // Pinned, the search sits inside the renderer, whose keys play and draw: what is typed
            // is the search's own. Escape goes on, to put the pick down or close the popover.
            box(
                class = "wt-renderer-tools__search",
                on:key_down = |ev| {
                    if ev.key != Key::Named(NamedKey::Escape) {
                        ev.stop_propagation();
                    }
                }
            ) {
                Input(
                    value = query,
                    placeholder = t!("ui-renderer-annotations-ship_hint").into_owned(),
                    label = t!("ui-renderer-annotations-ship_hint").into_owned(),
                    disabled = locked,
                    node_ref = escape.node_ref(),
                    attr:data-testid = "replay-renderer-ship-search",
                    on:key_down = move |ev| {
                        escape.key_down(ev);
                    }
                )
            }
            box(class = "wt-renderer-tools__matches") {
                {matches}
            }
        }
    }
}

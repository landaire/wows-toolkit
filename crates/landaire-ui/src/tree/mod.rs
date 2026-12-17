//! A tree of fixed-height rows, of which only the visible ones exist.

mod flat;
mod keys;
mod model;
mod state;
mod style;

use std::collections::HashSet;
use std::rc::Rc;

use zgui::component;
use zgui::elements::Focus;
use zgui::geom::Css;
use zgui::geom::CssPx;
use zgui::geom::Device;
use zgui::geom::DevicePx;
use zgui::geom::Point;
use zgui::reactive::Callable;
use zgui::reactive::LocalStorage;
use zgui::reactive::Memo;
use zgui::reactive::RenderEffect;
use zgui::reactive::RwSignal;
use zgui::reactive::Signal;
use zgui::reactive::StoredValue;
use zgui::reactive::UnsyncCallback;
use zgui::reactive::on_cleanup_local;
use zgui::reactive::prelude::Get;
use zgui::reactive::prelude::GetUntracked;
use zgui::reactive::prelude::GetValue;
use zgui::reactive::prelude::Set;
use zgui::reactive::prelude::SetValue;
use zgui::reactive::prelude::Track;
use zgui::reactive::prelude::Update;
use zgui::reactive::prelude::With;
use zgui::reactive::prelude::WithUntracked;
use zgui::view;
use zgui::view::A11yBinding;
use zgui::view::AnyView;
use zgui::view::AttrName;
use zgui::view::Attrs;
use zgui::view::ClassName;
use zgui::view::Classes;
use zgui::view::CustomPropertyName;
use zgui::view::EventCx;
use zgui::view::ForProps;
use zgui::view::IntoView;
use zgui::view::NodeRef;
use zgui::view::ScrollBehavior;
use zgui::view::ScrollTarget;
use zgui::view::events;
use zgui::view::install_stylesheet;
use zgui::vocab::FocusCause;
use zgui::vocab::Key;
use zgui::vocab::Modifiers;
use zgui::vocab::PointerButton;
use zgui::vocab::Role;
use zgui::vocab::SemanticFlags;
use zgui_ui::ContextMenuContentProps;
use zgui_ui::ContextMenuPlace;
use zgui_ui::ContextMenuProps;
use zgui_ui::ContextMenuTriggerProps;
use zgui_ui::menu::Typeahead;
use zgui_ui::prelude::Binding;
use zgui_ui::virtualize::VirtualWindow;
use zgui_ui::virtualize::Virtualize;
use zgui_ui_icons::IconProps;
use zgui_ui_icons::IconSize;
use zgui_ui_icons::set::chevron::CHEVRON_RIGHT;

use crate::context_menu::MenuItems;
use crate::surface;
use crate::surface::IndentGuidesProps;
use crate::surface::IndentWidth;
use crate::surface::RowHeight;
use crate::surface::RowIndex;
use crate::surface::STRIPE_CLASS;
use crate::surface::TreeDepth;
use crate::tooltip::TooltipContentProps;
use crate::tooltip::TooltipProps;
use crate::tooltip::TooltipTriggerProps;
use crate::tree::flat::FlatRow;
use crate::tree::flat::FlatRows;
use crate::tree::flat::PinnedRow;
use crate::tree::keys::Command;
use crate::tree::state::KeptPlace;
use crate::tree::state::TreeState;

pub use crate::tree::flat::NodeKind;
pub use crate::tree::model::TreeModel;
pub use crate::tree::state::SelectionMode;

/// What a [`Tree`]'s row slot is handed to draw one node.
///
/// The slot draws what follows the indent and the disclosure chevron, which the tree draws.
pub struct TreeRow<K> {
    pub key: K,
    /// Where the row sits among the visible rows.
    pub index: RowIndex,
    pub depth: TreeDepth,
    pub kind: NodeKind,
    pub expanded: Signal<bool, LocalStorage>,
    pub selected: Signal<bool, LocalStorage>,
    /// Whether the keyboard cursor is on the row.
    pub focused: Signal<bool, LocalStorage>,
    /// The row's element, for placing a surface beside it.
    pub anchor: NodeRef,
}

/// Which rows of a [`Tree`] are lifted, as [`STRIPE_CLASS`] lifts them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TreeStripes {
    #[default]
    None,
    /// Every other visible row, starting with the first.
    Rows,
    /// The leaves among every other visible row, so branch rows keep the panel's ground and read
    /// as headings.
    Leaves,
}

/// What a leaf row puts where a branch row has its chevron.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum LeafLead {
    /// Space as wide as the chevron, so a leaf's content lines up with its sibling branches'.
    #[default]
    Space,
    /// Nothing: a leaf's content starts at its indent.
    Nothing,
}

/// What a plain click on a branch row does besides selecting it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BranchClick {
    /// Only selects. The chevron and the arrow keys expand and collapse.
    #[default]
    Select,
    /// Selects and expands or collapses the node, unless
    /// [`TreeModel::click_toggles`] declines for it.
    SelectAndToggle,
}

/// What opening a [`Tree`]'s context menu over a row does to the selection.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum MenuSelection {
    /// A row outside the selection becomes the selection and the cursor, so a menu that acts on
    /// the selection acts on what was clicked.
    #[default]
    Follow,
    /// The selection and the cursor stay where they are. The menu acts on the row it was opened
    /// over, for a selection that marks something the menu does not change.
    Keep,
}

/// Decides from a row's key whether the row has a menu, and gives what builds its items when it
/// does.
type BuildMenu<K> = Rc<dyn Fn(&K) -> Option<MenuItems>>;

/// The menu a secondary click on a row of a [`Tree`] opens, decided for the row's key. A key
/// that gives `None` has no menu: asking for one over its row opens nothing and leaves the
/// selection alone. The key is asked once per request, before the selection follows the row,
/// and the items are built when the menu shows them.
pub struct TreeMenu<K> {
    build: BuildMenu<K>,
    selection: MenuSelection,
}

impl<K> TreeMenu<K> {
    pub fn new(build: impl Fn(&K) -> Option<MenuItems> + 'static) -> Self {
        Self { build: Rc::new(build), selection: MenuSelection::Follow }
    }

    /// The menu, with `selection` deciding what opening it does to the selection.
    pub fn with_selection(self, selection: MenuSelection) -> Self {
        Self { selection, ..self }
    }
}

impl<K> Clone for TreeMenu<K> {
    fn clone(&self) -> Self {
        Self { build: Rc::clone(&self.build), selection: self.selection }
    }
}

/// Builds a row's tooltip for its key, or `None` when the row has none.
type BuildTooltip<K> = Rc<dyn Fn(&K) -> Option<AnyView>>;

/// The tooltip a row of a [`Tree`] shows, built for the row's key. It covers the whole row,
/// indent and chevron included. A key that builds `None` has no tooltip.
pub struct TreeTooltip<K> {
    build: BuildTooltip<K>,
}

impl<K> TreeTooltip<K> {
    pub fn new<V>(build: impl Fn(&K) -> Option<V> + 'static) -> Self
    where
        V: IntoView + 'static,
    {
        Self { build: Rc::new(move |key: &K| build(key).map(AnyView::new)) }
    }
}

impl<K> Clone for TreeTooltip<K> {
    fn clone(&self) -> Self {
        Self { build: Rc::clone(&self.build) }
    }
}

/// Asks the [`Tree`] it is given to bring a node into view, or to put its cursor there.
pub struct TreeHandle<K: 'static> {
    request: RwSignal<Option<K>, LocalStorage>,
    landing: RwSignal<Option<Landing<K>>, LocalStorage>,
}

/// A row the cursor is asked onto through a [`TreeHandle`].
#[derive(Clone)]
struct Landing<K> {
    key: K,
    focus: bool,
    /// Whether the list scrolls to show the row.
    reveal: bool,
}

impl<K: 'static> TreeHandle<K> {
    /// A handle on no tree yet, belonging to the current reactive scope.
    pub fn new() -> Self {
        Self { request: RwSignal::new_local(None), landing: RwSignal::new_local(None) }
    }

    /// Expands the ancestors of `key` and scrolls its row into view.
    pub fn scroll_to_key(&self, key: K) {
        self.request.set(Some(key));
    }

    /// Makes the row of `key` the selection and the cursor, and scrolls it into view. A key no
    /// visible row shows yet waits for the rows to change, until another key is asked for.
    pub fn select_key(&self, key: K) {
        self.landing.set(Some(Landing { key, focus: false, reveal: true }));
    }

    /// As [`Self::select_key`], leaving the list scrolled where the reader left it.
    pub fn mark_key(&self, key: K) {
        self.landing.set(Some(Landing { key, focus: false, reveal: false }));
    }

    /// As [`Self::select_key`], and gives the tree the keyboard focus.
    pub fn focus_key(&self, key: K) {
        self.landing.set(Some(Landing { key, focus: true, reveal: true }));
    }
}

impl<K: 'static> Default for TreeHandle<K> {
    fn default() -> Self {
        Self::new()
    }
}

impl<K: 'static> Clone for TreeHandle<K> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<K: 'static> Copy for TreeHandle<K> {}

/// What a [`Tree`] leaves for the next tree given the same memory: the keyboard cursor, the shift
/// anchor and the scroll offset. An application that builds the tree again over the same nodes,
/// as when it shows something else for a while, keeps one outside the tree so the new tree is
/// where the reader left the old one.
pub struct TreeMemory<K: 'static> {
    cursor: RwSignal<Option<K>, LocalStorage>,
    anchor: RwSignal<Option<K>, LocalStorage>,
    /// The offset the last tree was scrolled to, once it was laid out.
    offset: StoredValue<Option<Point<DevicePx, Device>>, LocalStorage>,
}

impl<K: 'static> TreeMemory<K> {
    /// Memory of no tree yet, belonging to the current reactive scope.
    pub fn new() -> Self {
        Self {
            cursor: RwSignal::new_local(None),
            anchor: RwSignal::new_local(None),
            offset: StoredValue::new_local(None),
        }
    }
}

impl<K: 'static> Default for TreeMemory<K> {
    fn default() -> Self {
        Self::new()
    }
}

impl<K: 'static> Clone for TreeMemory<K> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<K: 'static> Copy for TreeMemory<K> {}

/// A tree of fixed-height rows over an application's [`TreeModel`]. Only the rows in view are
/// built, so a tree of any size costs about as much as its scrollport.
///
/// The tree draws each row's indent guides and disclosure chevron; `row` draws the rest.
/// `expanded` and `selection` are the application's when bound, and the tree's own otherwise.
/// A row is keyed by its position and its node, so a `row` slot that shows changing data reads
/// it from a signal.
///
/// # Keyboard
///
/// The tree is one tab stop. Inside it:
///
/// | Key | What it does |
/// |---|---|
/// | Up, Down, Page Up, Page Down, Home, End | move the cursor and select its row |
/// | Shift with those | select the run from the anchor to the cursor |
/// | Primary modifier with those | move the cursor only |
/// | Right | expand the node, or step to its first child |
/// | Left | collapse the node, or step to its parent |
/// | Space | select the cursor's row; with the primary modifier, toggle it |
/// | Primary modifier and A | select every visible row |
/// | Enter | activate the cursor's row |
/// | Menu, Shift and F10 | open the row's context menu |
/// | Printable characters | move to the next row whose [`TreeModel::text`] begins with them |
#[allow(clippy::too_many_arguments, reason = "each prop is a named field of the props builder")]
#[component]
pub fn Tree<M, V, F>(
    /// The nodes. A signal, not `into`, so the model's type is inferred from it.
    model: Signal<M, LocalStorage>,
    /// Draws one row's content.
    row: F,
    #[prop(into, default = Signal::stored_local(RowHeight(22.0)))] row_height: Signal<RowHeight, LocalStorage>,
    #[prop(default = IndentWidth(16.0))] indent: IndentWidth,
    /// The keys of the expanded nodes.
    #[prop(into, optional)]
    expanded: Binding<HashSet<M::Key>>,
    /// The keys of the selected nodes.
    #[prop(into, optional)]
    selection: Binding<HashSet<M::Key>>,
    #[prop(optional)] selection_mode: SelectionMode,
    #[prop(optional)] branch_click: BranchClick,
    #[prop(optional)] stripes: TreeStripes,
    #[prop(optional)] leaf_lead: LeafLead,
    /// Whether each level of indent draws a guide.
    #[prop(default = true)]
    guides: bool,
    /// Whether an expanded branch stays at the top of the scrollport, below the branches that
    /// hold it, while its descendants scroll past it.
    #[prop(optional)]
    sticky_branches: bool,
    /// Told the key of a row that is double-clicked, or the cursor's when Enter is pressed.
    #[prop(optional)]
    on_activate: Option<UnsyncCallback<M::Key>>,
    #[prop(optional)] context_menu: Option<TreeMenu<M::Key>>,
    #[prop(optional)] tooltip: Option<TreeTooltip<M::Key>>,
    #[prop(optional)] handle: Option<TreeHandle<M::Key>>,
    /// Where the cursor, the anchor and the scroll offset are kept, so a tree built again over
    /// the same nodes keeps them. The tree's own otherwise.
    #[prop(optional)]
    memory: Option<TreeMemory<M::Key>>,
    /// What the tree is called, for a screen reader.
    #[prop(into, optional)]
    label: Option<String>,
    #[prop(into, optional)] class: Classes,
    #[prop(attrs)] attrs: Attrs,
) -> impl IntoView
where
    M: TreeModel,
    V: IntoView + 'static,
    F: Fn(TreeRow<M::Key>) -> V + 'static,
{
    install_stylesheet(surface::SHEET, surface::CSS);
    install_stylesheet(style::SHEET, style::CSS);

    let kept = memory.map(|memory| KeptPlace { cursor: memory.cursor, anchor: memory.anchor });
    let state = TreeState::new(model, expanded, selection, selection_mode, kept);
    let port = NodeRef::new();
    let following = follow_model(state);
    // The key of a row the handle asked to bring into view, until the port is laid out.
    let viewing = RwSignal::new_local(None);
    let revealing = handle.map(|handle| follow_handle(state, handle, viewing));
    let landing = handle.map(|handle| follow_landing(state, handle, port, viewing));
    let showing = handle.map(|_| follow_view(state, viewing, port, row_height, sticky_branches));
    let remembering = memory.map(|memory| follow_scroll(memory, port));
    on_cleanup_local(move || {
        drop(following);
        drop(revealing);
        drop(landing);
        drop(showing);
        drop(remembering);
    });

    let menu_shown: RwSignal<Option<MenuItems>, LocalStorage> = RwSignal::new_local(None);
    let parts = Rc::new(RowParts {
        state,
        slot: Rc::new(row),
        indent,
        guides,
        stripes,
        leaf_lead,
        branch_click,
        on_activate,
        menu: context_menu.clone().map(|menu| TreeMenuState { menu, request: RwSignal::new_local(None) }),
        tooltip,
        cursor_row: RwSignal::new_local(None),
    });
    let body = Body { parts, port, row_height, sticky: sticky_branches, menu_shown, label, class, attrs };

    if context_menu.is_none() {
        return AnyView::new(body.into_view());
    }

    AnyView::new(view! {
        ContextMenu {
            ContextMenuTrigger(class = "lui-tree-area") {
                {body.into_view()}
            }
            ContextMenuContent {
                {move || menu_shown.get().map(|items| items.build())}
            }
        }
    })
}

/// What every row of one tree shares.
struct RowParts<M: TreeModel, F> {
    state: TreeState<M>,
    slot: Rc<F>,
    indent: IndentWidth,
    guides: bool,
    stripes: TreeStripes,
    leaf_lead: LeafLead,
    branch_click: BranchClick,
    on_activate: Option<UnsyncCallback<M::Key>>,
    /// `None` when the tree has no context menu.
    menu: Option<TreeMenuState<M::Key>>,
    /// The element of the row the cursor is on, while it is built.
    cursor_row: RwSignal<Option<NodeRef>, LocalStorage>,
    tooltip: Option<TreeTooltip<M::Key>>,
}

/// A tree's context menu, with the items a secondary press on a row asked it for.
struct TreeMenuState<K: 'static> {
    menu: TreeMenu<K>,
    /// The items of the row a secondary press landed on, taken by the scroll container as the
    /// press passes it.
    request: RwSignal<Option<MenuItems>, LocalStorage>,
}

impl<K: 'static> Clone for TreeMenuState<K> {
    fn clone(&self) -> Self {
        Self { menu: self.menu.clone(), request: self.request }
    }
}

/// One visible row as the keyed list of built rows knows it.
#[derive(Clone, PartialEq, Eq, Hash)]
struct RowSpec<K> {
    index: RowIndex,
    row: FlatRow<K>,
}

/// One row of the pane: a built row, or the space of a row drawn pinned instead.
#[derive(Clone, PartialEq, Eq, Hash)]
enum PaneRow<K> {
    Row(RowSpec<K>),
    Space(RowIndex),
}

/// The branches pinned at one scroll offset.
#[derive(Clone, PartialEq)]
struct Pins {
    offset: CssPx,
    rows: Vec<PinnedRow>,
}

/// The scroll container and the rows in it.
struct Body<M: TreeModel, F> {
    parts: Rc<RowParts<M, F>>,
    port: NodeRef,
    row_height: Signal<RowHeight, LocalStorage>,
    sticky: bool,
    /// The items of the menu last asked for.
    menu_shown: RwSignal<Option<MenuItems>, LocalStorage>,
    label: Option<String>,
    class: Classes,
    attrs: Attrs,
}

impl<M, V, F> Body<M, F>
where
    M: TreeModel,
    V: IntoView + 'static,
    F: Fn(TreeRow<M::Key>) -> V + 'static,
{
    /// Built inside the context menu's trigger, when there is one, so the keyboard can open it.
    fn into_view(self) -> impl IntoView {
        let Self { parts, port, row_height, sticky, menu_shown, label, class, attrs } = self;
        let state = parts.state;
        let cursor_row = parts.cursor_row;
        let menu_request = parts.menu.as_ref().map(|menu| menu.request);

        let count = Signal::derive_local(move || state.rows.with(FlatRows::len));
        let seen = Virtualize::new(port, count, Signal::derive_local(move || row_height.get().0), 4);
        let window = Signal::derive_local(move || seen.window());

        let pins = sticky.then(|| follow_pins(state, port, row_height));
        let holding = pins.map(|pins| hold_collapsed_pins(state, port, row_height, pins));
        on_cleanup_local(move || drop(holding));
        let held = Memo::new(move |_| {
            pins.and_then(|pins| pins.try_with(|pins| pins.rows.iter().map(|pin| pin.index).collect()))
                .unwrap_or_default()
        });
        let pinned_layer = pins.map(|pins| pinned_layer(state, pins, held, Rc::clone(&parts)));

        let keyboard = Keyboard {
            state,
            port,
            row_height,
            on_activate: parts.on_activate,
            place: ContextMenuPlace::current(),
            menu_shown,
            menu: parts.menu.as_ref().map(|menu| menu.menu.clone()),
            cursor_row,
            typed: Typeahead::new(),
            sticky,
        };
        let on_key_down = move |ev: &mut EventCx<'_, events::KeyDown>| {
            if keyboard.key(&ev.key, ev.modifiers, ev.repeat) {
                // Claimed, so an arrow does not also scroll whatever the tree is in.
                ev.prevent_default();
                ev.stop_propagation();
            }
        };

        // Not for a pointer: the press that focused the tree is about to move the cursor itself,
        // and scrolling first would move the row out from under it.
        let on_focus_in = move |ev: &mut EventCx<'_, events::FocusIn>| {
            let entered = state.enter();
            if ev.cause == FocusCause::Keyboard
                && let Some(index) = entered
            {
                bring_into_view(port, state, row_height.get_untracked(), index, sticky);
            }
        };

        // A secondary press that reached here without a request is on a row with no menu or on the
        // empty space below the rows, which has none.
        let claim_menu = move || {
            let Some(request) = menu_request else {
                return true;
            };
            let Some(items) = request.try_update(Option::take).flatten() else {
                return false;
            };
            menu_shown.set(Some(items));

            true
        };
        let on_pointer_down = move |ev: &mut EventCx<'_, events::PointerDown>| {
            if ev.button == Some(PointerButton::Secondary) && !claim_menu() {
                ev.stop_propagation();
            }
        };
        let on_context_menu = move |ev: &mut EventCx<'_, events::ContextMenu>| {
            if !claim_menu() {
                ev.stop_propagation();
            }
        };

        let multiple = state.mode == SelectionMode::Multiple;
        let mut semantics = A11yBinding::new(Role::Tree).step(move |a11y| {
            let a11y = a11y.flag(SemanticFlags::MULTISELECTABLE, multiple);
            match cursor_row.get().and_then(|row| row.get()) {
                Some(node) => a11y.active_descendant(zgui::vocab::NodeId(node.as_u64())),
                None => a11y,
            }
        });
        if let Some(label) = label {
            semantics = semantics.label(label);
        }
        let own = Attrs::new()
            .custom_property(CustomPropertyName::new("lui-tree-row"), move || {
                row_height.try_get().map(|height| format!("{}px", height.0))
            })
            .a11y_from(semantics);

        view! {
            scroll(
                node_ref = port,
                class = "lui-tree",
                tabindex = Focus::Sequential,
                on:key_down = on_key_down,
                on:pointer_down = on_pointer_down,
                on:focus_in = on_focus_in,
                on:context_menu = on_context_menu,
                {..own},
                {..attrs},
                class = class
            ) {
                {pinned_layer}
                box(
                    class = "lui-tree__pane",
                    style:padding-top = move || window.try_get().map(|seen| format!("{}px", seen.lead)),
                    style:padding-bottom = move || window.try_get().map(|seen| format!("{}px", seen.trail))
                ) {
                    for item in move || visible_rows(state, window.get(), &held.get()), key = |item: &PaneRow<M::Key>| item.clone() {
                        {pane_row(item, Rc::clone(&parts))}
                    }
                }
            }
        }
    }
}

/// The rows of `window` that exist among the visible rows. A row in `held` is drawn pinned, so
/// the pane keeps only its space.
fn visible_rows<M: TreeModel>(state: TreeState<M>, window: VirtualWindow, held: &[RowIndex]) -> Vec<PaneRow<M::Key>> {
    state.rows.with(|rows| {
        let end = window.end().min(rows.len());

        (window.first.min(end)..end)
            .filter_map(|index| {
                let index = RowIndex(index);
                if held.contains(&index) {
                    return Some(PaneRow::Space(index));
                }
                rows.get(index).map(|row| PaneRow::Row(RowSpec { index, row: row.clone() }))
            })
            .collect()
    })
}

fn pane_row<M, V, F>(item: PaneRow<M::Key>, parts: Rc<RowParts<M, F>>) -> AnyView
where
    M: TreeModel,
    V: IntoView + 'static,
    F: Fn(TreeRow<M::Key>) -> V + 'static,
{
    match item {
        PaneRow::Row(spec) => tree_row(spec, parts),
        PaneRow::Space(_) => AnyView::new(view! { box(class = "lui-tree__space", a11y:hidden = true) }),
    }
}

/// Follows which branches are pinned as `port` scrolls and its rows change.
fn follow_pins<M: TreeModel>(
    state: TreeState<M>,
    port: NodeRef,
    row_height: Signal<RowHeight, LocalStorage>,
) -> Memo<Pins> {
    let scroll = port.observe_scroll();
    let branches = Memo::new(move |_| state.rows.try_with(FlatRows::open_branches).unwrap_or_default());

    Memo::new(move |_| {
        // Gone as the tree is torn down, which then pins nothing.
        let (Some(position), Some(height)) = (scroll.try_get(), row_height.try_get()) else {
            return Pins { offset: CssPx(0.0), rows: Vec::new() };
        };
        let scale = port.scale();
        let offset = CssPx(position.offset.y.0 / scale);
        let room = pin_room(position.scrollport.height.0 / scale, height);
        let rows = branches.try_with(|branches| branches.pinned(offset, height, room)).unwrap_or_default();

        Pins { offset, rows }
    })
}

/// How many rows may be pinned in a scrollport `port_height` CSS pixels tall: all but one of the
/// rows it shows whole, so one row of content stays in view.
fn pin_room(port_height: f32, height: RowHeight) -> usize {
    if height.0 <= 0.0 {
        return 0;
    }

    ((port_height / height.0).floor() as usize).saturating_sub(1)
}

/// Builds the pinned branch rows, which lie over the pane at the top of the scrollport.
fn pinned_layer<M, V, F>(
    state: TreeState<M>,
    pins: Memo<Pins>,
    held: Memo<Vec<RowIndex>>,
    parts: Rc<RowParts<M, F>>,
) -> AnyView
where
    M: TreeModel,
    V: IntoView + 'static,
    F: Fn(TreeRow<M::Key>) -> V + 'static,
{
    AnyView::new(view! {
        box(class = "lui-tree__pins") {
            for spec in move || pinned_specs(state, &held.get()), key = |spec: &RowSpec<M::Key>| spec.clone() {
                {pinned_row(spec, pins, Rc::clone(&parts))}
            }
        }
    })
}

/// The rows at `held`, outermost first.
fn pinned_specs<M: TreeModel>(state: TreeState<M>, held: &[RowIndex]) -> Vec<RowSpec<M::Key>> {
    state.rows.with(|rows| {
        held.iter().filter_map(|&index| rows.get(index).map(|row| RowSpec { index, row: row.clone() })).collect()
    })
}

/// Builds one pinned branch row.
fn pinned_row<M, V, F>(spec: RowSpec<M::Key>, pins: Memo<Pins>, parts: Rc<RowParts<M, F>>) -> AnyView
where
    M: TreeModel,
    V: IntoView + 'static,
    F: Fn(TreeRow<M::Key>) -> V + 'static,
{
    let index = spec.index;
    let top = move || {
        pins.try_with(|pins| pins.rows.iter().find(|pin| pin.index == index).map(|pin| format!("{}px", pin.top.0)))
            .flatten()
    };
    // An outer row lies over the inner rows pushed up under it.
    let layer = move || {
        pins.try_with(|pins| {
            let at = pins.rows.iter().position(|pin| pin.index == index)?;
            Some((pins.rows.len() - at).to_string())
        })
        .flatten()
    };
    let own = Attrs::new().attribute(AttrName::new("data-last"), move || {
        pins.try_with(|pins| pins.rows.last().is_some_and(|pin| pin.index == index).to_string())
    });

    let row = tree_row(spec, parts);
    AnyView::new(view! {
        box(class = "lui-tree__pinned", style:top = top, style:z-index = layer, {..own}) {{row}}
    })
}

/// Scrolls a pinned branch that is collapsed to where it was pinned, so the rows that took its
/// descendants' place do not move it out of view.
fn hold_collapsed_pins<M: TreeModel>(
    state: TreeState<M>,
    port: NodeRef,
    row_height: Signal<RowHeight, LocalStorage>,
    pins: Memo<Pins>,
) -> RenderEffect<Vec<PinnedKey<M::Key>>> {
    RenderEffect::new(move |previous: Option<Vec<PinnedKey<M::Key>>>| {
        let Some(pins) = pins.try_get() else {
            return Vec::new();
        };
        let height = row_height.get_untracked();

        // A branch is collapsed when it leaves the expanded set. Its descendants leaving the rows
        // while it stays expanded is a change of the model, which keeps the offset.
        let collapsed = previous.into_iter().flatten().find_map(|pinned| {
            if state.expanded.contains_untracked(&pinned.key) {
                return None;
            }
            let index = state.rows.with_untracked(|rows| rows.position(&pinned.key))?;
            Some((index, pinned.from_port_top))
        });
        if let Some((index, from_port_top)) = collapsed {
            let target = (index.0 as f32 * height.0 - from_port_top) * port.scale();
            let position = port.scroll_position();
            port.scroll_to(
                ScrollTarget::Offset(Point::new(position.offset.x, DevicePx(target.max(0.0)))),
                ScrollBehavior::Instant,
            );
        }

        state.rows.with_untracked(|rows| {
            pins.rows
                .iter()
                .filter_map(|pin| {
                    let key = rows.get(pin.index)?.key.clone();
                    Some(PinnedKey { key, from_port_top: pin.top.0 - pins.offset.0 })
                })
                .collect()
        })
    })
}

/// A pinned branch as [`hold_collapsed_pins`] remembers it.
struct PinnedKey<K> {
    key: K,
    /// How far the pinned row was below the top of the scrollport, in CSS pixels.
    from_port_top: f32,
}

/// What the tree's keyboard handler holds.
struct Keyboard<M: TreeModel> {
    state: TreeState<M>,
    port: NodeRef,
    row_height: Signal<RowHeight, LocalStorage>,
    on_activate: Option<UnsyncCallback<M::Key>>,
    place: Option<ContextMenuPlace>,
    menu_shown: RwSignal<Option<MenuItems>, LocalStorage>,
    menu: Option<TreeMenu<M::Key>>,
    cursor_row: RwSignal<Option<NodeRef>, LocalStorage>,
    typed: Typeahead,
    /// Whether the tree pins branches, which then cover the top of the scrollport.
    sticky: bool,
}

impl<M: TreeModel> Keyboard<M> {
    /// Carries out what `key` asks, and says whether it asked for anything. A held Enter opens its
    /// row once rather than at the key-repeat rate.
    fn key(&self, key: &Key, modifiers: Modifiers, repeat: bool) -> bool {
        let state = self.state;
        let Some(command) = keys::command(key, modifiers) else {
            return self.type_ahead(key, modifiers);
        };

        let landed = match command {
            Command::Move(travel) => state.travel(travel, modifiers, self.page()),
            Command::Open => state.open(),
            Command::Close => state.close(),
            Command::Activate if repeat => None,
            Command::Activate => {
                if let (Some(activate), Some(index)) = (self.on_activate, state.cursor_index())
                    && let Some(key) = state.key_at(index)
                {
                    activate.run(key);
                }
                None
            }
            Command::Select => {
                let index = state.cursor_index().unwrap_or(RowIndex(0));
                let key = state.key_at(index);
                match key {
                    Some(key) if modifiers.primary() => state.toggle_selected(key),
                    Some(key) => state.select_only(key),
                    None => {}
                }
                None
            }
            Command::SelectAll => {
                if state.mode == SelectionMode::Single {
                    return false;
                }
                state.select_all();
                None
            }
            Command::OpenMenu => return self.open_menu(),
        };

        if let Some(index) = landed {
            self.bring_into_view(index);
        }

        true
    }

    fn type_ahead(&self, key: &Key, modifiers: Modifiers) -> bool {
        if modifiers.primary() || modifiers.alt() {
            return false;
        }
        let Some(text) = key.inserted_text().filter(|text| !text.trim().is_empty()) else {
            return false;
        };

        let typed = self.typed.push(text);
        // A longer prefix may still describe the row it found with a shorter one.
        let search = self.typed.search();
        let from_cursor = typed.chars().count() > 1 && !self.typed.is_cycling();
        let Some(index) = self.state.find(&search, from_cursor) else {
            return false;
        };
        self.state.land(index, Modifiers::NONE);
        self.bring_into_view(index);

        true
    }

    fn open_menu(&self) -> bool {
        let state = self.state;
        let (Some(place), Some(menu)) = (self.place, self.menu.as_ref()) else {
            return false;
        };
        let Some(key) = state.cursor_index().and_then(|index| state.key_at(index)) else {
            return false;
        };
        let Some(row) = self.cursor_row.get_untracked() else {
            return false;
        };
        let Some(bounds) = row.window_bounds() else {
            return false;
        };
        let Some(items) = (menu.build)(&key) else {
            return false;
        };

        if menu.selection == MenuSelection::Follow && !state.selection.contains_untracked(&key) {
            state.select_only(key.clone());
        }
        self.menu_shown.set(Some(items));

        // Below the row, so the menu does not cover the row it acts on.
        let scale = row.scale();
        let at: Point<CssPx, Css> =
            Point::new(CssPx(bounds.origin.x.0 / scale), CssPx((bounds.origin.y.0 + bounds.size.height.0) / scale));
        place.open_at(at);

        true
    }

    /// How many rows one page key moves: one fewer than the port shows, so a row of context
    /// stays in view.
    fn page(&self) -> usize {
        let height = self.row_height.get_untracked().0;
        let port = self.port.scroll_position().scrollport.height.0 / self.port.scale();
        let shown = if height > 0.0 { (port / height).floor() as usize } else { 0 };

        shown.saturating_sub(1).max(1)
    }

    fn bring_into_view(&self, index: RowIndex) {
        bring_into_view(self.port, self.state, self.row_height.get_untracked(), index, self.sticky);
    }
}

/// Builds one visible row.
fn tree_row<M, V, F>(spec: RowSpec<M::Key>, parts: Rc<RowParts<M, F>>) -> AnyView
where
    M: TreeModel,
    V: IntoView + 'static,
    F: Fn(TreeRow<M::Key>) -> V + 'static,
{
    let RowSpec { index, row: FlatRow { key, depth, kind, place } } = spec;
    let state = parts.state;
    let anchor = NodeRef::new();

    let expanded = {
        let key = key.clone();
        Signal::derive_local(move || state.expanded.contains(&key))
    };
    let selected = {
        let key = key.clone();
        Signal::derive_local(move || state.selection.contains(&key))
    };
    let focused = {
        let key = key.clone();
        Signal::derive_local(move || state.cursor.with(|cursor| cursor.as_ref() == Some(&key)))
    };

    // The tree names the cursor's row to a screen reader, and opens a menu from the keyboard
    // beside it.
    let cursor_row = parts.cursor_row;
    let pointing = RenderEffect::new(move |_| {
        if focused.get() && anchor.get().is_some() && cursor_row.get_untracked() != Some(anchor) {
            cursor_row.set(Some(anchor));
        }
    });
    on_cleanup_local(move || {
        drop(pointing);
        if cursor_row.try_get_untracked().flatten() == Some(anchor) {
            cursor_row.try_set(None);
        }
    });

    let striped = match parts.stripes {
        TreeStripes::None => false,
        TreeStripes::Rows => index.is_striped(),
        TreeStripes::Leaves => kind == NodeKind::Leaf && index.is_striped(),
    };
    let branch = kind == NodeKind::Branch;
    let mut semantics = A11yBinding::new(Role::TreeItem)
        .level(depth.0 + 1)
        .selected(selected)
        .step(move |a11y| a11y.set_position(place.position, place.count));
    if branch {
        semantics = semantics.expanded(expanded);
    }
    let own = Attrs::new()
        .class_toggle(ClassName::new("lui-tree__row"), true)
        .class_toggle(ClassName::new(STRIPE_CLASS), striped)
        .attribute(AttrName::new("data-selected"), move || Some(selected.get().to_string()))
        .attribute(AttrName::new("data-cursor"), move || Some(focused.get().to_string()))
        .attribute(AttrName::new("data-expanded"), move || branch.then(|| expanded.get().to_string()))
        .a11y_from(semantics);

    let pressed = key.clone();
    let toggles = branch && parts.branch_click == BranchClick::SelectAndToggle;
    let on_click = move |ev: &mut EventCx<'_, events::Click>| {
        state.press(pressed.clone(), ev.modifiers);
        if toggles && ev.modifiers.is_empty() && state.click_toggles(&pressed) {
            state.toggle_expanded(pressed.clone());
        }
    };

    let activated = key.clone();
    let on_activate = parts.on_activate;
    // With a modifier held, each click of a double-click is a selection gesture.
    let on_double_click = move |ev: &mut EventCx<'_, events::DoubleClick>| {
        if let Some(activate) = on_activate
            && ev.modifiers.is_empty()
        {
            activate.run(activated.clone());
        }
    };

    let asked = key.clone();
    let pressed_menu = parts.menu.clone();
    let on_pointer_down = move |ev: &mut EventCx<'_, events::PointerDown>| {
        if ev.button == Some(PointerButton::Secondary)
            && let Some(menu) = pressed_menu.as_ref()
        {
            ask_menu(state, menu, &asked);
        }
    };
    // A long press asks with this event alone, with no secondary press before it.
    let long_pressed = key.clone();
    let long_pressed_menu = parts.menu.clone();
    let on_context_menu = move |_: &mut EventCx<'_, events::ContextMenu>| {
        if let Some(menu) = long_pressed_menu.as_ref() {
            ask_menu(state, menu, &long_pressed);
        }
    };

    let indent = if parts.guides {
        AnyView::new(view! { IndentGuides(depth = depth, indent = parts.indent) })
    } else {
        let width = format!("{}px", depth.0 as f32 * parts.indent.0);
        AnyView::new(view! { box(class = "lui-tree__spacer", style:width = width, a11y:hidden = true) })
    };
    let lead = match (kind, parts.leaf_lead) {
        (NodeKind::Branch, _) => {
            let toggled = key.clone();
            AnyView::new(view! {
                box(
                    class = "lui-tree__chevron",
                    a11y:hidden = true,
                    on:click = move |ev: &mut EventCx<'_, events::Click>| {
                        ev.stop_propagation();
                        state.toggle_expanded(toggled.clone());
                    },
                    on:double_click = move |ev: &mut EventCx<'_, events::DoubleClick>| ev.stop_propagation()
                ) {
                    Icon(icon = CHEVRON_RIGHT, size = IconSize::Sm)
                }
            })
        }
        (NodeKind::Leaf, LeafLead::Space) => {
            AnyView::new(view! { box(class = "lui-tree__spacer", a11y:hidden = true) })
        }
        (NodeKind::Leaf, LeafLead::Nothing) => AnyView::new(()),
    };

    let tip = parts.tooltip.clone().filter(|tip| (tip.build)(&key).is_some()).map(|tip| {
        let key = key.clone();
        move || (tip.build)(&key)
    });
    let content = (parts.slot)(TreeRow { key, index, depth, kind, expanded, selected, focused, anchor });

    let row = view! {
        box(
            node_ref = anchor,
            on:click = on_click,
            on:double_click = on_double_click,
            on:pointer_down = on_pointer_down,
            on:context_menu = on_context_menu,
            {..own}
        ) {
            {indent}
            {lead}
            box(class = "lui-tree__content") {{content}}
        }
    };
    let Some(tip) = tip else {
        return AnyView::new(row);
    };

    AnyView::new(view! {
        Tooltip {
            TooltipTrigger(class = "lui-tree__tip") {{row}}
            TooltipContent {{tip.clone()}}
        }
    })
}

/// Records the items of `key`'s menu as the ones asked for, unless its row has no menu. Under
/// [`MenuSelection::Follow`] the row becomes the cursor and, unless it is already among them, the
/// selection.
fn ask_menu<M: TreeModel>(state: TreeState<M>, menu: &TreeMenuState<M::Key>, key: &M::Key) {
    let Some(items) = (menu.menu.build)(key) else {
        return;
    };

    match menu.menu.selection {
        MenuSelection::Follow if state.selection.contains_untracked(key) => state.cursor.set(Some(key.clone())),
        MenuSelection::Follow => state.select_only(key.clone()),
        // The menu acts on `key` alone, which its items were built for.
        MenuSelection::Keep => {}
    }
    menu.request.set(Some(items));
}

/// Keeps the visible rows in step with the model and the expanded set.
fn follow_model<M: TreeModel>(state: TreeState<M>) -> RenderEffect<(u64, HashSet<M::Key>)> {
    let model = state.model;
    // Counts the model's changes, so a change of the expanded set alone can be followed by
    // splicing rather than by walking the tree again.
    let generation = Memo::new(move |previous: Option<&u64>| {
        model.track();
        previous.map_or(0, |seen| seen + 1)
    });

    RenderEffect::new(move |previous: Option<(u64, HashSet<M::Key>)>| {
        let generation = generation.get();
        // A set whose scope is gone is being torn down with the tree, which then shows nothing.
        let after = state.expanded.snapshot().unwrap_or_default();
        model.with_untracked(|model| match previous {
            Some((seen, before)) if seen == generation => {
                state.rows.update(|rows| rows.follow(model, &before, &after));
            }
            _ => state.rows.set(FlatRows::build(model, &after)),
        });
        state.settle_cursor();

        (generation, after)
    })
}

/// Carries out the requests made through `handle`.
fn follow_handle<M: TreeModel>(
    state: TreeState<M>,
    handle: TreeHandle<M::Key>,
    viewing: RwSignal<Option<M::Key>, LocalStorage>,
) -> RenderEffect<()> {
    RenderEffect::new(move |_| {
        let Some(key) = handle.request.get() else {
            return;
        };

        // Read with tracking, so a request waiting on its ancestors to open runs again once their
        // rows are in.
        let found = state.rows.with(|rows| rows.position(&key).is_some());
        if found {
            handle.request.set(None);
            viewing.set(Some(key));
            return;
        }

        let closed = state.closed_ancestors(&key);
        if closed.is_empty() {
            // Every ancestor is open and the row is still not there: the model has no such node.
            handle.request.set(None);
            return;
        }
        state.expanded.update(move |set| set.extend(closed));
    })
}

/// Puts the cursor on the rows asked for through `handle`.
fn follow_landing<M: TreeModel>(
    state: TreeState<M>,
    handle: TreeHandle<M::Key>,
    port: NodeRef,
    viewing: RwSignal<Option<M::Key>, LocalStorage>,
) -> RenderEffect<()> {
    RenderEffect::new(move |_| {
        let Some(Landing { key, focus, reveal }) = handle.landing.get() else {
            return;
        };

        // Read with tracking, so a request made with the model it lands in runs again once the
        // rows follow that model.
        let found = state.rows.with(|rows| rows.position(&key).is_some());
        if !found {
            return;
        }
        handle.landing.set(None);
        state.select_only(key.clone());
        if reveal {
            viewing.set(Some(key));
        }
        if focus {
            port.focus();
        }
    })
}

/// Scrolls the row `viewing` names into view once `port` is laid out. A port that is not, as on a
/// page hidden when the request is made, has no scrollport to place the row in.
fn follow_view<M: TreeModel>(
    state: TreeState<M>,
    viewing: RwSignal<Option<M::Key>, LocalStorage>,
    port: NodeRef,
    row_height: Signal<RowHeight, LocalStorage>,
    sticky: bool,
) -> RenderEffect<()> {
    let scroll = port.observe_scroll_while(move || viewing.with(Option::is_some));

    RenderEffect::new(move |_| {
        let Some(key) = viewing.get() else {
            return;
        };
        // Tracked only to run again once the port is laid out; gone as the tree is torn down.
        if scroll.try_get().is_none() || port.scroll_position().scrollport.height.0 <= 0.0 {
            return;
        }

        viewing.set(None);
        // Rows that changed while the port waited may no longer hold the key.
        if let Some(index) = state.rows.with_untracked(|rows| rows.position(&key)) {
            bring_into_view(port, state, row_height.get_untracked(), index, sticky);
        }
    })
}

/// Scrolls the tree to the offset `memory` holds once its rows are laid out, then keeps the offset
/// the reader scrolls to in `memory`.
fn follow_scroll<K: 'static>(memory: TreeMemory<K>, port: NodeRef) -> RenderEffect<()> {
    let scroll = port.observe_scroll();
    let restoring = StoredValue::new_local(memory.offset.get_value());

    RenderEffect::new(move |_| {
        let position = scroll.get();
        // Not laid out yet, or the observation was given back as the tree goes.
        if position.content_size.height.0 <= 0.0 {
            return;
        }

        if let Some(target) = restoring.get_value() {
            let reachable = position.content_size.height.0 - position.scrollport.height.0;
            let arrived = (position.offset.y.0 - target.y.0).abs() < 1.0;
            // Rows taken away since leave the offset past the end; the end is as near as it gets.
            if !arrived && reachable >= target.y.0 {
                port.scroll_to(ScrollTarget::Offset(target), ScrollBehavior::Instant);
                return;
            }
            restoring.set_value(None);
        }
        memory.offset.set_value(Some(position.offset));
    })
}

/// Scrolls `port` the least distance that shows the row at `index` whole. With `sticky`, the
/// row's ancestors are pinned above it, so it is shown below them.
fn bring_into_view<M: TreeModel>(port: NodeRef, state: TreeState<M>, height: RowHeight, index: RowIndex, sticky: bool) {
    let (count, depth) = state.rows.with_untracked(|rows| (rows.len(), rows.get(index).map_or(0, |row| row.depth.0)));
    let layout = zgui_ui::virtualize::window(count, height.0, 0.0, 0.0, 0);
    let scale = port.scale();
    let top = layout.offset_of(index.0) * scale;
    let bottom = top + height.0 * scale;
    let position = port.scroll_position();
    let pinned_above = if sticky { depth.min(pin_room(position.scrollport.height.0 / scale, height)) } else { 0 };
    let covered = pinned_above as f32 * height.0 * scale;

    let start = position.offset.y.0;
    let span = position.scrollport.height.0;
    let target = if top - covered < start {
        (top - covered).max(0.0)
    } else if bottom > start + span {
        bottom - span
    } else {
        return;
    };

    port.scroll_to(ScrollTarget::Offset(Point::new(position.offset.x, DevicePx(target))), ScrollBehavior::Instant);
}

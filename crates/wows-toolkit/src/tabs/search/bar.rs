//! The query bar: the committed query drawn as pills, the box the next term is typed in, and the
//! completions or calendar hanging under it.

use std::ops::Range;

use landaire_ui::EscapeClears;
use landaire_ui::FocusText;
use landaire_ui::LoadingLineProps;
use landaire_ui::MarkedTextProps;
use landaire_ui::TooltipContentProps;
use landaire_ui::TooltipProps;
use landaire_ui::TooltipTriggerProps;
use landaire_ui::focus_when;
use wows_toolkit_config::index::query_text;
use wows_toolkit_icons::Glyph;
use wows_toolkit_viewmodel::query_bar::label::SegmentRole;
use wows_toolkit_viewmodel::query_bar::picker;
use wows_toolkit_viewmodel::query_bar::picker::Choice;
use wows_toolkit_viewmodel::query_bar::picker::PillMenuState;
use wows_toolkit_viewmodel::query_bar::picker::SegmentEditor;
use wows_toolkit_viewmodel::query_bar::picker::SelectionEdit;
use wows_toolkit_viewmodel::query_bar::picker::StructuralEdit;
use wows_toolkit_viewmodel::query_bar::picker::ValueAid;
use wows_toolkit_viewmodel::query_bar::select;
use wows_toolkit_viewmodel::query_bar::suggest;
use wows_toolkit_viewmodel::query_bar::tokens;
use wows_toolkit_viewmodel::query_bar::tokens::NodePath;
use wows_toolkit_viewmodel::query_bar::tokens::Token;
use wows_toolkit_viewmodel::query_bar::tokens::TokenKind;
use wt_translations::t;
use zgui::component;
use zgui::css;
use zgui::reactive::LocalStorage;
use zgui::reactive::Memo;
use zgui::reactive::RenderEffect;
use zgui::reactive::Signal;
use zgui::reactive::StoredValue;
use zgui::reactive::UnsyncCallback;
use zgui::reactive::on_cleanup_local;
use zgui::reactive::prelude::Get;
use zgui::reactive::prelude::GetUntracked;
use zgui::reactive::prelude::GetValue;
use zgui::reactive::prelude::SetValue;
use zgui::reactive::prelude::With;
use zgui::reactive::prelude::WithUntracked;
use zgui::view;
use zgui::view::AnyView;
use zgui::view::EventCx;
use zgui::view::ForProps;
use zgui::view::IntoView;
use zgui::view::NodeRef;
use zgui::view::ShowProps;
use zgui::view::events;
use zgui::view::focused_node;
use zgui::view::install_stylesheet;
use zgui::vocab::Key;
use zgui::vocab::NamedKey;
use zgui::vocab::PointerButton;
use zgui_ui::AnchoredSurfaceProps;
use zgui_ui::ButtonProps;
use zgui_ui::ButtonSize;
use zgui_ui::ButtonVariant;
use zgui_ui::CalendarProps;
use zgui_ui::ContextMenuContentProps;
use zgui_ui::ContextMenuProps;
use zgui_ui::ContextMenuTriggerProps;
use zgui_ui::Date;
use zgui_ui::DropdownMenuContentProps;
use zgui_ui::DropdownMenuProps;
use zgui_ui::DropdownMenuTriggerProps;
use zgui_ui::InputProps;
use zgui_ui::MenuCheckboxItemProps;
use zgui_ui::MenuItemProps;
use zgui_ui::MenuLabelProps;
use zgui_ui::MenuSeparatorProps;
use zgui_ui::OverlayState;
use zgui_ui_icons::IconProps;
use zgui_ui_icons::set::ui::SEARCH;
use zgui_ui_primitives::Align;
use zgui_ui_primitives::Binding;
use zgui_ui_primitives::Placement;
use zgui_ui_primitives::Side;

use crate::icons::AppIconProps;
use crate::services::GameDataState;
use crate::services::Services;
use crate::shell::Shell;
use crate::tabs::search::model::Offer;
use crate::tabs::search::model::PillClick;
use crate::tabs::search::model::Search;

const SHEET: &str = "wt-search-bar";

const CSS: &str = css!(
    ".wt-search-bar {
        display: flex;
        flex-direction: column;
        flex: none;
        gap: 4px;
        padding: 6px 8px;
        border-bottom: 1px solid var(--lui-color-border);
        background-color: var(--lui-color-panel);
    }
    .wt-search-entry {
        display: flex;
        flex-direction: row;
        align-items: center;
        gap: 8px;
    }
    .wt-search-pills {
        display: flex;
        flex-direction: row;
        flex-wrap: wrap;
        flex: 1 1 auto;
        align-items: center;
        gap: 4px;
        min-width: 0;
        padding: 2px 8px;
        border: 1px solid var(--lui-color-border);
        border-radius: 6px;
    }
    .wt-search-caret { flex: 1 1 120px; min-width: 120px; }
    .wt-search-caret .zui-input {
        border-width: 0;
        background-color: transparent;
        box-shadow: none;
        height: 24px;
        padding: 0 2px;
    }
    .wt-search-pill {
        display: flex;
        flex-direction: row;
        align-items: center;
        gap: 2px;
        padding: 1px 8px;
        border-radius: 10px;
        background-color: var(--lui-color-widget);
        border: 1px solid var(--lui-color-border);
        cursor: pointer;
    }
    .wt-search-pill[data-chosen] {
        border-color: var(--lui-color-accent);
        background-color: color-mix(in srgb, var(--lui-color-accent) 20%, transparent);
    }
    .wt-search-pill .zui-button { height: 20px; padding: 0 4px; }
    .wt-search-pill__segment {
        display: flex;
        flex-direction: row;
        align-items: center;
        gap: 2px;
    }
    .wt-search-pill__editor { display: flex; flex-direction: row; align-items: center; }
    .wt-search-pill__divider {
        flex: none;
        width: 1px;
        height: 14px;
        background-color: var(--lui-color-border);
    }
    .wt-search-pill__text { padding: 0 4px; font-size: var(--zui-type-size-xs); }
    .wt-search-pill__value .zui-input { width: 140px; height: 20px; }
    .wt-search-token { font-size: var(--zui-type-size-xs); color: var(--lui-color-text-dim); }
    .wt-search-token--not { color: var(--lui-color-accent); }
    .wt-search-token--bracket { color: var(--lui-color-text-faint); }
    .wt-search-pills .wt-search-joint {
        height: 20px;
        padding: 0 4px;
        font-size: var(--zui-type-size-xs);
        color: var(--lui-color-text-dim);
    }
    .wt-search-toolbar {
        display: flex;
        flex-direction: row;
        flex-wrap: wrap;
        align-items: center;
        gap: 4px;
        padding: 0 24px;
    }
    .wt-search-value-error { font-size: var(--zui-type-size-xs); color: var(--lui-color-accent); }
    .wt-search-completions {
        display: flex;
        flex-direction: column;
        gap: 1px;
        padding: 4px;
        min-width: 260px;
        max-width: 460px;
        max-height: 260px;
        overflow-y: auto;
    }
    .wt-search-completion {
        display: flex;
        flex-direction: row;
        align-items: center;
        justify-content: space-between;
        gap: 16px;
        padding: 4px 8px;
        border-radius: 4px;
        cursor: pointer;
    }
    .wt-search-completion:hover, .wt-search-completion[data-highlighted] {
        background-color: var(--lui-color-selection);
    }
    .wt-search-completion__label { font-size: var(--zui-type-size-sm); }
    .wt-search-completion__context { font-size: var(--zui-type-size-xs); color: var(--lui-color-text-dim); }
    .wt-search-looking-up { padding: 4px 8px; }
    .wt-search-no-values {
        padding: 4px 8px;
        font-size: var(--zui-type-size-sm);
        color: var(--lui-color-text-dim);
    }
    .wt-search-calendar { padding: 4px; }
    .wt-search-parse-error {
        display: flex;
        flex-direction: column;
        gap: 1px;
        padding: 0 20px;
        font-size: var(--zui-type-size-xs);
    }
    .wt-search-parse-error__message { color: var(--wt-color-warn); }
    .wt-search-parse-error__text { display: flex; flex-direction: row; font-family: monospace; }
    .wt-search-parse-error__around { color: var(--lui-color-text-dim); white-space: pre; }
    .wt-search-parse-error__marked {
        color: var(--wt-color-warn);
        text-decoration: underline;
        white-space: pre;
    }"
);

/// The bar, above the results.
#[component]
pub(crate) fn QueryBar(search: Search) -> impl IntoView {
    install_stylesheet(SHEET, CSS);
    let pills = NodeRef::new();
    let input = NodeRef::new();
    let focused = StoredValue::new(false);

    let typing = RenderEffect::new(move |_| {
        let text = search.pending.get();
        search.typed(&text, focused.get_value());
    });
    on_cleanup_local(move || drop(typing));

    // With the completions open, Escape closes them; with them closed, it empties the text.
    let escape =
        EscapeClears::with(Signal::derive_local(move || search.pending.with(|text| !text.is_empty())), move || {
            search.clear_typed()
        });
    let on_key = move |ev: &mut EventCx<'_, events::KeyDown>| {
        if handle_key(search, input, &ev.key, ev.modifiers) {
            ev.prevent_default();
            ev.stop_propagation();
            return;
        }
        escape.key_down(ev);
    };
    let stream = Memo::new(move |_| {
        search.reading.with(|reading| {
            reading.as_ref().map(|expr| tokens::tokenize(expr, &search.pill_names())).unwrap_or_default()
        })
    });
    let shell = Shell::current();
    let services = Services::current();
    let locale = services.locale;
    let game_data_ready = Signal::derive_local(move || matches!(services.game_data.state(), GameDataState::Ready(_)));
    let no_stats =
        Signal::derive_local(move || !game_data_ready.get() || search.results.with(|results| results.hits.is_empty()));
    let stats_tip = move || {
        locale.track();
        if game_data_ready.get() {
            t!("ui-stats-open_search_stats_tooltip").into_owned()
        } else {
            t!("ui-stats-directory_stats_unavailable").into_owned()
        }
    };
    let parse_error = move || match search.status.get() {
        crate::tabs::search::model::Status::Invalid { reason, span, text } => {
            Some(parse_error_strip(&reason, span, &text))
        }
        _ => None,
    };

    view! {
        box(class = "wt-search-bar", attr:data-testid = "search-bar") {
            row(class = "wt-search-entry") {
                Icon(icon = SEARCH)
                row(class = "wt-search-pills", node_ref = pills, attr:data-testid = "search-pills") {
                    for drawn in move || stream.with(|stream| drawn_tokens(stream)), key = |drawn: &Drawn| drawn.clone() {
                        {drawn_token(search, input, stream, drawn)}
                    }
                    box(
                        class = "wt-search-caret",
                        on:key_down:capture = on_key,
                        on:focus_in = move |_| focused.set_value(true),
                        on:focus_out = move |_| {
                            focused.set_value(false);
                            // The calendar is worked with the pointer, which takes the caret.
                            if !search.pending.with_untracked(|text| suggest::date_value_at_caret(text).is_some()) {
                                search.close_completions();
                            }
                        }
                    ) {
                        Input(
                            node_ref = input,
                            value = search.pending,
                            placeholder = t!("ui-search-add_filter").into_owned(),
                            label = t!("ui-tabs-search").into_owned(),
                            attr:data-testid = "search-query"
                        )
                    }
                }
                Button(
                    variant = ButtonVariant::Outline,
                    size = ButtonSize::Sm,
                    on:click = move |_| search.press_enter(),
                    attr:data-testid = "search-run"
                ) {
                    {t!("ui-tabs-search").into_owned()}
                }
                Tooltip {
                    TooltipTrigger {
                        Button(
                            variant = ButtonVariant::Outline,
                            size = ButtonSize::Sm,
                            disabled = no_stats,
                            on:click = move |_| {
                                if let Some(query) = search.searched_query() {
                                    shell.open_search_stats(query);
                                }
                            },
                            attr:data-testid = "search-stats"
                        ) {
                            AppIcon(glyph = Glyph::ChartColumn)
                            text {{locale.text("ui-tabs-stats")}}
                        }
                    }
                    TooltipContent {{stats_tip}}
                }
            }
            Show(when = move || search.selection.with(|selection| !selection.is_empty())) {
                SelectionToolbar(search = search, query = input)
            }
            Show(when = move || search.value_error.get()) {
                text(class = "wt-search-value-error") {
                    {t!("ui-search-invalid_value").into_owned()}
                }
            }
            {parse_error}
            Dropdown(search = search, anchor = pills)
        }
    }
}

/// Keyboard on the bar: the dropdown's rows are walked with the arrows and taken with Enter; with
/// no dropdown the arrows walk the history. At the start of the text, Left steps onto the pills.
/// `true` when the key was the bar's rather than the text box's.
fn handle_key(search: Search, input: NodeRef, key: &Key, modifiers: zgui::vocab::Modifiers) -> bool {
    if search.value_edit.with_untracked(Option::is_some) {
        return false;
    }
    if modifiers.primary()
        && let Key::Character(text) = key
    {
        match text.to_ascii_lowercase().as_str() {
            "z" if !modifiers.shift() => {
                search.undo_edit();
                return true;
            }
            "y" | "z" => {
                search.redo_edit();
                return true;
            }
            _ => {}
        }
    }
    let Key::Named(named) = key else { return false };
    let open = search.completions_open.get_untracked();
    let caret = input.selection();
    let text_len = search.pending.with_untracked(String::len);
    let at_start = caret.as_ref().is_some_and(|caret| caret.start == 0 && caret.end == 0);
    let at_end = caret.as_ref().is_some_and(|caret| caret.start == text_len && caret.end == text_len);
    match named {
        NamedKey::ArrowDown if open => search.move_cursor(1, search.offered_untracked().len()),
        NamedKey::ArrowUp if open => search.move_cursor(-1, search.offered_untracked().len()),
        NamedKey::ArrowUp => search.walk_history(1),
        NamedKey::ArrowDown => search.walk_history(-1),
        NamedKey::Escape if open => search.close_completions(),
        NamedKey::Escape if search.has_pill_selection() => search.clear_pill_selection(),
        NamedKey::ArrowLeft if at_start => search.step_pill_selection(true, modifiers.shift()),
        NamedKey::ArrowRight if at_end && search.has_pill_selection() => {
            search.step_pill_selection(false, modifiers.shift());
        }
        NamedKey::Delete if search.has_pill_selection() => search.delete_at_caret(),
        NamedKey::Backspace if text_len == 0 => search.delete_at_caret(),
        NamedKey::Enter => match search.cursor.get_untracked() {
            Some(at) => {
                let Some(taken) = search.offered_untracked().get(at).map(|row| row.replacement.clone()) else {
                    return false;
                };
                search.take_completion(taken, Offer::WhatFollows);
            }
            None => search.press_enter(),
        },
        _ => return false,
    }
    true
}

/// One token of the pill row, as it is told from the others. A pill's text is no part of it, so a
/// pill stays built, and a menu open on it stays open, while its text changes.
#[derive(Clone, PartialEq, Eq, Hash)]
struct Drawn {
    index: usize,
    path: NodePath,
    shape: Shape,
}

#[derive(Clone, PartialEq, Eq, Hash)]
enum Shape {
    Pill,
    Connector { is_or: bool },
    Not,
    GroupOpen,
    GroupClose,
    QuantOpen { prefix: String },
    QuantClose,
}

fn drawn_tokens(stream: &[Token]) -> Vec<Drawn> {
    stream
        .iter()
        .enumerate()
        .filter_map(|(index, token)| {
            let shape = match &token.kind {
                TokenKind::Pill { .. } => Shape::Pill,
                TokenKind::Connector { is_or } => Shape::Connector { is_or: *is_or },
                TokenKind::NotPrefix => Shape::Not,
                TokenKind::GroupOpen { .. } => Shape::GroupOpen,
                TokenKind::GroupClose => Shape::GroupClose,
                TokenKind::QuantOpen { prefix } => Shape::QuantOpen { prefix: prefix.clone() },
                TokenKind::QuantClose => Shape::QuantClose,
                // The box the next term is typed in sits after the pills, outside this row.
                TokenKind::Caret => return None,
            };
            Some(Drawn { index, path: token.path.clone(), shape })
        })
        .collect()
}

/// A pill, or the connector, negation or bracket between two. `query` is the box the caret goes
/// back to after a click, so the keyboard carries on from it.
fn drawn_token(search: Search, query: NodeRef, stream: Memo<Vec<Token>>, drawn: Drawn) -> AnyView {
    let Drawn { index, path, shape } = drawn;
    match shape {
        Shape::Pill => pill(search, query, stream, index, path),
        Shape::Connector { is_or } => joint(
            query,
            if is_or { "or" } else { "and" },
            format!("search-connector-{index}"),
            t!("ui-search-pill_flip_connector").into_owned(),
            move || search.flip_connector(&path),
        ),
        Shape::Not => AnyView::new(view! { text(class = "wt-search-token wt-search-token--not") {"not"} }),
        Shape::GroupOpen => joint(
            query,
            "(",
            format!("search-group-{index}"),
            t!("ui-search-pill_flip_connector").into_owned(),
            move || search.flip_connector(&path),
        ),
        Shape::GroupClose => {
            let dissolves = search
                .reading
                .with_untracked(|reading| reading.as_ref().is_some_and(|expr| select::can_ungroup(expr, &path)));
            if !dissolves {
                return AnyView::new(view! { text(class = "wt-search-token wt-search-token--bracket") {")"} });
            }
            joint(query, ")", format!("search-ungroup-{index}"), t!("ui-search-pill_ungroup").into_owned(), move || {
                search.ungroup(&path)
            })
        }
        Shape::QuantOpen { prefix } => AnyView::new(view! {
            row {
                text(class = "wt-search-token") {{prefix}}
                text(class = "wt-search-token wt-search-token--bracket") {"["}
            }
        }),
        Shape::QuantClose => AnyView::new(view! { text(class = "wt-search-token wt-search-token--bracket") {"]"} }),
    }
}

/// A connector or bracket that changes the group it belongs to when clicked. `tip` says how.
fn joint(query: NodeRef, label: &'static str, test_id: String, tip: String, edit: impl Fn() + 'static) -> AnyView {
    let name = format!("{label}: {tip}");
    AnyView::new(view! {
        Tooltip {
            TooltipTrigger {
                Button(
                    variant = ButtonVariant::Ghost,
                    size = ButtonSize::Xs,
                    class = "wt-search-joint",
                    a11y:label = name,
                    on:click = move |_| {
                        edit();
                        query.focus();
                    },
                    attr:data-testid = test_id
                ) {
                    {label}
                }
            }
            TooltipContent {{tip.clone()}}
        }
    })
}

/// A pill, inside the menu that acts on the query's shape. A click between its segments selects
/// it; with a modifier held, a click anywhere on it does.
fn pill(search: Search, query: NodeRef, stream: Memo<Vec<Token>>, index: usize, path: NodePath) -> AnyView {
    let select = move |path: &NodePath, click: PillClick| {
        search.click_pill(path.clone(), click);
        query.focus();
    };
    let (chosen, clicked, reached, menu) = (path.clone(), path.clone(), path.clone(), path.clone());
    let segments = Memo::new(move |_| {
        stream.with(|stream| match stream.get(index).map(|token| &token.kind) {
            Some(TokenKind::Pill { segments }) => {
                segments.iter().enumerate().map(|(at, segment)| (at, segment.role)).collect::<Vec<_>>()
            }
            _ => Vec::new(),
        })
    });

    AnyView::new(view! {
        ContextMenu {
            ContextMenuTrigger {
                row(
                    class = "wt-search-pill",
                    attr:data-chosen = move || {
                        search.selection.with(|selection| selection.contains(&chosen)).then(String::new)
                    },
                    // A segment's menu opens on the press, which a press with a modifier is not for.
                    on:pointer_down:capture = |ev: &mut EventCx<'_, events::PointerDown>| {
                        if ev.button == Some(PointerButton::Primary) && PillClick::of(ev.modifiers) != PillClick::Only {
                            ev.stop_propagation();
                        }
                    },
                    on:click:capture = move |ev: &mut EventCx<'_, events::Click>| {
                        let click = PillClick::of(ev.modifiers);
                        if click != PillClick::Only {
                            ev.stop_propagation();
                            select(&reached, click);
                        }
                    },
                    on:click = move |ev: &mut EventCx<'_, events::Click>| {
                        if PillClick::of(ev.modifiers) == PillClick::Only {
                            select(&clicked, PillClick::Only);
                        }
                    },
                    attr:data-testid = format!("search-pill-{index}")
                ) {
                    for segment in move || segments.get(), key = |segment: &(usize, SegmentRole)| *segment {
                        {segment_view(search, query, stream, index, path.clone(), segment)}
                    }
                }
            }
            ContextMenuContent {
                {pill_menu_items(search, query, &menu)}
            }
        }
    })
}

/// One segment of a pill: a menu where there is something to pick, a button that opens a box for a
/// typed value, or plain text.
fn segment_view(
    search: Search,
    query: NodeRef,
    stream: Memo<Vec<Token>>,
    index: usize,
    path: NodePath,
    (at, role): (usize, SegmentRole),
) -> AnyView {
    let label = Signal::derive_local(move || {
        stream.with(|stream| match stream.get(index).map(|token| &token.kind) {
            Some(TokenKind::Pill { segments }) => {
                segments.get(at).map(|segment| segment.text.clone()).unwrap_or_default()
            }
            _ => String::new(),
        })
    });
    let term = path.clone();
    let editor = Memo::new(move |_| {
        search.reading.with(|reading| {
            reading.as_ref().map_or(SegmentEditor::Nothing, |expr| picker::segment_editor(expr, &term, role))
        })
    });
    let edited = path.clone();
    let editing = Memo::new(move |_| {
        role == SegmentRole::Value
            && search.value_edit.with(|edit| edit.as_ref().is_some_and(|edit| edit.path == edited))
    });
    let body = move || match editor.get() {
        SegmentEditor::Menu => choice_menu(search, query, path.clone(), role, label, editing.get()),
        SegmentEditor::Box(aid) if editing.get() => {
            // The name of a value nobody chose would be offered as if it had been.
            let awaits_value =
                search.value_edit.with_untracked(|edit| edit.as_ref().is_some_and(|edit| edit.awaits_value()));
            let placeholder = if awaits_value { value_word() } else { label.get_untracked() };
            AnyView::new(view! { ValueEditor(search = search, query = query, aid = aid, placeholder = placeholder) })
        }
        SegmentEditor::Box(_) => value_button(search, path.clone(), label),
        SegmentEditor::Nothing => AnyView::new(view! { text(class = "wt-search-pill__text") {{move || label.get()}} }),
    };

    AnyView::new(view! {
        row(class = "wt-search-pill__segment") {
            {(at > 0).then(|| view! { box(class = "wt-search-pill__divider") {} })}
            box(
                class = "wt-search-pill__editor",
                // A click on something that edits the segment is not a click on the pill.
                on:click = move |ev: &mut EventCx<'_, events::Click>| {
                    if editor.get_untracked() != SegmentEditor::Nothing {
                        ev.stop_propagation();
                    }
                }
            ) {
                {body}
            }
        }
    })
}

fn value_word() -> String {
    t!("ui-search-bar-context_value").into_owned()
}

/// The button that opens the box a typed value is changed in.
fn value_button(search: Search, path: NodePath, label: Signal<String, LocalStorage>) -> AnyView {
    AnyView::new(view! {
        Tooltip {
            TooltipTrigger {
                Button(
                    variant = ButtonVariant::Ghost,
                    size = ButtonSize::Xs,
                    on:click = move |_| search.begin_value_edit(path.clone()),
                    attr:data-testid = "search-pill-value"
                ) {
                    {move || label.get()}
                }
            }
            TooltipContent {{t!("ui-search-edit_value").into_owned()}}
        }
    })
}

/// A segment picked from a menu. `awaiting` is set on the value of a field just changed to: its
/// menu opens by itself, and closing it with nothing picked takes the change back.
fn choice_menu(
    search: Search,
    query: NodeRef,
    path: NodePath,
    role: SegmentRole,
    label: Signal<String, LocalStorage>,
    awaiting: bool,
) -> AnyView {
    let test_id = match role {
        SegmentRole::Filter => "search-pill-field",
        SegmentRole::Operator => "search-pill-operator",
        SegmentRole::Value => "search-pill-choice",
    };
    AnyView::new(view! {
        DropdownMenu(
            default_open = awaiting,
            on_open_change = UnsyncCallback::new(move |open: bool| {
                if awaiting && !open {
                    search.cancel_value_edit();
                }
            })
        ) {
            DropdownMenuTrigger(variant = ButtonVariant::Ghost, size = ButtonSize::Xs, attr:data-testid = test_id) {
                {move || if awaiting { value_word() } else { label.get() }}
            }
            DropdownMenuContent(attr:data-testid = "search-pill-menu") {
                {choice_items(search, query, &path, role, awaiting)}
            }
        }
    })
}

/// What a segment's menu lists, read from the query as the menu opens. The field of a scoped
/// roster pill lists whose field it may be above the fields.
fn choice_items(search: Search, query: NodeRef, path: &NodePath, role: SegmentRole, awaiting: bool) -> Vec<AnyView> {
    let (scopes, choices) = search.reading.with_untracked(|reading| {
        let Some(expr) = reading else { return (Vec::new(), Vec::new()) };
        let scopes = if role == SegmentRole::Filter { picker::scope_choices(expr, path) } else { Vec::new() };
        (scopes, picker::choices(expr, path, role))
    });
    let item = |choice: Choice| {
        let Choice { label, edit, current } = choice;
        let path = path.clone();
        AnyView::new(view! {
            MenuCheckboxItem(
                default_checked = current && !awaiting,
                on_change = UnsyncCallback::new(move |_| {
                    // Asked first: an editor the choice opens takes the caret after it.
                    query.focus();
                    search.edit_term(&path, &edit);
                })
            ) {
                {label}
            }
        })
    };

    let mut items = Vec::with_capacity(scopes.len() + choices.len() + 2);
    if !scopes.is_empty() {
        items.push(AnyView::new(view! {
            MenuLabel(inset = true) {{t!("ui-search-field-relation").into_owned()}}
        }));
        items.extend(scopes.into_iter().map(item));
        items.push(AnyView::new(view! { MenuSeparator() }));
    }
    items.extend(choices.into_iter().map(item));

    items
}

/// The menu on a pill as a whole. Every item stays listed, greyed out where it does not apply.
fn pill_menu_items(search: Search, query: NodeRef, path: &NodePath) -> Vec<AnyView> {
    let menu = search.reading.with_untracked(|reading| {
        let expr = reading.as_ref()?;
        Some(search.selection.with_untracked(|selection| PillMenuState::new(expr, path, selection)))
    });
    let Some(menu) = menu else { return Vec::new() };
    let item = |label: String, edit: StructuralEdit, enabled: bool| {
        let path = path.clone();
        AnyView::new(view! {
            MenuItem(
                disabled = !enabled,
                on_select = UnsyncCallback::new(move |()| {
                    search.apply_structural_edit(path.clone(), edit);
                    query.focus();
                })
            ) {
                {label}
            }
        })
    };
    let separator = || AnyView::new(view! { MenuSeparator() });
    let select_label = t!(if menu.selected { "ui-search-pill_deselect" } else { "ui-search-pill_select" }).into_owned();
    vec![
        item(select_label, StructuralEdit::ToggleSelected, menu.stands_alone),
        separator(),
        item(t!("ui-search-pill_group_all").into_owned(), StructuralEdit::Group { is_or: false }, menu.can_group),
        item(t!("ui-search-pill_group_any").into_owned(), StructuralEdit::Group { is_or: true }, menu.can_group),
        item(t!("ui-search-pill_ungroup").into_owned(), StructuralEdit::Ungroup, menu.can_ungroup),
        separator(),
        item(t!("ui-search-pill_negate").into_owned(), StructuralEdit::Negate, menu.stands_alone),
        item(t!("ui-search-pill_flip_connector").into_owned(), StructuralEdit::FlipConnector, menu.can_flip),
        separator(),
        item(t!("ui-search-pill_delete").into_owned(), StructuralEdit::Delete, true),
    ]
}

/// What can be done to the selected pills together, shown while there are any.
#[component]
fn SelectionToolbar(search: Search, query: NodeRef) -> impl IntoView {
    let ungroupable = Signal::derive_local(move || {
        !search.selection.with(|selection| {
            search.reading.with(|reading| reading.as_ref().is_some_and(|expr| select::can_group(expr, selection)))
        })
    });
    let edit = move |edit: SelectionEdit| {
        search.edit_selection(edit);
        query.focus();
    };

    view! {
        row(class = "wt-search-toolbar", attr:data-testid = "search-selection") {
            Button(
                variant = ButtonVariant::Outline,
                size = ButtonSize::Xs,
                disabled = ungroupable,
                on:click = move |_| edit(SelectionEdit::Group { is_or: false }),
                attr:data-testid = "search-selection-group-all"
            ) {
                {t!("ui-search-pill_group_all").into_owned()}
            }
            Button(
                variant = ButtonVariant::Outline,
                size = ButtonSize::Xs,
                disabled = ungroupable,
                on:click = move |_| edit(SelectionEdit::Group { is_or: true }),
                attr:data-testid = "search-selection-group-any"
            ) {
                {t!("ui-search-pill_group_any").into_owned()}
            }
            Button(
                variant = ButtonVariant::Outline,
                size = ButtonSize::Xs,
                on:click = move |_| edit(SelectionEdit::Negate),
                attr:data-testid = "search-selection-negate"
            ) {
                {t!("ui-search-pill_negate").into_owned()}
            }
            Button(
                variant = ButtonVariant::Outline,
                size = ButtonSize::Xs,
                on:click = move |_| edit(SelectionEdit::Delete),
                attr:data-testid = "search-selection-delete"
            ) {
                {t!("ui-search-pill_delete").into_owned()}
            }
            Button(
                variant = ButtonVariant::Ghost,
                size = ButtonSize::Xs,
                on:click = move |_| {
                    search.clear_pill_selection();
                    query.focus();
                },
                attr:data-testid = "search-selection-clear"
            ) {
                {t!("ui-search-bar-clear_selection").into_owned()}
            }
        }
    }
}

/// The box a value is changed in, inside its pill, with the names or the calendar its field calls
/// for hung under it. Enter or moving on writes a typed value; Escape cancels. Once the edit ends
/// from the keyboard or by picking, the caret goes back to `query`.
#[component]
fn ValueEditor(search: Search, query: NodeRef, aid: ValueAid, placeholder: String) -> impl IntoView {
    let input = NodeRef::new();
    let anchor = NodeRef::new();
    let surface = NodeRef::new();
    let focused = focused_node();
    focus_when(input, || true, FocusText::Keep, || ());

    let shown = Memo::new(move |_| match aid {
        ValueAid::Nothing => false,
        ValueAid::Calendar => true,
        ValueAid::Lookup => {
            search.pill_values.running.get() || !search.value_rows().is_empty() || search.value_unmatched()
        }
    });
    let give_up = move || {
        search.cancel_value_edit();
        query.focus();
    };
    let on_key = move |ev: &mut EventCx<'_, events::KeyDown>| {
        match ev.key {
            Key::Named(NamedKey::Enter) => {
                search.enter_value();
                // A value the field cannot read keeps the box open for correcting.
                if search.value_edit.with_untracked(Option::is_none) {
                    query.focus();
                }
            }
            Key::Named(NamedKey::Escape) => give_up(),
            Key::Named(NamedKey::ArrowDown) if aid == ValueAid::Lookup => search.move_value_cursor(1),
            Key::Named(NamedKey::ArrowUp) if aid == ValueAid::Lookup => search.move_value_cursor(-1),
            _ => return,
        }
        ev.prevent_default();
        ev.stop_propagation();
    };
    // Paging the calendar moves the focus into it, which is not moving on.
    let left_box = move |_: &mut EventCx<'_, events::FocusOut>| {
        if focused.get_untracked().is_none_or(|node| !surface.contains(node)) {
            search.leave_value_edit();
        }
    };
    let left_surface = move |_: &mut EventCx<'_, events::FocusOut>| {
        // Nothing holds the focus while a new month's days are built.
        if focused.get_untracked().is_some_and(|node| !surface.contains(node) && !input.contains(node)) {
            search.leave_value_edit();
        }
    };
    let surface_key = move |ev: &mut EventCx<'_, events::KeyDown>| {
        if ev.key == Key::Named(NamedKey::Escape) {
            give_up();
            ev.prevent_default();
            ev.stop_propagation();
        }
    };
    let placement: Signal<Placement, LocalStorage> = Signal::stored_local(Placement::new(Side::Bottom, Align::Start));
    let hanging = move || {
        if !shown.get() {
            return None;
        }
        // Open for as long as the edit is, so a press elsewhere ends the edit rather than hiding
        // what it offers.
        let open = Binding::controlled(Signal::stored_local(true), move |open: bool| {
            if !open {
                search.leave_value_edit();
            }
        });
        let state = OverlayState::new(open, true, None).anchored_to(anchor);
        Some(AnyView::new(view! {
            AnchoredSurface(
                state = state,
                placement = placement,
                dismiss_on_escape = false,
                class = "wt-search-dropdown"
            ) {
                box(
                    node_ref = surface,
                    // A press in here keeps the caret in the box, so it does not end the edit
                    // before the value is taken.
                    on:pointer_down = |ev: &mut EventCx<'_, events::PointerDown>| ev.prevent_default(),
                    on:focus_out = left_surface,
                    on:key_down = surface_key
                ) {
                    {match aid {
                        ValueAid::Nothing => AnyView::new(()),
                        ValueAid::Calendar => value_calendar(search, query),
                        ValueAid::Lookup => AnyView::new(view! { ValueRows(search = search, query = query) }),
                    }}
                }
            }
        }))
    };

    view! {
        box(class = "wt-search-pill__value", node_ref = anchor, on:key_down = on_key, on:focus_out = left_box) {
            {hanging}
            Input(
                node_ref = input,
                value = search.value_text,
                placeholder = placeholder,
                label = value_word(),
                on_change = UnsyncCallback::new(move |_| search.value_typed()),
                invalid = Signal::derive_local(move || search.value_error.get()),
                attr:data-testid = "search-value-input"
            )
        }
    }
}

/// The calendar under a date's box. It shows the day the box spells, and a picked day is written
/// as that day typed would be.
fn value_calendar(search: Search, query: NodeRef) -> AnyView {
    let shown = Signal::derive_local(move || search.value_day().and_then(calendar_date));
    let picked = move |day: Option<Date>| {
        match day {
            Some(day) => search.take_value(&day.to_iso()),
            // Pressing the day the box already spells asks for that day.
            None => search.enter_value(),
        }
        query.focus();
    };
    AnyView::new(view! {
        box(class = "wt-search-calendar", attr:data-testid = "search-value-calendar") {
            Calendar(value = Binding::controlled(shown, picked), today = {today()})
        }
    })
}

/// `day` as the calendar holds it.
fn calendar_date(day: jiff::civil::Date) -> Option<Date> {
    Date::from_iso(&day.to_string())
}

/// The local day, which a calendar with no day chosen opens on.
fn today() -> Option<Date> {
    calendar_date(query_text::local_date(query_text::start_of_today()))
}

/// The names under a pill's box, best first, with a line while the index is still being asked.
#[component]
fn ValueRows(search: Search, query: NodeRef) -> impl IntoView {
    let rows = move || {
        let cursor = search.value_cursor.get();
        search
            .value_rows()
            .into_iter()
            .enumerate()
            .map(|(index, row)| {
                let token = row.token;
                let row = ListRow {
                    test_id: format!("search-value-row-{index}"),
                    label: row.label,
                    marks: row.marks,
                    context: None,
                    highlighted: cursor == Some(index),
                };
                list_row(row, move || {
                    search.take_value(&token);
                    query.focus();
                })
            })
            .collect::<Vec<_>>()
    };

    view! {
        box(class = "wt-search-completions", attr:data-testid = "search-value-rows") {
            Show(when = move || search.pill_values.running.get()) {
                LoadingLine(label = t!("ui-search-looking_up_values").into_owned(), class = "wt-search-looking-up")
            }
            Show(when = move || search.value_unmatched()) {
                text(class = "wt-search-no-values") {{t!("ui-search-no_matches").into_owned()}}
            }
            {rows}
        }
    }
}

/// The completions, or for a date field a calendar, hung under the bar while the reader types.
#[component]
fn Dropdown(search: Search, anchor: NodeRef) -> impl IntoView {
    let calendar = Memo::new(move |_| search.pending.with(|text| suggest::date_value_at_caret(text).is_some()));
    let shown = Memo::new(move |_| {
        search.completions_open.get()
            && (calendar.get() || search.typed_values.running.get() || !search.offered().is_empty())
    });
    let placement: Signal<Placement, LocalStorage> = Signal::stored_local(Placement::new(Side::Bottom, Align::Start));

    move || {
        if !shown.get() {
            return None;
        }
        let state = OverlayState::uncontrolled(
            true,
            Some(UnsyncCallback::new(move |open: bool| {
                if !open {
                    search.close_completions();
                }
            })),
        )
        .anchored_to(anchor);
        let body = move || {
            if calendar.get() {
                AnyView::new(view! {
                    box(class = "wt-search-calendar", attr:data-testid = "search-calendar") {
                        Calendar(
                            today = {today()},
                            on_change = UnsyncCallback::new(move |day: Option<Date>| {
                                if let Some(day) = day {
                                    search.take_date(&day.to_iso());
                                }
                            })
                        )
                    }
                })
            } else {
                AnyView::new(view! { CompletionRows(search = search) })
            }
        };
        Some(AnyView::new(view! {
            AnchoredSurface(state = state, placement = placement, class = "wt-search-dropdown") {
                {body}
            }
        }))
    }
}

/// One row of a list hung under a text box.
struct ListRow {
    test_id: String,
    label: String,
    /// The parts of `label` the typed text matched, as byte ranges.
    marks: Vec<Range<usize>>,
    /// The breadcrumb after the label.
    context: Option<String>,
    /// Whether the keyboard is on it.
    highlighted: bool,
}

fn list_row(row: ListRow, take: impl Fn() + 'static) -> AnyView {
    let ListRow { test_id, label, marks, context, highlighted } = row;
    let named = label.clone();
    let label = AnyView::new(view! {
        MarkedText(class = "wt-search-completion__label", text = label, ranges = marks.into())
    });
    AnyView::new(view! {
        row(
            class = "wt-search-completion",
            attr:data-highlighted = highlighted.then(String::new),
            attr:data-testid = test_id,
            a11y:label = named,
            on:click = move |_| take()
        ) {
            {label}
            {context.map(|context| view! { text(class = "wt-search-completion__context") {{context}} })}
        }
    })
}

/// The completion rows, best first, with a line while the index is still being asked.
#[component]
fn CompletionRows(search: Search) -> impl IntoView {
    let rows = move || {
        let cursor = search.cursor.get();
        search
            .offered()
            .into_iter()
            .enumerate()
            .map(|(index, completion)| {
                let replacement = completion.replacement;
                let row = ListRow {
                    test_id: format!("search-completion-{index}"),
                    label: completion.label,
                    marks: completion.marks,
                    context: Some(completion.context),
                    highlighted: cursor == Some(index),
                };
                list_row(row, move || search.take_completion(replacement.clone(), Offer::WhatFollows))
            })
            .collect::<Vec<_>>()
    };

    view! {
        box(
            class = "wt-search-completions",
            // A press on a row keeps the caret in the box, so its leaving does not close the
            // dropdown before the row is taken.
            on:pointer_down = |ev: &mut EventCx<'_, events::PointerDown>| ev.prevent_default(),
            attr:data-testid = "search-completions"
        ) {
            Show(when = move || search.typed_values.running.get()) {
                LoadingLine(label = t!("ui-search-looking_up_values").into_owned(), class = "wt-search-looking-up")
            }
            {rows}
        }
    }
}

/// The parse error: the message, and the query with the run the parser objected to marked. An
/// empty or out-of-range span marks nothing.
fn parse_error_strip(reason: &str, span: Range<usize>, text: &str) -> AnyView {
    let message = t!("ui-search-parse_failed", reason = reason).into_owned();
    let marked = text.get(span.clone()).filter(|marked| !marked.is_empty()).map(|marked| {
        let before = text[..span.start].to_string();
        let after = text[span.end..].to_string();
        let marked = marked.to_string();
        view! {
            row(class = "wt-search-parse-error__text") {
                text(class = "wt-search-parse-error__around") {{before}}
                text(class = "wt-search-parse-error__marked") {{marked}}
                text(class = "wt-search-parse-error__around") {{after}}
            }
        }
    });

    AnyView::new(view! {
        box(class = "wt-search-parse-error", a11y:label = message.clone(), attr:data-testid = "search-parse-error") {
            text(class = "wt-search-parse-error__message") {{message}}
            {marked}
        }
    })
}

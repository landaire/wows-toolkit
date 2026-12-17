//! The listing's header: its caption, the selected directory's search and index actions, the
//! listing's options, and the open actions.

use std::path::PathBuf;

use landaire_ui::TooltipContentProps;
use landaire_ui::TooltipProps;
use landaire_ui::TooltipTriggerProps;
use wows_toolkit_config::ListingRowElement;
use wows_toolkit_config::ReplayGrouping;
use wows_toolkit_icons::Glyph;
use wows_toolkit_replay_data::columns::ReplayColumn;
use wows_toolkit_replay_data::paths::shown_path;
use wows_toolkit_viewmodel::settings::keys;
use wt_translations::t;
use zgui::component;
use zgui::css;
use zgui::reactive::Callable;
use zgui::reactive::LocalStorage;
use zgui::reactive::RwSignal;
use zgui::reactive::Signal;
use zgui::reactive::StoredValue;
use zgui::reactive::UnsyncCallback;
use zgui::reactive::prelude::Get;
use zgui::reactive::prelude::GetValue;
use zgui::reactive::prelude::Set;
use zgui::reactive::prelude::With;
use zgui::reactive::prelude::WithValue;
use zgui::view;
use zgui::view::AnyView;
use zgui::view::IntoView;
use zgui::view::NodeRef;
use zgui::view::install_stylesheet;
use zgui_ui::ButtonProps;
use zgui_ui::ButtonSize;
use zgui_ui::ButtonVariant;
use zgui_ui::CheckboxProps;
use zgui_ui::Checked;
use zgui_ui::DropdownMenuContentProps;
use zgui_ui::DropdownMenuProps;
use zgui_ui::DropdownMenuTriggerProps;
use zgui_ui::LabelProps;
use zgui_ui::MenuItemProps;
use zgui_ui::PopoverContentProps;
use zgui_ui::PopoverProps;
use zgui_ui::PopoverTriggerProps;
use zgui_ui::SeparatorProps;
use zgui_ui::ToggleGroupItemProps;
use zgui_ui::ToggleGroupProps;
use zgui_ui::ToggleSize;
use zgui_ui::ToggleVariant;
use zgui_ui_primitives::Align;
use zgui_ui_primitives::Binding;
use zgui_ui_primitives::Placement;
use zgui_ui_primitives::Side;

use crate::icons::AppIconProps;
use crate::services::GameDataState;
use crate::services::Services;
use crate::shell::palette::open_replay_file;
use crate::tabs::replays::browser::BrowserEvents;
use crate::tabs::replays::browser::ReplayBrowserEvent;
use crate::tabs::replays::browser::actions;
use crate::tabs::replays::browser::actions::Offer;
use crate::tabs::replays::browser::folders::BrowserControl;
use crate::tabs::stats::session::SessionScopeChoiceProps;
use crate::tabs::stats::session::scope_hint;

const SHEET: &str = "wt-replay-listing-header";

// The options are 300px wide, which is where a long path wraps. They scroll when the window is too
// short to hold them, and their parts keep their height rather than shrinking to fit.
const CSS: &str = css!(
    ".wt-listing-header {
        display: flex;
        flex: none;
        align-items: center;
        gap: 4px;
        padding: 1px 8px;
        border-bottom: 1px solid var(--lui-color-border);
    }
    .wt-listing-header__caption {
        flex: 1;
        min-width: 0;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
        font-size: 14px;
        font-weight: 700;
    }
    .wt-listing-options {
        display: flex;
        flex-direction: column;
        gap: 4px;
        width: 300px;
        padding: 4px;
        overflow-y: auto;
    }
    .wt-listing-options > * { flex: none; }
    .wt-listing-options__path {
        display: flex;
        align-items: flex-start;
        gap: 4px;
        font-size: 12px;
        color: var(--wt-color-text-dim);
    }
    .wt-listing-options__path-text { flex: 1 1 auto; min-width: 0; user-select: text; overflow-wrap: anywhere; }
    .wt-listing-options__item { display: flex; flex-direction: column; gap: 2px; }
    .wt-listing-options__action { width: 100%; justify-content: flex-start; }
    .wt-listing-options__hint { font-size: 12px; color: var(--wt-color-text-dim); }
    .wt-listing-options__title { font-size: 14px; font-weight: 700; }
    .wt-listing-options__check { display: flex; align-items: center; gap: 8px; font-size: 14px; }
    .wt-listing-options__checks { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 4px 8px; }
    .wt-listing-options__checks .wt-listing-options__check { min-width: 0; }"
);

/// The grouping choices, in order.
const GROUPINGS: [ReplayGrouping; 3] = [ReplayGrouping::Date, ReplayGrouping::Ship, ReplayGrouping::None];

#[component]
pub fn ListingHeader(control: BrowserControl, events: BrowserEvents) -> impl IntoView {
    install_stylesheet(SHEET, CSS);
    let locale = Services::current().locale;
    let search_offer = Signal::derive_local(move || {
        locale.track();
        actions::search_offer(control)
    });
    let index_offer = Signal::derive_local(move || {
        locale.track();
        actions::index_offer(control)
    });
    let search_tip =
        Signal::derive_local(move || offer_tip(search_offer.get(), t!("ui-replay-search_these_replays").into_owned()));
    let index_tip =
        Signal::derive_local(move || offer_tip(index_offer.get(), t!("ui-index_folder-tooltip").into_owned()));

    view! {
        row(class = "wt-listing-header", attr:data-testid = "replay-listing-header") {
            text(class = "wt-listing-header__caption") {{locale.text("ui-replay-listing_caption")}}
            HeaderAction(
                glyph = Glyph::Search,
                offer = search_offer,
                tip = search_tip,
                test_id = "replay-listing-search",
                on_press = UnsyncCallback::new(move |()| actions::search_selected_folder(control))
            )
            HeaderAction(
                glyph = Glyph::Database,
                offer = index_offer,
                tip = index_tip,
                test_id = "replay-listing-index",
                on_press = UnsyncCallback::new(move |()| actions::index_selected_folder(control))
            )
            ListingOptions(control = control, events = events)
            OpenMenu(control = control)
        }
    }
}

/// What an action's tooltip says: what it does, or why it is not offered.
fn offer_tip(offer: Offer, enabled: String) -> String {
    match offer {
        Offer::Enabled => enabled,
        Offer::Disabled(reason) => reason,
    }
}

/// An icon action, disabled with the reason as its tooltip when it is not offered.
#[component]
fn HeaderAction(
    glyph: Glyph,
    offer: Signal<Offer, LocalStorage>,
    tip: Signal<String, LocalStorage>,
    test_id: &'static str,
    on_press: UnsyncCallback<()>,
) -> impl IntoView {
    let disabled = Signal::derive_local(move || offer.with(|offer| matches!(offer, Offer::Disabled(_))));

    view! {
        Tooltip {
            TooltipTrigger {
                Button(
                    variant = ButtonVariant::Ghost,
                    size = ButtonSize::IconXs,
                    disabled = disabled,
                    attr:data-testid = test_id,
                    a11y:label = move || tip.get(),
                    on:click = move |_| on_press.run(())
                ) {
                    AppIcon(glyph = glyph)
                }
            }
            TooltipContent {{move || tip.get()}}
        }
    }
}

/// The listing's options: the selected directory's path and the actions on it as a whole,
/// autoload, name anonymization and the session stats' scope, then the grouping, which game modes
/// the group win rates count, the column filters, and which
/// elements a replay row draws.
///
/// Grouping is a row of exclusive toggles rather than a select: a select's list is drawn outside
/// the popover, and a press on it would dismiss the popover before the choice landed.
#[component]
fn ListingOptions(control: BrowserControl, events: BrowserEvents) -> impl IntoView {
    let services = Services::current();
    let shell = control.shell();
    let locale = services.locale;
    let open = RwSignal::new_local(false);
    let events = StoredValue::new_local(events);
    let directory = Signal::derive_local(move || {
        let selected = control.selected.get();
        let listing = control.listings.with(|listings| listings.get(&selected).copied())?;
        listing.directory.get()
    });
    let ready = Signal::derive_local(move || matches!(services.game_data.state(), GameDataState::Ready(_)));
    let tip = locale.text("ui-replay-listing_options");
    let session_hint = Signal::derive_local(move || {
        locale.track();
        scope_hint(services.session)
    });

    let check_game_data = move |_: &mut zgui::view::EventCx<'_, zgui::view::events::Click>| {
        let missing = control.selected_listing().map(|listing| listing.missing_builds()).unwrap_or_default();
        events.with_value(|events| events.send(ReplayBrowserEvent::CheckGameData(missing)));
        open.set(false);
    };
    let path_line = move || directory.get().map(|path| AnyView::new(view! { FolderPathLine(path = path) }));
    let stats = move || {
        let path = directory.get()?;
        let stats_tip = move || {
            locale.track();
            if ready.get() {
                t!("ui-stats-open_directory_stats_tooltip").into_owned()
            } else {
                t!("ui-stats-directory_stats_unavailable").into_owned()
            }
        };
        let path = StoredValue::new_local(path);
        Some(AnyView::new(view! {
            Tooltip {
                TooltipTrigger {
                    Button(
                        variant = ButtonVariant::Ghost,
                        size = ButtonSize::Sm,
                        class = "wt-listing-options__action",
                        disabled = Signal::derive_local(move || !ready.get()),
                        attr:data-testid = "directory-stats",
                        on:click = move |_| {
                            shell.open_directory_stats(path.get_value());
                            open.set(false);
                        }
                    ) {
                        AppIcon(glyph = Glyph::ChartColumn)
                        text {{locale.text("ui-stats-open_directory_stats")}}
                    }
                }
                TooltipContent {{stats_tip}}
            }
        }))
    };
    let auto_load = Signal::derive_local(move || {
        // Unchecked until the settings are read, as the setting's own default is.
        let on = services.settings.read(|settings| settings.auto_load_latest_replay).unwrap_or(false);
        if on { Checked::Yes } else { Checked::No }
    });
    let set_auto_load = move |checked: Checked| {
        let on = checked == Checked::Yes;
        services.settings.edit(keys::AUTO_LOAD_LATEST_REPLAY, |settings| {
            settings.auto_load_latest_replay = on;
            on
        });
    };
    let anonymize = Signal::derive_local(move || {
        // Unchecked until the settings are read, as the setting's own default is.
        let on = services.settings.read(|settings| settings.replay.anonymize_player_names).unwrap_or(false);
        if on { Checked::Yes } else { Checked::No }
    });
    let set_anonymize = move |checked: Checked| {
        services.settings.edit(keys::REPLAY_SETTINGS, |settings| {
            settings.replay.anonymize_player_names = checked == Checked::Yes;
            settings.replay.clone()
        });
    };
    let hide_test_ship_stats = Signal::derive_local(move || {
        // Checked until the settings are read, as the setting's own default is.
        let on = services.settings.read(|settings| settings.replay.hide_test_ship_stats_in_listing).unwrap_or(true);
        if on { Checked::Yes } else { Checked::No }
    });
    let set_hide_test_ship_stats = move |checked: Checked| {
        services.settings.edit(keys::REPLAY_SETTINGS, |settings| {
            settings.replay.hide_test_ship_stats_in_listing = checked == Checked::Yes;
            settings.replay.clone()
        });
    };
    let show_unreadable = Signal::derive_local(move || {
        // Unchecked until the settings are read, as the setting's own default is.
        let on = services.settings.read(|settings| settings.replay.show_replays_without_game_data).unwrap_or(false);
        if on { Checked::Yes } else { Checked::No }
    });
    let set_show_unreadable = move |checked: Checked| {
        services.settings.edit(keys::REPLAY_SETTINGS, |settings| {
            settings.replay.show_replays_without_game_data = checked == Checked::Yes;
            settings.replay.clone()
        });
    };
    let show_unreadable_box = NodeRef::new();
    let show_unreadable_name = NodeRef::new();
    let grouping = Signal::derive_local(move || vec![grouping_value(control.grouping.get()).to_owned()]);
    let set_grouping = move |values: Vec<String>| {
        // A press on the grouping already chosen would leave none; the choice stays.
        let Some(grouping) =
            values.first().and_then(|value| GROUPINGS.into_iter().find(|offered| grouping_value(*offered) == value))
        else {
            return;
        };
        control.grouping.set(grouping);
        services.settings.edit(keys::REPLAY_SETTINGS, |settings| {
            settings.replay.grouping = grouping;
            settings.replay.clone()
        });
    };
    let auto_load_box = NodeRef::new();
    let auto_load_name = NodeRef::new();
    let anonymize_box = NodeRef::new();
    let anonymize_name = NodeRef::new();
    let hide_test_ship_stats_box = NodeRef::new();
    let hide_test_ship_stats_name = NodeRef::new();
    let all_modes = Signal::derive_local(move || {
        // Unchecked until the settings are read, as the setting's own default is.
        let on = services.settings.read(|settings| settings.replay.group_win_rate_all_modes).unwrap_or(false);
        if on { Checked::Yes } else { Checked::No }
    });
    let set_all_modes = move |checked: Checked| {
        services.settings.edit(keys::REPLAY_SETTINGS, |settings| {
            settings.replay.group_win_rate_all_modes = checked == Checked::Yes;
            settings.replay.clone()
        });
    };
    let all_modes_box = NodeRef::new();
    let all_modes_name = NodeRef::new();

    view! {
        Tooltip {
            TooltipTrigger {
                Popover(open = open) {
                    PopoverTrigger(
                        variant = ButtonVariant::Ghost,
                        size = ButtonSize::IconXs,
                        attr:data-testid = "replay-listing-options",
                        a11y:label = tip
                    ) {
                        AppIcon(glyph = Glyph::Settings)
                    }
                    PopoverContent(
                        placement = Placement::new(Side::Bottom, Align::End),
                        class = "wt-listing-options",
                        attr:data-testid = "replay-listing-options-menu"
                    ) {
                        {path_line}
                        column(class = "wt-listing-options__item") {
                            Button(
                                variant = ButtonVariant::Ghost,
                                size = ButtonSize::Sm,
                                class = "wt-listing-options__action",
                                attr:data-testid = "directory-game-data",
                                on:click = check_game_data
                            ) {
                                AppIcon(glyph = Glyph::Download)
                                text {{locale.text("ui-replay-check_game_data")}}
                            }
                            text(class = "wt-listing-options__hint") {{locale.text("ui-replay-check_game_data_tooltip")}}
                        }
                        {stats}
                        Separator()
                        Tooltip {
                            TooltipTrigger {
                                row(class = "wt-listing-options__check") {
                                    Checkbox(
                                        checked = Binding::controlled(auto_load, set_auto_load),
                                        node_ref = auto_load_box,
                                        labelled_by = auto_load_name,
                                        attr:data-testid = "replay-listing-auto-load-latest"
                                    )
                                    Label(node_ref = auto_load_name, control = auto_load_box) {
                                        {locale.text("ui-replay-autoload_latest")}
                                    }
                                }
                            }
                            TooltipContent {{locale.text("ui-replay-autoload_latest_tooltip")}}
                        }
                        Tooltip {
                            TooltipTrigger {
                                row(class = "wt-listing-options__check") {
                                    Checkbox(
                                        checked = Binding::controlled(anonymize, set_anonymize),
                                        node_ref = anonymize_box,
                                        labelled_by = anonymize_name,
                                        attr:data-testid = "replay-listing-anonymize-names"
                                    )
                                    Label(node_ref = anonymize_name, control = anonymize_box) {
                                        {locale.text("ui-replay-anonymize_names")}
                                    }
                                }
                            }
                            TooltipContent {{locale.text("ui-replay-anonymize_names_tooltip")}}
                        }
                        Tooltip {
                            TooltipTrigger {
                                row(class = "wt-listing-options__check") {
                                    Checkbox(
                                        checked = Binding::controlled(hide_test_ship_stats, set_hide_test_ship_stats),
                                        node_ref = hide_test_ship_stats_box,
                                        labelled_by = hide_test_ship_stats_name,
                                        attr:data-testid = "replay-listing-hide-test-ship-stats"
                                    )
                                    Label(node_ref = hide_test_ship_stats_name, control = hide_test_ship_stats_box) {
                                        {locale.text("ui-replay-hide_test_ship_stats")}
                                    }
                                }
                            }
                            TooltipContent {{locale.text("ui-replay-hide_test_ship_stats_tooltip")}}
                        }
                        Tooltip {
                            TooltipTrigger {
                                row(class = "wt-listing-options__check") {
                                    Checkbox(
                                        checked = Binding::controlled(show_unreadable, set_show_unreadable),
                                        node_ref = show_unreadable_box,
                                        labelled_by = show_unreadable_name,
                                        attr:data-testid = "replay-listing-show-without-game-data"
                                    )
                                    Label(node_ref = show_unreadable_name, control = show_unreadable_box) {
                                        {locale.text("ui-replay-show_without_game_data")}
                                    }
                                }
                            }
                            TooltipContent {{locale.text("ui-replay-show_without_game_data_tooltip")}}
                        }
                        Separator()
                        text(class = "wt-listing-options__title") {{locale.text("ui-stats-session_title")}}
                        SessionScopeChoice(test_id = "replay-listing-session-scope")
                        text(class = "wt-listing-options__hint") {{move || session_hint.get()}}
                        Separator()
                        text(class = "wt-listing-options__title") {{locale.text("ui-replay-group_label")}}
                        ToggleGroup(
                            value = Binding::controlled(grouping, set_grouping),
                            variant = ToggleVariant::Outline,
                            size = ToggleSize::Sm,
                            label = t!("ui-replay-group_label").into_owned(),
                            attr:data-testid = "replay-listing-grouping"
                        ) {
                            ToggleGroupItem(value = grouping_value(ReplayGrouping::Date), attr:data-testid = "replay-listing-grouping-date") {
                                {locale.text("ui-replay-group-date")}
                            }
                            ToggleGroupItem(value = grouping_value(ReplayGrouping::Ship), attr:data-testid = "replay-listing-grouping-ship") {
                                {locale.text("ui-replay-group-ship")}
                            }
                            ToggleGroupItem(value = grouping_value(ReplayGrouping::None), attr:data-testid = "replay-listing-grouping-none") {
                                {locale.text("ui-replay-group-none")}
                            }
                        }
                        Tooltip {
                            TooltipTrigger {
                                row(class = "wt-listing-options__check") {
                                    Checkbox(
                                        checked = Binding::controlled(all_modes, set_all_modes),
                                        node_ref = all_modes_box,
                                        labelled_by = all_modes_name,
                                        attr:data-testid = "replay-listing-group-win-rate-all-modes"
                                    )
                                    Label(node_ref = all_modes_name, control = all_modes_box) {
                                        {locale.text("ui-replay-group_win_rate_all_modes")}
                                    }
                                }
                            }
                            TooltipContent {{locale.text("ui-replay-group_win_rate_all_modes_tooltip")}}
                        }
                        Separator()
                        text(class = "wt-listing-options__title") {{locale.text("ui-replay-column_filters")}}
                        ColumnFilterCheck(column = ReplayColumn::RawXp, test_id = "replay-listing-filter-raw-xp")
                        ColumnFilterCheck(column = ReplayColumn::ObservedDamage, test_id = "replay-listing-filter-observed-damage")
                        ColumnFilterCheck(column = ReplayColumn::Heals, test_id = "replay-listing-filter-heals")
                        Separator()
                        text(class = "wt-listing-options__title") {{locale.text("ui-replay-row_elements")}}
                        box(class = "wt-listing-options__checks") {
                            RowElementCheck(element = ListingRowElement::PersonalRating)
                            RowElementCheck(element = ListingRowElement::MatchContribution)
                            RowElementCheck(element = ListingRowElement::Division)
                            RowElementCheck(element = ListingRowElement::Twitch)
                            RowElementCheck(element = ListingRowElement::Damage)
                            RowElementCheck(element = ListingRowElement::Kills)
                            RowElementCheck(element = ListingRowElement::Time)
                        }
                    }
                }
            }
            TooltipContent {{tip}}
        }
    }
}

/// The value a grouping toggle carries.
const fn grouping_value(grouping: ReplayGrouping) -> &'static str {
    match grouping {
        ReplayGrouping::Date => "date",
        ReplayGrouping::Ship => "ship",
        ReplayGrouping::None => "none",
    }
}

/// The selected directory's whole path, selectable for copying, with the path as its tooltip. It
/// wraps rather than truncating.
#[component]
fn FolderPathLine(path: PathBuf) -> impl IntoView {
    let shown = shown_path(&path);
    let tip = shown.clone();

    view! {
        Tooltip {
            TooltipTrigger {
                row(class = "wt-listing-options__path", attr:data-testid = "replay-listing-folder-path", a11y:label = shown.clone()) {
                    AppIcon(glyph = Glyph::Folder)
                    text(class = "wt-listing-options__path-text") {{shown.clone()}}
                }
            }
            TooltipContent {{tip.clone()}}
        }
    }
}

/// One column filter's checkbox, writing the replay settings as it changes.
#[component]
fn ColumnFilterCheck(column: ReplayColumn, test_id: &'static str) -> impl IntoView {
    let services = Services::current();
    let checked = Signal::derive_local(move || {
        // Unchecked until the settings are read; the column follows them once they are.
        Checked::from(services.settings.read(|settings| column.is_visible(&settings.replay)) == Some(true))
    });
    let set = move |checked: Checked| {
        services.settings.edit_replay(|replay| column.set_visible(replay, checked == Checked::Yes));
    };
    let label = column.visibility_label();
    let control = NodeRef::new();
    let name = NodeRef::new();

    view! {
        row(class = "wt-listing-options__check") {
            Checkbox(
                checked = Binding::controlled(checked, set),
                node_ref = control,
                labelled_by = name,
                attr:data-testid = test_id
            )
            Label(node_ref = name, control = control) {{label}}
        }
    }
}

/// One row element's checkbox, writing the replay settings as it changes.
#[component]
fn RowElementCheck(element: ListingRowElement) -> impl IntoView {
    let services = Services::current();
    let checked = Signal::derive_local(move || {
        // Checked until the settings are read, as the setting's own default is.
        let shown =
            services.settings.read(|settings| settings.replay.listing_row_elements.shows(element)).unwrap_or(true);
        if shown { Checked::Yes } else { Checked::No }
    });
    let set = move |checked: Checked| {
        services.settings.edit(keys::REPLAY_SETTINGS, |settings| {
            settings.replay.listing_row_elements.set(element, checked == Checked::Yes);
            settings.replay.clone()
        });
    };
    let label = row_element_label(element);
    let control = NodeRef::new();
    let name = NodeRef::new();

    view! {
        row(class = "wt-listing-options__check") {
            Checkbox(
                checked = Binding::controlled(checked, set),
                node_ref = control,
                labelled_by = name,
                attr:data-testid = row_element_test_id(element)
            )
            Label(node_ref = name, control = control) {{label}}
        }
    }
}

fn row_element_label(element: ListingRowElement) -> String {
    match element {
        ListingRowElement::PersonalRating => t!("ui-replay-row_element_personal_rating"),
        ListingRowElement::MatchContribution => t!("ui-replay-row_element_match_contribution"),
        ListingRowElement::Division => t!("ui-replay-row_element_division"),
        ListingRowElement::Twitch => t!("ui-replay-row_element_twitch"),
        ListingRowElement::Damage => t!("ui-replay-row_element_damage"),
        ListingRowElement::Kills => t!("ui-replay-row_element_kills"),
        ListingRowElement::Time => t!("ui-replay-row_element_time"),
    }
    .into_owned()
}

const fn row_element_test_id(element: ListingRowElement) -> &'static str {
    match element {
        ListingRowElement::PersonalRating => "replay-listing-row-personal-rating",
        ListingRowElement::MatchContribution => "replay-listing-row-match-contribution",
        ListingRowElement::Division => "replay-listing-row-division",
        ListingRowElement::Twitch => "replay-listing-row-twitch",
        ListingRowElement::Damage => "replay-listing-row-damage",
        ListingRowElement::Kills => "replay-listing-row-kills",
        ListingRowElement::Time => "replay-listing-row-time",
    }
}

/// The open actions: one replay file, or a directory of replays opened as a tab of its own.
#[component]
fn OpenMenu(control: BrowserControl) -> impl IntoView {
    let shell = control.shell();
    let locale = shell.services().locale;
    let tip = locale.text("ui-replay-open");

    view! {
        Tooltip {
            TooltipTrigger {
                DropdownMenu {
                    DropdownMenuTrigger(
                        variant = ButtonVariant::Ghost,
                        size = ButtonSize::IconXs,
                        attr:data-testid = "replay-listing-open",
                        a11y:label = tip
                    ) {
                        AppIcon(glyph = Glyph::FolderOpen)
                    }
                    DropdownMenuContent(placement = Placement::new(Side::Bottom, Align::End)) {
                        MenuItem(on_select = UnsyncCallback::new(move |()| open_replay_file(shell))) {
                            {t!("ui-replay-open_file").into_owned()}
                        }
                        MenuItem(on_select = UnsyncCallback::new(move |()| control.browse_folder())) {
                            {t!("ui-replay-open_directory").into_owned()}
                        }
                    }
                }
            }
            TooltipContent {{tip}}
        }
    }
}

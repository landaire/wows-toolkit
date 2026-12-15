//! One listing on screen: its rows, what it says while it has none, the rows' menu and the hover
//! preview.

use std::collections::HashSet;
use std::num::NonZeroU64;
use std::path::Path;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use landaire_ui::BranchClick;
use landaire_ui::Fraction;
use landaire_ui::IndentWidth;
use landaire_ui::LeafLead;
use landaire_ui::LoadingPlacement;
use landaire_ui::LoadingProps;
use landaire_ui::MenuItems;
use landaire_ui::MenuSelection;
use landaire_ui::RowHeight;
use landaire_ui::TABULAR_CLASS;
use landaire_ui::TooltipContentProps;
use landaire_ui::TooltipProps;
use landaire_ui::TooltipTriggerProps;
use landaire_ui::TreeDepth;
use landaire_ui::TreeMenu;
use landaire_ui::TreeProps;
use landaire_ui::TreeRow;
use landaire_ui::TreeStripes;
use wows_toolkit_config::ListingRowElement;
use wows_toolkit_config::ListingRowElements;
use wows_toolkit_config::index::rows::MatchOutcome;
use wows_toolkit_icons::Glyph;
use wows_toolkit_replay_data::browser_tree::GroupRecord;
use wows_toolkit_replay_data::browser_tree::RecordScope;
use wows_toolkit_replay_data::force_reindex::Confirm;
use wows_toolkit_replay_data::paths::shown_path;
use wows_toolkit_viewmodel::listing_row::LineGlyph;
use wows_toolkit_viewmodel::listing_row::LinePart;
use wows_toolkit_viewmodel::personal_rating::BattleRating;
use wows_toolkit_viewmodel::personal_rating::PersonalRatingCategory;
use wows_toolkit_viewmodel::personal_rating::chip_hue;
use wows_toolkit_viewmodel::personal_rating::chip_text;
use wows_toolkit_viewmodel::rating_breakdown::MatchContributionWithheld;
use wows_toolkit_viewmodel::stats::session::SessionScope;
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
use zgui::reactive::prelude::GetValue;
use zgui::reactive::prelude::Update;
use zgui::reactive::prelude::With;
use zgui::reactive::prelude::WithUntracked;
use zgui::reactive::prelude::WithValue;
use zgui::task::spawn_local;
use zgui::view;
use zgui::view::AnyView;
use zgui::view::EventCx;
use zgui::view::ForProps;
use zgui::view::IntoView;
use zgui::view::NodeRef;
use zgui::view::ShowProps;
use zgui::view::events;
use zgui::view::install_stylesheet;
use zgui_ui::AlertDialogActionProps;
use zgui_ui::AlertDialogCancelProps;
use zgui_ui::AlertDialogContentProps;
use zgui_ui::AlertDialogDescriptionProps;
use zgui_ui::AlertDialogFooterProps;
use zgui_ui::AlertDialogHeaderProps;
use zgui_ui::AlertDialogProps;
use zgui_ui::AlertDialogTitleProps;
use zgui_ui::MenuItemProps;
use zgui_ui::MenuLabelProps;
use zgui_ui::MenuSeparatorProps;

use crate::icons::AppIconProps;
use crate::long_job::JobPanicked;
use crate::preview::HoverPreview;
use crate::preview::PreviewTarget;
use crate::preview::card::HoverPreviewCardProps;
use crate::services::GameDataState;
use crate::services::Services;
use crate::shell::Shell;
use crate::tabs::replays::browser::BrowserControl;
use crate::tabs::replays::browser::BrowserEvents;
use crate::tabs::replays::browser::ReplayBrowserEvent;
use crate::tabs::replays::browser::controls;
use crate::tabs::replays::browser::files;
use crate::tabs::replays::browser::listing::Listing;
use crate::tabs::replays::browser::listing::ListingSource;
use crate::tabs::replays::browser::listing::ScanStatus;
use crate::tabs::replays::browser::thumbnails::Thumbnail;
use crate::tabs::replays::browser::thumbnails::Thumbnails;
use crate::tabs::replays::browser::tree::BrowserTree;
use crate::tabs::replays::browser::tree::LeafMc;
use crate::tabs::replays::browser::tree::LeafRow;
use crate::tabs::replays::browser::tree::NodeKey;
use crate::tabs::stats::session::opened_label;
use crate::theme::WinRateBand;
use crate::theme::rating_band_name;

const SHEET: &str = "wt-replay-listing";

/// The dash a leaf shows in place of a rating for a battle no rating applies to.
pub const UNRATED_LEAF_ID: &str = "replay-row-unrated";

/// The dash a leaf shows in place of an MC for a battle MC does not apply to.
pub const UNRATED_MC_LEAF_ID: &str = "replay-row-unrated-mc";

// The row is the theme's font size (12.5px) times 2.8: the
// identity line, the smaller stats line under it, and a little space around both. The
// thumbnail's ground is Ocean's water, so a thumbnail on its way does not flash.
//
// A replay row starts at the list's edge so its outcome edge runs down that edge; its content is
// indented inside the row instead. Only a group row, which has a disclosure, keeps the tree's lead.
// A replay row's content spans the whole row, so the pointer leaving it has left the row.
const CSS: &str = css!(
    ".wt-listing {
        position: relative;
        display: flex;
        flex-direction: column;
        flex: 1;
        min-height: 0;
    }
    .wt-listing .lui-tree-area, .wt-listing .lui-tree { flex: 1; min-height: 0; }
    .wt-listing .lui-tree__row { gap: 0; padding-left: 0; padding-right: 0; }
    .wt-listing .lui-tree__row[data-expanded] { gap: 4px; padding-left: 8px; }
    .wt-listing__state {
        display: flex;
        flex-direction: column;
        gap: 4px;
        padding: 8px;
        font-size: 14px;
    }
    .wt-listing__state-hint { font-size: 12px; color: var(--wt-color-text-dim); }
    .wt-row {
        display: flex;
        flex: 1;
        align-items: center;
        gap: 4px;
        height: 100%;
        min-width: 0;
        padding-right: 8px;
    }
    .wt-row-arrived { animation: wt-row-arrival 1200ms cubic-bezier(0.5, 1, 0.89, 1); }
    [reduced-motion] .wt-row-arrived { animation: none; }
    @keyframes wt-row-arrival {
        from { background-color: color-mix(in srgb, var(--lui-color-accent) 30%, transparent); }
        to { background-color: transparent; }
    }
    .wt-row-pointed { background-color: color-mix(in srgb, var(--lui-color-accent) 16%, transparent); }
    .wt-row__edge { flex: none; width: 3px; align-self: stretch; }
    .wt-row__edge--win { background-color: var(--wt-color-win); }
    .wt-row__edge--loss { background-color: var(--wt-color-loss); }
    .wt-row__edge--draw { background-color: var(--wt-color-draw); }
    .wt-row__thumb-slot { display: flex; flex: none; }
    .wt-row__thumb {
        flex: none;
        width: 27px;
        height: 27px;
        border-radius: 2px;
        overflow: hidden;
        background-color: #06272e;
    }
    .wt-row__thumb--missing {
        background-color: var(--lui-color-widget);
        border: 1px solid var(--lui-color-border);
    }
    .wt-row__thumb image { width: 27px; height: 27px; }
    /* Two lines at the inherited leading overflow the row, so each is held to 16px. */
    .wt-row__lines {
        display: flex;
        flex-direction: column;
        justify-content: center;
        flex: 1;
        min-width: 0;
        overflow: hidden;
        line-height: 16px;
    }
    .wt-row__identity {
        display: flex;
        align-items: center;
        gap: 4px;
        min-width: 0;
    }
    .wt-row__label {
        min-width: 0;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }
    .wt-row__group-label {
        min-width: 0;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
        font-size: 14px;
    }
    .wt-row__group-record { flex: none; display: flex; gap: 4px; font-size: 14px; white-space: nowrap; }
    .wt-row__division { color: var(--wt-color-division); }
    .wt-row__twitch { flex: none; }
    /* As tall as the label's line, so a tagged row lays out as any other. */
    .wt-row__new {
        flex: none;
        padding: 0 4px;
        border-radius: 2px;
        border: 1px solid var(--lui-color-accent);
        font-size: 12px;
        line-height: 14px;
        color: var(--lui-color-accent);
    }
    .wt-row__scores {
        flex: none;
        display: flex;
        flex-direction: column;
        justify-content: center;
        gap: 1px;
        min-width: 52px;
        margin-left: 4px;
    }
    .wt-row__score-slot { display: flex; justify-content: flex-end; height: 13px; }
    .wt-row__score {
        flex: none;
        padding: 0 3px;
        border-radius: 2px;
        font-size: 10px;
        line-height: 13px;
        font-weight: 700;
    }
    .wt-row__stats .wt-row__glyph { width: 1em; height: 1em; margin-right: 3px; }
    .wt-row__stats .wt-row__glyph--later { margin-left: 8px; }
    .wt-row__stats {
        display: flex;
        align-items: center;
        font-size: 12px;
        color: var(--wt-color-text-dim);
        white-space: nowrap;
        overflow: hidden;
    }
    .wt-hover-facts { display: flex; flex-direction: column; max-width: 384px; padding: 2px 4px; }
    .wt-hover-fact { display: flex; gap: 8px; align-items: flex-start; font-size: 12px; }
    .wt-hover-fact__label { flex: none; width: 92px; color: var(--wt-color-text-dim); }
    .wt-hover-fact__value { flex: 1; min-width: 0; }
    .wt-row__unreadable-icon { flex: none; margin: 0 8px; color: var(--wt-color-error); }
    .wt-row__unreadable-error { font-size: 12px; color: var(--wt-color-error); white-space: nowrap; overflow: hidden; }"
);

/// The row height: the theme font size of 12.5px times 2.8.
const ROW_HEIGHT: RowHeight = RowHeight(35.0);

/// What a listing shows: its rows, or what it is doing until it has them.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Shown {
    Scan,
    NoInstall,
    Empty(PathBuf),
    Failed(JobPanicked),
    /// The install's rows wait on the game data that names their ships, of the version the
    /// install says, when it says one.
    GameData(Option<String>),
    Rows,
}

/// The handles a replay row reads beyond its own facts.
#[derive(Clone, Copy)]
struct LeafSources {
    listing: Listing,
    control: BrowserControl,
    thumbnails: Thumbnails,
}

/// One listing: its rows once it has some, what it is doing until then.
#[component]
pub fn ListingView(listing: Listing, events: BrowserEvents) -> impl IntoView {
    install_stylesheet(SHEET, CSS);
    let services = Services::current();
    let preview = HoverPreview::new();
    let thumbnails = Thumbnails::new();
    follow_thumbnails(listing, thumbnails, services);

    // Only a change of what is shown builds the body again, so the rows stay as they are while
    // replays land and the game data changes under them.
    let shown = Memo::new(move |_| {
        let install = listing.source.with(|source| *source == ListingSource::Install);
        match listing.status.get() {
            ScanStatus::Loading => Shown::Scan,
            ScanStatus::NoInstall => Shown::NoInstall,
            ScanStatus::Empty(dir) => Shown::Empty(dir),
            ScanStatus::Failed(err) => Shown::Failed(err),
            ScanStatus::Loaded => match services.game_data.state() {
                GameDataState::Loading { version } if install => Shown::GameData(version),
                _ => Shown::Rows,
            },
        }
    });
    let body = move || match shown.get() {
        Shown::Scan => AnyView::new(view! { ScanLoading(listing = listing) }),
        Shown::NoInstall => AnyView::new(view! {
            box(class = "wt-listing__state", attr:data-testid = "replay-listing-no-install") {
                // Not in the catalog, so it is English in every locale.
                text(class = "wt-listing__state-hint") {"World of Warships directory is not set"}
            }
        }),
        Shown::Empty(dir) => AnyView::new(view! {
            column(class = "wt-listing__state", attr:data-testid = "replay-listing-empty") {
                text {{t!("ui-replay-no_replays_in", folder = shown_path(&dir)).into_owned()}}
                text(class = "wt-listing__state-hint") {{t!("ui-replay-drop_folder_hint").into_owned()}}
            }
        }),
        Shown::Failed(err) => AnyView::new(view! {
            box(class = "wt-listing__state", attr:data-testid = "replay-listing-failed") {
                text {{t!("ui-replay-listing_failed", reason = err.report.to_string()).into_owned()}}
            }
        }),
        Shown::GameData(version) => {
            let said = match version {
                Some(version) => t!("ui-replay-loading_game_data_version", version = version).into_owned(),
                None => t!("ui-replay-loading_game_data").into_owned(),
            };
            AnyView::new(view! {
                Loading(label = said, placement = LoadingPlacement::Top, attr:data-testid = "replay-listing-loading")
            })
        }
        Shown::Rows => AnyView::new(view! {
            ListingRows(listing = listing, events = events.clone(), preview = preview, thumbnails = thumbnails)
        }),
    };
    let facts = move || {
        let path = preview.watched()?;
        let hover = listing.tree.with(|tree| tree.leaf(&path).map(|leaf| leaf.hover.clone()))?;
        Some(view! {
            column(class = "wt-hover-facts") {
                for fact in move || hover.clone(), key = |fact: &wows_toolkit_viewmodel::listing_row::HoverFact| fact.label.clone() {
                    row(class = "wt-hover-fact") {
                        text(class = "wt-hover-fact__label") {{fact.label}}
                        text(class = "wt-hover-fact__value") {{fact.value}}
                    }
                }
            }
        })
    };

    let area = NodeRef::new();

    view! {
        column(class = "wt-listing", node_ref = area, attr:data-testid = "replay-listing", on:pointer_leave = move |_| preview.leave()) {
            {body}
            HoverPreviewCard(preview = preview, beyond = area) {
                {facts}
            }
        }
    }
}

/// Keeps the thumbnails of the listed maps loaded from the newest build open.
fn follow_thumbnails(listing: Listing, thumbnails: Thumbnails, services: Services) {
    let effect = RenderEffect::new(move |_| {
        let cache = services.game_data.cache();
        // The newest build changes as builds load, which the state follows.
        let _ = services.game_data.state();
        let spaces: HashSet<String> =
            listing.files.with(|files| files.iter().map(|file| file.listed.map_name.clone()).collect());
        thumbnails.want(cache.as_ref(), spaces);
    });
    on_cleanup_local(move || drop(effect));
}

/// The scan's wait, with how far it has read once it knows how much there is.
#[component]
fn ScanLoading(listing: Listing) -> impl IntoView {
    let caption = move || match listing.progress.get() {
        Some(progress) if progress.total > 0 => {
            t!("ui-replay-scanning_count", done = progress.done, total = progress.total).into_owned()
        }
        _ => t!("ui-replay-scanning").into_owned(),
    };
    let fraction = move || {
        let progress = listing.progress.get()?;
        let total = NonZeroU64::new(progress.total as u64)?;
        Some(Fraction::of(progress.done as u64, total))
    };
    let counted = Memo::new(move |_| fraction().is_some());

    move || {
        let label = Signal::derive_local(caption);
        if counted.get() {
            // A scan restarted without a count remounts the indeterminate bar.
            let done = Signal::derive_local(move || fraction().unwrap_or(Fraction::NONE));
            AnyView::new(view! {
                Loading(label = label, done = done, placement = LoadingPlacement::Top, attr:data-testid = "replay-listing-scan")
            })
        } else {
            AnyView::new(view! {
                Loading(label = label, placement = LoadingPlacement::Top, attr:data-testid = "replay-listing-scan")
            })
        }
    }
}

/// The rows, as a tree grouped the way the reader chose.
#[component]
fn ListingRows(
    listing: Listing,
    events: BrowserEvents,
    preview: HoverPreview,
    thumbnails: Thumbnails,
) -> impl IntoView {
    let shell = Shell::current();
    let services = Services::current();
    let model: Signal<Rc<BrowserTree>, LocalStorage> = listing.tree.into();
    // Every element is shown until the settings are read, as the setting's own default is.
    let elements =
        Memo::new(move |_| services.settings.read(|settings| settings.replay.listing_row_elements).unwrap_or_default());
    let control = events.control;
    let activate_events = events.clone();
    // Enter or a double-click opens a replay, and opens or closes a group, as a click on it does.
    let on_activate = UnsyncCallback::new(move |key: NodeKey| match key {
        NodeKey::Leaf(path) => activate_events.send(ReplayBrowserEvent::Open(path)),
        group @ NodeKey::Group(_) => listing.expanded.update(|expanded| {
            if !expanded.remove(&group) {
                expanded.insert(group);
            }
        }),
        NodeKey::Unreadable(_) => {}
    });
    let menu_events = events.clone();
    // The selection marks the open replay, and the menu acts on its own row without moving it.
    let menu = TreeMenu::new(move |key: &NodeKey| row_menu(shell, listing, menu_events.clone(), key))
        .with_selection(MenuSelection::Keep);

    view! {
        Tree(
            model = model,
            row = move |row: TreeRow<NodeKey>| row_view(listing, control, preview, thumbnails, elements, row),
            row_height = ROW_HEIGHT,
            expanded = listing.expanded,
            selection = listing.selection,
            memory = listing.kept,
            branch_click = BranchClick::SelectAndToggle,
            stripes = TreeStripes::Leaves,
            leaf_lead = LeafLead::Nothing,
            indent = IndentWidth(0.0),
            guides = false,
            sticky_branches = true,
            on_activate = on_activate,
            context_menu = menu,
            label = t!("ui-replay-listing_caption").into_owned(),
            attr:data-testid = "replay-listing-rows"
        )
    }
}

fn row_view(
    listing: Listing,
    control: BrowserControl,
    preview: HoverPreview,
    thumbnails: Thumbnails,
    elements: Memo<ListingRowElements>,
    row: TreeRow<NodeKey>,
) -> AnyView {
    match row.key {
        NodeKey::Group(id) => {
            let title_id = id.clone();
            let title = move || {
                listing.tree.with(|tree| tree.group(&title_id).map(|group| group.title.clone()).unwrap_or_default())
            };
            let record =
                move || listing.tree.with(|tree| tree.group(&id).and_then(|group| group.record)).map(group_record_view);
            AnyView::new(view! {
                row(class = "wt-row") {
                    text(class = "wt-row__group-label") {{title}}
                    {record}
                }
            })
        }
        NodeKey::Leaf(path) => {
            let anchor = row.anchor;
            let depth = row.depth;
            let leaf_path = path.clone();
            let left_path = path.clone();
            // A row made while it glows, as when another landing moves it, carries on its fade.
            // Taken once per row: the row is kept while its facts change, and a new delay would
            // move its running fade on.
            let glowed = listing.glow_elapsed(&path);
            let content = move || {
                let leaf = listing.tree.with(|tree| tree.leaf(&leaf_path).cloned())?;
                let elements = elements.get();
                let sources = LeafSources { listing, control, thumbnails };
                Some(leaf_view(sources, leaf_path.clone(), leaf, elements, depth, glowed))
            };
            let enter = move |_: &mut EventCx<'_, events::PointerEnter>| {
                let map_name = listing.tree.with_untracked(|tree| tree.leaf(&path).map(|leaf| leaf.map_name.clone()));
                preview.enter(PreviewTarget { path: path.clone(), map_name, anchor });
            };
            // A group header has no preview, so leaving a replay row for anything but another
            // ends it. Moving onto the next row enters it in the same pointer move, so the leave
            // waits for the move and ends only a preview still on this row.
            let leave = move |_: &mut EventCx<'_, events::PointerLeave>| {
                let path = left_path.clone();
                spawn_local(async move {
                    if preview.watched_untracked().as_deref() == Some(path.as_path()) {
                        preview.leave();
                    }
                });
            };
            AnyView::new(view! {
                box(class = "wt-row-host", style:display = "contents", on:pointer_enter = enter, on:pointer_leave = leave) {
                    {content}
                }
            })
        }
        NodeKey::Unreadable(path) => {
            let content = move || {
                let unreadable = listing.tree.with(|tree| tree.unreadable(&path).cloned())?;
                let said = t!("ui-replay_folders-unreadable_replay", error = unreadable.error).into_owned();
                Some(view! {
                    row(class = "wt-row", attr:data-testid = format!("replay-row-unreadable-{}", path.display())) {
                        AppIcon(glyph = Glyph::TriangleAlert, class = "wt-row__unreadable-icon")
                        column(class = "wt-row__lines") {
                            text(class = "wt-row__label") {{unreadable.label}}
                            text(class = "wt-row__unreadable-error") {{said}}
                        }
                    }
                })
            };
            AnyView::new(view! { box(class = "wt-row-host", style:display = "contents") {{content}} })
        }
    }
}

/// What a replay row draws: the outcome edge, the map, the identity line with its tags and the
/// stats line, less the elements the reader hides. The map is set in by `depth`, since the tree
/// indents nothing. `glowed` is how long the row had glowed when it was made. The row is tinted
/// while the pointer is on the title of its replay's open tab.
fn leaf_view(
    sources: LeafSources,
    path: PathBuf,
    leaf: LeafRow,
    elements: ListingRowElements,
    depth: TreeDepth,
    glowed: Option<Duration>,
) -> AnyView {
    // Under a group the map starts 24px in from the edge.
    const LEVEL_INSET: f32 = 17.0;

    let LeafSources { listing, control, thumbnails } = sources;

    let edge = match leaf.outcome {
        MatchOutcome::Win => "wt-row__edge wt-row__edge--win",
        MatchOutcome::Loss => "wt-row__edge wt-row__edge--loss",
        MatchOutcome::Draw => "wt-row__edge wt-row__edge--draw",
        MatchOutcome::Unknown => "wt-row__edge",
    };
    let (tagged_path, glow_path, pointed_path) = (path.clone(), path.clone(), path.clone());
    let tagged = Signal::derive_local(move || listing.arrivals.with(|arrivals| arrivals.contains(&tagged_path)));
    let glowing = Signal::derive_local(move || listing.glowing.with(|glowing| glowing.contains(&glow_path)));
    let pointed = Signal::derive_local(move || control.is_pointed(&pointed_path));
    let glow_delay = glowed.map(|elapsed| format!("-{}ms", elapsed.as_millis()));
    let space = leaf.map_name.clone();
    let thumb = move || match thumbnails.get(&space) {
        Some(Thumbnail::Ready(bytes)) => AnyView::new(view! {
            box(class = "wt-row__thumb") { image(src = bytes.url()) }
        }),
        Some(Thumbnail::Missing) => AnyView::new(view! { box(class = "wt-row__thumb wt-row__thumb--missing") }),
        Some(Thumbnail::Loading) | None => AnyView::new(view! { box(class = "wt-row__thumb") }),
    };
    let division = (leaf.in_division && elements.division)
        .then(|| view! { AppIcon(glyph = Glyph::Users, class = "wt-row__division") });
    // The players and their logins are on the hover card, beside the division mates.
    let twitch = (leaf.in_twitch_chat && elements.twitch).then(|| {
        view! {
            AppIcon(
                glyph = Glyph::Twitch,
                label = t!("ui-replay-hover-twitch").into_owned(),
                class = "wt-row__twitch",
                attr:data-testid = "replay-row-twitch"
            )
        }
    });
    let rating_chip = |id: &'static str, name: &str, value: f64| {
        let said = format!("{name} {value:.0}");
        let style = rating_style(PersonalRatingCategory::from_pr(value));
        AnyView::new(view! {
            text(
                class = format!("wt-row__score {TABULAR_CLASS}"),
                style = style,
                attr:data-rating = id,
                a11y:label = said.clone()
            ) {{said.clone()}}
        })
    };
    let unrated_chip = |id: &'static str, test_id: &'static str, hover: String| {
        let said = hover.clone();
        AnyView::new(view! {
            Tooltip {
                TooltipTrigger {
                    text(
                        class = format!("wt-row__score {TABULAR_CLASS}"),
                        attr:data-testid = test_id,
                        attr:data-rating = id,
                        a11y:label = said
                    ) {"-"}
                }
                TooltipContent {{hover.clone()}}
            }
        })
    };
    let pr_name = t!("ui-replay-column-personal_rating");
    let pr = match leaf.personal_rating.filter(|_| elements.personal_rating) {
        Some(BattleRating::Rated(rating)) => Some(rating_chip("pr", &pr_name, rating.pr)),
        Some(BattleRating::Unrated) => {
            Some(unrated_chip("pr", UNRATED_LEAF_ID, t!("ui-personal_rating-unrated_hover").into_owned()))
        }
        None => None,
    };
    let mc = match leaf.match_contribution.filter(|_| elements.match_contribution) {
        Some(LeafMc::Rated(value)) => Some(rating_chip("mc", &t!("ui-replay-column-match_contribution"), value)),
        Some(LeafMc::Unrated) => {
            Some(unrated_chip("mc", UNRATED_MC_LEAF_ID, MatchContributionWithheld::UnratedBattle.explanation()))
        }
        None => None,
    };
    // PR keeps the upper slot and MC the lower one, so each lines up with its own kind across rows.
    // A hidden kind gives up its slot, so the other sits centred in every row.
    let scores = (pr.is_some() || mc.is_some()).then(|| {
        let pr_slot = elements
            .personal_rating
            .then(|| view! { box(class = "wt-row__score-slot") {{pr.map(IntoView::into_view)}} });
        let mc_slot = elements
            .match_contribution
            .then(|| view! { box(class = "wt-row__score-slot") {{mc.map(IntoView::into_view)}} });
        view! {
            column(class = "wt-row__scores") {
                {pr_slot.map(IntoView::into_view)}
                {mc_slot.map(IntoView::into_view)}
            }
        }
    });
    // With the whole line hidden the identity line sits alone, centred on the map.
    let shown_parts = if elements.shows_stats_line() { shown_stats(leaf.stats, elements) } else { Vec::new() };
    let stats = (!shown_parts.is_empty()).then(|| {
        let parts: Vec<AnyView> = shown_parts
            .into_iter()
            .enumerate()
            .map(|(at, part)| match part {
                // The figures are spaced by their glyphs' margins, not by the spaces around them.
                LinePart::Text(text) => AnyView::new(view! { text(class = "wt-row__part") {{text.trim().to_owned()}} }),
                LinePart::Glyph(glyph) => {
                    let class = if at == 0 { "wt-row__glyph" } else { "wt-row__glyph wt-row__glyph--later" };
                    AnyView::new(view! { AppIcon(glyph = line_glyph(glyph), class = class) })
                }
            })
            .collect();
        view! { row(class = "wt-row__stats") {{parts}} }
    });
    let inset = format!("{}px", depth.0 as f32 * LEVEL_INSET);

    AnyView::new(view! {
        row(
            class = "wt-row",
            class:wt-row-arrived = glowing,
            class:wt-row-pointed = pointed,
            style:animation-delay = move || glow_delay.clone(),
            attr:data-testid = format!("replay-row-{}", path.display())
        ) {
            box(class = edge)
            box(class = "wt-row__thumb-slot", style:margin-left = inset) {{thumb}}
            column(class = "wt-row__lines") {
                row(class = "wt-row__identity") {
                    text(class = "wt-row__label") {{leaf.label}}
                    {division.map(IntoView::into_view)}
                    {twitch.map(IntoView::into_view)}
                    Show(when = move || tagged.get()) {
                        text(class = "wt-row__new", attr:data-testid = "replay-row-new") {{t!("ui-replay-new_tag").into_owned()}}
                    }
                }
                {stats.map(IntoView::into_view)}
            }
            {scores.map(IntoView::into_view)}
        }
    })
}

/// The stats line's parts for the elements the reader shows. A figure is the glyph that introduces
/// it and the text after it. A note before any glyph, which says the replay is not indexed, stands
/// in for the figures and is kept.
fn shown_stats(parts: Vec<LinePart>, elements: ListingRowElements) -> Vec<LinePart> {
    let mut figure: Option<LineGlyph> = None;
    let mut shown = Vec::with_capacity(parts.len());
    for part in parts {
        if let LinePart::Glyph(glyph) = part {
            figure = Some(glyph);
        }
        if figure.is_none_or(|glyph| elements.shows(line_element(glyph))) {
            shown.push(part);
        }
    }

    shown
}

/// The icon a stats-line glyph is drawn as.
const fn line_glyph(glyph: LineGlyph) -> Glyph {
    match glyph {
        LineGlyph::Clock => Glyph::Clock,
        LineGlyph::Crosshair => Glyph::Crosshair,
        LineGlyph::Sword => Glyph::Sword,
    }
}

/// The row element the figure a stats-line glyph introduces belongs to.
const fn line_element(glyph: LineGlyph) -> ListingRowElement {
    match glyph {
        LineGlyph::Clock => ListingRowElement::Time,
        LineGlyph::Crosshair => ListingRowElement::Damage,
        LineGlyph::Sword => ListingRowElement::Kills,
    }
}

/// The rating chip's colours: the band's text colour on its hue at 46/255, through the theme's
/// properties, falling back to the dark theme's values.
fn rating_style(category: PersonalRatingCategory) -> String {
    let band = rating_band_name(category);
    let text = chip_text(category, true);
    let hue = chip_hue(category);

    format!(
        "color: var(--wt-pr-{band}-text, #{text:06x}); \
         background-color: color-mix(in srgb, var(--wt-pr-{band}-hue, #{hue:06x}) 18%, transparent);"
    )
}

/// A group's wins and losses, then its win rate. A record of Random and Ranked battles alone is
/// drawn in its account win rate band; the bands are calibrated for Random battles, so a record of
/// every mode is not.
fn group_record_view(record: GroupRecord) -> AnyView {
    let band = match record.scope() {
        RecordScope::Rated => Some(WinRateBand::from_rate(record.win_rate())),
        RecordScope::AllModes => None,
    };
    let band_name = band.as_ref().map(|band| band.name.clone());
    let color = band.map(|band| band.color);

    AnyView::new(view! {
        row(class = "wt-row__group-record") {
            text(class = "wt-row__group-tally") {{format!("- {}", record.tally_text())}}
            text(class = "wt-row__group-rate", attr:data-band = band_name, style:color = color) {{record.rate_text()}}
        }
    })
}

/// The menu a secondary click on `key` opens. A group with no replays under it has none.
fn row_menu(shell: Shell, listing: Listing, events: BrowserEvents, key: &NodeKey) -> Option<MenuItems> {
    match key {
        NodeKey::Group(id) => {
            let paths = listing.tree.with_untracked(|tree| tree.group(id).map(|group| group.paths.clone()))?;
            if paths.is_empty() {
                return None;
            }
            Some(MenuItems::new(move || group_menu(shell, listing, events.clone(), paths.clone())))
        }
        NodeKey::Leaf(path) => {
            let path = path.to_path_buf();
            Some(MenuItems::new(move || leaf_menu(shell, listing, events.clone(), &path)))
        }
        NodeKey::Unreadable(path) => {
            let (listed, revealed) = (path.to_path_buf(), path.to_path_buf());
            Some(MenuItems::new(move || {
                let (listed, revealed) = (listed.clone(), revealed.clone());
                view! {
                    MenuItem(inset = true, on_select = UnsyncCallback::new(move |()| files::copy_paths(shell, std::slice::from_ref(&listed)))) {
                        {t!("ui-replay-context-copy_path").into_owned()}
                    }
                    MenuItem(on_select = UnsyncCallback::new(move |()| wows_toolkit_services::child_process::reveal_in_file_manager(&revealed))) {
                        AppIcon(glyph = Glyph::FolderOpen) {}
                        {t!("ui-replay-context-show_in_explorer").into_owned()}
                    }
                }
            }))
        }
    }
}

fn group_menu(shell: Shell, listing: Listing, events: BrowserEvents, paths: Vec<PathBuf>) -> impl IntoView {
    let count = paths.len();
    let (copied, listed, reindexed) = (paths.clone(), paths.clone(), paths.clone());
    let label = move |key: &str| t!(key, count = count).into_owned();
    let send = {
        let events = events.clone();
        move |event: ReplayBrowserEvent| {
            let events = events.clone();
            UnsyncCallback::new(move |()| events.send(event.clone()))
        }
    };
    let set_session = {
        let (events, paths) = (events.clone(), paths.clone());
        UnsyncCallback::new(move |()| {
            let (events, paths) = (events.clone(), paths.clone());
            confirm(
                shell,
                t!("ui-replay-context-set_session_stats", count = count).into_owned(),
                t!("confirm-set_as_session_stats").into_owned(),
                move || events.send(ReplayBrowserEvent::SessionStats { paths: paths.clone(), replace: true }),
            );
        })
    };
    let unavailable = session_unavailable();
    let session_off = unavailable.is_some();

    view! {
        MenuItem(on_select = send(ReplayBrowserEvent::RenderManyToVideo(paths.clone()))) {
            AppIcon(glyph = Glyph::Download) {}
            {label("ui-replay-context-render_to_video")}
        }
        MenuItem(on_select = send(ReplayBrowserEvent::RenderManyToClipboard(paths.clone()))) {
            AppIcon(glyph = Glyph::Clipboard) {}
            {label("ui-replay-context-render_to_clipboard")}
        }
        MenuItem(on_select = send(ReplayBrowserEvent::GenerateStatsCard(paths.clone()))) {
            AppIcon(glyph = Glyph::ChartColumn) {}
            {label("ui-replay-context-generate_stats_card")}
        }
        MenuSeparator()
        MenuItem(on_select = UnsyncCallback::new(move |()| files::copy_replay_files(shell.toasts(), &copied))) {
            {label("ui-replay-context-copy_replays")}
        }
        MenuItem(on_select = UnsyncCallback::new(move |()| files::copy_paths(shell, &listed))) {
            {label("ui-replay-context-copy_paths")}
        }
        MenuItem(disabled = session_off, on_select = set_session) {
            {label("ui-replay-context-set_session_stats")}
        }
        MenuItem(disabled = session_off, on_select = send(ReplayBrowserEvent::SessionStats { paths, replace: false })) {
            {label("ui-replay-context-add_session_stats")}
        }
        {unavailable.map(session_unavailable_line)}
        MenuSeparator()
        MenuItem(on_select = UnsyncCallback::new(move |()| events.force_reindex(listing, &reindexed, Confirm::Always))) {
            {label("ui-reindex-context")}
        }
    }
}

fn leaf_menu(shell: Shell, listing: Listing, events: BrowserEvents, path: &Path) -> AnyView {
    let selection = listing.selected_paths();
    // Acting on the selection only when the row is part of it: a secondary click elsewhere acts
    // on that row alone.
    let batch =
        if selection.len() > 1 && selection.iter().any(|selected| selected == path) { selection } else { Vec::new() };
    let session = if batch.is_empty() { vec![path.to_path_buf()] } else { batch.clone() };
    let count = session.len();
    let path = path.to_path_buf();
    let has_game_data = Services::current().game_data.cache_untracked().is_some();

    let item = {
        let events = events.clone();
        move |glyph: Option<Glyph>, label: String, event: ReplayBrowserEvent| {
            let events = events.clone();
            view! {
                MenuItem(inset = glyph.is_none(), on_select = UnsyncCallback::new(move |()| events.send(event.clone()))) {
                    {glyph.map(|glyph| view! { AppIcon(glyph = glyph) }.into_view())}
                    {label}
                }
            }
        }
    };
    let batch_items = (!batch.is_empty()).then(|| {
        let many = batch.len();
        let (copied, listed) = (batch.clone(), batch.clone());
        view! {
            MenuItem(inset = true, on_select = UnsyncCallback::new(move |()| files::copy_replay_files(shell.toasts(), &copied))) {
                {t!("ui-replay-context-copy_replays", count = many).into_owned()}
            }
            MenuItem(inset = true, on_select = UnsyncCallback::new(move |()| files::copy_paths(shell, &listed))) {
                {t!("ui-replay-context-copy_paths", count = many).into_owned()}
            }
            {item(Some(Glyph::Download), t!("ui-replay-context-render_to_video", count = many).into_owned(), ReplayBrowserEvent::RenderManyToVideo(batch.clone()))}
            {item(Some(Glyph::Clipboard), t!("ui-replay-context-render_to_clipboard", count = many).into_owned(), ReplayBrowserEvent::RenderManyToClipboard(batch.clone()))}
            {item(Some(Glyph::ChartColumn), t!("ui-replay-context-generate_stats_card", count = many).into_owned(), ReplayBrowserEvent::GenerateStatsCard(batch.clone()))}
            MenuSeparator()
        }
    });
    // A batch is rendered and summed up from the items above; a lone row acts on itself.
    let single_items = batch.is_empty().then(|| {
        view! {
            {item(Some(Glyph::Download), t!("ui-replay-context-render_to_video", count = 1).into_owned(), ReplayBrowserEvent::RenderManyToVideo(vec![path.to_path_buf()]))}
            {item(Some(Glyph::Clipboard), t!("ui-replay-context-render_to_clipboard", count = 1).into_owned(), ReplayBrowserEvent::RenderManyToClipboard(vec![path.to_path_buf()]))}
            {item(Some(Glyph::ChartColumn), t!("ui-replay-context-generate_stats_card", count = 1).into_owned(), ReplayBrowserEvent::GenerateStatsCard(vec![path.to_path_buf()]))}
        }
    });

    let set_label = t!("ui-replay-context-set_session_stats", count = count).into_owned();
    let add_label = t!("ui-replay-context-add_session_stats", count = count).into_owned();
    let set_session = {
        let events = events.clone();
        let paths = session.clone();
        UnsyncCallback::new(move |()| {
            let events = events.clone();
            let paths = paths.clone();
            confirm(
                shell,
                t!("ui-replay-context-set_session_stats", count = count).into_owned(),
                t!("confirm-set_as_session_stats").into_owned(),
                move || events.send(ReplayBrowserEvent::SessionStats { paths: paths.clone(), replace: true }),
            );
        })
    };
    let reindex = {
        let events = events.clone();
        let paths = session.clone();
        UnsyncCallback::new(move |()| events.force_reindex(listing, &paths, Confirm::WhenNotPlain))
    };
    let (copied, listed, revealed) = (path.clone(), path.clone(), path.clone());
    let controls = has_game_data.then(|| {
        view! {
            MenuItem(inset = true, on_select = UnsyncCallback::new(move |()| controls::show(shell))) {
                {t!("ui-replay-context-show_replay_controls").into_owned()}
            }
        }
    });
    let in_game = {
        let replay = path.clone();
        let blocked = Signal::derive_local(move || files::in_game_block(shell));
        view! {
            MenuItem(
                inset = true,
                disabled = Signal::derive_local(move || blocked.get().is_some()),
                on_select = UnsyncCallback::new(move |()| files::ask_to_open_in_game(shell, replay.clone()))
            ) {
                {t!("ui-replay-context-open_in_game").into_owned()}
            }
            {move || blocked.get().map(|block| AnyView::new(view! {
                MenuLabel(attr:data-testid = "replay-open-in-game-unavailable") {{block.reason()}}
            }))}
        }
    };
    let unavailable = session_unavailable();
    let session_off = unavailable.is_some();
    let added = session.clone();

    AnyView::new(view! {
        {batch_items.map(IntoView::into_view)}
        {item(None, t!("ui-collab-open").into_owned(), ReplayBrowserEvent::Open(path.clone()))}
        {item(Some(Glyph::AppWindow), t!("ui-replay-context-open_in_new_tab").into_owned(), ReplayBrowserEvent::OpenInNewTab(path.clone()))}
        {item(Some(Glyph::Play), t!("ui-replay-context-render_replay").into_owned(), ReplayBrowserEvent::RenderReplay(path.clone()))}
        {item(Some(Glyph::SquareArrowOutUpRight), t!("ui-replay-context-share_on_shipbuilds").into_owned(), ReplayBrowserEvent::ShareOnShipBuilds(path.clone()))}
        {single_items.map(IntoView::into_view)}
        MenuSeparator()
        MenuItem(disabled = session_off, on_select = set_session) {{set_label}}
        MenuItem(disabled = session_off, on_select = UnsyncCallback::new(move |()| events.send(ReplayBrowserEvent::SessionStats { paths: added.clone(), replace: false }))) {{add_label}}
        {unavailable.map(session_unavailable_line)}
        MenuItem(on_select = reindex) {{t!("ui-reindex-context", count = count).into_owned()}}
        MenuSeparator()
        MenuItem(inset = true, on_select = UnsyncCallback::new(move |()| files::copy_replay_files(shell.toasts(), std::slice::from_ref(&copied)))) {
            {t!("ui-replay-context-copy_replays", count = 1).into_owned()}
        }
        MenuItem(inset = true, on_select = UnsyncCallback::new(move |()| files::copy_paths(shell, std::slice::from_ref(&listed)))) {
            {t!("ui-replay-context-copy_path").into_owned()}
        }
        MenuItem(on_select = UnsyncCallback::new(move |()| wows_toolkit_services::child_process::reveal_in_file_manager(&revealed))) {
            AppIcon(glyph = Glyph::FolderOpen) {}
            {t!("ui-replay-context-show_in_explorer").into_owned()}
        }
        {controls.map(IntoView::into_view)}
        {in_game}
    })
}

/// Why Set and Add are not offered: they change the saved session, which a session since the app
/// opened leaves alone. `None` while the session is the saved one.
fn session_unavailable() -> Option<String> {
    let session = Services::current().session;
    if session.scope_untracked() != SessionScope::SinceAppOpened {
        return None;
    }

    Some(t!("ui-stats-session_set_add_unavailable", time = opened_label(session.opened())).into_owned())
}

fn session_unavailable_line(reason: String) -> AnyView {
    AnyView::new(view! {
        MenuLabel(attr:data-testid = "replay-session-unavailable") {{reason}}
    })
}

/// Asks before running `then`, with a Cancel beside it.
pub(super) fn confirm(shell: Shell, title: String, description: String, then: impl Fn() + 'static) {
    let then: Rc<dyn Fn()> = Rc::new(then);
    shell.dialogs.open(move |handle| {
        let open = zgui::reactive::RwSignal::new_local(true);
        let (title, description) = (StoredValue::new_local(title.clone()), StoredValue::new_local(description.clone()));
        let then = StoredValue::new_local(Rc::clone(&then));
        AnyView::new(view! {
            AlertDialog(open = open, on_open_change = handle.on_open_change()) {
                AlertDialogContent(attr:data-testid = "replay-listing-confirm") {
                    AlertDialogHeader {
                        AlertDialogTitle {{title.get_value()}}
                        AlertDialogDescription {{description.get_value()}}
                    }
                    AlertDialogFooter {
                        AlertDialogCancel {{t!("ui-buttons-no").into_owned()}}
                        AlertDialogAction(on:click = move |_| then.with_value(|then| then())) {{t!("ui-buttons-yes").into_owned()}}
                    }
                }
            }
        })
    });
}

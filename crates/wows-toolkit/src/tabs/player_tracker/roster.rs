//! The selected session match: its two teams, statistics, previous encounters, and Twitch sightings.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use jiff::Timestamp;
use landaire_ui::LoadingLineProps;
use landaire_ui::LoadingPace;
use landaire_ui::LoadingProps;
use landaire_ui::TABULAR_CLASS;
use landaire_ui::TooltipContentProps;
use landaire_ui::TooltipProps;
use landaire_ui::TooltipTriggerProps;
use wows_core::pseudonym::NameDisplay;
use wows_core::rating_scope::RatingScope;
use wows_replays::types::AccountId;
use wows_toolkit_config::index::rows::TwitchHistory;
use wows_toolkit_icons::Glyph;
use wows_toolkit_replay_data::replay_dir::scan_folder;
use wows_toolkit_replay_data::replay_folder::ReplayFolder;
use wows_toolkit_viewmodel::formatting::separate_number;
use wows_toolkit_viewmodel::match_stats::PlayerStatsOut;
use wows_toolkit_viewmodel::match_stats::PlayerStatsStatus;
use wows_toolkit_viewmodel::personal_rating::PersonalRatingCategory;
use wows_toolkit_viewmodel::player_tracker::annotations::PlayerAnnotation;
use wows_toolkit_viewmodel::player_tracker::annotations::shown_name;
use wows_toolkit_viewmodel::player_tracker::history;
use wows_toolkit_viewmodel::player_tracker::live::CurrentMatchViewMode;
use wows_toolkit_viewmodel::player_tracker::live::DebugReplayChoice;
use wows_toolkit_viewmodel::player_tracker::live::LiveRosterRow;
use wows_toolkit_viewmodel::player_tracker::live::PlayerTint;
use wows_toolkit_viewmodel::player_tracker::live::RowStats;
use wows_toolkit_viewmodel::player_tracker::live::StatsState;
use wows_toolkit_viewmodel::player_tracker::live::WinRateMode;
use wows_toolkit_viewmodel::player_tracker::live::borrowed_stats;
use wows_toolkit_viewmodel::player_tracker::live::debug_replay_choices;
use wows_toolkit_viewmodel::player_tracker::live::row_stats;
use wows_toolkit_viewmodel::player_tracker::live::team_average_personal_rating;
use wows_toolkit_viewmodel::player_tracker::live::team_average_win_rate;
use wows_toolkit_viewmodel::player_tracker::live::visible_stat_modes;
use wows_toolkit_viewmodel::player_tracker::live::win_rate_hover;
use wows_toolkit_viewmodel::player_tracker::shipbuilds_player_url;
use wows_toolkit_viewmodel::player_tracker::tracked::TrackedPlayer;
use wows_toolkit_viewmodel::player_tracker::wows_numbers_player_url;
use wows_toolkit_viewmodel::twitch;
use wows_toolkit_viewmodel::twitch::SniperCandidate;
use wowsunpack::data::ResourceLoader;
use wowsunpack::game_params::types::GameParamProvider;
use wt_translations::t;
use zgui::component;
use zgui::reactive::RenderEffect;
use zgui::reactive::RwSignal;
use zgui::reactive::Signal;
use zgui::reactive::StoredValue;
use zgui::reactive::Task;
use zgui::reactive::UnsyncCallback;
use zgui::reactive::on_cleanup_local;
use zgui::reactive::prelude::Get;
use zgui::reactive::prelude::GetValue;
use zgui::reactive::prelude::Set;
use zgui::reactive::prelude::SetValue;
use zgui::reactive::prelude::With;
use zgui::reactive::prelude::WithUntracked;
use zgui::reactive::spawn_local;
use zgui::view;
use zgui::view::AnyView;
use zgui::view::ForProps;
use zgui::view::IntoView;
use zgui::view::ShowProps;
use zgui_image::ImageBytes;
use zgui_ui::ButtonProps;
use zgui_ui::ButtonSize;
use zgui_ui::ButtonVariant;
use zgui_ui::DropdownMenuContentProps;
use zgui_ui::DropdownMenuProps;
use zgui_ui::DropdownMenuTriggerProps;
use zgui_ui::MenuItemProps;
use zgui_ui::SelectContentProps;
use zgui_ui::SelectItemProps;
use zgui_ui::SelectProps;
use zgui_ui::SelectTriggerProps;
use zgui_ui::SelectTriggerSize;
use zgui_ui::SelectValueProps;
use zgui_ui::prelude::Binding;
use zgui_ui_icons::IconProps;
use zgui_ui_icons::IconSize;
use zgui_ui_icons::set::ui::ELLIPSIS;

use crate::desktop;
use crate::game_art::ClassIconKey;
use crate::icons::AppIconProps;
use crate::long_job::long_job;
use crate::player_name::PlayerNameProps;
use crate::services::Services;
use crate::shell::Shell;
use crate::shell::no_game_dir::NoGameDirectoryProps;
use crate::tabs::player_tracker::live::LiveModel;
use crate::tabs::player_tracker::live::MatchModel;
use crate::tabs::player_tracker::model::TrackerModel;
use crate::tabs::player_tracker::tables::HoverTextProps;
use crate::tabs::player_tracker::tables::severity;
use crate::theme::rating_band_name;

/// The `data-tint` a roster name is drawn in: the same tones the replay inspector's names use.
fn tint_name(tint: PlayerTint) -> &'static str {
    match tint {
        PlayerTint::SelfPlayer => "self",
        PlayerTint::Ally => "ally",
        PlayerTint::Enemy => "enemy",
        PlayerTint::DivisionMate => "division",
        PlayerTint::Abuser => "abuser",
    }
}

/// A scoped column heading: the scope, then the column.
fn scoped_heading(scope: &str, column_key: &str) -> String {
    format!("{scope} {}", t!(column_key))
}

/// The chip's hover: each candidate login and the minutes from the battle start it was seen.
pub fn sniper_hover_text(candidates: &[SniperCandidate]) -> String {
    let mut out = String::new();
    for candidate in candidates {
        if !out.is_empty() {
            out.push_str("\n\n");
        }
        let minutes: Vec<String> = candidate.minutes.iter().map(i64::to_string).collect();
        out.push_str(&t!("ui-twitch-possible_name", name = candidate.login));
        out.push('\n');
        out.push_str(&t!("ui-twitch-seen_minutes", minutes = minutes.join(", ")));
    }
    out.push_str("\n\n");
    out.push_str(&t!("ui-twitch-click_to_copy"));
    out
}

/// What every row of the roster reads from, shared across both teams and every row via `Arc`.
struct RosterContext {
    stats: Option<HashMap<AccountId, PlayerStatsOut>>,
    /// Tracked history for the accounts on this roster only.
    met: HashMap<AccountId, TrackedPlayer>,
    /// The reader's nicknames and notes for the accounts on this roster only.
    annotations: HashMap<AccountId, PlayerAnnotation>,
    count_division_mates: bool,
    /// Lower bound of the tracker's selected time period, for in-range encounter counts and severity.
    period_since: Option<Timestamp>,
    twitch: HashMap<String, Vec<SniperCandidate>>,
    /// The earlier battles' Twitch chat matches, by account.
    twitch_history: HashMap<AccountId, TwitchHistory>,
    view_mode: CurrentMatchViewMode,
    /// The selected scope. It colors the rows and picks the team averages in either view.
    mode: WinRateMode,
    class_icons: HashMap<ClassIconKey, ImageBytes>,
    names: NameDisplay,
    /// Whether the match is one the ratings are shown for.
    rating_scope: RatingScope,
}

impl RosterContext {
    fn is_detailed(&self) -> bool {
        self.view_mode == CurrentMatchViewMode::Detailed
    }

    fn modes(&self) -> Vec<WinRateMode> {
        visible_stat_modes(self.view_mode, self.mode)
    }
}

/// The Current Match tab.
#[component]
pub fn CurrentMatchSection(model: TrackerModel) -> impl IntoView {
    let locale = Services::current().locale;
    let shell = Shell::current();
    let live = model.live;

    let status = move || {
        locale.track();
        if !live.checked.get() {
            return (t!("ui-player_tracker-live_checking").into_owned(), true);
        }
        (t!("ui-player_tracker-live_none").into_owned(), false)
    };

    let body = move || {
        if let Some(selected) = live.selected_match() {
            return AnyView::new(view! { Roster(model = model, shell = shell, live = selected) });
        }
        if shell.wows_dir_unset() == Some(true) {
            let body = t!("ui-player_tracker-live_no_directory").into_owned();
            return AnyView::new(view! { NoGameDirectory(body = body) });
        }
        let (text, waiting) = status();
        if waiting {
            return AnyView::new(view! { Loading(label = text, attr:data-testid = "tracker-live-status") });
        }

        AnyView::new(view! {
            row(class = "wt-tracker-status", attr:data-testid = "tracker-live-status") {
                text {{text}}
            }
        })
    };

    view! {
        column(class = "wt-tracker-section", attr:data-testid = "tracker-current-match") {
            Show(when = move || live.matches.with(|matches| !matches.is_empty())) {
                SessionMatchPicker(live = live)
            }
            Show(when = move || shell.debug_mode.get()) {
                DebugReplayPicker(live = live)
            }
            ModeBar(model = model)
            box(class = "wt-tracker-fill") {
                {body}
            }
        }
    }
}

#[allow(clippy::redundant_closure, reason = "the view macro's `for` takes a closure literal")]
#[component]
fn SessionMatchPicker(live: LiveModel) -> impl IntoView {
    let services = Services::current();
    let locale = services.locale;
    let choices = move || {
        locale.track();
        live.matches.with(|matches| {
            matches
                .iter()
                .rev()
                .enumerate()
                .filter_map(|(index, entry)| {
                    let (timestamp, own_ship) = entry.live_match.with(|entry| {
                        let entry = entry.as_ref()?;
                        let own_ship = entry.players.iter().find(|player| player.relation.is_self());

                        Some((entry.started_at, own_ship.map(|player| player.ship_id)))
                    })?;
                    let time = history::exact_timestamp_text(timestamp);
                    let ship = own_ship.and_then(|ship_id| {
                        entry.metadata.with(|data| {
                            let provider = data.as_ref()?.provider().as_ref();
                            let ship = GameParamProvider::game_param_by_id(provider, ship_id)?;

                            provider.localized_name_from_param(&ship)
                        })
                    });
                    let label = match ship {
                        Some(ship) => t!("ui-player_tracker-session_match_ship", time = time, ship = ship).into_owned(),
                        None => time,
                    };
                    let label = if index == 0 {
                        t!("ui-player_tracker-session_match_latest", match_label = label).into_owned()
                    } else {
                        label
                    };

                    Some((timestamp, label))
                })
                .collect::<Vec<_>>()
        })
    };
    let value = Signal::derive_local(move || {
        live.selection.with(|selected| selected.map(|selected| selected.to_string()).unwrap_or_default())
    });
    let choose = move |value: String| {
        let Ok(timestamp) = value.parse::<Timestamp>() else { return };
        live.select_match(services, timestamp);
    };

    view! {
        row(class = "wt-tracker-modes", attr:data-testid = "tracker-session-matches") {
            Select(value = Binding::controlled(value, choose)) {
                SelectTrigger(
                    size = SelectTriggerSize::Sm,
                    label = t!("ui-player_tracker-session_matches").into_owned(),
                    attr:data-testid = "tracker-session-match-trigger"
                ) {
                    SelectValue(placeholder = t!("ui-player_tracker-session_match_none").into_owned())
                }
                SelectContent {
                    for entry in move || choices(), key = |entry: &(Timestamp, String)| entry.clone() {
                        SelectItem(
                            value = entry.0.to_string(),
                            text = entry.1.clone(),
                            attr:data-testid = format!("tracker-session-match-{}", entry.0.as_second())
                        ) {
                            {entry.1.clone()}
                        }
                    }
                }
            }
            text(class = "wt-tracker-small wt-tracker-dim") {
                {move || {
                    locale.track();
                    t!("ui-player_tracker-session_matches_hint").into_owned()
                }}
            }
        }
    }
}

/// Debug mode's picker of a finished replay to take as the battle in progress, so the roster scan
/// and the stats lookup can be exercised outside a battle. Lists the watched install's replays
/// folder, read again whenever the watch moves to another install.
#[component]
fn DebugReplayPicker(live: LiveModel) -> impl IntoView {
    let services = Services::current();
    let choices = RwSignal::new_local(Vec::<DebugReplayChoice>::new());
    let chosen = RwSignal::new_local(None::<PathBuf>);
    let listing = StoredValue::new_local(None::<Task>);
    let selection = RenderEffect::new(move |_| {
        if live.selection.get().is_some() {
            chosen.set(None);
        }
    });

    let list = RenderEffect::new(move |_| {
        if let Some(previous) = listing.get_value() {
            previous.cancel();
        }
        let install_dir = live.source.with(|source| source.as_ref().map(|config| config.install_dir.clone()));
        let Some(install_dir) = install_dir else {
            choices.set(Vec::new());
            listing.set_value(None);
            return;
        };
        let task = spawn_local(async move {
            let scanned = long_job(move || {
                // Nothing shows the scan's progress.
                let (reports, _) = futures::channel::mpsc::unbounded();
                scan_folder(&ReplayFolder::from_app_install(&install_dir), &reports)
            })
            .await;
            // The choices listed before stay.
            let scanned = match scanned {
                Ok(scanned) => scanned,
                Err(err) => {
                    tracing::warn!(%err, "live match: the debug replays were not listed");
                    return;
                }
            };
            choices.set(debug_replay_choices(scanned.files.iter().map(|file| (file.path.as_path(), &file.listed))));
        });
        listing.set_value(Some(task));
    });
    on_cleanup_local(move || {
        if let Some(task) = listing.get_value() {
            task.cancel();
        }
        drop(list);
        drop(selection);
    });

    // The choice is kept by path, so a list read again keeps it chosen wherever it moved to.
    let value = Signal::derive_local(move || {
        chosen
            .with(|chosen| {
                let chosen = chosen.as_ref()?;
                choices.with(|choices| choices.iter().position(|choice| choice.path == *chosen))
            })
            .map(|index| index.to_string())
            .unwrap_or_default()
    });
    let choose = move |value: String| {
        let Ok(index) = value.parse::<usize>() else { return };
        let Some(path) = choices.with_untracked(|choices| choices.get(index).map(|choice| choice.path.clone())) else {
            return;
        };
        chosen.set(Some(path.clone()));
        live.adopt_finished_replay(services, path);
    };

    view! {
        row(class = "wt-tracker-modes", attr:data-testid = "tracker-debug-replay") {
            Select(value = Binding::controlled(value, choose)) {
                SelectTrigger(
                    size = SelectTriggerSize::Sm,
                    label = t!("ui-player_tracker-debug_replay_picker").into_owned(),
                    attr:data-testid = "tracker-debug-replay-trigger"
                ) {
                    SelectValue(placeholder = t!("ui-player_tracker-debug_replay_none").into_owned())
                }
                SelectContent {
                    for entry in move || choices.get().into_iter().enumerate().collect::<Vec<_>>(),
                        key = |entry: &(usize, DebugReplayChoice)| (entry.0, entry.1.path.clone())
                    {
                        SelectItem(
                            value = entry.0.to_string(),
                            text = entry.1.label.clone(),
                            attr:data-testid = format!("tracker-debug-replay-{}", entry.0)
                        ) {
                            {entry.1.label.clone()}
                        }
                    }
                }
            }
            Tooltip {
                TooltipTrigger {
                    text(class = "wt-tracker-small wt-tracker-dim") {{t!("ui-player_tracker-debug_replay_picker").into_owned()}}
                }
                TooltipContent {{t!("ui-player_tracker-debug_replay_picker_hover").into_owned()}}
            }
        }
    }
}

/// The view and scope selectors above the roster: they say nothing about the tables beside it.
#[component]
fn ModeBar(model: TrackerModel) -> impl IntoView {
    let locale = Services::current().locale;
    let views = Signal::derive_local(move || {
        locale.track();
        CurrentMatchViewMode::ALL.to_vec()
    });
    let scopes = Signal::derive_local(move || {
        locale.track();
        WinRateMode::ALL.to_vec()
    });

    view! {
        row(class = "wt-tracker-modes") {
            for mode in move || views.get(), key = |mode: &CurrentMatchViewMode| *mode as usize {
                Button(
                    variant = ButtonVariant::Ghost,
                    size = ButtonSize::Xs,
                    class = "wt-tracker-mode",
                    attr:data-testid = format!("tracker-view-mode-{mode:?}"),
                    attr:data-selected = move || (model.view_mode.get() == mode).then(String::new),
                    a11y:selected = move || model.view_mode.get() == mode,
                    on:click = move |_| model.set_view_mode(mode)
                ) {{t!(mode.label_key()).into_owned()}}
            }
            box(class = "wt-tracker-modes__gap")
            for mode in move || scopes.get(), key = |mode: &WinRateMode| *mode as usize {
                Button(
                    variant = ButtonVariant::Ghost,
                    size = ButtonSize::Xs,
                    class = "wt-tracker-mode",
                    attr:data-testid = format!("tracker-win-rate-mode-{mode:?}"),
                    attr:data-selected = move || (model.win_rate_mode.get() == mode).then(String::new),
                    a11y:selected = move || model.win_rate_mode.get() == mode,
                    on:click = move |_| model.set_win_rate_mode(mode)
                ) {{t!(mode.label_key()).into_owned()}}
            }
        }
    }
}

/// The two teams, with the lookup's progress or failure above them.
#[component]
fn Roster(model: TrackerModel, shell: Shell, live: MatchModel) -> impl IntoView {
    let locale = Services::current().locale;

    let note = move || {
        locale.track();
        live.stats.with(|stats| match stats {
            // A failure is reported even while the ships are unresolved: a build that did not load
            // is why they are unresolved.
            StatsState::Failed(reason) => {
                Some((t!("ui-player_tracker-stats_unavailable", reason = reason).into_owned(), false))
            }
            StatsState::Scanning if live.metadata.with(Option::is_none) => {
                Some((t!("ui-player_tracker-live_loading_build").into_owned(), true))
            }
            StatsState::Scanning => Some((t!("ui-player_tracker-stats_resolving").into_owned(), true)),
            StatsState::Held | StatsState::Fetching => {
                Some((t!("ui-player_tracker-stats_fetching").into_owned(), true))
            }
            StatsState::Idle | StatsState::Ready(_) => None,
        })
    };

    // Outside the battle type the figures belong to, they say whose they are.
    let borrowed = move || {
        locale.track();
        let mode = live.live_match.with(|live| live.as_ref().and_then(|live| borrowed_stats(live.rating_scope)))?;
        let label = t!(mode.label_key()).into_owned();
        let hover = StoredValue::new(t!(mode.hover_key()).into_owned());
        Some(
            view! {
                row(class = "wt-tracker-roster__note wt-tracker-small wt-tracker-dim") {
                    Tooltip {
                        TooltipTrigger {
                            text(attr:data-testid = "tracker-stats-mode") {{label}}
                        }
                        TooltipContent {{hover.get_value()}}
                    }
                }
            }
            .into_view(),
        )
    };

    // The icons are drawn off the UI thread once the build is in; until then the column is blank.
    let wanting = RenderEffect::new(move |_| {
        let Some(roster) = live.roster() else { return };
        let keys: Vec<ClassIconKey> = roster
            .friendly
            .iter()
            .chain(&roster.enemy)
            .filter_map(|row| Some(ClassIconKey::new(row.species?, row.tint)))
            .collect();
        live.want_class_icons(keys);
    });
    on_cleanup_local(move || drop(wanting));

    let teams = move || {
        locale.track();
        let roster = live.roster()?;
        // Project only the accounts on this roster so large tracker databases are not cloned whole.
        let met = model.tracked.with(|tracked| {
            roster
                .friendly
                .iter()
                .chain(&roster.enemy)
                .filter_map(|row| {
                    let id = row.tracked?;
                    tracked.get(&id).cloned().map(|player| (id, player))
                })
                .collect()
        });
        let annotations = model.services.annotations.with(|annotations| {
            roster
                .friendly
                .iter()
                .chain(&roster.enemy)
                .filter_map(|row| {
                    let id = row.account_id.or(row.tracked)?;
                    annotations.get(&id).cloned().map(|annotation| (id, annotation))
                })
                .collect()
        });
        let context = Arc::new(RosterContext {
            stats: live.stats.with(|stats| stats.players().cloned()),
            met,
            annotations,
            count_division_mates: model.show_division_mates.get(),
            period_since: model.period.get().earliest(Timestamp::now()),
            twitch: live.twitch.get(),
            twitch_history: live.twitch_history.get(),
            view_mode: model.view_mode.get(),
            mode: model.win_rate_mode.get(),
            class_icons: live.class_icons.get(),
            names: model.names.get(),
            rating_scope: roster.rating_scope,
        });
        Some(
            view! {
                row(class = "wt-tracker-teams") {
                    TeamColumn(
                        title = t!("ui-player_tracker-allies").into_owned(),
                        side = "ally",
                        rows = roster.friendly.clone(),
                        context = Arc::clone(&context),
                        shell = shell
                    )
                    box(class = "wt-tracker-teams__rule")
                    TeamColumn(
                        title = t!("ui-player_tracker-enemies").into_owned(),
                        side = "enemy",
                        rows = roster.enemy.clone(),
                        context = context,
                        shell = shell
                    )
                }
            }
            .into_view(),
        )
    };

    view! {
        column(class = "wt-tracker-roster") {
            {move || note().map(|(text, waiting)| view! {
                row(class = "wt-tracker-roster__note wt-tracker-small wt-tracker-dim", attr:data-testid = "tracker-live-note") {
                    {if waiting {
                        AnyView::new(view! { LoadingLine(label = text, pace = LoadingPace::Unbounded) })
                    } else {
                        AnyView::new(view! { text {{text}} })
                    }}
                }
            }.into_view())}
            {borrowed}
            scroll(class = "wt-tracker-roster__scroll") {
                {teams}
            }
        }
    }
}

/// One team's heading, column header and rows.
#[component]
fn TeamColumn(
    title: String,
    side: &'static str,
    rows: Vec<LiveRosterRow>,
    context: Arc<RosterContext>,
    shell: Shell,
) -> impl IntoView {
    // The averages are the shared ones, over the selected scope that also colours the rows, so the
    // heading and the rows under it cannot disagree. A team nobody has stats for shows no average.
    let win_rate = context.stats.as_ref().and_then(|stats| team_average_win_rate(&rows, stats, context.mode));
    let rating = context
        .stats
        .as_ref()
        .and_then(|stats| team_average_personal_rating(&rows, stats, context.mode, context.rating_scope));
    let unrated = (!context.rating_scope.is_rated())
        .then(|| unrated_text(format!("{}: -", t!("stat-avg_pr")), format!("tracker-team-{side}-avg-pr-unrated")));
    let players = t!("ui-player_tracker-team_players", count = rows.len()).into_owned();

    let mut headings = vec![
        ("name", t!("ui-player_tracker-column-player_name").into_owned()),
        ("ship", t!("ui-player_tracker-win_rate_ship").into_owned()),
    ];
    // Compact names the one scope its figures come from. Detailed stacks both scopes in each
    // column, and the ship cell labels the second line.
    let scope = (!context.is_detailed()).then(|| t!(context.mode.label_key()).into_owned());
    for key in [
        "ui-player_tracker-column-win_rate",
        "ui-player_tracker-column-personal_rating",
        "ui-player_tracker-column-avg_damage",
        "ui-player_tracker-column-battles",
    ] {
        let heading = match &scope {
            Some(scope) => scoped_heading(scope, key),
            None => t!(key).into_owned(),
        };
        headings.push(("stat", heading));
    }
    headings.push(("met", t!("ui-player_tracker-column-encounters").into_owned()));
    let indexed: Vec<(usize, LiveRosterRow)> = rows.into_iter().enumerate().collect();

    view! {
        column(class = "wt-tracker-team", attr:data-testid = format!("tracker-team-{side}")) {
            row(class = "wt-tracker-team__heading") {
                text(class = "wt-tracker-team__title") {{title}}
                text(class = "wt-tracker-small wt-tracker-dim") {{players}}
                {win_rate.map(|rate| view! {
                    text(
                        class = "wt-tracker-small wt-tracker-team__average",
                        attr:data-band = rating_band_name(PersonalRatingCategory::from_win_rate(rate)),
                        attr:data-testid = format!("tracker-team-{side}-avg-wr")
                    ) {
                        {t!("ui-player_tracker-team_average_win_rate", rate = format!("{rate:.1}%")).into_owned()}
                    }
                }.into_view())}
                {rating.map(|pr| view! {
                    text(
                        class = "wt-tracker-small wt-tracker-team__average",
                        attr:data-band = rating_band_name(PersonalRatingCategory::from_pr(pr)),
                        attr:data-testid = format!("tracker-team-{side}-avg-pr")
                    ) {
                        {format!("{}: {pr:.0}", t!("stat-avg_pr"))}
                    }
                }.into_view())}
                {unrated.map(IntoView::into_view)}
            }
            row(class = "wt-tracker-team__header") {
                box(class = "wt-tracker-roster-col--class")
                box(class = "wt-tracker-roster-col--chip")
                for heading in move || headings.clone().into_iter().enumerate().collect::<Vec<_>>(), key = |heading: &(usize, (&'static str, String))| heading.0 {
                    text(class = format!("wt-tracker-roster-col--{}", heading.1.0)) {{heading.1.1}}
                }
                box(class = "wt-tracker-roster-col--chip")
            }
            for entry in move || indexed.clone(), key = |entry: &(usize, LiveRosterRow)| entry.0 {
                RosterRow(side = side, index = entry.0, row = entry.1, context = Arc::clone(&context), shell = shell)
            }
        }
    }
}

/// One live roster entry.
#[component]
fn RosterRow(
    side: &'static str,
    index: usize,
    row: LiveRosterRow,
    context: Arc<RosterContext>,
    shell: Shell,
) -> impl IntoView {
    let locale = wt_translations::locale();
    // The scan's account, else the tracker's join by name, names whose annotation applies.
    let account = row.account_id.or(row.tracked);
    let annotation = account.and_then(|account| context.annotations.get(&account));
    let shown_name = shown_name(context.names, &row.name, annotation);
    let name = match row.clan.as_deref() {
        Some(clan) => format!("[{}] {shown_name}", context.names.clan_tag(clan)),
        None => shown_name.clone().into_owned(),
    };
    // A row whose account the scan never named cannot be looked up at all, which is a different
    // absence from a player the service had no data for.
    let player = row.account_id.and_then(|id| context.stats.as_ref()?.get(&id));
    let pending = context.stats.is_none();
    let status = player.map_or(PlayerStatsStatus::Ok, |player| player.status);
    let both_scopes = win_rate_hover(player, Some(locale));
    // The selected scope's band, far fainter than a chip, so a screen of rows reads as bands first.
    let band = row_stats(player, context.mode, context.rating_scope).band.map(rating_band_name);
    let detailed = context.is_detailed();
    let cells = stat_columns(side, index, player, status, pending, &context, both_scopes, locale);

    // How often this player has been met, counted the way the Players table counts.
    let tracked = row.tracked.and_then(|account| context.met.get(&account));
    let total = tracked.map_or(0, |tracked| tracked.visible_arena_ids(context.count_division_mates).count());
    let in_range = tracked
        .map_or(0, |tracked| history::encounters_in_range(tracked, context.period_since, context.count_division_mates));
    let met_hover = match tracked {
        Some(tracked) if total > 0 => {
            let last = tracked
                .last_visible_timestamp(context.count_division_mates)
                .map(|at| history::last_seen_text(Some(at), Timestamp::now()))
                .unwrap_or_else(|| t!("ui-player_tracker-never_encountered").into_owned());
            t!("ui-player_tracker-encounters_hover", total = total, range = in_range, last = last).into_owned()
        }
        _ => t!("ui-player_tracker-never_encountered").into_owned(),
    };
    let met_hover = StoredValue::new(met_hover);
    let candidates = context.twitch.get(&row.name).cloned().filter(|candidates| !candidates.is_empty());
    // Earlier battles' matches show only where this battle's chat named nobody.
    let history = match candidates {
        Some(_) => None,
        None => row.twitch_account().and_then(|account| context.twitch_history.get(&account).cloned()),
    };
    let ship = ship_cell(side, index, &row, detailed);
    let class = class_icon_cell(&row, &context.class_icons);

    view! {
        row(
            class = "wt-tracker-roster-row",
            attr:data-testid = format!("tracker-roster-{side}-{index}"),
            attr:data-band = band.map(str::to_owned),
            attr:data-view = detailed.then(|| "detailed".to_owned()),
            a11y:label = name.clone()
        ) {
            {class}
            {twitch_chip(side, index, candidates, history, context.names, shell)}
            {name_cell(side, index, &row, account, context.names)}
            {ship}
            {cells}
            Tooltip {
                TooltipTrigger(class = "wt-tracker-roster-col--met") {
                    text(
                        class = "wt-tracker-small",
                        class = TABULAR_CLASS,
                        attr:data-testid = format!("tracker-roster-{side}-{index}-met"),
                        attr:data-severity = severity(in_range),
                        a11y:label = met_hover.get_value()
                    ) {{if total == 0 { String::new() } else { separate_number(total as i64, Some(locale)) }}}
                }
                TooltipContent {{met_hover.get_value()}}
            }
            {row_menu(side, index, &row, &shown_name, shell)}
        }
    }
}

/// The row's ship-class icon in its tone, with the class as its hover. The slot keeps its width
/// while the icon is drawn, so the names stay in line.
fn class_icon_cell(row: &LiveRosterRow, icons: &HashMap<ClassIconKey, ImageBytes>) -> AnyView {
    let icon = row.species.and_then(|species| {
        let bytes = icons.get(&ClassIconKey::new(species, row.tint))?;
        Some((species, bytes.url()))
    });
    let Some((species, url)) = icon else {
        return AnyView::new(view! { box(class = "wt-tracker-roster-col--class") });
    };
    let class = StoredValue::new(row.species_text.clone().unwrap_or_else(|| format!("{species:?}")));
    let url = StoredValue::new(url);
    let test_id = StoredValue::new(format!("tracker-class-{}", row.name));
    AnyView::new(view! {
        Tooltip {
            TooltipTrigger(class = "wt-tracker-roster-col--class") {
                image(
                    class = "wt-tracker-class-icon",
                    src = Some(url.get_value()),
                    attr:data-testid = test_id.get_value(),
                    a11y:label = class.get_value()
                )
            }
            TooltipContent {{class.get_value()}}
        }
    })
}

/// The row's clan tag and name, the name drawn as every view draws a player's.
fn name_cell(
    side: &'static str,
    index: usize,
    row: &LiveRosterRow,
    account: Option<AccountId>,
    names: NameDisplay,
) -> AnyView {
    let tag = row.clan.as_deref().map(|clan| format!("[{}]", names.clan_tag(clan)));
    let name = names.player_name(&row.name).into_owned();

    AnyView::new(view! {
        row(class = "wt-tracker-roster-col--name", attr:data-tint = tint_name(row.tint)) {
            {tag.map(|tag| view! { text(class = "wt-tracker-roster__clan") {{tag}} })}
            PlayerName(
                name = name,
                account = account,
                clan = row.clan.clone(),
                test_id = format!("tracker-roster-{side}-{index}-name"),
                class = "wt-tracker-truncate"
            )
        }
    })
}

/// The logins a Twitch chip copies, how it is drawn, and what its hover says.
struct LoginChip {
    logins: Vec<String>,
    glyph: Glyph,
    /// The test id's stem: `twitch` for this battle's matches, `twitch-history` for earlier ones.
    kind: &'static str,
    hover: String,
}

/// The possible-stream-sniper chip. One candidate copies on click; several open a picker,
/// because copying an arbitrary one of them would be a guess. A player this battle's chat did not
/// name, but earlier battles' chat did, carries the logo with a clock, which copies the same way.
/// Both chips' logins follow `names`, as the Players list's do.
fn twitch_chip(
    side: &'static str,
    index: usize,
    candidates: Option<Vec<SniperCandidate>>,
    history: Option<TwitchHistory>,
    names: NameDisplay,
    shell: Shell,
) -> AnyView {
    let chip = match (candidates, history) {
        (Some(candidates), _) => {
            let shown: Vec<SniperCandidate> = candidates
                .into_iter()
                .map(|candidate| SniperCandidate {
                    login: names.player_name(&candidate.login).into_owned(),
                    minutes: candidate.minutes,
                })
                .collect();
            LoginChip {
                logins: shown.iter().map(|candidate| candidate.login.clone()).collect(),
                glyph: Glyph::Twitch,
                kind: "twitch",
                hover: sniper_hover_text(&shown),
            }
        }
        (None, Some(history)) => {
            let shown = twitch::shown_history(&history, names);
            LoginChip {
                logins: shown.logins.iter().map(|login| login.0.clone()).collect(),
                glyph: Glyph::TwitchHistory,
                kind: "twitch-history",
                hover: twitch::history_hover_text(&shown),
            }
        }
        (None, None) => return AnyView::new(view! { box(class = "wt-tracker-roster-col--chip") }),
    };
    let LoginChip { logins, glyph, kind, hover } = chip;
    let hover = StoredValue::new(hover);
    let test_id = StoredValue::new(format!("tracker-{kind}-{side}-{index}"));
    let copy = move |login: String| {
        shell.copy_text(login.clone());
        shell.toasts().ok(t!("ui-twitch-copied", name = login).into_owned());
    };

    if let [only] = logins.as_slice() {
        let login = StoredValue::new(only.clone());
        return AnyView::new(view! {
            Tooltip {
                TooltipTrigger(class = "wt-tracker-roster-col--chip") {
                    Button(
                        variant = ButtonVariant::Ghost,
                        size = ButtonSize::IconXs,
                        class = "wt-tracker-twitch",
                        attr:data-testid = test_id.get_value(),
                        a11y:label = hover.get_value(),
                        on:click = move |_| copy(login.get_value())
                    ) {
                        AppIcon(glyph = glyph)
                    }
                }
                TooltipContent(class = "wt-tracker-pre") {{hover.get_value()}}
            }
        });
    }

    let logins = StoredValue::new(logins);
    AnyView::new(view! {
        Tooltip {
            TooltipTrigger(class = "wt-tracker-roster-col--chip") {
                DropdownMenu {
                    DropdownMenuTrigger(
                        variant = ButtonVariant::Ghost,
                        size = ButtonSize::IconXs,
                        class = "wt-tracker-twitch",
                        attr:data-testid = test_id.get_value(),
                        a11y:label = hover.get_value()
                    ) {
                        AppIcon(glyph = glyph)
                    }
                    DropdownMenuContent {
                        for entry in move || logins.get_value().into_iter().enumerate().collect::<Vec<_>>(), key = |entry: &(usize, String)| entry.clone() {
                            MenuItem(
                                attr:data-testid = format!("tracker-{kind}-pick-{side}-{index}-{}", entry.0),
                                a11y:label = entry.1.clone(),
                                on_select = {
                                    let login = entry.1.clone();
                                    UnsyncCallback::new(move |()| copy(login.clone()))
                                }
                            ) {{entry.1.clone()}}
                        }
                    }
                }
            }
            TooltipContent(class = "wt-tracker-pre") {{hover.get_value()}}
        }
    })
}

/// A roster row's menu: external profile links when the scan named an account and region, and
/// match search whenever an account is known from the scan or the tracker.
fn row_menu(side: &'static str, index: usize, row: &LiveRosterRow, label: &str, shell: Shell) -> AnyView {
    let profile = row.account_id.zip(row.region);
    let find_account = row.account_id.or(row.tracked);
    if profile.is_none() && find_account.is_none() {
        // The column holds its width, so a row with no menu does not pull the others out of line.
        return AnyView::new(view! { box(class = "wt-tracker-roster-col--chip") });
    }
    let links = profile.map(|(account, region)| {
        (
            StoredValue::new(wows_numbers_player_url(region, account, &row.name)),
            StoredValue::new(shipbuilds_player_url(region, account, &row.name)),
        )
    });
    let profile_links = move || {
        links.map(|(numbers, builds)| {
            AnyView::new(view! {
                MenuItem(on_select = UnsyncCallback::new(move |()| desktop::open_url(&numbers.get_value()))) {
                    AppIcon(glyph = Glyph::SquareArrowOutUpRight)
                    text {{t!("ui-player_tracker-open_wows_numbers").into_owned()}}
                }
                MenuItem(on_select = UnsyncCallback::new(move |()| desktop::open_url(&builds.get_value()))) {
                    AppIcon(glyph = Glyph::SquareArrowOutUpRight)
                    text {{t!("ui-player_tracker-open_shipbuilds").into_owned()}}
                }
            })
        })
    };
    let find_matches = move || {
        find_account.map(|account| {
            AnyView::new(view! {
                MenuItem(on_select = UnsyncCallback::new(move |()| TrackerModel::find_player_matches(shell, account))) {
                    AppIcon(glyph = Glyph::Search)
                    text {{t!("ui-player_tracker-find_matches").into_owned()}}
                }
            })
        })
    };
    let name = StoredValue::new(label.to_owned());

    AnyView::new(view! {
        box(class = "wt-tracker-roster-col--chip") {
            DropdownMenu {
                DropdownMenuTrigger(
                    variant = ButtonVariant::Ghost,
                    size = ButtonSize::IconXs,
                    attr:data-testid = format!("tracker-roster-actions-{side}-{index}"),
                    a11y:label = name.get_value()
                ) {
                    Icon(icon = ELLIPSIS, size = IconSize::Sm)
                }
                DropdownMenuContent {
                    {profile_links()}
                    {find_matches()}
                }
            }
        }
    })
}

/// A stats figure: the value when the service answered with one, a dash when it did not, and
/// nothing while the lookup is still running.
fn stat_text(text: Option<String>, pending: bool) -> String {
    match (text, pending) {
        (Some(text), _) => text,
        (None, true) => String::new(),
        (None, false) => "-".to_owned(),
    }
}

fn stat_line(text: Option<String>, pending: bool) -> AnyView {
    let text = stat_text(text, pending);
    AnyView::new(view! { text(class = "wt-tracker-small wt-tracker-dim", class = TABULAR_CLASS) {{text}} })
}

/// The ship cell. In Detailed it also carries the "Ship Stats" caption on the second line, which
/// labels the per-ship figures beside it.
fn ship_cell(side: &'static str, index: usize, row: &LiveRosterRow, detailed: bool) -> AnyView {
    let ship = row.ship_name.clone().unwrap_or_else(|| "-".to_owned());
    if !detailed {
        return AnyView::new(
            view! { text(class = "wt-tracker-roster-col--ship wt-tracker-small wt-tracker-dim") {{ship}} },
        );
    }

    AnyView::new(view! {
        column(class = "wt-tracker-roster-col--ship wt-tracker-roster-lines") {
            row(class = "wt-tracker-roster-line") {
                text(class = "wt-tracker-truncate wt-tracker-small wt-tracker-dim") {{ship}}
            }
            row(class = "wt-tracker-roster-line") {
                text(
                    class = "wt-tracker-truncate wt-tracker-small wt-tracker-faint",
                    attr:data-testid = format!("tracker-roster-{side}-{index}-ship-stats")
                ) {{t!("ui-player_tracker-ship_stats").into_owned()}}
            }
        }
    })
}

/// The four stat columns, each with one line per scope in the context's modes: the selected scope
/// alone in Compact, Overall over Ship in Detailed.
#[allow(clippy::too_many_arguments)]
fn stat_columns(
    side: &'static str,
    index: usize,
    player: Option<&PlayerStatsOut>,
    status: PlayerStatsStatus,
    pending: bool,
    context: &RosterContext,
    both_scopes: Option<String>,
    locale: &str,
) -> Vec<AnyView> {
    let mut columns: [Vec<AnyView>; 4] = Default::default();
    for mode in context.modes() {
        let id = format!("tracker-roster-{side}-{index}-status-{}", mode as usize);
        let stats = row_stats(player, mode, context.rating_scope);
        let lines = scope_lines(
            id,
            stats,
            player.is_some(),
            status,
            pending,
            mode,
            context.rating_scope,
            both_scopes.clone(),
            locale,
        );
        for (column, line) in columns.iter_mut().zip(lines) {
            column.push(AnyView::new(view! { row(class = "wt-tracker-roster-line") { {line} } }));
        }
    }

    columns
        .into_iter()
        .map(|lines| {
            AnyView::new(view! { column(class = "wt-tracker-roster-col--stat wt-tracker-roster-lines") { {lines} } })
        })
        .collect()
}

/// One scope's line in each of the four stat columns.
#[allow(clippy::too_many_arguments)]
fn scope_lines(
    id: String,
    stats: RowStats,
    has_entry: bool,
    status: PlayerStatsStatus,
    pending: bool,
    mode: WinRateMode,
    rating_scope: RatingScope,
    both_scopes: Option<String>,
    locale: &str,
) -> [AnyView; 4] {
    // A hidden profile, a service with nothing, and a service out of reach are three answers.
    if !matches!(status, PlayerStatsStatus::Ok) {
        let (glyph, hover) = match status {
            PlayerStatsStatus::Hidden => (Glyph::EyeOff, t!("ui-player_tracker-stats_hidden")),
            PlayerStatsStatus::Unavailable => (Glyph::TriangleAlert, t!("ui-player_tracker-stats_no_data")),
            PlayerStatsStatus::Unknown | PlayerStatsStatus::Ok => (Glyph::Info, t!("ui-player_tracker-stats_no_data")),
        };
        let hover = StoredValue::new(hover.into_owned());
        let status_id = StoredValue::new(id.clone());
        let icon = AnyView::new(view! {
            Tooltip {
                TooltipTrigger(class = "wt-tracker-dim") {
                    AppIcon(glyph = glyph, label = hover.get_value(), attr:data-testid = status_id.get_value())
                }
                TooltipContent {{hover.get_value()}}
            }
        });
        let rating = if rating_scope.is_rated() {
            stat_line(None, false)
        } else {
            unrated_text("-".to_owned(), format!("{id}-pr-unrated"))
        };
        return [icon, rating, stat_line(None, false), stat_line(None, false)];
    }

    let win_rate = stat_text(stats.win_rate.map(|rate| format!("{rate:.1}%")), pending);
    let rate_band = stats.band.map(rating_band_name);
    let rate_cell = match rate_band {
        Some(band) => AnyView::new(view! {
            box(attr:data-band = band.to_owned(), class = "wt-tracker-band") {
                HoverText(text = win_rate.clone(), hover = both_scopes.clone().unwrap_or_default(), class = "wt-tracker-small")
            }
        }),
        None => {
            // An answered `Ok` row with no rate for this scope has no recorded battles in it.
            let hover = if !pending && has_entry {
                match mode {
                    WinRateMode::Ship => t!("ui-player_tracker-stats_unplayed_ship").into_owned(),
                    WinRateMode::Overall => t!("ui-player_tracker-stats_no_data").into_owned(),
                }
            } else {
                both_scopes.unwrap_or_default()
            };
            AnyView::new(view! {
                HoverText(text = win_rate, hover = hover, class = "wt-tracker-small")
            })
        }
    };

    let rating = match stats.pr {
        // The ratings are career figures, shown only where the match itself is rated.
        None if !rating_scope.is_rated() => unrated_text("-".to_owned(), format!("{id}-pr-unrated")),
        Some(pr) => {
            let band = rating_band_name(PersonalRatingCategory::from_pr(pr));
            let id = StoredValue::new(format!("{id}-pr"));
            let hover = StoredValue::new(
                t!(match mode {
                    WinRateMode::Overall => "ui-player_tracker-pr_overall_hover",
                    WinRateMode::Ship => "ui-player_tracker-pr_ship_hover",
                })
                .into_owned(),
            );
            AnyView::new(view! {
                Tooltip {
                    TooltipTrigger {
                        text(
                            class = "wt-tracker-chip wt-tracker-small",
                            class = TABULAR_CLASS,
                            attr:data-band = band.to_owned(),
                            attr:data-testid = id.get_value(),
                            a11y:label = hover.get_value()
                        ) {{format!("{pr:.0}")}}
                    }
                    TooltipContent {{hover.get_value()}}
                }
            })
        }
        None => stat_line(None, pending),
    };

    [
        rate_cell,
        rating,
        stat_line(stats.avg_damage.map(|damage| separate_number(damage, Some(locale))), pending),
        stat_line(stats.battles.map(|battles| separate_number(battles, Some(locale))), pending),
    ]
}

/// `text` in place of a rating in a match no rating applies to, with the reason as its hover.
fn unrated_text(text: String, test_id: String) -> AnyView {
    let hover = StoredValue::new(t!("ui-personal_rating-unrated_hover").into_owned());
    let test_id = StoredValue::new(test_id);

    AnyView::new(view! {
        Tooltip {
            TooltipTrigger(class = "wt-tracker-small wt-tracker-dim") {
                text(attr:data-testid = test_id.get_value(), a11y:label = hover.get_value()) {{text}}
            }
            TooltipContent {{hover.get_value()}}
        }
    })
}

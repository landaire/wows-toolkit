//! A Stats tab over a set of replays: every one in a directory, or every one a search matches.
//!
//! The replays are read off the UI thread by
//! `wows_toolkit_replay_data::replay_set::read_replays` and folded into the games
//! [`StatsBody`] shows as they arrive. Closing the tab drops the reading task, which stops the read.

#[cfg(test)]
mod tests;

use std::ops::ControlFlow;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use futures::StreamExt as _;
use futures::channel::mpsc::UnboundedReceiver;
use landaire_ui::TooltipContentProps;
use landaire_ui::TooltipProps;
use landaire_ui::TooltipTriggerProps;
use wows_toolkit_config::index::query;
use wows_toolkit_config::index::query_sql::CompileCtx;
use wows_toolkit_config::index::rows::IndexError;
use wows_toolkit_icons::Glyph;
use wows_toolkit_replay_data::load::GameDataCache;
use wows_toolkit_replay_data::replay_set::ReadState;
use wows_toolkit_replay_data::replay_set::ReplaySetUpdate;
use wows_toolkit_replay_data::replay_set::read_replays;
use wows_toolkit_replay_data::replay_set::replays_beneath;
use wows_toolkit_viewmodel::personal_rating::PersonalRatingData;
use wows_toolkit_viewmodel::stats::PerGameStat;
use wows_toolkit_viewmodel::stats::replay_set::ReplaySetGames;
use wows_toolkit_viewmodel::stats::replay_set::ReplaySetProgress;
use wows_toolkit_viewmodel::stats::replay_set::ReplaySetSkips;
use wt_translations::t;
use zgui::component;
use zgui::css;
use zgui::reactive::Callable;
use zgui::reactive::LocalStorage;
use zgui::reactive::Owner;
use zgui::reactive::RenderEffect;
use zgui::reactive::RwSignal;
use zgui::reactive::Signal;
use zgui::reactive::StoredValue;
use zgui::reactive::UnsyncCallback;
use zgui::reactive::on_cleanup_local;
use zgui::reactive::prelude::Get;
use zgui::reactive::prelude::GetUntracked;
use zgui::reactive::prelude::Set;
use zgui::reactive::prelude::SetValue;
use zgui::reactive::prelude::Update;
use zgui::reactive::prelude::With;
use zgui::reactive::prelude::WithValue;
use zgui::task::Task;
use zgui::task::spawn_local;
use zgui::view;
use zgui::view::AnyView;
use zgui::view::IntoView;
use zgui::view::ShowProps;
use zgui::view::Timers;
use zgui::view::install_stylesheet;
use zgui_ui::ButtonProps;
use zgui_ui::ButtonSize;
use zgui_ui::ButtonVariant;
use zgui_ui::ProgressProps;
use zgui_ui::SpinnerProps;

use crate::http::USER_AGENT;
use crate::icons::AppIconProps;
use crate::long_job::JobPanicked;
use crate::long_job::long_job;
use crate::services::Job;
use crate::services::Progress;
use crate::services::Services;
use crate::services::TokioError;
use crate::shell::Shell;
use crate::shell::tabs::ReplaySetSource;
use crate::shell::tabs::ReplaySetStatsId;
use crate::tabs::stats::StatsBodyProps;
use crate::tabs::stats::StatsScope;

const SHEET: &str = "wt-replay-set-stats";

const CSS: &str = css!(
    ".wt-replay-set-stats {
        display: flex;
        flex-direction: column;
        width: 100%;
        height: 100%;
        min-width: 0;
        min-height: 0;
    }
    .wt-replay-set-stats__header {
        display: flex;
        flex-direction: column;
        flex: none;
    }
    .wt-replay-set-stats__bar {
        display: flex;
        flex-direction: row;
        flex: none;
        align-items: center;
        gap: 8px;
        min-width: 0;
        padding: 4px 8px;
        background-color: var(--lui-color-surface);
        border-bottom: 1px solid var(--lui-color-border);
    }
    .wt-replay-set-stats__root {
        display: flex;
        flex-direction: row;
        align-items: center;
        gap: 4px;
        min-width: 0;
    }
    .wt-replay-set-stats__title {
        min-width: 0;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }
    .wt-replay-set-stats__rule {
        flex: none;
        width: 1px;
        height: 16px;
        margin: 0 4px;
        background-color: var(--lui-color-border);
    }
    .wt-replay-set-stats__status {
        display: flex;
        flex-direction: row;
        align-items: center;
        gap: 8px;
        font-size: 0.85em;
    }
    .wt-replay-set-stats__skipped {
        font-size: 0.85em;
        color: var(--wt-color-text-dim);
    }
    .wt-replay-set-stats__failure {
        font-size: 0.85em;
        color: var(--wt-color-error);
    }
    .wt-replay-set-stats__body {
        display: flex;
        flex-direction: column;
        flex: 1 1 0;
        min-height: 0;
    }"
);

/// Folds of a fast read are this far apart: each one re-sorts the set and refilters every panel.
const FOLD_INTERVAL: Duration = Duration::from_millis(250);

/// Why the replays of a set could not be listed.
#[derive(Debug, thiserror::Error)]
enum ListReplaysError {
    #[error("the replay index is not open")]
    IndexNotOpen,
    #[error(transparent)]
    Index(#[from] IndexError),
    #[error(transparent)]
    Runtime(#[from] TokioError),
    #[error(transparent)]
    Panicked(#[from] JobPanicked),
}

/// How far the read of a replay set has got, and what it skipped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ReplaySetRead {
    state: ReadState,
    skips: ReplaySetSkips,
}

impl ReplaySetRead {
    fn started() -> Self {
        Self { state: ReadState::Walking, skips: ReplaySetSkips::default() }
    }

    fn progress(self) -> Option<ReplaySetProgress> {
        match self.state {
            ReadState::Scanning(progress) | ReadState::Reading(progress) => Some(progress),
            ReadState::Walking | ReadState::Finished => None,
        }
    }

    /// The translated status line, `None` once the read has finished.
    fn status(self) -> Option<String> {
        match self.state {
            ReadState::Walking => Some(t!("ui-stats-directory_walking").into_owned()),
            ReadState::Scanning(progress) => {
                Some(t!("ui-stats-directory_scanning", done = progress.done, total = progress.total).into_owned())
            }
            ReadState::Reading(progress) => {
                Some(t!("ui-stats-directory_reading", done = progress.done, total = progress.total).into_owned())
            }
            ReadState::Finished => None,
        }
    }
}

#[component]
pub fn ReplaySetStatsTab(id: ReplaySetStatsId) -> impl IntoView {
    let services = Services::current();
    let shell = Shell::current();
    let game_data = Signal::derive_local(move || services.game_data.cache());
    // Built once rather than from a closure: a closure builds the view again whenever anything
    // read while building it changes, and the dock is read there, so choosing a dock tab would
    // reset it.
    let body = shell
        .replay_set_stats(id)
        .map(|tab| AnyView::new(view! { ReplaySetStats(source = tab.source, game_data = game_data) }));

    view! {
        box(class = "wt-replay-set-stats", attr:data-testid = format!("replay-set-stats-tab-{}", id.0)) {
            {body}
        }
    }
}

/// The header and the stats body over the replays of `source`, read against `game_data` once the
/// settings say where the install is, and again whenever another cache is adopted.
#[component]
fn ReplaySetStats(
    source: ReplaySetSource,
    #[prop(into)] game_data: Signal<Option<GameDataCache>, LocalStorage>,
) -> impl IntoView {
    install_stylesheet(SHEET, CSS);
    let services = Services::current();
    let games: RwSignal<Arc<[PerGameStat]>> = RwSignal::new(Arc::from([]));
    let read = RwSignal::new_local(ReplaySetRead::started());
    let failure = RwSignal::new_local(None::<String>);
    let personal_rating: RwSignal<Option<Arc<PersonalRatingData>>> = RwSignal::new(None);

    load_personal_rating(services, personal_rating);

    // A reload is asked for from the reload button, whose scope goes as the read restarts: the
    // read belongs to this component instead.
    let owner = Owner::current();
    let reader = StoredValue::new_local(None::<Task>);
    let start = {
        let source = source.clone();
        UnsyncCallback::new(move |game_data: GameDataCache| {
            reader.with_value(|task| task.as_ref().map(Task::cancel));
            let read_in = || start_read(services, source.clone(), game_data, games, read, failure);
            let task = match &owner {
                Some(owner) => owner.with(read_in),
                None => read_in(),
            };
            reader.set_value(Some(task));
        })
    };
    // A cache adopted for another install reads the set again through it.
    let following = RenderEffect::new(move |_| {
        if let Some(game_data) = game_data.get() {
            start.run(game_data);
        }
    });
    on_cleanup_local(move || drop(following));
    let reload = UnsyncCallback::new(move |()| {
        // A read still running would be cut off and its games thrown away.
        if read.get_untracked().state == ReadState::Finished
            && let Some(game_data) = game_data.get_untracked()
        {
            start.run(game_data);
        }
    });

    view! {
        column(class = "wt-replay-set-stats") {
            ReplaySetHeader(source = source, read = read, failure = failure, on_reload = reload)
            box(class = "wt-replay-set-stats__body") {
                StatsBody(
                    scope = StatsScope::ReplaySet,
                    games = games,
                    personal_rating = personal_rating,
                    reading = Signal::derive_local(move || read.get().state != ReadState::Finished)
                )
            }
        }
    }
}

/// Lists the replays of `source` as they stand: the directory is walked, or the query run, anew.
async fn list_replays(services: Services, source: ReplaySetSource) -> Result<Vec<PathBuf>, ListReplaysError> {
    match source {
        ReplaySetSource::Directory(root) => Ok(long_job(move || replays_beneath(&root)).await?),
        ReplaySetSource::Search(searched) => {
            let pool = services.settings.pool().ok_or(ListReplaysError::IndexNotOpen)?;
            let found = services
                .on_tokio(
                    async move { query::replay_paths_by_ast(&pool, &searched.expr, &CompileCtx::default()).await },
                )
                .await?;

            Ok(found?)
        }
    }
}

/// Reads the replays of `source` off the UI thread, folding what it finds into `games` and `read`.
/// `failure` says why when they could not be listed.
fn start_read(
    services: Services,
    source: ReplaySetSource,
    game_data: GameDataCache,
    games: RwSignal<Arc<[PerGameStat]>>,
    read: RwSignal<ReplaySetRead, LocalStorage>,
    failure: RwSignal<Option<String>, LocalStorage>,
) -> Task {
    games.set(Arc::from([]));
    read.set(ReplaySetRead::started());
    failure.set(None);

    let timers = Timers::current();
    let task_name_key = source.reading_task_key();

    spawn_local(async move {
        let job = services.jobs.start(Job { name: t!(task_name_key).into_owned(), progress: None });
        let paths = match list_replays(services, source).await {
            Ok(paths) => paths,
            Err(err) => {
                tracing::warn!(%err, "replay set stats: the replays were not listed");
                failure.set(Some(err.to_string()));
                read.update(|read| read.state = ReadState::Finished);
                return;
            }
        };

        let (tx, rx) = futures::channel::mpsc::unbounded();
        // Not cancelled with this task: the reader stops at its next send once `rx` is dropped
        // with it.
        let reading = long_job(move || {
            read_replays(paths, &game_data, |update| match tx.unbounded_send(update) {
                Ok(()) => ControlFlow::Continue(()),
                Err(_) => ControlFlow::Break(()),
            });
        });

        // Lent to each fold's job and handed back; `None` once a fold panicked.
        let mut set = Some(ReplaySetGames::new());
        fold_updates(rx, timers, async |updates| {
            let mut shown = read.get_untracked();
            let mut found = Vec::new();
            for update in updates {
                shown.state = update.read_state();
                if let ReplaySetUpdate::Read { game, skips, .. } = update {
                    shown.skips = skips;
                    found.extend(game.map(|game| *game));
                }
            }
            if let Some(progress) = shown.progress() {
                job.report(Job {
                    name: t!(task_name_key).into_owned(),
                    progress: Progress::new(progress.done as u64, progress.total as u64),
                });
            }
            read.set(shown);
            if found.is_empty() {
                return;
            }
            let Some(mut held) = set.take() else { return };
            // Sorted and copied on a long-job thread: the set holds every game read so far.
            let folded = long_job(move || {
                held.extend(found);
                let snapshot: Arc<[PerGameStat]> = Arc::from(held.games());
                (held, snapshot)
            })
            .await;
            match folded {
                Ok((held, snapshot)) => {
                    set = Some(held);
                    let replaced = games.get_untracked();
                    games.set(snapshot);
                    // Freed off the UI thread for the same reason.
                    drop(long_job(move || drop(replaced)));
                }
                Err(err) => tracing::warn!(%err, "replay set stats: the games read from here on are not shown"),
            }
        })
        .await;
        // The reader has returned once its sender is gone, or stopped on a panic.
        if let Err(err) = reading.await {
            tracing::warn!(%err, "replay set stats: the read stopped");
        }
        read.update(|read| read.state = ReadState::Finished);
    })
}

/// Hands every batch of updates waiting on `rx` to `fold`, at most once per [`FOLD_INTERVAL`],
/// until the reader drops its sender.
async fn fold_updates(
    mut rx: UnboundedReceiver<ReplaySetUpdate>,
    timers: Option<Timers>,
    mut fold: impl AsyncFnMut(Vec<ReplaySetUpdate>),
) {
    while let Some(first) = rx.next().await {
        let mut updates = vec![first];
        while let Ok(update) = rx.try_recv() {
            updates.push(update);
        }
        fold(updates).await;

        if let Some(timers) = &timers {
            let (fired, wait) = futures::channel::oneshot::channel();
            let _timeout = timers.set_timeout(FOLD_INTERVAL, move || {
                let _ = fired.send(());
            });
            let _ = wait.await;
        }
    }
}

/// Loads the personal-rating table, refreshing the cached copy first when it is stale.
fn load_personal_rating(services: Services, table: RwSignal<Option<Arc<PersonalRatingData>>>) {
    let proxy = services.settings.read_untracked(|settings| settings.proxy_url.clone()).unwrap_or_default();
    let loading = services
        .on_tokio(async move { wows_toolkit_services::personal_rating::load_refreshed(USER_AGENT, &proxy).await });
    spawn_local(async move {
        match loading.await {
            Ok(loaded) => table.set(loaded.map(Arc::new)),
            Err(error) => tracing::warn!("replay set stats: the personal rating table was not loaded: {error}"),
        }
    });
}

/// The line above the stats body: the directory or the query, how far the read has got, why it
/// failed, and what it skipped.
#[component]
fn ReplaySetHeader(
    source: ReplaySetSource,
    #[prop(into)] read: Signal<ReplaySetRead, LocalStorage>,
    #[prop(into)] failure: Signal<Option<String>, LocalStorage>,
    on_reload: UnsyncCallback<()>,
) -> impl IntoView {
    install_stylesheet(SHEET, CSS);
    let services = Services::current();
    let locale = services.locale;
    let glyph = source.glyph();
    let reading_task_key = source.reading_task_key();
    let reload_tooltip_key = source.reload_tooltip_key();
    let title = move || {
        locale.track();
        source.title(services.settings.name_display())
    };
    let status = move || {
        locale.track();
        read.get().status()
    };
    let skipped = move || read.get().skips.total() > 0;

    view! {
        column(class = "wt-replay-set-stats__header", attr:data-testid = "replay-set-stats-header") {
            row(class = "wt-replay-set-stats__bar") {
                row(class = "wt-replay-set-stats__root") {
                    AppIcon(glyph = glyph)
                    text(class = "wt-replay-set-stats__title", attr:data-testid = "replay-set-stats-title") {
                        {title}
                    }
                }
                box(class = "wt-replay-set-stats__rule")
                Show(when = move || status().is_some()) {
                    row(class = "wt-replay-set-stats__status", attr:data-testid = "replay-set-stats-status") {
                        Spinner(label = t!(reading_task_key).into_owned())
                        text {{move || status().unwrap_or_default()}}
                    }
                }
                Show(when = move || read.get().state == ReadState::Finished) {
                    Tooltip {
                        TooltipTrigger {
                            Button(
                                size = ButtonSize::Sm,
                                variant = ButtonVariant::Outline,
                                attr:data-testid = "replay-set-stats-reload",
                                on:click = move |_| on_reload.run(())
                            ) {
                                AppIcon(glyph = Glyph::RotateCw)
                                text {{move || {
                                    locale.track();
                                    t!("ui-stats-directory_reload").into_owned()
                                }}}
                            }
                        }
                        TooltipContent {{move || {
                            locale.track();
                            t!(reload_tooltip_key).into_owned()
                        }}}
                    }
                }
                Show(when = move || failure.with(Option::is_some)) {
                    text(class = "wt-replay-set-stats__failure", attr:data-testid = "replay-set-stats-failure") {
                        {move || {
                            locale.track();
                            failure.get().map(|reason| t!("ui-search-failed", reason = reason).into_owned())
                        }}
                    }
                }
                Show(when = skipped) {
                    box(class = "wt-replay-set-stats__rule")
                    Tooltip {
                        TooltipTrigger {
                            text(class = "wt-replay-set-stats__skipped", attr:data-testid = "replay-set-stats-skipped") {
                                {move || {
                                    locale.track();
                                    t!("ui-stats-directory_skipped", count = read.get().skips.total()).into_owned()
                                }}
                            }
                        }
                        TooltipContent {{move || {
                            locale.track();
                            let skips = read.get().skips;
                            t!(
                                "ui-stats-directory_skipped_detail",
                                unreadable = skips.unreadable,
                                missing_build = skips.missing_build,
                                no_results = skips.no_results
                            )
                            .into_owned()
                        }}}
                    }
                }
            }
            Show(when = move || read.get().progress().is_some()) {
                Progress(
                    attr:data-testid = "replay-set-stats-progress",
                    label = t!(reading_task_key).into_owned(),
                    value = Signal::derive_local(move || {
                        read.get().progress().map(|progress| f64::from(progress.fraction()) * 100.0)
                    })
                )
            }
        }
    }
}

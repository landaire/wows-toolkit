//! Saving the replays dock's arrangement, and putting it back with its replays when the tab is
//! built again.

use std::path::PathBuf;
use std::time::Duration;

use landaire_ui::PanelWidth;
use landaire_ui::SavedLayout;
use landaire_ui::SavedNode;
use landaire_ui::WidthRange;
use wows_toolkit_config::queries;
use zgui::reactive::LocalStorage;
use zgui::reactive::RenderEffect;
use zgui::reactive::RwSignal;
use zgui::reactive::StoredValue;
use zgui::reactive::on_cleanup_local;
use zgui::reactive::prelude::Get;
use zgui::reactive::prelude::GetUntracked;
use zgui::reactive::prelude::GetValue;
use zgui::reactive::prelude::Set;
use zgui::reactive::prelude::SetValue;
use zgui::reactive::prelude::UpdateValue;
use zgui::reactive::prelude::WithValue;
use zgui::task::spawn_local;
use zgui::view::TimeoutHandle;
use zgui::view::Timers;

use crate::long_job::short_job;
use crate::services::Services;
use crate::tabs::replays::workspace::Docked;
use crate::tabs::replays::workspace::ReplayWorkspace;

/// The settings row this dock's layout is kept in.
pub const DOCK_LAYOUT_KEY: &str = "replay_inspector_dock_layout_zgui";

/// The settings row the replay listing panel's width is kept in.
pub const LISTING_WIDTH_KEY: &str = "replay_listing_width";

/// How long the listing width sits still after a drag or key step before it is saved.
pub(super) const LISTING_WIDTH_SAVE_DELAY: Duration = Duration::from_millis(250);

/// Reads the saved listing width once settings are open and saves changes once the drag settles.
pub fn persist_listing_width(services: Services, width: RwSignal<PanelWidth, LocalStorage>, range: WidthRange) {
    let timers = StoredValue::new_local(Timers::current());
    let pending: StoredValue<Option<TimeoutHandle>, LocalStorage> = StoredValue::new_local(None);
    let saved: StoredValue<Option<f32>> = StoredValue::new(None);
    let edited = StoredValue::new(false);
    let started = StoredValue::new(false);

    let loading = RenderEffect::new(move |_| {
        if services.settings.read(|_| ()).is_none() || started.get_value() {
            return;
        }
        let Some(pool) = services.settings.pool() else { return };
        started.set_value(true);
        let _task = spawn_local(async move {
            let read =
                services.on_tokio(async move { queries::try_get_setting::<f32>(&pool, LISTING_WIDTH_KEY).await }).await;
            let stored = match read {
                Ok(Ok(stored)) => stored,
                Ok(Err(err)) => {
                    tracing::warn!("replays: the saved listing width could not be read: {err}");
                    None
                }
                Err(err) => {
                    tracing::warn!("replays: the saved listing width was not read: {err}");
                    None
                }
            };
            if let Some(stored) = stored.filter(|value| value.is_finite())
                && !edited.get_value()
            {
                let clamped = stored.clamp(range.min.0, range.max.0);
                saved.set_value(Some(clamped));
                width.set(PanelWidth(clamped));
            } else {
                saved.set_value(Some(width.get_untracked().0));
            }
        });
    });

    let saving = RenderEffect::new(move |previous: Option<f32>| {
        let now = width.get().0.clamp(range.min.0, range.max.0);
        let Some(previous) = previous else {
            return now;
        };
        if (now - previous).abs() < f32::EPSILON {
            return now;
        }
        if saved.get_value().is_some_and(|stored| (stored - now).abs() < f32::EPSILON) {
            return now;
        }
        edited.set_value(true);
        let write = move || {
            services.settings.save(LISTING_WIDTH_KEY, &now);
            saved.set_value(Some(now));
        };
        let timer = timers
            .with_value(|timers| timers.as_ref().map(|timers| timers.set_timeout(LISTING_WIDTH_SAVE_DELAY, write)));
        match timer {
            Some(timer) => pending.set_value(Some(timer)),
            None => write(),
        }
        now
    });

    on_cleanup_local(move || {
        // Flush a width whose settle timer has not fired yet when the tab closes.
        if pending.try_update_value(Option::take).flatten().is_some()
            && let Some(current) = width.try_get_untracked()
        {
            let now = current.0.clamp(range.min.0, range.max.0);
            if saved.try_get_value().flatten().is_none_or(|stored| (stored - now).abs() >= f32::EPSILON) {
                services.settings.save(LISTING_WIDTH_KEY, &now);
            }
        }
        drop(loading);
        drop(saving);
    });
}

/// Reads the saved layout once the settings are open and puts it back, then saves every change.
///
/// A viewport, a watched playback and a replay whose file is gone are left out of what is put
/// back. Nothing is put back once the reader has opened something, which then wins.
pub fn persist(workspace: ReplayWorkspace) {
    let services = workspace.services;
    // Off until the saved layout was read, so the empty dock does not overwrite it.
    let enabled = StoredValue::new(false);
    let saved: StoredValue<Option<SavedLayout>> = StoredValue::new(None);
    let started = StoredValue::new(false);

    let loading = RenderEffect::new(move |_| {
        if services.settings.read(|_| ()).is_none() || started.get_value() {
            return;
        }
        let Some(pool) = services.settings.pool() else { return };
        started.set_value(true);
        let _task = spawn_local(async move {
            let read = services
                .on_tokio(async move { queries::try_get_setting::<SavedLayout>(&pool, DOCK_LAYOUT_KEY).await })
                .await;
            // An unreadable row is written over by the next change rather than never again.
            let layout = match read {
                Ok(Ok(layout)) => layout,
                Ok(Err(err)) => {
                    tracing::warn!("replays: the saved dock layout could not be read: {err}");
                    None
                }
                Err(err) => {
                    tracing::warn!("replays: the saved dock layout was not read: {err}");
                    None
                }
            };
            if let Some(layout) = layout.filter(|_| !workspace.touched.get_value()) {
                let listed = layout_replays(&layout);
                // Replays that could not be looked for are not opened again; the layout is.
                let present: Vec<PathBuf> =
                    short_job(move || listed.into_iter().filter(|path| path.is_file()).collect()).await.unwrap_or_else(
                        |err| {
                            tracing::warn!(%err, "replays: the saved layout's replays were not looked for");
                            Vec::new()
                        },
                    );
                if !workspace.touched.get_value() {
                    restore(workspace, &layout, present);
                }
            }
            saved.set_value(Some(workspace.dock.dump_untracked()));
            enabled.set_value(true);
        });
    });
    let saving = RenderEffect::new(move |_| {
        let layout = workspace.dock.dump();
        if !enabled.get_value() || saved.with_value(|saved| saved.as_ref() == Some(&layout)) {
            return;
        }
        services.settings.save(DOCK_LAYOUT_KEY, &layout);
        saved.set_value(Some(layout));
    });
    on_cleanup_local(move || {
        drop(loading);
        drop(saving);
    });
}

/// Puts `layout` back with the replays of `present` in it, and takes out what cannot be put back.
pub(super) fn restore(workspace: ReplayWorkspace, layout: &SavedLayout, present: Vec<PathBuf>) {
    let dock = workspace.dock;
    workspace.adopt_restored(present.clone());
    if let Err(err) = dock.restore(layout) {
        tracing::warn!("replays: the saved dock layout was not restored: {err}");
    }
    for entry in dock.panels_untracked() {
        let keeps = matches!(Docked::of(&entry.id), Some(Docked::Replay(path)) if present.contains(&path));
        if !keeps {
            let _ = dock.remove(&entry.id);
        }
    }
    workspace.forget_closed();
}

/// The replays `layout` holds, in no order.
fn layout_replays(layout: &SavedLayout) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    let mut pending: Vec<&SavedNode> = [&layout.center, &layout.left, &layout.right, &layout.bottom]
        .iter()
        .filter_map(|region| region.root.as_ref())
        .collect();
    while let Some(node) = pending.pop() {
        match node {
            SavedNode::Tabs { panels, .. } => {
                paths.extend(panels.iter().filter_map(|entry| match Docked::of(&entry.id) {
                    Some(Docked::Replay(path)) => Some(path),
                    _ => None,
                }))
            }
            SavedNode::Split { parts, .. } => pending.extend(parts.iter().map(|part| &part.node)),
        }
    }
    paths
}

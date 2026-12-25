//! The walk of the replays for capture layouts, which every board window shares.
//!
//! One walk at a time: two would read the same replays and write the same layouts. It belongs to
//! the main window rather than to the board that asked, so that board can close while others wait
//! for what it finds, and it stops when the last board closes.

use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use wows_toolkit_replay_data::tactics::ScanProgress;
use wows_toolkit_replay_data::tactics::board::BoardNotice;
use wows_toolkit_replay_data::tactics::scan::ScanOutcome;
use zgui::reactive::prelude::Set;
use zgui::reactive::prelude::SetValue;
use zgui::reactive::prelude::Update;
use zgui::reactive::prelude::WithUntracked;
use zgui::task::spawn_local;

use crate::long_job::long_job;
use crate::services::Services;
use crate::windows::tactics::TacticsHost;
use crate::windows::tactics::WindowKey;
use crate::windows::tactics::model::BoardModel;

impl TacticsHost {
    /// Reads every replay for the capture layouts of the modes they were played in, for `model`'s
    /// window, writing each new one to the store. Nothing while a walk is running.
    pub(super) fn scan_replays(self, services: Services, model: BoardModel) {
        if self.scan.with_untracked(Option::is_some) {
            return;
        }
        let cancelled = Arc::new(AtomicBool::new(false));
        let Some(job) = model.change(|board| board.scan_job(Arc::clone(&cancelled))).flatten() else { return };
        self.scan.set(Some(ScanProgress { read: 0, total: None }));
        self.scan_cancelled.set_value(cancelled);

        let asked = model.key();
        let pool = services.settings.pool();
        let runtime = services.runtime();
        // The walk reports itself as it goes rather than being polled.
        let (reports, mut progress) = futures::channel::mpsc::unbounded::<ScanProgress>();
        self.in_main_window(move || {
            spawn_local(async move {
                while let Some(step) = futures::StreamExt::next(&mut progress).await {
                    self.scan.update(|scan| {
                        // A report can be read after the walk that made it has ended.
                        if scan.is_some() {
                            *scan = Some(step);
                        }
                    });
                }
            });
            spawn_local(async move {
                let outcome = long_job(move || {
                    let outcome = job.run(|step| {
                        let _ = reports.unbounded_send(step);
                    });
                    // Each new layout on its own rather than the whole store: this walk holds a
                    // copy taken when it began, and writing all of it would put those rows back
                    // over anything written since.
                    if let (Some(pool), Some(runtime)) = (pool, runtime.as_ref()) {
                        for layout in &outcome.fresh {
                            let saved = runtime
                                .block_on(wows_toolkit_replay_data::cap_layout_store::save_layout_to_db(&pool, layout));
                            if let Err(err) = saved {
                                tracing::warn!("tactics: a capture layout was not saved: {err}");
                            }
                        }
                    }
                    outcome
                })
                .await;
                self.scan.set(None);
                match outcome {
                    Ok(ScanOutcome { found, fresh, total }) => {
                        let added = fresh.len();
                        if added > 0 {
                            self.adopt_layouts(found);
                        }
                        self.tell(asked, &BoardNotice::ScanDone { added, total });
                    }
                    Err(err) => self.tell(asked, &BoardNotice::ScanFailed { report: err.report }),
                }
            });
        });
    }

    /// Says `notice` in the window `asked`, or in the one last used when that has closed.
    fn tell(self, asked: WindowKey, notice: &BoardNotice) {
        let model = self.windows.with_untracked(|windows| {
            windows.iter().find(|window| window.seat.key == asked).or(windows.last()).and_then(|window| window.model)
        });
        if let Some(model) = model {
            model.tell(notice);
        }
    }
}

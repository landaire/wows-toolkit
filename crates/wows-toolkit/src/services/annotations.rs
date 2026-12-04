//! The nicknames and notes the reader keeps against other players. The replay inspector, the
//! Current Match roster and the tracker's tables all read and edit this one copy.

use std::collections::HashMap;
use std::sync::Arc;

use futures::StreamExt;
use futures::channel::mpsc;
use sqlx::SqlitePool;
use tokio::runtime::Runtime;
use wows_replays::types::AccountId;
use wows_toolkit_viewmodel::player_tracker::annotations;
use wows_toolkit_viewmodel::player_tracker::annotations::AnnotationEdit;
use wows_toolkit_viewmodel::player_tracker::annotations::PlayerAnnotation;
use wows_toolkit_viewmodel::player_tracker::annotations::PlayerIdentity;
use wows_toolkit_viewmodel::player_tracker::store;
use zgui::reactive::LocalStorage;
use zgui::reactive::RwSignal;
use zgui::reactive::StoredValue;
use zgui::reactive::prelude::Get;
use zgui::reactive::prelude::GetValue;
use zgui::reactive::prelude::Set;
use zgui::reactive::prelude::SetValue;
use zgui::reactive::prelude::Update;
use zgui::reactive::prelude::UpdateValue;
use zgui::reactive::prelude::With;
use zgui::reactive::prelude::WithUntracked;
use zgui::reactive::prelude::WithValue;
use zgui::task::spawn_detached;
use zgui::task::spawn_local;

use crate::services::Settings;
use crate::services::error::AnnotationWriteError;
use crate::services::on_tokio;

/// One edit to write, in the order the edits were made.
struct AnnotationWrite {
    pool: SqlitePool,
    account: AccountId,
    identity: PlayerIdentity,
    edit: AnnotationEdit,
}

/// The annotated accounts, as one handle.
#[derive(Clone, Copy)]
pub struct PlayerAnnotations {
    annotations: RwSignal<HashMap<AccountId, PlayerAnnotation>>,
    /// Whether the stored annotations have been read.
    read: RwSignal<bool>,
    /// Why the last edit was not saved; `None` after one that was.
    error: RwSignal<Option<String>>,
    /// How many edits have been made, so a read that started before one is not taken over it.
    edits: StoredValue<u64>,
    /// Feeds the one task that writes, so two edits of one field land in order. Started by the
    /// first edit.
    writes: StoredValue<Option<mpsc::UnboundedSender<AnnotationWrite>>, LocalStorage>,
    settings: Settings,
    runtime: StoredValue<Option<Arc<Runtime>>>,
}

impl PlayerAnnotations {
    pub(super) fn new(settings: Settings, runtime: StoredValue<Option<Arc<Runtime>>>) -> Self {
        Self {
            annotations: RwSignal::new(HashMap::new()),
            read: RwSignal::new(false),
            error: RwSignal::new(None),
            edits: StoredValue::new(0),
            writes: StoredValue::new_local(None),
            settings,
            runtime,
        }
    }

    /// Reads the stored annotations. Called once the settings database is open, and again after
    /// the tracker is cleared.
    ///
    /// The tracker's legacy settings blob is imported first, since the notes it holds are part
    /// of what this reads; the import runs once, whichever reader reaches it first.
    pub fn read_saved(self) {
        let Some(pool) = self.settings.pool() else { return };
        let runtime = self.runtime.get_value();
        spawn_local(async move {
            // An edit made while the read is out would be undone by what it read: read again.
            loop {
                let edits = self.edits.get_value();
                let reading = pool.clone();
                let read = on_tokio(runtime.clone(), async move {
                    if let Err(err) = store::import_blob_once(&reading).await {
                        tracing::warn!("player annotations: the stored tracker blob was not imported: {err}");
                    }
                    annotations::load(&reading).await
                })
                .await;
                if self.edits.get_value() != edits {
                    continue;
                }
                match read {
                    Ok(Ok(read)) => {
                        self.annotations.set(read);
                        self.read.set(true);
                    }
                    // Left unread rather than taken as empty: an edit made against an empty copy
                    // would overwrite a stored note the reader never saw.
                    Ok(Err(err)) => tracing::warn!("player annotations: the stored annotations were not read: {err}"),
                    Err(err) => tracing::warn!("player annotations: the read did not complete: {err}"),
                }
                break;
            }
        });
    }

    /// Takes `read` as the stored annotations, for a test with no database.
    #[cfg(test)]
    pub fn adopt_for_test(self, read: HashMap<AccountId, PlayerAnnotation>) {
        self.annotations.set(read);
        self.read.set(true);
    }

    /// Whether the stored annotations have been read, before which nothing offers to edit them.
    pub fn is_read(self) -> bool {
        self.read.get()
    }

    /// `account`'s annotation, subscribing to changes.
    pub fn annotation(self, account: AccountId) -> Option<PlayerAnnotation> {
        self.annotations.with(|annotations| annotations.get(&account).cloned())
    }

    /// Reads every annotation, subscribing to changes.
    pub fn with<R>(self, read: impl FnOnce(&HashMap<AccountId, PlayerAnnotation>) -> R) -> R {
        self.annotations.with(read)
    }

    /// Reads every annotation without subscribing.
    pub fn with_untracked<R>(self, read: impl FnOnce(&HashMap<AccountId, PlayerAnnotation>) -> R) -> R {
        self.annotations.with_untracked(read)
    }

    /// Why the last edit was not saved, subscribing to changes.
    pub fn error(self) -> Option<String> {
        self.error.get()
    }

    /// Takes `edit` for `account` at once and writes it in the background. `identity` names the
    /// row the write creates when the tracker has none for the account.
    pub fn edit(self, account: AccountId, identity: PlayerIdentity, edit: AnnotationEdit) {
        let holds = self.annotations.with_untracked(|annotations| {
            annotations.get(&account).map_or_else(|| edit.is_clear(), |annotation| annotation.holds(&edit))
        });
        if holds {
            return;
        }

        self.edits.update_value(|edits| *edits += 1);
        self.annotations.update(|annotations| {
            let annotation = annotations.entry(account).or_default();
            annotation.apply(&edit);
            if annotation.is_empty() {
                annotations.remove(&account);
            }
        });

        let Some(pool) = self.settings.pool() else {
            self.error.set(Some(AnnotationWriteError::NoDatabase.to_string()));
            return;
        };
        let write = AnnotationWrite { pool, account, identity, edit };
        if self.writer().unbounded_send(write).is_err() {
            tracing::warn!("player annotations: the writer has stopped; the edit was not saved");
        }
    }

    fn writer(self) -> mpsc::UnboundedSender<AnnotationWrite> {
        if let Some(writer) = self.writes.with_value(Option::clone) {
            return writer;
        }

        let (writer, mut writes) = mpsc::unbounded::<AnnotationWrite>();
        self.writes.set_value(Some(writer.clone()));
        // Detached: a write must land even when the menu or dialog that asked for it has closed.
        spawn_detached(async move {
            while let Some(write) = writes.next().await {
                let AnnotationWrite { pool, account, identity, edit } = write;
                let runtime = self.runtime.try_get_value().flatten();
                let saved = on_tokio(runtime, async move { annotations::save(&pool, account, &identity, &edit).await })
                    .await
                    .map_err(AnnotationWriteError::from)
                    .and_then(|saved| saved.map_err(AnnotationWriteError::from));
                let failed = saved.err().map(|err| err.to_string());
                if let Some(reason) = &failed {
                    tracing::warn!("player annotations: the edit was not saved: {reason}");
                }
                self.error.set(failed);
            }
        });

        writer
    }
}

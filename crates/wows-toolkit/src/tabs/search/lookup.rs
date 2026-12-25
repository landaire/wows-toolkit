//! The values the index offers for the field a text box is typing into.

use std::sync::Arc;
use std::time::Duration;

use sqlx::SqlitePool;
use wows_core::pseudonym::NameDisplay;
use wows_toolkit_viewmodel::query_bar::suggest::ValueOption;
use wows_toolkit_viewmodel::query_bar::suggest::ValueRequest;
use wows_toolkit_viewmodel::search_results::NameList;
use wows_toolkit_viewmodel::search_results::ValueNames;
use wows_toolkit_viewmodel::search_results::look_up_maps;
use wows_toolkit_viewmodel::search_results::look_up_sources;
use zgui::reactive::LocalStorage;
use zgui::reactive::Owner;
use zgui::reactive::RwSignal;
use zgui::reactive::StoredValue;
use zgui::reactive::prelude::GetValue;
use zgui::reactive::prelude::Set;
use zgui::reactive::prelude::SetValue;
use zgui::reactive::prelude::UpdateValue;
use zgui::reactive::prelude::WithValue;
use zgui::view::TimeoutHandle;
use zgui::view::Timers;

use crate::services::Services;
use crate::services::TokioError;
use crate::tabs::search::model::spawn_under;

/// How long the box sits still before its lookup is sent.
const DEBOUNCE: Duration = Duration::from_millis(150);

/// The names a player or ship field ranks, read for one list and labelled for one display.
struct FieldNames {
    list: NameList,
    display: NameDisplay,
    names: Arc<ValueNames>,
}

/// One text box's lookup, as a `Copy` handle. Each box has its own, so an answer for one is never
/// offered under another.
#[derive(Clone, Copy)]
pub(crate) struct ValueLookup {
    services: Services,
    request: StoredValue<Option<ValueRequest>, LocalStorage>,
    pub options: RwSignal<Vec<ValueOption>, LocalStorage>,
    pub running: RwSignal<bool, LocalStorage>,
    /// Counts the requests, so an answer to one the box has moved on from is told apart.
    asked: StoredValue<u64>,
    /// The names the box's player or ship field ranks, read once while it stays in that field.
    names: StoredValue<Option<FieldNames>, LocalStorage>,
    /// Counts visits to a player or ship field, with the list the current one ranks.
    field: StoredValue<(u64, Option<NameList>)>,
    timers: StoredValue<Option<Timers>, LocalStorage>,
    owner: StoredValue<Option<Owner>, LocalStorage>,
    pause: StoredValue<Option<TimeoutHandle>, LocalStorage>,
}

impl ValueLookup {
    /// Called from the tab's body, which the lookups are cancelled with.
    pub fn new(services: Services) -> Self {
        Self {
            services,
            request: StoredValue::new_local(None),
            options: RwSignal::new_local(Vec::new()),
            running: RwSignal::new_local(false),
            asked: StoredValue::new(0),
            names: StoredValue::new_local(None),
            field: StoredValue::new((0, None)),
            timers: StoredValue::new_local(Timers::current()),
            owner: StoredValue::new_local(Owner::current()),
            pause: StoredValue::new_local(None),
        }
    }

    pub fn with_request<T>(self, read: impl FnOnce(Option<&ValueRequest>) -> T) -> T {
        self.request.with_value(|request| read(request.as_ref()))
    }

    /// Asks the index for `request` once the box has sat still for a moment, or drops the last
    /// answer when the box wants none. A player or ship field's names are read once and ranked for
    /// each value typed into it.
    pub fn ask(self, request: Option<ValueRequest>) {
        if self.request.with_value(|asked| *asked == request) {
            return;
        }
        self.request.set_value(request.clone());
        self.options.set(Vec::new());
        self.pause.set_value(None);
        self.asked.update_value(|asked| *asked += 1);
        // Leaving a player or ship field ends its visit, and the names read for it.
        let list = request.as_ref().and_then(name_list);
        if self.field.with_value(|(_, held)| *held != list) {
            self.names.set_value(None);
            self.field.update_value(|(visit, held)| {
                *visit += 1;
                *held = list;
            });
        }
        let Some((request, pool)) = request.and_then(|request| Some((request, self.services.settings.pool()?))) else {
            self.running.set(false);
            return;
        };

        self.running.set(true);
        let asked = self.asked.get_value();
        let send = move || {
            spawn_under(self.owner, async move {
                let options = self.look_up(pool, request).await;
                // The box has moved on to another value since.
                if self.asked.get_value() != asked {
                    return;
                }
                self.running.set(false);
                self.options.set(options);
            });
        };
        let timer =
            self.timers.with_value(|timers| timers.as_ref().map(|timers| timers.set_timeout(DEBOUNCE, send.clone())));
        match timer {
            Some(timer) => self.pause.set_value(Some(timer)),
            None => send(),
        }
    }

    /// The values `request` offers. A failed lookup offers nothing and is logged: the box still
    /// takes typed text.
    async fn look_up(self, pool: SqlitePool, request: ValueRequest) -> Vec<ValueOption> {
        let services = self.services;
        let (list, needle) = match request {
            ValueRequest::Players { needle } => (NameList::Players, needle),
            ValueRequest::Ships { needle } => (NameList::Ships, needle),
            ValueRequest::Maps => return finished(services.on_tokio(async move { look_up_maps(&pool).await }).await),
            ValueRequest::Sources => {
                return finished(services.on_tokio(async move { look_up_sources(&pool).await }).await);
            }
        };
        let Some(names) = self.field_names(list, pool).await else { return Vec::new() };

        finished(services.on_tokio(async move { names.options(&needle) }).await)
    }

    /// The names `list` ranks: those held for the box's field, or a read of them made now and held
    /// while the box stays in a field of that list.
    async fn field_names(self, list: NameList, pool: SqlitePool) -> Option<Arc<ValueNames>> {
        let display = self.services.settings.name_display_untracked();
        let held = self.names.with_value(|held| {
            held.as_ref()
                .filter(|held| held.list == list && held.display == display)
                .map(|held| Arc::clone(&held.names))
        });
        if held.is_some() {
            return held;
        }

        let started = self.field.with_value(|(visit, _)| *visit);
        let names = match self.services.on_tokio(async move { list.load(&pool).await }).await {
            Ok(Ok(names)) => Arc::new(names.with_display(display)),
            Ok(Err(err)) => {
                tracing::warn!(?list, %err, "search: the name lookup failed");
                return None;
            }
            Err(err) => {
                tracing::warn!(?list, %err, "search: the name lookup did not finish");
                return None;
            }
        };
        // A read that outlived its field visit is not kept for a later one.
        if self.field.with_value(|(visit, _)| *visit == started) {
            self.names.set_value(Some(FieldNames { list, display, names: Arc::clone(&names) }));
        }

        Some(names)
    }
}

/// Which names `request` ranks; none for a field whose values are offered entire.
fn name_list(request: &ValueRequest) -> Option<NameList> {
    match request {
        ValueRequest::Players { .. } => Some(NameList::Players),
        ValueRequest::Ships { .. } => Some(NameList::Ships),
        ValueRequest::Maps | ValueRequest::Sources => None,
    }
}

/// The values a lookup on the runtime found; none, logged, when it did not finish.
fn finished(read: Result<Vec<ValueOption>, TokioError>) -> Vec<ValueOption> {
    read.unwrap_or_else(|err| {
        tracing::warn!(%err, "search: the value lookup did not finish");
        Vec::new()
    })
}

//! The Search tab's state: the query bar's committed pills and typed term, its history, undo and
//! completions, and the results of the last run.
//!
//! The bar keeps two texts apart: `committed`, the finished terms drawn as pills, and `pending`,
//! the term still being typed. Enter, or a completion that leaves a query that parses, moves the
//! typed term into the pills.

use std::collections::HashMap;
use std::collections::HashSet;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use wows_replays::types::AccountId;
use wows_replays::types::GameParamId;
use wows_toolkit_config::index::query;
use wows_toolkit_config::index::query::SortColumn;
use wows_toolkit_config::index::query::SortSpec;
use wows_toolkit_config::index::query_ast::MatchExpr;
use wows_toolkit_config::index::query_ast::OperatorPreferences;
use wows_toolkit_config::index::query_ast::Value;
use wows_toolkit_config::index::query_ast::ValueKind;
use wows_toolkit_config::index::query_sql::CompileCtx;
use wows_toolkit_config::index::query_text;
use wows_toolkit_config::index::rows::MatchHit;
use wows_toolkit_config::index::rows::SourceId;
use wows_toolkit_viewmodel::query_bar::label::NameCache;
use wows_toolkit_viewmodel::query_bar::label::PillIds;
use wows_toolkit_viewmodel::query_bar::picker;
use wows_toolkit_viewmodel::query_bar::picker::Completion;
use wows_toolkit_viewmodel::query_bar::picker::SelectionEdit;
use wows_toolkit_viewmodel::query_bar::picker::StructuralEdit;
use wows_toolkit_viewmodel::query_bar::picker::TermEdit;
use wows_toolkit_viewmodel::query_bar::picker::ValueRow;
use wows_toolkit_viewmodel::query_bar::select;
use wows_toolkit_viewmodel::query_bar::select::Selection;
use wows_toolkit_viewmodel::query_bar::suggest;
use wows_toolkit_viewmodel::query_bar::suggest::TermField;
use wows_toolkit_viewmodel::query_bar::suggest::ValueEditor;
use wows_toolkit_viewmodel::query_bar::suggest::ValueOption;
use wows_toolkit_viewmodel::query_bar::tokens;
use wows_toolkit_viewmodel::query_bar::tokens::NodePath;
use wows_toolkit_viewmodel::search::try_resolve_ship_name;
use wows_toolkit_viewmodel::search_results::RESULT_LIMIT;
use wows_toolkit_viewmodel::search_results::look_up_pill_names;
use wows_toolkit_viewmodel::search_settings;
use wows_toolkit_viewmodel::search_settings::SEARCH_SETTINGS_KEY;
use wows_toolkit_viewmodel::search_settings::SavedSearch;
use zgui::reactive::LocalStorage;
use zgui::reactive::Owner;
use zgui::reactive::RwSignal;
use zgui::reactive::StoredValue;
use zgui::reactive::prelude::Get;
use zgui::reactive::prelude::GetUntracked;
use zgui::reactive::prelude::GetValue;
use zgui::reactive::prelude::Set;
use zgui::reactive::prelude::SetValue;
use zgui::reactive::prelude::Update;
use zgui::reactive::prelude::UpdateValue;
use zgui::reactive::prelude::With;
use zgui::reactive::prelude::WithUntracked;
use zgui::reactive::prelude::WithValue;
use zgui::task::spawn_local;
use zgui::view::TimeoutHandle;
use zgui::view::Timers;
use zgui::vocab::Modifiers;

use crate::long_job::long_job;
use crate::long_job::short_job;
use crate::services::Services;
use crate::shell::tabs::SearchedQuery;
use crate::tabs::search::lookup::ValueLookup;

/// How many structural edits can be stepped back through.
const UNDO_DEPTH: usize = 64;

/// How long a typed edit waits before the results follow it.
const RERUN_DELAY: Duration = Duration::from_millis(250);

/// Whether replacing the box's text is something the reader may want completions for.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Offer {
    /// A fragment was taken and may be continued, so what can follow it is offered.
    WhatFollows,
    /// The text is an answer rather than a fragment: a committed query, a step through the history,
    /// a picked date.
    Nothing,
}

/// Where the tab is in running a query.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Status {
    /// Nothing asked for yet.
    Idle,
    /// The query text did not parse: what the parser objected to, the part of the text it
    /// objected at, and the text.
    Invalid {
        reason: String,
        span: std::ops::Range<usize>,
        text: String,
    },
    Running,
    Failed(String),
    Done,
}

/// What a click on a pill does to the selection, by the modifiers held.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PillClick {
    /// Selects the pill alone.
    Only,
    /// Adds the pill to the selection, or takes it out again.
    Toggle,
    /// Selects every pill from the one last selected through this one.
    Through,
}

impl PillClick {
    pub fn of(modifiers: Modifiers) -> Self {
        if modifiers.shift() {
            Self::Through
        } else if modifiers.primary() {
            Self::Toggle
        } else {
            Self::Only
        }
    }
}

/// A value being changed in its pill.
#[derive(Clone)]
pub(crate) struct ValueEdit {
    pub path: NodePath,
    leaf: NodePath,
    seed: MatchExpr,
    tail: NodePath,
    field: TermField,
    /// The text the box opened with, so a box left untouched is told apart.
    opened_with: String,
    /// The query to go back to if no value is chosen. Set while the pill was just given a field
    /// its old value does not fit, so the value it holds is one nobody chose.
    before: Option<MatchExpr>,
}

impl ValueEdit {
    /// Whether the pill waits for a value to go with its new field.
    pub fn awaits_value(&self) -> bool {
        self.before.is_some()
    }

    /// Whether the box holds a name to look up rather than the value itself, as a ship's does. A
    /// map's name is its value.
    fn holds_name(&self) -> bool {
        self.field.value_kind() != ValueKind::Text && matches!(suggest::value_editor(self.field), ValueEditor::Lookup)
    }

    /// What `text` asks the lookup for. The value the box opened with is not a search.
    fn needle<'a>(&self, text: &'a str) -> &'a str {
        if text == self.opened_with { "" } else { text.trim() }
    }

    /// The value `text` spells for the field. Text is taken as it stands, since quoting belongs to
    /// the grammar and not to the box.
    fn read(&self, text: &str) -> Option<Value> {
        match self.field.value_kind() {
            ValueKind::Text => (!text.trim().is_empty()).then(|| Value::Text(text.to_owned())),
            kind => query_text::parse_roster_value(kind, text.trim()),
        }
    }
}

/// What the bar holds: the finished terms, and the one still being typed.
#[derive(Clone, Debug, PartialEq, Eq)]
struct BarText {
    committed: String,
    pending: String,
}

/// One run's results.
#[derive(Clone, Default)]
pub(crate) struct Results {
    pub hits: Rc<Vec<MatchHit>>,
    /// Whether each hit's replay is still on disk, checked once per run rather than per draw.
    pub on_disk: Rc<Vec<bool>>,
    /// Whether the run had more matches than it asked for.
    pub truncated: bool,
    /// Which run these came from, so a row from another run is told apart.
    pub generation: u64,
}

/// Which saved fields the reader changed before the saved row was read back, so the read does not
/// overwrite them.
#[derive(Clone, Copy, Default)]
struct Dirty {
    query: bool,
    history: bool,
    sort: bool,
    operator_preferences: bool,
}

impl Dirty {
    fn any(self) -> bool {
        self.query || self.history || self.sort || self.operator_preferences
    }
}

/// A field of the `search` row whose write failed, kept for the retry.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct FailedWrite {
    pub field: &'static str,
    pub value: serde_json::Value,
    pub message: String,
}

/// An Up walk through the history: how far back it is, and the text it started from.
#[derive(Clone)]
struct HistoryWalk {
    at: usize,
    started_from: String,
}

/// The ids a name lookup was sent for, found or not, so an id the index does not know is not asked
/// for again on every edit while its pill stays.
#[derive(Default)]
struct AskedNames {
    /// Counts the times the index changed under the names asked for, so a reply to a lookup sent
    /// before the change is told apart.
    round: u64,
    ships: HashSet<GameParamId>,
    players: HashSet<AccountId>,
    sources: HashSet<SourceId>,
}

impl AskedNames {
    /// Drops from `ids` what was asked for already, noting the rest as asked.
    fn keep_unasked(&mut self, ids: &mut PillIds) {
        ids.ships.retain(|id| self.ships.insert(*id));
        ids.players.retain(|id| self.players.insert(*id));
        ids.sources.retain(|id| self.sources.insert(*id));
    }

    /// Forgets every id asked for, and every lookup still out, since the index changed.
    fn forget(&mut self) {
        self.round += 1;
        self.ships.clear();
        self.players.clear();
        self.sources.clear();
    }
}

/// Whether the game-mode gap is being counted, and whether a run asked for it again meanwhile.
#[derive(Clone, Copy, PartialEq, Eq)]
enum GapLookup {
    Idle,
    Running { again: bool },
}

/// The Search tab's state, as one `Copy` handle.
#[derive(Clone, Copy)]
pub(crate) struct Search {
    services: Services,
    pub committed: RwSignal<String, LocalStorage>,
    /// The term being typed, which the bar's text box is bound to.
    pub pending: RwSignal<String, LocalStorage>,
    /// The committed query, which is what the pills read back.
    pub reading: RwSignal<Option<MatchExpr>, LocalStorage>,
    /// The names the pills' ids stand for, players by their real names. See [`Self::pill_names`].
    names: RwSignal<NameCache, LocalStorage>,
    asked_names: StoredValue<AskedNames, LocalStorage>,
    pub selection: RwSignal<Selection, LocalStorage>,
    selection_anchor: StoredValue<Option<NodePath>, LocalStorage>,
    selection_focus: StoredValue<Option<NodePath>, LocalStorage>,
    undo: StoredValue<Vec<BarText>, LocalStorage>,
    redo: StoredValue<Vec<BarText>, LocalStorage>,
    pub history: RwSignal<Vec<String>, LocalStorage>,
    history_walk: StoredValue<Option<HistoryWalk>, LocalStorage>,
    pub completions: RwSignal<Vec<Completion>, LocalStorage>,
    /// The text the completions were last built for. Text the tab sets itself is recorded here so
    /// it is not read back as typing.
    completion_source: RwSignal<String, LocalStorage>,
    pub completions_open: RwSignal<bool, LocalStorage>,
    /// The dropdown row the keyboard is on. `None` while the caret is being typed at, so Enter
    /// runs the query rather than taking whatever row happened to be first.
    pub cursor: RwSignal<Option<usize>, LocalStorage>,
    /// The values the index offers the term being typed.
    pub typed_values: ValueLookup,
    pub value_edit: RwSignal<Option<ValueEdit>, LocalStorage>,
    pub value_text: RwSignal<String, LocalStorage>,
    pub value_error: RwSignal<bool, LocalStorage>,
    /// The values the index offers the pill being edited.
    pub pill_values: ValueLookup,
    /// The row under the pill's box the keyboard is on.
    pub value_cursor: RwSignal<Option<usize>, LocalStorage>,
    pub sort: RwSignal<SortSpec, LocalStorage>,
    pub operator_preferences: RwSignal<OperatorPreferences, LocalStorage>,
    pub results: RwSignal<Results, LocalStorage>,
    pub status: RwSignal<Status, LocalStorage>,
    /// The query the results on screen came from.
    pub ran: RwSignal<Option<MatchExpr>, LocalStorage>,
    /// How many indexed matches carry no game mode. `None` until asked.
    pub game_mode_gap: RwSignal<Option<i64>, LocalStorage>,
    gap_lookup: StoredValue<GapLookup>,
    /// How many game-mode gap counts have landed, for the tests.
    #[cfg(test)]
    gap_counts: StoredValue<u32>,
    generation: StoredValue<u64>,
    last_run: StoredValue<String, LocalStorage>,
    dirty: StoredValue<Dirty>,
    opened: StoredValue<bool>,
    pub load_error: RwSignal<Option<String>, LocalStorage>,
    pub save_error: RwSignal<Option<FailedWrite>, LocalStorage>,
    write_lock: StoredValue<Arc<futures::lock::Mutex<()>>>,
    /// Ship names resolved against each result's own build, keyed by that build.
    pub resolved_ships: RwSignal<HashMap<(u32, GameParamId), String>, LocalStorage>,
    timers: StoredValue<Option<Timers>, LocalStorage>,
    /// The tab's scope. Work started from a timer runs outside it, so every task is spawned in it
    /// to be cancelled with the tab.
    owner: StoredValue<Option<Owner>, LocalStorage>,
    rerun: StoredValue<Option<TimeoutHandle>, LocalStorage>,
}

impl Search {
    /// Called from the tab's body.
    pub fn new(services: Services) -> Self {
        Self {
            services,
            committed: RwSignal::new_local(String::new()),
            pending: RwSignal::new_local(String::new()),
            reading: RwSignal::new_local(None),
            names: RwSignal::new_local(NameCache::default()),
            asked_names: StoredValue::new_local(AskedNames::default()),
            selection: RwSignal::new_local(Selection::default()),
            selection_anchor: StoredValue::new_local(None),
            selection_focus: StoredValue::new_local(None),
            undo: StoredValue::new_local(Vec::new()),
            redo: StoredValue::new_local(Vec::new()),
            history: RwSignal::new_local(Vec::new()),
            history_walk: StoredValue::new_local(None),
            completions: RwSignal::new_local(Vec::new()),
            completion_source: RwSignal::new_local(String::new()),
            completions_open: RwSignal::new_local(false),
            cursor: RwSignal::new_local(None),
            typed_values: ValueLookup::new(services),
            value_edit: RwSignal::new_local(None),
            value_text: RwSignal::new_local(String::new()),
            value_error: RwSignal::new_local(false),
            pill_values: ValueLookup::new(services),
            value_cursor: RwSignal::new_local(None),
            sort: RwSignal::new_local(SortSpec::default()),
            operator_preferences: RwSignal::new_local(OperatorPreferences::default()),
            results: RwSignal::new_local(Results::default()),
            status: RwSignal::new_local(Status::Idle),
            ran: RwSignal::new_local(None),
            game_mode_gap: RwSignal::new_local(None),
            gap_lookup: StoredValue::new(GapLookup::Idle),
            #[cfg(test)]
            gap_counts: StoredValue::new(0),
            generation: StoredValue::new(0),
            last_run: StoredValue::new_local(String::new()),
            dirty: StoredValue::new(Dirty::default()),
            opened: StoredValue::new(false),
            load_error: RwSignal::new_local(None),
            save_error: RwSignal::new_local(None),
            write_lock: StoredValue::new(Arc::new(futures::lock::Mutex::new(()))),
            resolved_ships: RwSignal::new_local(HashMap::new()),
            timers: StoredValue::new_local(Timers::current()),
            owner: StoredValue::new_local(Owner::current()),
            rerun: StoredValue::new_local(None),
        }
    }

    /// The whole query: what the pills hold and what is being typed after them.
    pub fn full_query(self) -> String {
        let pending = self.pending.get_untracked();
        let pending = pending.trim();
        self.committed.with_untracked(|committed| match (committed.trim(), pending) {
            ("", rest) => rest.to_string(),
            (pills, "") => pills.to_string(),
            (pills, rest) => format!("{pills} {rest}"),
        })
    }

    /// What the dropdown offers: the values the caret's own field takes once the index has
    /// answered, and otherwise the vocabulary a new term may start with. Reactive.
    pub fn offered(self) -> Vec<Completion> {
        let options = self.typed_values.options.get();
        if options.is_empty() {
            return self.completions.get();
        }
        self.typed_values
            .with_request(|request| picker::value_completions(&self.completion_source.get(), request, &options))
    }

    /// Runs `work` in the tab's scope, so it is cancelled with the tab wherever it was started.
    fn spawn(self, work: impl Future<Output = ()> + 'static) {
        spawn_under(self.owner, work);
    }

    /// [`Self::offered`], for a listener.
    pub fn offered_untracked(self) -> Vec<Completion> {
        let options = self.typed_values.options.get_untracked();
        if options.is_empty() {
            return self.completions.get_untracked();
        }
        self.typed_values.with_request(|request| {
            picker::value_completions(&self.completion_source.get_untracked(), request, &options)
        })
    }

    /// Replaces the box's text. `Offer::Nothing` also records it as what the completions were last
    /// built for, so it is not read back as typing.
    pub fn set_bar_text(self, text: &str, offer: Offer) {
        if offer == Offer::Nothing {
            self.completions.set(Vec::new());
            self.completion_source.set(text.to_string());
            self.cursor.set(None);
            self.completions_open.set(false);
        }
        self.pending.set(text.to_string());
    }

    /// Follows the box's text after an edit. Text the tab set itself is skipped: only typing
    /// offers completions and queues a re-run. `focused` is whether the box has the caret.
    pub fn typed(self, text: &str, focused: bool) {
        if self.completion_source.with_untracked(|source| source == text) {
            return;
        }
        let completions = self.operator_preferences.with_untracked(|prefs| picker::completions(text, prefs));
        self.completions.set(completions);
        self.completion_source.set(text.to_string());
        self.cursor.set(None);
        self.completions_open.set(focused);
        self.typed_values.ask(suggest::value_request_for(text));

        self.dirty.update_value(|dirty| dirty.query = true);
        let whole = self.full_query();
        if whole == self.last_run.get_value() {
            return;
        }
        // Typing is a new query, not a step in the walk.
        let left_walk = self.history_walk.with_value(|walk| {
            walk.as_ref()
                .is_some_and(|walk| self.history.with_untracked(|history| history.get(walk.at) != Some(&whole)))
        });
        if left_walk {
            self.history_walk.set_value(None);
        }
        let timer = self
            .timers
            .with_value(|timers| timers.as_ref().map(|timers| timers.set_timeout(RERUN_DELAY, move || self.run())));
        match timer {
            Some(timer) => self.rerun.set_value(Some(timer)),
            None => self.run(),
        }
    }

    /// Enter in the box: the query runs, is remembered, and the typed term becomes a pill.
    pub fn press_enter(self) {
        self.dirty.update_value(|dirty| dirty.query = true);
        self.rerun.set_value(None);
        self.completions_open.set(false);
        self.cursor.set(None);
        self.remember_query();
        self.commit_typed();
    }

    /// Turns what has been typed into a pill. A term half typed is not a filter, so this waits for
    /// Enter rather than following each keystroke.
    pub fn commit_typed(self) {
        let whole = self.full_query();
        let parsed = query_text::parse_query(&whole);
        // Nothing typed adds no term, and text that is not a query yet stays in the box with its
        // error showing.
        if parsed.is_err() || self.pending.with_untracked(|pending| pending.trim().is_empty()) {
            self.run();
            return;
        }
        self.remember_for_undo();
        // The pills' places in the query shift as a term joins them.
        self.clear_pill_selection();
        self.committed.set(whole);
        self.set_bar_text("", Offer::Nothing);
        self.reading.set(parsed.ok());
        self.run();
    }

    /// Puts a taken completion in the box, committing it when it leaves a query that parses.
    pub fn take_completion(self, replacement: String, offer: Offer) {
        self.set_bar_text(&replacement, offer);
        self.cursor.set(None);
        if query_text::parse_query(&self.full_query()).is_ok() {
            self.commit_typed();
        }
    }

    /// A day taken from the calendar replaces the half-typed value under the caret.
    pub fn take_date(self, day: &str) {
        let text = self.pending.get_untracked();
        self.take_completion(suggest::replace_active_value(&text, day), Offer::Nothing);
    }

    /// Puts `query` in the bar as pills and runs it, for a caller outside the bar such as the
    /// palette's seeded searches.
    pub fn set_query_text(self, text: String) {
        self.dirty.update_value(|dirty| dirty.query = true);
        self.restore_query_text(text);
        self.run();
    }

    fn restore_query_text(self, text: String) {
        self.end_value_edit();
        self.clear_pill_selection();
        let reading = query_text::parse_query(&text).ok();
        if reading.is_some() {
            self.committed.set(text);
            self.set_bar_text("", Offer::Nothing);
        } else {
            // A query that does not parse stays in the box for correction.
            self.committed.set(String::new());
            self.set_bar_text(&text, Offer::Nothing);
        }
        self.reading.set(reading);
    }

    fn bar_text(self) -> BarText {
        BarText { committed: self.committed.get_untracked(), pending: self.pending.get_untracked() }
    }

    /// Puts back what the bar held and runs it.
    fn restore_bar_text(self, held: BarText) {
        let BarText { committed, pending } = held;
        self.history_walk.set_value(None);
        self.restore_query_text(committed);
        // Committed text that does not parse went to the box instead of the pills.
        if self.pending.with_untracked(String::is_empty) {
            self.set_bar_text(&pending, Offer::Nothing);
        }
        self.dirty.update_value(|dirty| dirty.query = true);
        self.rerun.set_value(None);
        self.run();
    }

    /// Puts the query as it stands on the undo stack.
    fn remember_for_undo(self) {
        let current = self.bar_text();
        if self.undo.with_value(|undo| undo.last() == Some(&current)) {
            return;
        }
        self.undo.update_value(|undo| {
            undo.push(current);
            if undo.len() > UNDO_DEPTH {
                undo.remove(0);
            }
        });
        // A new edit is a new branch; what was undone no longer follows.
        self.redo.update_value(Vec::clear);
    }

    #[cfg(test)]
    pub fn can_undo(self) -> bool {
        self.undo.with_value(|undo| !undo.is_empty())
    }

    #[cfg(test)]
    pub fn can_redo(self) -> bool {
        self.redo.with_value(|redo| !redo.is_empty())
    }

    /// Steps back to the query before the last structural edit.
    pub fn undo_edit(self) {
        let Some(previous) = self.undo.try_update_value(Vec::pop).flatten() else { return };
        let current = self.bar_text();
        self.redo.update_value(|redo| redo.push(current));
        self.restore_bar_text(previous);
    }

    /// Steps forward again to a query that was undone.
    pub fn redo_edit(self) {
        let Some(next) = self.redo.try_update_value(Vec::pop).flatten() else { return };
        let current = self.bar_text();
        self.undo.update_value(|undo| undo.push(current));
        self.restore_bar_text(next);
    }

    /// The query as its reader means it: what the pills show, less a value nobody has chosen yet.
    fn settled(self) -> Option<MatchExpr> {
        let before = self.value_edit.with_untracked(|edit| edit.as_ref().and_then(|edit| edit.before.clone()));

        before.or_else(|| self.reading.get_untracked())
    }

    /// Makes `expr` the pills' query, as one undo step, and runs it. The term being typed stays in
    /// the box. An edit that changed nothing takes no step.
    fn commit_edit(self, expr: MatchExpr) {
        if self.settled().as_ref() == Some(&expr) {
            self.cancel_value_edit();
            return;
        }
        self.remember_for_undo();
        self.history_walk.set_value(None);
        self.end_value_edit();
        self.clear_pill_selection();
        self.committed.set(query_text::print_query(&expr));
        self.reading.set(Some(expr));
        self.dirty.update_value(|dirty| dirty.query = true);
        self.rerun.set_value(None);
        self.run();
    }

    /// Applies one of a pill menu's edits.
    pub fn apply_structural_edit(self, path: NodePath, edit: StructuralEdit) {
        if edit == StructuralEdit::ToggleSelected {
            // An arrow step afterwards carries on from the pill just clicked.
            let selected = self.selection.with_untracked(|selection| selection.contains(&path));
            let end = (!selected).then(|| path.clone());
            self.selection_anchor.set_value(end.clone());
            self.selection_focus.set_value(end);
            self.selection.update(|selection| selection.toggle(path));
            return;
        }

        let Some(expr) = self.settled() else { return };
        self.commit_edit(
            self.selection.with_untracked(|selection| picker::apply_structural_edit(expr, &path, edit, selection)),
        );
    }

    /// Applies a toolbar button's edit to every selected pill.
    pub fn edit_selection(self, edit: SelectionEdit) {
        let Some(expr) = self.settled() else { return };
        self.commit_edit(self.selection.with_untracked(|selection| picker::edit_selection(expr, selection, edit)));
    }

    /// Swaps the and/or joining the group at `group`.
    pub fn flip_connector(self, group: &NodePath) {
        let Some(expr) = self.settled() else { return };
        self.commit_edit(picker::with_connector_flipped(expr, group));
    }

    /// Lifts the members of the group at `group` into the one above it.
    pub fn ungroup(self, group: &NodePath) {
        let Some(mut expr) = self.settled() else { return };
        if select::ungroup(&mut expr, group) {
            select::canonicalise(&mut expr);
            self.commit_edit(expr);
        }
    }

    /// Makes a change taken from a pill's menu. A field the old value does not fit opens an editor
    /// for a new value, and the query stays as it was until one is chosen.
    pub fn edit_term(self, path: &NodePath, edit: &TermEdit) {
        let Some(expr) = self.reading.get_untracked() else { return };
        let edited =
            self.operator_preferences.with_untracked(|prefs| picker::apply_term_edit(&expr, path, edit, prefs));
        let Some(edited) = edited else { return };
        if edited.value_chosen {
            self.commit_edit(edited.expr);
            return;
        }

        let before = self.settled();
        self.end_value_edit();
        self.clear_pill_selection();
        self.reading.set(Some(edited.expr));
        self.open_value_edit(path.clone(), before);
    }

    /// Puts the caret back in the text, with no pill under it.
    pub fn clear_pill_selection(self) {
        // Left alone when empty, so what follows the selection does not run for nothing.
        if self.has_pill_selection() {
            self.selection.set(Selection::default());
        }
        self.selection_anchor.set_value(None);
        self.selection_focus.set_value(None);
    }

    /// Selects with the pointer. A pill inside a quantifier's bracket is passed over: the query
    /// holds the quantifier as a whole, so nothing could be done to the pill alone.
    pub fn click_pill(self, path: NodePath, click: PillClick) {
        let Some(expr) = self.reading.get_untracked() else { return };
        if !select::addresses_match_node(&expr, &path) {
            return;
        }
        self.close_completions();
        match click {
            PillClick::Only => self.select_only(path),
            PillClick::Toggle => self.apply_structural_edit(path, StructuralEdit::ToggleSelected),
            PillClick::Through => self.select_through(&self.selectable_paths(&expr), path),
        }
    }

    fn selectable_paths(self, expr: &MatchExpr) -> Vec<NodePath> {
        select::selectable_paths(expr, &self.names.with_untracked(|names| tokens::tokenize(expr, names)))
    }

    fn select_only(self, path: NodePath) {
        self.selection.update(|selection| selection.set_one(path.clone()));
        self.selection_anchor.set_value(Some(path.clone()));
        self.selection_focus.set_value(Some(path));
    }

    /// Selects the pills of `paths` from the anchor through `target`.
    fn select_through(self, paths: &[NodePath], target: NodePath) {
        let anchor = self.selection_anchor.get_value().unwrap_or_else(|| target.clone());
        self.selection.update(|selection| selection.set_many(select::range(paths, &anchor, &target)));
        self.selection_anchor.set_value(Some(anchor));
        self.selection_focus.set_value(Some(target));
    }

    /// Moves the selection onto the pill beside the one it is on, or onto the last pill when the
    /// caret is still in the text. `extend` grows the selection from its anchor.
    pub fn step_pill_selection(self, back: bool, extend: bool) {
        let Some(expr) = self.reading.get_untracked() else { return };
        let paths = self.selectable_paths(&expr);
        let from = self.selection_focus.get_value();
        let Some(target) = select::step(&paths, from.as_deref(), back) else {
            // Stepping forward off the last pill puts the caret back in the text.
            if !back {
                self.clear_pill_selection();
            }
            return;
        };

        if extend {
            self.select_through(&paths, target);
        } else {
            self.select_only(target);
        }
    }

    /// Takes the pill before the caret, or the selection where there is one.
    pub fn delete_at_caret(self) {
        let Some(mut expr) = self.settled() else { return };
        if self.selection.with_untracked(Selection::is_empty) {
            let stream = self.names.with_untracked(|names| tokens::tokenize(&expr, names));
            let Some(target) = select::step(&select::pill_paths(&stream), None, true) else { return };
            if !select::addresses_node(&expr, &target) {
                return;
            }
            let mut one = Selection::default();
            one.set_one(target);
            select::delete(&mut expr, &one);
        } else {
            self.selection.with_untracked(|selection| select::delete(&mut expr, selection));
        }
        select::canonicalise(&mut expr);
        self.commit_edit(expr);
    }

    pub fn has_pill_selection(self) -> bool {
        !self.selection.with_untracked(Selection::is_empty)
    }

    /// Moves the dropdown highlight `delta` rows, out of `offered`. The first press lands on the
    /// first row whichever way it went: Down opens at the top and Up at the bottom.
    pub fn move_cursor(self, delta: isize, offered: usize) {
        if let Some(next) = stepped(self.cursor.get_untracked(), delta, offered) {
            self.cursor.set(Some(next));
        }
    }

    /// [`Self::move_cursor`], for the rows under the pill's box.
    pub fn move_value_cursor(self, delta: isize) {
        let offered = self.value_rows_untracked().len();
        if let Some(next) = stepped(self.value_cursor.get_untracked(), delta, offered) {
            self.value_cursor.set(Some(next));
        }
    }

    pub fn close_completions(self) {
        if self.completions_open.get_untracked() {
            self.completions_open.set(false);
            self.cursor.set(None);
        }
    }

    /// Empties the box and runs what the pills hold, with the completions closed. Run at once
    /// rather than after the typing delay, so a search still running for the old text cannot land.
    pub fn clear_typed(self) {
        self.set_bar_text("", Offer::Nothing);
        self.typed_values.ask(None);
        self.dirty.update_value(|dirty| dirty.query = true);
        self.rerun.set_value(None);
        self.run();
    }

    /// Puts an older (positive `delta`) or newer query in the bar. Walking past the newest
    /// restores the text the walk started from.
    pub fn walk_history(self, delta: isize) {
        if self.history.with_untracked(Vec::is_empty) {
            return;
        }
        let (at, started_from) = match self.history_walk.get_value() {
            Some(walk) => (walk.at as isize + delta, walk.started_from),
            None if delta > 0 => (0, self.full_query()),
            // Down with no walk in progress is not a recall.
            None => return,
        };

        let text = if at < 0 {
            started_from.clone()
        } else {
            match self.history.with_untracked(|history| history.get(at as usize).cloned()) {
                Some(entry) => entry,
                // Past the oldest: stay where the walk already is.
                None => return,
            }
        };

        self.remember_for_undo();
        self.end_value_edit();
        self.clear_pill_selection();
        self.committed.set(text.clone());
        self.set_bar_text("", Offer::Nothing);
        self.reading.set(query_text::parse_query(&text).ok());
        self.history_walk.set_value((at >= 0).then_some(HistoryWalk { at: at as usize, started_from }));
        self.run();
    }

    /// Records the bar's text as a query that was run. Only an explicit run is remembered, or the
    /// history would fill with every prefix of a typed query.
    fn remember_query(self) {
        let text = self.full_query();
        let changed =
            self.history.try_update(|history| search_settings::remember_query(history, &text)).unwrap_or(false);
        if !changed {
            return;
        }
        self.dirty.update_value(|dirty| dirty.history = true);
        let history = self.history.get_untracked();
        self.save_field("history", serde_json::json!(history));
    }

    /// Starts changing the value of the pill at `path`.
    pub fn begin_value_edit(self, path: NodePath) {
        self.clear_pill_selection();
        self.open_value_edit(path, None);
    }

    /// Opens the editor on the value of the pill at `path`. `before` is the query to go back to
    /// when the value it holds is one nobody chose, and the box then opens empty.
    fn open_value_edit(self, path: NodePath, before: Option<MatchExpr>) {
        let Some(expr) = self.reading.get_untracked() else { return };
        let Some(term_path) = select::segment_path(&expr, &path) else { return };
        let Some((field, _, value)) = select::term_at(&expr, &term_path) else { return };
        let Some((leaf, seed, tail)) = select::leaf_seed(&expr, &term_path) else { return };

        let mut edit = ValueEdit { path, leaf, seed, tail, field, opened_with: String::new(), before };
        if !edit.awaits_value() && !edit.holds_name() {
            edit.opened_with = match value {
                Value::Text(text) => text.clone(),
                value => query_text::print_value(value),
            };
        }
        self.value_text.set(edit.opened_with.clone());
        self.value_error.set(false);
        self.value_cursor.set(None);
        self.close_completions();
        self.value_edit.set(Some(edit));
        self.ask_pill_values();
    }

    /// Follows the text of the pill's box after an edit.
    pub fn value_typed(self) {
        self.value_error.set(false);
        self.value_cursor.set(None);
        self.ask_pill_values();
    }

    fn ask_pill_values(self) {
        let request = self.value_edit.with_untracked(|edit| {
            let edit = edit.as_ref()?;
            self.value_text.with_untracked(|text| suggest::segment_value_request(edit.field, edit.needle(text)))
        });
        self.pill_values.ask(request);
    }

    /// The rows under the pill's box. Reactive.
    pub fn value_rows(self) -> Vec<ValueRow> {
        self.value_edit.with(|edit| {
            self.value_text
                .with(|text| self.pill_values.options.with(|options| self.rows_for(edit.as_ref(), text, options)))
        })
    }

    /// [`Self::value_rows`], for a listener.
    fn value_rows_untracked(self) -> Vec<ValueRow> {
        self.value_edit.with_untracked(|edit| {
            self.value_text.with_untracked(|text| {
                self.pill_values.options.with_untracked(|options| self.rows_for(edit.as_ref(), text, options))
            })
        })
    }

    fn rows_for(self, edit: Option<&ValueEdit>, text: &str, options: &[ValueOption]) -> Vec<ValueRow> {
        let Some(edit) = edit else { return Vec::new() };

        self.pill_values
            .with_request(|request| Some(picker::value_rows(request?, edit.needle(text), options)))
            .unwrap_or_default()
    }

    /// Whether the text typed in the pill's box matches nothing the index offers. Reactive.
    pub fn value_unmatched(self) -> bool {
        let searching = self
            .value_edit
            .with(|edit| edit.as_ref().is_some_and(|edit| self.value_text.with(|text| !edit.needle(text).is_empty())));

        searching && !self.pill_values.running.get() && self.value_rows().is_empty()
    }

    /// The day the text of a date's box names, for its calendar to show. Reactive.
    pub fn value_day(self) -> Option<jiff::civil::Date> {
        let read = self.value_text.with(|text| query_text::parse_roster_value(ValueKind::Timestamp, text.trim()));
        match read {
            Some(Value::Timestamp(at)) => Some(query_text::local_date(at)),
            _ => None,
        }
    }

    /// Enter in the pill's box: takes the highlighted row, else the best match for a name, else
    /// what is typed.
    pub fn enter_value(self) {
        let Some(edit) = self.value_edit.get_untracked() else { return };
        let mut rows = self.value_rows_untracked();
        let highlighted = self.value_cursor.get_untracked().filter(|at| *at < rows.len());
        if let Some(at) = highlighted {
            self.take_value(&rows.swap_remove(at).token);
            return;
        }
        if !edit.holds_name() {
            self.commit_typed_value(&edit);
            return;
        }

        if self.value_text.with_untracked(|text| text.trim().is_empty()) {
            self.cancel_value_edit();
        } else if !rows.is_empty() {
            self.take_value(&rows.swap_remove(0).token);
        } else if !self.pill_values.running.get_untracked() {
            // An id no name in the index stands for is still a value.
            self.commit_typed_value(&edit);
        }
    }

    /// Takes a value offered under the pill's box, spelled as the grammar spells it.
    pub fn take_value(self, token: &str) {
        let Some(edit) = self.value_edit.get_untracked() else { return };
        match query_text::parse_roster_value(edit.field.value_kind(), token) {
            Some(value) => self.write_value(&edit, value),
            None => self.value_error.set(true),
        }
    }

    /// Writes the typed value into its pill. A value the field cannot read stays in the box,
    /// marked, until it is corrected or the edit is cancelled.
    fn commit_typed_value(self, edit: &ValueEdit) {
        match self.value_text.with_untracked(|text| edit.read(text)) {
            Some(value) => self.write_value(edit, value),
            None => self.value_error.set(true),
        }
    }

    fn write_value(self, edit: &ValueEdit, value: Value) {
        let Some(mut expr) = self.reading.get_untracked() else { return };
        if select::commit_value(&mut expr, &edit.leaf, &edit.seed, &edit.tail, value) {
            self.commit_edit(expr);
        } else {
            self.cancel_value_edit();
        }
    }

    /// Moving on from the pill's box: a typed value is kept, an id among them. A box left untouched,
    /// or holding a name still being looked up, holds no value to keep.
    pub fn leave_value_edit(self) {
        let Some(edit) = self.value_edit.get_untracked() else { return };
        let nothing_to_keep = self
            .value_text
            .with_untracked(|text| *text == edit.opened_with || (edit.holds_name() && edit.read(text).is_none()));
        if nothing_to_keep {
            self.cancel_value_edit();
        } else {
            self.commit_typed_value(&edit);
        }
    }

    /// Gives the edit up. A pill waiting for the value of its new field goes back to its old one.
    pub fn cancel_value_edit(self) {
        if let Some(before) = self.end_value_edit().and_then(|edit| edit.before) {
            self.reading.set(Some(before));
        }
    }

    /// Closes the editor, leaving the pills as they are.
    fn end_value_edit(self) -> Option<ValueEdit> {
        let edit = self.value_edit.get_untracked()?;
        self.value_edit.set(None);
        self.value_error.set(false);
        self.value_cursor.set(None);
        self.pill_values.ask(None);

        Some(edit)
    }

    /// A header press re-sorts, which re-runs: the ordering is the query's, not the page's.
    pub fn sort_by(self, column: SortColumn) {
        self.dirty.update_value(|dirty| dirty.sort = true);
        let sort = self.sort.get_untracked().after_click(column);
        self.sort.set(sort);
        self.save_field("sort", search_settings::sort_value(sort));
        if matches!(self.status.get_untracked(), Status::Done | Status::Running) {
            self.run();
        }
    }

    /// Parses the query and searches the index with it. An empty query matches everything; one
    /// that does not parse says where, and the results it replaces stay.
    pub fn run(self) {
        let text = self.full_query();
        self.last_run.set_value(text.clone());
        // Bumped first: every exit below changes what is on screen, and a search in flight must
        // not land over it.
        self.generation.update_value(|generation| *generation = generation.wrapping_add(1));
        let generation = self.generation.get_value();

        let expr = match query_text::parse_query(&text) {
            Ok(expr) => expr,
            Err(err) => {
                self.status.set(Status::Invalid { reason: err.kind.to_string(), span: err.span.clone(), text });
                return;
            }
        };
        self.ran.set(Some(expr.clone()));
        let mut preferences = self.operator_preferences.get_untracked();
        select::record_operators(&expr, &mut preferences);
        if self.operator_preferences.with_untracked(|prior| *prior != preferences) {
            self.dirty.update_value(|dirty| dirty.operator_preferences = true);
            match serde_json::to_value(&preferences) {
                Ok(value) => self.save_field("op_prefs", value),
                Err(error) => tracing::warn!("search: operator preferences could not be serialized: {error}"),
            }
            self.operator_preferences.set(preferences);
        }
        self.save_field("query", serde_json::Value::String(text));

        let Some(pool) = self.services.settings.pool() else {
            self.status.set(Status::Failed("the replay index is not open".to_string()));
            return;
        };

        self.status.set(Status::Running);
        self.look_up_game_mode_gap(pool.clone());

        let sort = self.sort.get_untracked();
        let services = self.services;
        self.spawn(async move {
            let found = services
                .on_tokio(async move {
                    // The query fetches one row past the limit, so a set of exactly the limit
                    // reads as complete. The extra row is dropped below.
                    query::search_by_ast(&pool, &expr, &CompileCtx::default(), RESULT_LIMIT, sort).await
                })
                .await;
            if self.generation.get_value() != generation {
                return;
            }
            let mut results = Results { generation, ..Results::default() };
            match found {
                Ok(Ok(mut hits)) => {
                    results.truncated = hits.len() as i64 > RESULT_LIMIT;
                    hits.truncate(RESULT_LIMIT as usize);
                    let paths: Vec<PathBuf> = hits.iter().map(|hit| hit.replay_path.clone()).collect();
                    let on_disk = short_job(move || paths.into_iter().map(|path| path.is_file()).collect::<Vec<_>>())
                        .await
                        .unwrap_or_else(|err| {
                            tracing::warn!(%err, "search: the result files could not be checked");
                            vec![false; hits.len()]
                        });
                    if self.generation.get_value() != generation {
                        return;
                    }
                    results.on_disk = Rc::new(on_disk);
                    results.hits = Rc::new(hits);
                    self.status.set(Status::Done);
                }
                Ok(Err(err)) => self.status.set(Status::Failed(err.to_string())),
                Err(err) => self.status.set(Status::Failed(err.to_string())),
            }
            self.results.set(results);
            self.resolve_ship_names();
        });
    }

    /// Shows `hits` as a finished run's results, with no index behind them.
    #[cfg(test)]
    pub fn show_results_for_test(self, hits: Vec<MatchHit>, on_disk: Vec<bool>) {
        self.generation.update_value(|generation| *generation += 1);
        let generation = self.generation.get_value();
        self.results.set(Results { hits: Rc::new(hits), on_disk: Rc::new(on_disk), truncated: false, generation });
        self.status.set(Status::Done);
    }

    #[cfg(test)]
    pub fn gap_counts(self) -> u32 {
        self.gap_counts.get_value()
    }

    /// Asks how many matches carry no game mode, so a query on one can say what it cannot see.
    /// Asked per search, since ingest appends to the index while the app runs.
    fn look_up_game_mode_gap(self, pool: sqlx::SqlitePool) {
        if let GapLookup::Running { .. } = self.gap_lookup.get_value() {
            // The count in flight may have been read before the index changed.
            self.gap_lookup.set_value(GapLookup::Running { again: true });
            return;
        }
        self.gap_lookup.set_value(GapLookup::Running { again: false });
        let services = self.services;
        self.spawn(async move {
            let found = services.on_tokio(async move { query::matches_missing_game_mode_count(&pool).await }).await;
            let again = self.gap_lookup.get_value() == GapLookup::Running { again: true };
            self.gap_lookup.set_value(GapLookup::Idle);
            #[cfg(test)]
            self.gap_counts.update_value(|counts| *counts += 1);
            match found {
                Ok(Ok(count)) => self.game_mode_gap.set(Some(count)),
                // The results still stand; only the hint is missing.
                Ok(Err(err)) => tracing::warn!("search: the game-mode gap lookup failed: {err}"),
                Err(err) => tracing::warn!("search: the game-mode gap lookup did not complete: {err}"),
            }

            if again && let Some(pool) = self.services.settings.pool() {
                self.look_up_game_mode_gap(pool);
            }
        });
    }

    /// Resolves each result's ship name against its own build, asking only builds already loaded:
    /// a search can span years of replays.
    fn resolve_ship_names(self) {
        let Some(cache) = self.services.game_data.cache_untracked() else { return };
        let wanted: Vec<(u32, GameParamId)> = self.results.with_untracked(|results| {
            self.resolved_ships.with_untracked(|resolved| {
                results
                    .hits
                    .iter()
                    .filter_map(|hit| Some((hit.version_build?, hit.self_ship_id?)))
                    .filter(|key| !resolved.contains_key(key))
                    .collect()
            })
        });
        if wanted.is_empty() {
            return;
        }
        self.spawn(async move {
            let resolved = short_job(move || {
                let mut resolved = HashMap::new();
                for (build, ship_id) in wanted {
                    let Some(loaded) = cache.loaded_build(build) else { continue };
                    if let Some(name) = try_resolve_ship_name(ship_id, Some(loaded.provider())) {
                        resolved.insert((build, ship_id), name);
                    }
                }
                resolved
            })
            .await;
            // Left unnamed when the lookup panicked.
            match resolved {
                Ok(resolved) => self.resolved_ships.update(|names| names.extend(resolved)),
                Err(err) => tracing::warn!(%err, "search: the ships of the results were not named"),
            }
        });
    }

    /// Loads the hovered row's own build, if it is not open, and names its ship from it: its build
    /// is about to be loaded for the preview anyway.
    pub fn resolve_hovered_ship(self, hit: &MatchHit) {
        let Some(cache) = self.services.game_data.cache_untracked() else { return };
        let Some(key) = hit.version_build.zip(hit.self_ship_id) else { return };
        if self.resolved_ships.with_untracked(|resolved| resolved.contains_key(&key)) {
            return;
        }
        let (build, ship_id) = key;
        self.spawn(async move {
            let named = long_job(move || {
                let loaded = cache.get_or_load_build_for(build, None).ok()?;
                try_resolve_ship_name(ship_id, Some(loaded.provider()))
            })
            .await;
            // Left unnamed when the lookup panicked; the hook logged why.
            if let Ok(Some(name)) = named {
                self.resolved_ships.update(|names| {
                    names.insert(key, name);
                });
            }
        });
    }

    /// Follows an indexing pass that wrote rows: the query runs again, which also asks for the
    /// game-mode gap again, and the pills' ids are looked up anew. A query not run yet, or one that
    /// does not parse, has no results to refresh.
    pub fn index_written(self) {
        self.asked_names.update_value(AskedNames::forget);
        if let Some(expr) = self.reading.get_untracked() {
            self.resolve_pill_names(&expr);
        }
        if matches!(self.status.get_untracked(), Status::Idle | Status::Invalid { .. }) {
            return;
        }

        self.run();
    }

    /// The names the pills read, players as the name setting shows them. Reactive.
    pub fn pill_names(self) -> NameCache {
        self.names.get().with_display(self.services.settings.name_display())
    }

    /// The query last run, for a stats tab over every replay it matches.
    pub fn searched_query(self) -> Option<SearchedQuery> {
        let expr = self.ran.get_untracked()?;

        Some(SearchedQuery { expr, names: self.names.get_untracked() })
    }

    /// Looks up the names of the ids `expr` names that were not asked for yet, so their pills read
    /// as names rather than as `#<id>`.
    pub fn resolve_pill_names(self, expr: &MatchExpr) {
        let Some(pool) = self.services.settings.pool() else { return };
        let mut ids = PillIds::of(expr);
        self.asked_names.update_value(|asked| asked.keep_unasked(&mut ids));
        if ids.is_empty() {
            return;
        }

        let round = self.asked_names.with_value(|asked| asked.round);
        let services = self.services;
        self.spawn(async move {
            let found = services.on_tokio(async move { look_up_pill_names(&pool, &ids).await }).await;
            // Asked before the index changed: the lookup sent since then answers instead.
            if self.asked_names.with_value(|asked| asked.round) != round {
                return;
            }
            match found {
                Ok(found) => self.names.update(|names| names.adopt(found)),
                // The pills keep reading as ids.
                Err(err) => tracing::warn!(%err, "search: the pill name lookup did not finish"),
            }
        });
    }

    /// Reads the query the bar was last left holding and runs it, once the config database is
    /// open.
    pub fn open_saved_query(self) {
        if self.opened.get_value() {
            return;
        }
        let Some(pool) = self.services.settings.pool() else { return };
        self.opened.set_value(true);

        let services = self.services;
        self.spawn(async move {
            let stored = services
                .on_tokio(async move {
                    wows_toolkit_config::queries::try_get_setting::<serde_json::Value>(&pool, SEARCH_SETTINGS_KEY).await
                })
                .await;
            let parsed = match stored {
                Ok(Ok(stored)) => search_settings::parse_saved_search(stored).map_err(|error| error.to_string()),
                Ok(Err(error)) => Err(format!("Could not read Search settings: {error}")),
                Err(error) => Err(format!("Search settings read did not complete: {error}")),
            };
            match parsed {
                Ok(saved) => self.adopt_saved(saved),
                Err(message) => {
                    self.load_error.set(Some(message.clone()));
                    if !self.dirty.get_value().any() {
                        self.status.set(Status::Failed(message));
                    }
                }
            }
        });
    }

    /// Reads the saved row again after a failed read.
    pub fn retry_load(self) {
        self.load_error.set(None);
        self.opened.set_value(false);
        self.open_saved_query();
    }

    fn adopt_saved(self, saved: SavedSearch) {
        let SavedSearch { query, history, sort, operator_preferences } = saved;
        let dirty = self.dirty.get_value();
        self.load_error.set(None);
        if !dirty.history {
            self.history.set(history);
        }
        if !dirty.sort {
            self.sort.set(sort);
        }
        if !dirty.operator_preferences {
            self.operator_preferences.set(operator_preferences);
        }
        if !dirty.query {
            self.restore_query_text(query);
            // An empty query matches everything, which is the page the tab opens on.
            self.completions_open.set(false);
            self.run();
        } else if !dirty.sort && self.last_run.get_value() == self.full_query() {
            self.run();
        }
    }

    /// Writes `field` of the shared row, keeping its other fields.
    /// Writes are serialised so two fields saved together do not lose each other.
    fn save_field(self, field: &'static str, value: serde_json::Value) {
        let Some(pool) = self.services.settings.pool() else { return };
        let lock = self.write_lock.get_value();
        let retry = value.clone();
        let services = self.services;
        self.spawn(async move {
            let _guard = lock.lock().await;
            let written = services
                .on_tokio(async move {
                    let stored =
                        wows_toolkit_config::queries::try_get_setting::<serde_json::Value>(&pool, SEARCH_SETTINGS_KEY)
                            .await
                            .map_err(|error| {
                                format!("Could not read Search settings before saving {field}: {error}")
                            })?;
                    let row = search_settings::with_field(stored, field, value)
                        .ok_or_else(|| format!("Search settings are not an object; {field} was not saved"))?;
                    wows_toolkit_config::queries::set_setting_raw(&pool, SEARCH_SETTINGS_KEY, &row.to_string())
                        .await
                        .map_err(|error| format!("Search {field} could not be saved: {error}"))
                })
                .await;
            let message = match written {
                Ok(Ok(())) => None,
                Ok(Err(error)) => Some(error),
                Err(error) => Some(format!("Search settings update for {field} did not complete: {error}")),
            };
            if let Some(message) = &message {
                tracing::warn!("{message}");
            }
            self.save_error.set(message.map(|message| FailedWrite { field, value: retry, message }));
        });
    }

    /// Writes the failed field again.
    pub fn retry_save(self) {
        if let Some(failed) = self.save_error.get_untracked() {
            self.save_field(failed.field, failed.value);
        }
    }
}

/// The row `delta` from `at`, wrapping over `offered` rows. `None` when there are none.
fn stepped(at: Option<usize>, delta: isize, offered: usize) -> Option<usize> {
    if offered == 0 {
        return None;
    }

    Some(match at {
        None if delta > 0 => 0,
        None => offered - 1,
        Some(at) => (at as isize + delta).rem_euclid(offered as isize) as usize,
    })
}

/// Runs `work` in the tab's scope, so it is cancelled with the tab wherever it was started.
pub(super) fn spawn_under(owner: StoredValue<Option<Owner>, LocalStorage>, work: impl Future<Output = ()> + 'static) {
    match owner.with_value(Clone::clone) {
        Some(owner) => owner.with(|| spawn_local(work)),
        None => spawn_local(work),
    };
}

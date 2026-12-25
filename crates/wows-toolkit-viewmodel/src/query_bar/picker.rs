//! What a query bar's pills and completions offer: the choices behind a pill's field, operator and
//! value segments, the edits its menu and the selection toolbar make to the query's shape, and the
//! completions for the fragment under the caret.
//!
//! The bar draws these; deciding them here keeps the rules for what a query may be changed to
//! testable without a UI.

use std::ops::Range;

use wows_toolkit_config::index::query_ast::Expr;
use wows_toolkit_config::index::query_ast::MatchExpr;
use wows_toolkit_config::index::query_ast::MatchTerm;
use wows_toolkit_config::index::query_ast::Op;
use wows_toolkit_config::index::query_ast::OperatorPreferences;
use wows_toolkit_config::index::query_ast::Value;
use wows_toolkit_config::index::query_ast::ValueKind;
use wows_toolkit_config::index::query_text;
use wt_translations::t;

use crate::query_bar::label;
use crate::query_bar::label::SegmentRole;
use crate::query_bar::select;
use crate::query_bar::select::Selection;
use crate::query_bar::suggest;
use crate::query_bar::suggest::Scope;
use crate::query_bar::suggest::SuggestionKind;
use crate::query_bar::suggest::TermField;
use crate::query_bar::suggest::ValueEditor;
use crate::query_bar::suggest::ValueOption;
use crate::query_bar::suggest::ValueRequest;
use crate::query_bar::tokens::NodePath;
use crate::text_filter::FilterQuery;

/// How many completions the dropdown offers at once.
pub const MAX_SUGGESTIONS: usize = 8;

/// What a click on one segment of a pill opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SegmentEditor {
    /// A menu of [`choices`].
    Menu,
    /// A box the value is typed in, with what is offered under it.
    Box(ValueAid),
    /// Nothing. Free text and a quantifier drawn whole name no single term.
    Nothing,
}

/// What the box a value is typed in offers under it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ValueAid {
    Nothing,
    Calendar,
    /// The names the index holds for the field.
    Lookup,
}

/// What a click on the `role` segment of the pill at `pill` opens.
pub fn segment_editor(expr: &MatchExpr, pill: &NodePath, role: SegmentRole) -> SegmentEditor {
    let Some((field, _, _)) = term_of(expr, pill) else { return SegmentEditor::Nothing };

    match role {
        SegmentRole::Filter | SegmentRole::Operator => SegmentEditor::Menu,
        SegmentRole::Value => match suggest::value_editor(field) {
            ValueEditor::Enum(_) => SegmentEditor::Menu,
            ValueEditor::Lookup => SegmentEditor::Box(ValueAid::Lookup),
            ValueEditor::Plain if field.value_kind() == ValueKind::Timestamp => SegmentEditor::Box(ValueAid::Calendar),
            ValueEditor::Plain => SegmentEditor::Box(ValueAid::Nothing),
        },
    }
}

/// The term a pill shows: a collapsed roster pill's own term, past its scope.
fn term_of<'a>(expr: &'a MatchExpr, pill: &NodePath) -> Option<(TermField, Op, &'a Value)> {
    select::term_at(expr, &select::segment_path(expr, pill)?)
}

/// A change a pill's menu makes to its term.
#[derive(Clone, Debug, PartialEq)]
pub enum TermEdit {
    Field(TermField),
    /// Whose row of the roster the term is about.
    Scope(Scope),
    Operator(Op),
    Value(Value),
}

/// One choice a pill's menu offers.
#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    pub label: String,
    pub edit: TermEdit,
    /// Whether this is what the term already says.
    pub current: bool,
}

/// What the menu on the `role` segment of the pill at `pill` offers. Empty for a segment that
/// opens no menu.
pub fn choices(expr: &MatchExpr, pill: &NodePath, role: SegmentRole) -> Vec<Choice> {
    let Some((field, op, value)) = term_of(expr, pill) else { return Vec::new() };

    match role {
        SegmentRole::Filter => suggest::field_options(field)
            .into_iter()
            .map(|option| Choice {
                label: option.label,
                current: option.field == field,
                edit: TermEdit::Field(option.field),
            })
            .collect(),
        SegmentRole::Operator => {
            let Some(term) = select::segment_path(expr, pill) else { return Vec::new() };
            suggest::operator_options(field)
                .into_iter()
                .filter(|option| select::can_set_op(expr, &term, option.op))
                .map(|option| Choice {
                    label: option.label,
                    current: option.op == op,
                    edit: TermEdit::Operator(option.op),
                })
                .collect()
        }
        SegmentRole::Value => suggest::enum_values(field.value_kind())
            .unwrap_or_default()
            .into_iter()
            .filter_map(|option| {
                let offered = query_text::parse_roster_value(field.value_kind(), &option.token)?;
                Some(Choice { label: option.label, current: offered == *value, edit: TermEdit::Value(offered) })
            })
            .collect(),
    }
}

/// Whose row of the roster the pill at `pill` may be about instead, worded with its field. Empty
/// for a pill that shows no scope beside its field.
pub fn scope_choices(expr: &MatchExpr, pill: &NodePath) -> Vec<Choice> {
    let Some(Expr::Leaf(MatchTerm::Roster { quant, pred })) = select::node_at(expr, pill) else { return Vec::new() };
    let Some(current) = label::sugar_scope(*quant, pred) else { return Vec::new() };
    let Some((TermField::Roster(field), _, _)) = term_of(expr, pill) else { return Vec::new() };

    Scope::ALL
        .into_iter()
        .map(|scope| Choice {
            label: suggest::composed_label(field, scope),
            current: scope == current,
            edit: TermEdit::Scope(scope),
        })
        .collect()
}

/// A query after a [`TermEdit`].
#[derive(Clone, Debug, PartialEq)]
pub struct EditedTerm {
    pub expr: MatchExpr,
    /// Whether the term holds a value someone chose. A field that cannot carry the old value gets
    /// an arbitrary one of its own kind, which the reader is then asked to replace.
    pub value_chosen: bool,
}

/// `expr` with `edit` made to the pill at `pill`. `None` when the term does not take the edit.
///
/// A new field that refuses the term's operator takes the one `operator_preferences` remembers
/// for it.
pub fn apply_term_edit(
    expr: &MatchExpr,
    pill: &NodePath,
    edit: &TermEdit,
    operator_preferences: &OperatorPreferences,
) -> Option<EditedTerm> {
    let term = select::segment_path(expr, pill)?;
    let mut edited = expr.clone();
    let applied = match edit {
        TermEdit::Field(field) => select::set_field(&mut edited, &term, *field, operator_preferences),
        TermEdit::Scope(scope) => select::set_scope(&mut edited, pill, *scope),
        TermEdit::Operator(op) => select::set_op(&mut edited, &term, *op),
        TermEdit::Value(value) => select::set_value(&mut edited, &term, value.clone()),
    };
    if !applied {
        return None;
    }

    // The values rather than the fields' kinds: leaving an operator that takes no value for one
    // that does also makes a value up, whatever the kinds.
    let value_chosen = match edit {
        TermEdit::Field(_) => {
            let value = |expr| select::term_at(expr, &term).map(|(_, _, value)| value);
            value(&edited) == value(expr)
        }
        TermEdit::Scope(_) | TermEdit::Operator(_) | TermEdit::Value(_) => true,
    };

    Some(EditedTerm { expr: edited, value_chosen })
}

/// One value offered under the box a pill's value is typed in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ValueRow {
    pub label: String,
    /// The literal the grammar reads as this value.
    pub token: String,
    /// Where the typed text matched `label`, as byte ranges.
    pub marks: Vec<Range<usize>>,
}

/// The values the index answered for `request`, as rows under a pill's box holding `needle`.
///
/// Players and ships arrive ranked for the needle. Maps and sources arrive entire and are narrowed
/// here.
pub fn value_rows(request: &ValueRequest, needle: &str, options: &[ValueOption]) -> Vec<ValueRow> {
    let typed = FilterQuery::new(needle);
    let arrives_entire = matches!(request, ValueRequest::Maps | ValueRequest::Sources);

    options
        .iter()
        .filter_map(|option| {
            let marks = match typed.ranges(&option.label) {
                Some(marks) => marks,
                None if arrives_entire => return None,
                None => Vec::new(),
            };
            Some(ValueRow { label: option.label.clone(), token: option.token.clone(), marks })
        })
        .collect()
}

/// What a pill's own menu can do to the query's shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StructuralEdit {
    /// Add this pill to the selection, or take it out again.
    ToggleSelected,
    /// Wrap the selection in a group of its own.
    Group { is_or: bool },
    /// Dissolve the group this pill is in, lifting its members into the group above.
    Ungroup,
    /// Put a `not` in front of this pill, or take the one that is there off.
    Negate,
    /// Drop the selection from the query.
    Delete,
    /// Swap the connector joining this pill to its siblings.
    FlipConnector,
}

/// `expr` after `edit`, made from the pill at `path`'s menu, canonicalised.
///
/// The edit acts on `selection` where there is one and on the pill at `path` where there is not,
/// so a right-click on an unselected pill still does the obvious thing.
/// [`StructuralEdit::ToggleSelected`] changes the selection rather than the query and is
/// returned unchanged.
pub fn apply_structural_edit(
    mut expr: MatchExpr,
    path: &NodePath,
    edit: StructuralEdit,
    selection: &Selection,
) -> MatchExpr {
    let target = if selection.is_empty() {
        let mut one = Selection::default();
        one.set_one(path.clone());
        one
    } else {
        selection.clone()
    };

    match edit {
        StructuralEdit::ToggleSelected => return expr,
        StructuralEdit::Group { is_or } => select::group(&mut expr, &target, is_or),
        StructuralEdit::Ungroup => {
            if let Some(group) = select::enclosing_group(&expr, path) {
                select::ungroup(&mut expr, &group);
            }
        }
        StructuralEdit::Negate => select::negate(&mut expr, path),
        StructuralEdit::Delete => select::delete(&mut expr, &target),
        StructuralEdit::FlipConnector => {
            if let Some(group) = select::enclosing_group(&expr, path) {
                expr = with_connector_flipped(expr, &group);
            }
        }
    }
    select::canonicalise(&mut expr);
    expr
}

/// `expr` with the and/or joining the children of the node at `group` swapped for the other.
pub fn with_connector_flipped(mut expr: MatchExpr, group: &[usize]) -> MatchExpr {
    if let Some(is_or) = select::connector_at(&expr, group) {
        select::set_connector(&mut expr, group, !is_or);
    }
    expr
}

/// What the selection toolbar does to every selected pill.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectionEdit {
    Group { is_or: bool },
    Negate,
    Delete,
}

/// `expr` with `edit` made to every pill of `selection`, canonicalised.
pub fn edit_selection(mut expr: MatchExpr, selection: &Selection, edit: SelectionEdit) -> MatchExpr {
    match edit {
        SelectionEdit::Group { is_or } => select::group(&mut expr, selection, is_or),
        SelectionEdit::Negate => {
            for path in &selection.nodes {
                select::negate(&mut expr, path);
            }
        }
        SelectionEdit::Delete => select::delete(&mut expr, selection),
    }
    select::canonicalise(&mut expr);
    expr
}

/// Which of a pill menu's edits apply, for the pill at `path`.
///
/// Everything the menu offers is refused rather than hidden when it does not apply: a menu whose
/// items move around is harder to learn than one whose items grey out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PillMenuState {
    pub selected: bool,
    /// Whether the pill can be selected and negated. One inside a quantifier's bracket cannot:
    /// the query holds the quantifier as a whole.
    pub stands_alone: bool,
    pub can_group: bool,
    pub can_ungroup: bool,
    pub can_flip: bool,
}

impl PillMenuState {
    pub fn new(expr: &MatchExpr, path: &[usize], selection: &Selection) -> Self {
        let group = select::enclosing_group(expr, path);
        Self {
            selected: selection.contains(path),
            stands_alone: select::addresses_match_node(expr, path),
            can_group: select::can_group(expr, selection),
            can_ungroup: group.as_ref().is_some_and(|group| select::can_ungroup(expr, group)),
            can_flip: group.is_some(),
        }
    }
}

/// One completion the bar is offering.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Completion {
    /// What the row shows.
    pub label: String,
    /// The breadcrumb after it.
    pub context: String,
    /// The query text this completion produces when taken.
    pub replacement: String,
    /// Where the typed text matched `label`, as byte ranges.
    pub marks: Vec<Range<usize>>,
}

/// The completions for the fragment the caret sits in, best first.
///
/// `query` is the whole bar text; the fragment is the part after the last boundary, which is what
/// [`suggest::active_fragment`] decides. An empty fragment offers everything, which is how the bar
/// opens its dropdown on a fresh query.
pub fn completions(query: &str, operator_preferences: &OperatorPreferences) -> Vec<Completion> {
    let fragment = suggest::active_fragment(query);
    let typed = FilterQuery::new(fragment);
    let all = suggest::static_suggestions();

    suggest::rank(fragment, &all)
        .into_iter()
        .take(MAX_SUGGESTIONS)
        .filter_map(|index| {
            let suggestion = &all[index];
            // A suggestion is read as a phrase and written as grammar: the label says "Enemy
            // ship", the query takes `enemy.ship:`.
            let taken = match &suggestion.kind {
                SuggestionKind::MatchField(field) => suggest::match_field_prefix(*field, operator_preferences)?,
                SuggestionKind::RosterField { field, scope } => {
                    suggest::roster_field_prefix(*field, scope.unwrap_or(suggest::Scope::Anyone), operator_preferences)?
                }
                SuggestionKind::Preset(key) => {
                    let preset = suggest::PRESETS.iter().find(|preset| preset.key == *key)?;
                    query_text::print_query(&(preset.build)())
                }
            };
            Some(Completion {
                label: suggestion.label.clone(),
                context: category_label(suggestion.context),
                replacement: suggest::replace_active_fragment(query, &taken),
                marks: label_marks(&typed, &suggestion.label),
            })
        })
        .collect()
}

/// The values the index answered for `request`, the caret's field, as completions of `text`.
pub fn value_completions(text: &str, request: Option<&ValueRequest>, options: &[ValueOption]) -> Vec<Completion> {
    // A player or ship lookup is narrowed by the typed value; a catalogue is offered entire, so
    // nothing in it is marked.
    let typed = match request {
        Some(ValueRequest::Players { needle } | ValueRequest::Ships { needle }) => FilterQuery::new(needle),
        Some(ValueRequest::Sources | ValueRequest::Maps) | None => FilterQuery::default(),
    };

    let context = t!("ui-search-bar-context_value").into_owned();
    options
        .iter()
        .map(|option| Completion {
            label: option.label.clone(),
            context: context.clone(),
            replacement: suggest::replace_active_value(text, &option.token),
            marks: label_marks(&typed, &option.label),
        })
        .collect()
}

/// Where `typed` matched `label`. A label it does not match, kept by a text other than the label,
/// is left unmarked.
fn label_marks(typed: &FilterQuery, label: &str) -> Vec<Range<usize>> {
    typed.ranges(label).unwrap_or_default()
}

/// The breadcrumb text for a suggestion's category.
///
/// The category is typed rather than a string so this match is exhaustive: a new one cannot reach
/// the screen unnamed.
fn category_label(category: suggest::SuggestionCategory) -> String {
    match category {
        suggest::SuggestionCategory::Preset => t!("ui-search-bar-context_preset"),
        suggest::SuggestionCategory::Match => t!("ui-search-bar-context_match"),
        suggest::SuggestionCategory::Roster => t!("ui-search-bar-context_roster"),
    }
    .into_owned()
}

#[cfg(test)]
mod tests {
    use wows_toolkit_config::index::query_ast::MatchExpr;
    use wows_toolkit_config::index::query_ast::MatchField;
    use wows_toolkit_config::index::query_ast::Op;
    use wows_toolkit_config::index::query_ast::OperatorPreferences;
    use wows_toolkit_config::index::query_ast::RosterField;
    use wows_toolkit_config::index::query_text;

    use super::Choice;
    use super::EditedTerm;
    use super::SegmentEditor;
    use super::SelectionEdit;
    use super::StructuralEdit;
    use super::TermEdit;
    use super::ValueAid;
    use super::apply_structural_edit;
    use super::apply_term_edit;
    use super::choices;
    use super::completions;
    use super::edit_selection;
    use super::scope_choices;
    use super::segment_editor;
    use super::value_completions;
    use super::value_rows;
    use crate::query_bar::label::NameCache;
    use crate::query_bar::label::SegmentRole;
    use crate::query_bar::select;
    use crate::query_bar::select::Selection;
    use crate::query_bar::suggest;
    use crate::query_bar::suggest::Scope;
    use crate::query_bar::suggest::TermField;
    use crate::query_bar::suggest::ValueOption;
    use crate::query_bar::suggest::ValueRequest;
    use crate::query_bar::tokens;
    use crate::query_bar::tokens::NodePath;

    fn parsed(query: &str) -> MatchExpr {
        query_text::parse_query(query).expect("the fixture parses")
    }

    fn pills(expr: &MatchExpr) -> Vec<NodePath> {
        select::pill_paths(&tokens::tokenize(expr, &NameCache::default()))
    }

    fn first_pill(expr: &MatchExpr) -> NodePath {
        pills(expr).first().cloned().expect("one pill")
    }

    /// `query` with `edit` made to its first pill.
    fn edited(query: &str, edit: TermEdit) -> EditedTerm {
        let expr = parsed(query);
        apply_term_edit(&expr, &first_pill(&expr), &edit, &OperatorPreferences::default()).expect("the edit applies")
    }

    fn currents(offered: &[Choice]) -> Vec<&TermEdit> {
        offered.iter().filter(|choice| choice.current).map(|choice| &choice.edit).collect()
    }

    /// The fragment under the caret is what gets completed; the finished part of the query in front
    /// of it survives. The needle comes from a real suggestion so the test keeps exercising
    /// something when the vocabulary changes.
    #[test]
    fn a_completion_replaces_only_the_fragment_under_the_caret() {
        let first = suggest::static_suggestions().first().expect("there are suggestions").label.clone();
        let needle: String = first.chars().take(3).collect();

        let offered = completions(&format!("map:ocean {needle}"), &OperatorPreferences::default());

        assert!(!offered.is_empty(), "a fragment of a real label offers it back: {needle:?}");
        for completion in &offered {
            assert!(completion.replacement.starts_with("map:ocean "), "{:?}", completion.replacement);
            assert!(!completion.replacement.contains(&format!("{needle}{needle}")), "replaced, not appended to");
        }
    }

    #[test]
    fn no_more_than_the_dropdown_can_show_are_offered() {
        assert!(completions("", &OperatorPreferences::default()).len() <= super::MAX_SUGGESTIONS);
    }

    #[test]
    fn completions_use_recorded_operator_preferences() {
        let mut prefs = OperatorPreferences::default();
        prefs.record("damage", Op::Le);

        let offered = completions("damage", &prefs);
        let damage = offered
            .iter()
            .find(|c| c.replacement.contains(".damage") && !c.replacement.contains("aa-damage"))
            .expect("a damage field is offered");
        assert!(damage.replacement.ends_with("<="), "expected recorded <= operator, got {:?}", damage.replacement);
    }

    /// Taking an operator from a pill's menu rewrites only that operator, on a match pill and on a
    /// roster pill that shows a scope.
    #[test]
    fn an_operator_can_be_changed_from_its_pill() {
        for (query, expected) in [("build>9000000", "build<=9000000"), ("enemy.damage>100000", "enemy.damage<=100000")]
        {
            let expr = parsed(query);
            let offered = choices(&expr, &first_pill(&expr), SegmentRole::Operator);
            assert_eq!(currents(&offered), [&TermEdit::Operator(Op::Gt)], "{query}");
            assert!(offered.iter().any(|choice| choice.edit == TermEdit::Operator(Op::Le)), "{query}");

            let EditedTerm { expr, value_chosen } = edited(query, TermEdit::Operator(Op::Le));
            assert_eq!(query_text::print_query(&expr), expected);
            assert!(value_chosen);
        }
    }

    /// The field menu offers the fields of the pill's own level, and a value the new field can
    /// carry stays.
    #[test]
    fn a_field_keeps_a_value_it_can_carry() {
        let expr = parsed("map:ocean");
        let offered = choices(&expr, &first_pill(&expr), SegmentRole::Filter);
        assert_eq!(currents(&offered), [&TermEdit::Field(TermField::Match(MatchField::Map))]);
        assert_eq!(offered.len(), MatchField::ALL.len());

        let expr = parsed("enemy.damage>100000");
        let offered = choices(&expr, &first_pill(&expr), SegmentRole::Filter);
        assert_eq!(currents(&offered), [&TermEdit::Field(TermField::Roster(RosterField::Damage))]);
        assert_eq!(offered.len(), RosterField::ALL.len());

        let kept = edited("enemy.damage>100000", TermEdit::Field(TermField::Roster(RosterField::Spotting)));
        assert_eq!(query_text::print_query(&kept.expr), "enemy.spotting>100000");
        assert!(kept.value_chosen);
    }

    /// A field that cannot carry the value says the one it holds was not chosen, whether the kinds
    /// differ or the old operator took no value.
    #[test]
    fn a_field_says_when_its_value_is_made_up() {
        for query in ["enemy.damage>100000", "enemy.damage is-set"] {
            let moved = edited(query, TermEdit::Field(TermField::Roster(RosterField::Ship)));
            assert!(!moved.value_chosen, "{query}");
        }
    }

    /// A pill that shows a scope offers the others, and moving keeps the rest of the term.
    #[test]
    fn a_scoped_pill_moves_to_another_scope() {
        let expr = parsed("enemy.damage>100000");
        let offered = scope_choices(&expr, &first_pill(&expr));
        assert_eq!(offered.len(), Scope::ALL.len());
        assert_eq!(currents(&offered), [&TermEdit::Scope(Scope::Enemy)]);

        let moved = edited("enemy.damage>100000", TermEdit::Scope(Scope::Ally));
        assert_eq!(query_text::print_query(&moved.expr), "ally.damage>100000");

        let expr = parsed("map:ocean");
        assert!(scope_choices(&expr, &first_pill(&expr)).is_empty(), "a fact of the match has no scope");
    }

    /// A value opens what its field calls for: a menu where the values enumerate, roster relations
    /// included, and otherwise a box with a lookup, a calendar or nothing under it.
    #[test]
    fn a_value_opens_the_editor_its_field_calls_for() {
        let opened = |query: &str| {
            let expr = parsed(query);
            segment_editor(&expr, &first_pill(&expr), SegmentRole::Value)
        };
        assert_eq!(opened("outcome=win"), SegmentEditor::Menu);
        assert_eq!(opened("anyone.relation=enemy"), SegmentEditor::Menu);
        assert_eq!(opened("date>=2026-07-01"), SegmentEditor::Box(ValueAid::Calendar));
        assert_eq!(opened("enemy.ship=4281000111"), SegmentEditor::Box(ValueAid::Lookup));
        assert_eq!(opened("map:ocean"), SegmentEditor::Box(ValueAid::Lookup));
        assert_eq!(opened("build>9000000"), SegmentEditor::Box(ValueAid::Nothing));
        assert_eq!(opened("ocean"), SegmentEditor::Nothing, "free text names no field");
    }

    #[test]
    fn a_relation_can_be_changed_from_its_pill() {
        let expr = parsed("none(relation=enemy and class=aircarrier)");
        let pill = first_pill(&expr);
        let offered = choices(&expr, &pill, SegmentRole::Value);
        assert_eq!(offered.len(), 3, "self, ally and enemy");
        let ally = offered.iter().find(|choice| choice.label == "Ally").expect("an ally is offered");

        let moved = apply_term_edit(&expr, &pill, &ally.edit, &OperatorPreferences::default()).expect("it applies");
        assert!(query_text::print_query(&moved.expr).contains("relation=ally"));
    }

    #[test]
    fn every_suggestion_carries_a_breadcrumb() {
        for suggestion in suggest::static_suggestions() {
            assert!(!super::category_label(suggestion.context).is_empty());
        }
    }

    /// Deleting the only selected pill of two leaves the other, and negating one wraps it.
    #[test]
    fn a_pill_menu_edit_reshapes_the_query() {
        let expr = query_text::parse_query("map:ocean outcome=win").expect("the fixture parses");
        let paths = select::pill_paths(&tokens::tokenize(&expr, &NameCache::default()));
        let mut selection = Selection::default();
        selection.set_one(paths[0].clone());

        let deleted = apply_structural_edit(expr.clone(), &paths[0], StructuralEdit::Delete, &selection);
        let printed = query_text::print_query(&deleted);
        assert!(!printed.contains("ocean") && printed.contains("win"), "{printed}");

        let negated = apply_structural_edit(expr.clone(), &paths[1], StructuralEdit::Negate, &Selection::default());
        let printed = query_text::print_query(&negated);
        assert_ne!(printed, query_text::print_query(&expr), "negating changes the query");
        let twice = apply_structural_edit(negated, &paths[1], StructuralEdit::Negate, &Selection::default());
        assert_eq!(query_text::print_query(&twice), query_text::print_query(&expr), "and negating again undoes it");
    }

    /// Flipping and ungrouping act on the group the pill is in, past the `not` in front of it.
    #[test]
    fn a_pill_menu_flips_and_dissolves_its_group() {
        let expr = parsed("outcome=win and (map:ocean or not map:north)");
        let paths = pills(&expr);
        let after = |path: &NodePath, edit| {
            query_text::print_query(&apply_structural_edit(expr.clone(), path, edit, &Selection::default()))
        };

        assert_eq!(after(&paths[2], StructuralEdit::FlipConnector), "outcome=win and (map:ocean and not map:north)");
        assert_eq!(after(&paths[0], StructuralEdit::FlipConnector), "outcome=win or (map:ocean or not map:north)");
        assert_eq!(after(&paths[2], StructuralEdit::Ungroup), "outcome=win and map:ocean and not map:north");
    }

    /// The toolbar's edits reach every selected pill.
    #[test]
    fn a_toolbar_edit_reaches_every_selected_pill() {
        let expr = parsed("outcome=win and build>9000000 and map:ocean");
        let mut selection = Selection::default();
        selection.set_many(pills(&expr)[..2].to_vec());
        let after = |edit| query_text::print_query(&edit_selection(expr.clone(), &selection, edit));

        assert_eq!(after(SelectionEdit::Group { is_or: true }), "(outcome=win or build>9000000) and map:ocean");
        assert_eq!(after(SelectionEdit::Delete), "map:ocean");
        let negated = after(SelectionEdit::Negate);
        assert_eq!(parsed(&negated), parsed("outcome!=win and build<=9000000 and map:ocean"));
    }

    /// A map catalogue is narrowed by the typed text; ships arrive ranked for it, and one found by
    /// another of its names stays.
    #[test]
    fn value_rows_narrow_only_what_arrives_entire() {
        let options = ["Ocean", "North"].map(|name| ValueOption { label: name.to_string(), token: name.to_string() });
        let labels = |request: &ValueRequest, needle: &str| {
            value_rows(request, needle, &options).into_iter().map(|row| row.label).collect::<Vec<_>>()
        };

        assert_eq!(labels(&ValueRequest::Maps, "oce"), ["Ocean"]);
        assert_eq!(labels(&ValueRequest::Maps, ""), ["Ocean", "North"]);
        assert_eq!(labels(&ValueRequest::Ships { needle: "oce".to_string() }, "oce"), ["Ocean", "North"]);
    }

    /// Each completion marks the letters of its label the fragment matched; an empty fragment
    /// marks nothing.
    #[test]
    fn a_completion_marks_what_the_fragment_matched() {
        let prefs = OperatorPreferences::default();
        let offered = completions("tier>5 dam", &prefs);
        assert!(!offered.is_empty(), "damage fields are offered");
        for completion in &offered {
            let marked: String = completion.marks.iter().map(|range| &completion.label[range.clone()]).collect();
            assert_eq!(marked.to_lowercase(), "dam", "{}", completion.label);
        }

        assert!(completions("", &prefs).iter().all(|completion| completion.marks.is_empty()));
    }

    /// A player value marks what its typed value matched, accents folded; a map catalogue is
    /// offered entire and marks nothing.
    #[test]
    fn a_value_completion_marks_the_typed_value() {
        let options = [ValueOption { label: "Sm\u{e5}land_fan".to_string(), token: "1234".to_string() }];

        let players = ValueRequest::Players { needle: "smaland".to_string() };
        let offered = value_completions("player:smaland", Some(&players), &options);
        assert_eq!(offered[0].marks, std::iter::once(0..8).collect::<Vec<_>>());

        let offered = value_completions("map:", Some(&ValueRequest::Maps), &options);
        assert!(offered[0].marks.is_empty());
    }
}

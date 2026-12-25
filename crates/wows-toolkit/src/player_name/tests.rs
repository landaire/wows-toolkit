use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use landaire_ui::test_support::HeadlessOptions;
use landaire_ui::test_support::HeadlessWindow;
use landaire_ui::test_support::WindowSize;
use wows_toolkit_viewmodel::settings::ThemeChoice;
use zgui::vocab::NamedKey;

use super::*;
use crate::shell::DialogHostProps;
use crate::shell::ShellHarnessProps;
use crate::shell::settings::tests::test_settings;

/// Who the name in a test is, and what the reader wrote about them.
#[derive(Clone)]
struct Case {
    account: Option<AccountId>,
    annotation: Option<PlayerAnnotation>,
    hover: Option<HoverBody>,
    beside: bool,
    no_menu: bool,
    pseudonyms: bool,
}

impl Case {
    fn new() -> Self {
        Self { account: Some(HARVEY), annotation: None, hover: None, beside: false, no_menu: false, pseudonyms: false }
    }

    fn noted(note: &str) -> Self {
        Self { annotation: Some(PlayerAnnotation { nickname: None, note: Some(note.to_owned()) }), ..Self::new() }
    }

    fn nicknamed(nickname: &str) -> Self {
        Self { annotation: Some(PlayerAnnotation { nickname: Some(nickname.to_owned()), note: None }), ..Self::new() }
    }
}

const HARVEY: AccountId = AccountId(7);

type Caught = Rc<Cell<Option<PlayerAnnotations>>>;

/// One player's name over the window's dialog host.
#[component]
fn Harness(case: Case, caught: Caught) -> impl IntoView {
    let services = Services::current();
    if case.pseudonyms {
        let mut settings = test_settings();
        settings.replay.anonymize_player_names = true;
        services.settings.adopt_unsaved(settings);
    }
    let read: HashMap<AccountId, PlayerAnnotation> =
        case.annotation.map(|annotation| (HARVEY, annotation)).into_iter().collect();
    services.annotations.adopt_for_test(read);
    caught.set(Some(services.annotations));
    let shell = Shell::current();

    view! {
        column(style = "width: 100%; height: 100%; padding: 16px") {
            row {
                PlayerName(
                    name = "Harvey635",
                    account = case.account,
                    clan = "WTK",
                    hover = case.hover,
                    beside = case.beside,
                    no_menu = case.no_menu,
                    test_id = "name"
                )
            }
            DialogHost(dialogs = shell.dialogs)
        }
    }
}

fn open(case: Case) -> (HeadlessWindow, PlayerAnnotations) {
    let caught: Caught = Rc::new(Cell::new(None));
    let inner = Rc::clone(&caught);
    let mut window =
        HeadlessWindow::open(HeadlessOptions::new(WindowSize { width: 800.0, height: 600.0 }), move || {
            let case = case.clone();
            let caught = Rc::clone(&inner);
            view! { ShellHarness(theme = ThemeChoice::Dark) { Harness(case = case, caught = caught) } }
        })
        .expect("the name opens headlessly");
    window.advance(Duration::from_millis(100));
    let annotations = caught.get().expect("the harness is built");

    (window, annotations)
}

fn names(window: &HeadlessWindow) -> Vec<String> {
    window.texts_by_class("wt-player-name__text")
}

fn hover_name(window: &mut HeadlessWindow) {
    let name = window.by_test_id("name").expect("the name is drawn");
    window.hover(name).expect("the name takes the pointer");
    window.advance(Duration::from_millis(700));
}

fn right_click_name(window: &mut HeadlessWindow) {
    let name = window.by_test_id("name").expect("the name is drawn");
    window.right_click(name).expect("the name takes a right-click");
    window.advance(Duration::from_millis(300));
}

fn press(window: &mut HeadlessWindow, id: &str) {
    let found = window.by_test_id(id).unwrap_or_else(|| panic!("{id} is shown"));
    window.click(found).unwrap_or_else(|err| panic!("{id} can be pressed: {err}"));
    window.advance(Duration::from_millis(300));
}

fn identity() -> PlayerIdentity {
    PlayerIdentity { name: "Harvey635".to_owned(), clan: "WTK".to_owned() }
}

#[test]
fn a_nickname_stands_in_for_the_name_with_the_in_game_name_in_its_hover() {
    let (mut window, _) = open(Case::nicknamed("Camper"));
    assert_eq!(names(&window), ["Camper"]);

    hover_name(&mut window);
    let hover = window.texts_by_class("wt-player-name__hover").concat();
    let real = t!("ui-player_tracker-real_name_hover", name = "Harvey635").into_owned();
    assert!(hover.contains(&real), "the hover names the in-game name: {hover}");
}

#[test]
fn beside_draws_the_in_game_name_after_the_nickname() {
    let (window, _) = open(Case { beside: true, ..Case::nicknamed("Camper") });
    assert_eq!(names(&window), ["Camper", "Harvey635"]);
    assert!(window.by_test_id("name-real").is_some(), "the in-game name is drawn beside the nickname");
}

#[test]
fn the_note_mark_follows_the_note() {
    let (mut window, annotations) = open(Case::noted("tilts early"));
    assert!(window.by_test_id("name-note").is_some(), "a note is marked");

    annotations.edit(HARVEY, identity(), AnnotationEdit::Note(None));
    window.advance(Duration::from_millis(100));
    assert!(window.by_test_id("name-note").is_none(), "a cleared note leaves no mark");

    annotations.edit(HARVEY, identity(), AnnotationEdit::note("cap first"));
    window.advance(Duration::from_millis(100));
    assert!(window.by_test_id("name-note").is_some(), "a new note is marked again");
}

#[test]
fn a_right_click_opens_the_menu_and_its_note_item_writes_a_note() {
    let (mut window, annotations) = open(Case::new());
    right_click_name(&mut window);
    assert!(window.by_test_id("player-name-menu").is_some(), "the right-click opens the name's menu");
    assert!(window.by_test_id("player-menu-clear-nickname").is_none(), "nothing to clear without a nickname");

    press(&mut window, "player-menu-note");
    assert!(window.by_test_id("player-annotation-dialog").is_some(), "the note item opens the dialog");
    window.type_text("tilts early");
    window.press_key(NamedKey::Enter, Modifiers::NONE);
    window.type_text("rushes B");
    assert!(window.by_test_id("player-annotation-dialog").is_some(), "Enter starts a new line of the note");
    press(&mut window, "player-annotation-save");

    assert_eq!(
        annotations.annotation(HARVEY).and_then(|annotation| annotation.note).as_deref(),
        Some("tilts early\nrushes B")
    );
    assert!(window.by_test_id("name-note").is_some(), "the saved note is marked");
}

#[test]
fn the_menu_clears_a_nickname() {
    let (mut window, annotations) = open(Case::nicknamed("Camper"));
    right_click_name(&mut window);
    press(&mut window, "player-menu-clear-nickname");

    assert_eq!(annotations.annotation(HARVEY), None);
    assert_eq!(names(&window), ["Harvey635"]);
}

#[test]
fn shift_f10_opens_the_menu_from_the_keyboard() {
    let (mut window, _) = open(Case::new());
    press(&mut window, "name");
    window.press_key(NamedKey::F10, Modifiers::SHIFT);
    window.advance(Duration::from_millis(300));

    assert!(window.by_test_id("player-name-menu").is_some(), "Shift+F10 opens the name's menu");
}

#[test]
fn a_name_with_no_account_has_no_annotations_and_no_menu() {
    let (mut window, _) = open(Case { account: None, ..Case::nicknamed("Camper") });
    assert_eq!(names(&window), ["Harvey635"]);

    right_click_name(&mut window);
    assert!(window.by_test_id("player-name-menu").is_none(), "a bot's name offers no menu");
}

/// Replays from before 0.10.7 report every player as account 0, so a note set there would land on
/// every such player at once.
#[test]
fn account_zero_has_no_menu() {
    let (mut window, _) = open(Case { account: Some(AccountId(0)), ..Case::new() });

    right_click_name(&mut window);
    assert!(window.by_test_id("player-name-menu").is_none(), "account 0 offers no menu");
}

#[test]
fn pseudonyms_hide_the_annotations_and_the_menu() {
    let (mut window, _) = open(Case { pseudonyms: true, ..Case::noted("tilts early") });
    assert!(window.by_test_id("name-note").is_none(), "no note mark under pseudonyms");

    right_click_name(&mut window);
    assert!(window.by_test_id("player-name-menu").is_none(), "no menu under pseudonyms");
}

#[test]
fn an_enclosing_menu_keeps_the_right_click() {
    let (mut window, _) = open(Case { no_menu: true, ..Case::noted("tilts early") });
    assert!(window.by_test_id("name-note").is_some(), "the note is still marked");

    right_click_name(&mut window);
    assert!(window.by_test_id("player-name-menu").is_none(), "the name opens no menu of its own");
}

#[test]
fn the_callers_hover_follows_the_name() {
    let hover: HoverBody =
        Rc::new(|| AnyView::new(view! { text(attr:data-testid = "extra-hover") {"Destroyed by Bot"} }));
    let (mut window, _) = open(Case { hover: Some(hover), ..Case::nicknamed("Camper") });
    hover_name(&mut window);

    let shown = window.texts_by_class("wt-player-name__hover").concat();
    assert!(window.by_test_id("extra-hover").is_some(), "the caller's hover is drawn: {shown}");
    assert!(shown.contains("Harvey635"), "beneath the in-game name: {shown}");
}

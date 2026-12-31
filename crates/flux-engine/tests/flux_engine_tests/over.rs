// What lies over the whole window: the command palette and the sheet of keys.

use std::rc::Rc;

use flux_clipboard::Held;
use flux_config::Config;
use flux_engine::Router;
use flux_input::{Composed, Input, NamedKey, Wheel};
use flux_keys::Action;
use flux_math::{Point, Size};
use flux_testscene::{HalfItsSize, named, typed};

use crate::drive::{
    Drive as _, IN_THE_MAIN_AREA, WINDOW, any_moment, chord_of, click, every_pane, ids, in_front,
    noting_with, press, said, with_tabs,
};
use crate::fakes::{Board, ShellsRecord};

// In a window of 1000 by 600 its card is 560 wide from 220, and its rows are
// 25 tall from 84 down.
const ON_THE_FIFTH_ROW: Point = Point::new(500.0, 195.0);
const ON_A_TAB_S_ROW: Point = Point::new(100.0, 90.0);
const ITS_FIELD: &str = "type to search";
const THE_SHEET: &str = "Keyboard shortcuts";
// Every action but the palette itself, nine of them in view.
const ALL_OF_THEM: &str = "COMMANDS \u{b7} 1 of 41";

fn noting(board: &Rc<Board>) -> (Router, Rc<ShellsRecord>) {
    noting_with(WINDOW, Config::default().sidebar, &HalfItsSize, board)
}

fn says(router: &Router, what: &str) -> bool {
    said(router).iter().any(|line| line == what)
}

fn open_the_palette(router: &mut Router) {
    assert!(press(router, chord_of(Action::CommandPalette)));
    let _let_go = router.given(Input::Modifiers(flux_input::Modifiers::default()));
    assert!(says(router, ITS_FIELD), "the palette is open");
}

fn type_in(router: &mut Router, text: &str) {
    for letter in text.chars() {
        assert!(router.given(Input::Key(typed(&letter.to_string()))));
    }
}

fn key(router: &mut Router, key: NamedKey) -> bool {
    router.given(Input::Key(named(key)))
}

#[test]
fn the_palette_s_keys_open_it_with_every_action_and_close_it_again() {
    let mut router = with_tabs(1);
    assert!(!says(&router, ALL_OF_THEM));
    open_the_palette(&mut router);
    assert!(says(&router, ALL_OF_THEM));
    assert!(says(&router, "New tab") && says(&router, &chord_of(Action::NewTab).to_label()));
    assert!(
        !says(&router, "Command palette"),
        "it is not in its own list"
    );
    assert!(press(&mut router, chord_of(Action::CommandPalette)));
    assert!(!says(&router, ITS_FIELD));
}

#[test]
fn what_is_typed_there_finds_actions_and_reaches_no_shell() {
    let (mut router, shells) = noting(&Board::empty());
    open_the_palette(&mut router);
    type_in(&mut router, "splr");
    let now = said(&router);
    assert!(now.iter().any(|line| line == "splr"), "the field says it");
    assert!(now.iter().any(|line| line == "Split right"));
    assert!(!now.iter().any(|line| line == "New tab"));
    assert!(
        now.iter().any(|line| line == "COMMANDS"),
        "all found are in view"
    );
    for _ in "splr".chars() {
        assert!(key(&mut router, NamedKey::Backspace));
    }
    assert!(says(&router, ALL_OF_THEM));
    assert!(
        !key(&mut router, NamedKey::Backspace),
        "nothing is left to take"
    );
    assert_eq!(shells.sent(), [], "no key was the shell's");
}

#[test]
fn enter_runs_the_action_found_first_and_closes_it() {
    let mut router = with_tabs(1);
    open_the_palette(&mut router);
    type_in(&mut router, "split r");
    assert!(key(&mut router, NamedKey::Enter));
    assert_eq!(every_pane(&router).len(), 2);
    assert!(!says(&router, ITS_FIELD));
}

#[test]
fn the_arrows_choose_another_of_what_is_found() {
    let mut router = with_tabs(3);
    let before = in_front(&router);
    open_the_palette(&mut router);
    // The third is "Next tab".
    assert!(key(&mut router, NamedKey::ArrowDown));
    assert!(key(&mut router, NamedKey::ArrowDown));
    assert!(says(&router, "COMMANDS \u{b7} 3 of 41"));
    assert!(key(&mut router, NamedKey::Enter));
    assert_ne!(in_front(&router), before);
    assert_eq!(ids(&router).len(), 3);
}

#[test]
fn escape_closes_it_and_runs_nothing_with_rows_or_with_none() {
    let mut router = with_tabs(2);
    let before = (ids(&router), in_front(&router));
    open_the_palette(&mut router);
    assert!(key(&mut router, NamedKey::Escape));
    assert!(!says(&router, ITS_FIELD));
    open_the_palette(&mut router);
    type_in(&mut router, "zzzz");
    assert!(says(&router, "COMMANDS \u{b7} nothing matches"));
    assert!(
        !key(&mut router, NamedKey::Enter),
        "there is nothing to run"
    );
    assert!(says(&router, "zzzz"), "and it stays open");
    assert!(key(&mut router, NamedKey::Escape));
    assert!(!says(&router, "zzzz"));
    assert_eq!((ids(&router), in_front(&router)), before);
}

#[test]
fn it_opens_empty_each_time() {
    let mut router = with_tabs(1);
    open_the_palette(&mut router);
    type_in(&mut router, "quit");
    assert!(key(&mut router, NamedKey::Escape));
    open_the_palette(&mut router);
    assert!(says(&router, ALL_OF_THEM));
    assert!(!says(&router, "quit"));
}

#[test]
fn a_press_on_a_row_runs_its_action() {
    let mut router = with_tabs(1);
    open_the_palette(&mut router);
    assert!(click(&mut router, ON_THE_FIFTH_ROW), "Split right");
    assert_eq!(every_pane(&router).len(), 2);
    assert!(!says(&router, ITS_FIELD));
}

#[test]
fn a_press_off_it_closes_it_and_is_no_press_on_what_is_under_it() {
    let mut router = with_tabs(3);
    let before = in_front(&router);
    assert_eq!(before, [false, false, true]);
    open_the_palette(&mut router);
    assert!(click(&mut router, ON_A_TAB_S_ROW));
    assert!(!says(&router, ITS_FIELD));
    assert_eq!(
        in_front(&router),
        before,
        "the first tab's row was under it"
    );
    assert!(click(&mut router, ON_A_TAB_S_ROW));
    assert_eq!(in_front(&router), [true, false, false]);
}

#[test]
fn a_press_on_its_card_off_every_row_does_nothing() {
    let mut router = with_tabs(1);
    open_the_palette(&mut router);
    let on_its_field = Point::new(500.0, 70.0);
    let _moved = router.given(Input::PointerMoved(on_its_field));
    assert!(!router.given(crate::drive::LEFT_PRESS));
    assert!(says(&router, ITS_FIELD));
}

#[test]
fn another_action_s_keys_close_it_and_run_that_action() {
    let mut router = with_tabs(1);
    open_the_palette(&mut router);
    assert!(press(&mut router, chord_of(Action::NewTab)));
    assert_eq!(ids(&router).len(), 2);
    assert!(!says(&router, ITS_FIELD));
}

#[test]
fn the_sheet_s_keys_open_it_in_the_palette_s_place_and_escape_closes_it() {
    let (mut router, shells) = noting(&Board::empty());
    open_the_palette(&mut router);
    assert!(press(&mut router, chord_of(Action::ShowShortcuts)));
    let _let_go = router.given(Input::Modifiers(flux_input::Modifiers::default()));
    assert!(says(&router, THE_SHEET));
    assert!(!says(&router, ITS_FIELD), "one thing lies over the window");
    assert!(
        says(&router, "Split right") && says(&router, &chord_of(Action::SplitRight).to_label())
    );
    let foot = format!(
        "Esc closes \u{b7} {} runs any of these by name",
        chord_of(Action::CommandPalette).to_label()
    );
    assert!(says(&router, &foot));
    assert!(
        !router.given(Input::Key(typed("q"))),
        "a letter does nothing there"
    );
    assert!(!key(&mut router, NamedKey::Enter));
    assert_eq!(shells.sent(), [], "and none is the shell's");
    assert!(key(&mut router, NamedKey::Escape));
    assert!(!says(&router, THE_SHEET));
}

#[test]
fn the_sheet_s_keys_close_it_too_and_a_press_off_it_does() {
    let mut router = with_tabs(2);
    let before = in_front(&router);
    router.act(Action::ShowShortcuts);
    assert!(says(&router, THE_SHEET));
    router.act(Action::ShowShortcuts);
    assert!(!says(&router, THE_SHEET));
    router.act(Action::ShowShortcuts);
    let on_the_sheet = Point::new(500.0, 300.0);
    let _moved = router.given(Input::PointerMoved(on_the_sheet));
    assert!(!router.given(crate::drive::LEFT_PRESS));
    assert!(says(&router, THE_SHEET), "a press on it leaves it");
    assert!(click(&mut router, Point::new(100.0, 90.0)));
    assert!(!says(&router, THE_SHEET));
    assert_eq!(in_front(&router), before);
}

#[test]
fn the_palette_from_the_sheet_opens_in_its_place() {
    let mut router = with_tabs(1);
    router.act(Action::ShowShortcuts);
    router.act(Action::CommandPalette);
    assert!(says(&router, ITS_FIELD));
    assert!(!says(&router, THE_SHEET));
}

#[test]
fn what_is_pasted_is_looked_for_and_no_shell_s() {
    let board = Board::holding(Held::Text("split\ndown".to_owned()));
    let (mut router, shells) = noting(&board);
    open_the_palette(&mut router);
    router.act(Action::Paste);
    assert!(says(&router, "splitdown"), "in one line");
    assert!(says(&router, "Split down") && !says(&router, "Split right"));
    assert_eq!(shells.sent(), []);
    assert!(
        says(&router, ITS_FIELD) || says(&router, "splitdown"),
        "it is still open"
    );
}

#[test]
fn what_an_input_method_made_is_looked_for() {
    let (mut router, shells) = noting(&Board::empty());
    open_the_palette(&mut router);
    let made = Composed {
        text: "quit".to_owned(),
    };
    assert!(router.given(Input::Composed(made)));
    assert!(says(&router, "Quit Flux") && !says(&router, "New tab"));
    assert_eq!(shells.sent(), []);
}

#[test]
fn the_wheel_turns_its_list_wherever_over_the_window_the_pointer_is() {
    let (mut router, shells) = noting(&Board::empty());
    open_the_palette(&mut router);
    assert!(
        !says(&router, "Focus pane above"),
        "the tenth is out of view"
    );
    let _moved = router.given(Input::PointerMoved(IN_THE_MAIN_AREA));
    assert!(router.given(Input::Wheel(Wheel::Lines { x: 0.0, y: -3.0 })));
    assert!(says(&router, "Focus pane above"));
    assert!(!says(&router, "New tab"));
    assert_eq!(shells.sent(), [], "the pane under it is not scrolled");
}

#[test]
fn a_window_made_too_low_for_a_row_of_it_closes_it() {
    let mut router = with_tabs(1);
    open_the_palette(&mut router);
    let low = Size::new(1000.0, 120.0);
    router.resize(low, any_moment());
    assert!(!says(&router, ITS_FIELD));
    router.resize(WINDOW.size, any_moment());
    assert!(!says(&router, ITS_FIELD), "and it does not come back");
    open_the_palette(&mut router);
    assert!(says(&router, ALL_OF_THEM));
}

#[test]
fn quit_from_the_palette_quits() {
    let mut router = with_tabs(1);
    open_the_palette(&mut router);
    type_in(&mut router, "quit");
    assert!(key(&mut router, NamedKey::Enter));
    assert!(router.quitting());
}

#[test]
fn the_pointer_on_a_row_of_the_palette_chooses_it_and_enter_runs_it() {
    let mut router = with_tabs(1);
    open_the_palette(&mut router);
    assert!(says(&router, ALL_OF_THEM));
    assert!(router.given(Input::PointerMoved(ON_THE_FIFTH_ROW)));
    assert!(says(&router, "COMMANDS \u{b7} 5 of 41"));
    assert!(key(&mut router, NamedKey::ArrowUp));
    assert!(says(&router, "COMMANDS \u{b7} 4 of 41"));
    assert!(router.given(Input::PointerMoved(Point::new(510.0, 195.0))));
    assert!(key(&mut router, NamedKey::Enter), "Split right");
    assert_eq!(every_pane(&router).len(), 2);
}

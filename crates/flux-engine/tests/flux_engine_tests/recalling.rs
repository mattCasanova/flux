// The commands run before as a list over the box: opened by Up, and searched by
// Ctrl+R.

use std::time::{Duration, SystemTime};

use flux_clipboard::Held;
use flux_engine::{Handed, News};
use flux_history::Entry;
use flux_input::{Button, Composed, Input, KeyInput, Modifiers, NamedKey, Press, Wheel};
use flux_keys::Action;
use flux_lookup::Found;
use flux_math::{Point, Size};
use flux_testscene::{named, typed};

use crate::box_pane::{Pane, ctrl};
use crate::drive::{any_moment, handed};
use crate::fakes::is_a_submit;
use crate::history::knowing;

const COMMANDS: [&str; 4] = ["git pull", "cargo build", "git push origin", "ls"];

fn key(pane: &mut Pane, key: NamedKey) -> bool {
    pane.presses(named(key), Modifiers::default())
}

fn searches(pane: &mut Pane) -> bool {
    pane.presses(typed("r"), ctrl())
}

fn list(pane: &Pane) -> Vec<String> {
    pane.menu().expect("the list is open")
}

fn ran(pane: &Pane) -> bool {
    pane.sent().iter().any(|sent| is_a_submit(sent))
}

#[test]
fn up_opens_it_over_the_box_oldest_first_and_the_arrows_go_through_it() {
    let mut pane = knowing(&COMMANDS);
    pane.types("dra");
    assert!(key(&mut pane, NamedKey::ArrowUp));
    assert_eq!(
        list(&pane),
        ["git pull", "cargo build", "git push origin", "*ls"]
    );
    let card = pane.menu_card().expect("a list");
    let (_, line) = pane.boxes().pop().expect("a box");
    assert!(card.bottom() < line.origin.y - 9.0, "clear of its line");
    key(&mut pane, NamedKey::ArrowUp);
    assert_eq!(pane.text(), "git push origin");
    assert_eq!(list(&pane)[2], "*git push origin");
    key(&mut pane, NamedKey::ArrowDown);
    assert!(key(&mut pane, NamedKey::ArrowDown), "past the newest");
    assert_eq!((pane.text().as_str(), pane.menu()), ("dra", None));
}

#[test]
fn each_row_says_when_it_ran_and_the_title_how_far_back_the_walk_is() {
    let mut pane = Pane::at_a_prompt();
    let entry = |(command, at): (&str, Option<u64>)| {
        Entry::of(command.as_bytes().to_vec(), at).expect("one that is kept")
    };
    let many = (0..9_u8).map(|nth| entry((&format!("c{nth}"), None)));
    let timed = [("a", Some(1_000)), ("b", Some(8_000))].map(entry);
    let before = Found::Before(many.chain(timed).collect());
    let _nothing_drawn = pane.router.hear(News::History(before), handed(pane.now));
    let two_hours = Handed {
        date: SystemTime::UNIX_EPOCH + Duration::from_secs(8_200),
        zoom: 1.0,
        ..any_moment()
    };
    let up = Input::Key(named(NamedKey::ArrowUp));
    assert!(pane.router.input(up, two_hours));
    let said = pane.menu_says();
    assert_eq!(said[0], "HISTORY \u{b7} 1 of 11");
    let of_the_last_two = said.iter().filter(|says| says.ends_with("ago"));
    assert_eq!(
        of_the_last_two.collect::<Vec<_>>(),
        ["2 hours ago", "3 minutes ago"]
    );
    assert!(said.iter().any(|keys| keys.contains("enter to run")));
    assert_eq!(list(&pane).len(), 9 + 1, "the title, and nine rows");
}

#[test]
fn the_first_enter_runs_the_command_walked_to_and_an_undo_has_the_draft_again() {
    let mut pane = knowing(&COMMANDS);
    pane.types("draft");
    key(&mut pane, NamedKey::ArrowUp);
    pane.router.run(Action::Undo, handed(pane.now));
    assert_eq!((pane.text().as_str(), pane.menu()), ("draft", None));
    key(&mut pane, NamedKey::ArrowUp);
    key(&mut pane, NamedKey::ArrowUp);
    let held = KeyInput {
        repeat: true,
        ..named(NamedKey::Enter)
    };
    assert!(!pane.presses(held, Modifiers::default()));
    assert!(
        !ran(&pane),
        "one held since it did something else runs nothing"
    );
    assert_eq!(list(&pane)[2], "*git push origin");
    pane.enters();
    let sent = pane.sent();
    let line = sent.last().expect("a submit");
    let ran = line.windows(17).any(|part| part == b";git push origin;");
    assert!(ran, "the one the list stood on");
    assert_eq!(pane.menu(), None);
}

#[test]
fn a_redo_in_a_walk_leaves_it_open_with_the_draft_to_go_back_to() {
    let mut pane = knowing(&COMMANDS);
    pane.types("draft");
    key(&mut pane, NamedKey::ArrowUp);
    pane.router.run(Action::Redo, handed(pane.now));
    assert_eq!(pane.text(), "ls");
    assert_eq!(list(&pane)[3], "*ls");
    key(&mut pane, NamedKey::Escape);
    assert_eq!((pane.text().as_str(), pane.menu()), ("draft", None));
}

#[test]
fn a_redo_in_a_search_leaves_it_open_with_what_was_typed_to_go_back_to() {
    let mut pane = knowing(&COMMANDS);
    pane.types("push");
    searches(&mut pane);
    pane.router.run(Action::Redo, handed(pane.now));
    assert_eq!(pane.text(), "git push origin");
    assert_eq!(list(&pane), ["*git push origin"]);
    key(&mut pane, NamedKey::Escape);
    assert_eq!((pane.text().as_str(), pane.menu()), ("push", None));
}

#[test]
fn an_edit_of_the_command_closes_it_and_escape_gives_the_draft_back() {
    let mut pane = knowing(&COMMANDS);
    pane.types("draft");
    key(&mut pane, NamedKey::ArrowUp);
    pane.types("x");
    assert_eq!((pane.text().as_str(), pane.menu()), ("lsx", None));
    pane.enters();
    assert!(ran(&pane), "an Enter runs it, as no list is open");
    let mut left = knowing(&COMMANDS);
    left.types("draft");
    key(&mut left, NamedKey::ArrowUp);
    assert!(key(&mut left, NamedKey::Escape));
    assert_eq!((left.text().as_str(), left.menu()), ("draft", None));
}

#[test]
fn ctrl_r_looks_for_words_in_any_order_and_any_case_each_command_once() {
    let mut pane = knowing(&["git pull", "GIT push", "ls", "git pull", "x"]);
    assert!(searches(&mut pane));
    assert_eq!(pane.menu_says()[..2], ["type to search", "HISTORY"]);
    assert_eq!(list(&pane), ["GIT push", "ls", "git pull", "*x"]);
    pane.types("p git");
    assert_eq!(pane.menu_says()[..2], ["p git", "HISTORY"]);
    assert_eq!(list(&pane), ["GIT push", "*git pull"]);
    assert_eq!(pane.text(), "git pull");
    assert!(searches(&mut pane), "again is the one before");
    assert!(!key(&mut pane, NamedKey::ArrowUp), "there is no more");
    assert_eq!(list(&pane), ["*GIT push", "git pull"]);
    assert_eq!(pane.keeper.reads(), 1, "the files are read again, once");
}

#[test]
fn what_is_looked_for_is_taken_back_and_composed_and_enter_runs_the_command_found() {
    let mut pane = knowing(&["git pull", "GIT push", "ls"]);
    searches(&mut pane);
    pane.types("pullx");
    assert_eq!(list(&pane), [""; 0]);
    let let_go = KeyInput {
        press: Press::Released,
        ..typed("x")
    };
    assert!(!pane.gives(Input::Key(let_go)));
    assert_eq!(list(&pane), [""; 0], "a key let go ends no search");
    key(&mut pane, NamedKey::Backspace);
    assert_eq!(list(&pane), ["*git pull"]);
    for _ in 0..3_u8 {
        key(&mut pane, NamedKey::Backspace);
    }
    pane.gives(Input::Composed(Composed {
        text: "ush".to_owned(),
    }));
    assert_eq!(list(&pane), ["*GIT push"], "as an input method types");
    pane.enters();
    assert!(ran(&pane), "the first Enter runs the command found");
    assert_eq!(pane.menu(), None);
}

#[test]
fn a_search_begins_with_what_is_typed_and_escape_gives_it_back() {
    let mut pane = knowing(&COMMANDS);
    pane.types("i");
    searches(&mut pane);
    assert_eq!(list(&pane), ["git pull", "cargo build", "*git push origin"]);
    pane.types("zz");
    assert_eq!(list(&pane), [""; 0]);
    assert_eq!(
        pane.menu_says()[..2],
        ["izz", "HISTORY \u{b7} nothing matches"]
    );
    assert!(key(&mut pane, NamedKey::Escape));
    assert_eq!((pane.text().as_str(), pane.menu()), ("i", None));
    searches(&mut pane);
    pane.types("zz");
    pane.enters();
    assert_eq!((pane.text().as_str(), pane.menu()), ("i", None));
    assert!(!ran(&pane), "nothing was found to run");
}

#[test]
fn any_other_key_ends_a_search_and_does_what_it_does_to_the_command() {
    let mut pane = knowing(&COMMANDS);
    searches(&mut pane);
    pane.types("pull");
    key(&mut pane, NamedKey::Home);
    pane.types("x");
    assert_eq!((pane.text().as_str(), pane.menu()), ("xgit pull", None));
    let mut pasted = knowing(&COMMANDS);
    searches(&mut pasted);
    pasted.types("pull");
    pasted.board.hold(Held::Text(" -r".to_owned()));
    pasted.router.run(Action::Paste, handed(pasted.now));
    assert_eq!(
        (pasted.text().as_str(), pasted.menu()),
        ("git pull -r", None)
    );
}

#[test]
fn a_press_on_a_row_takes_it_and_one_elsewhere_leaves_the_command_there() {
    let click = |pane: &mut Pane, at: Point| {
        pane.gives(Input::PointerMoved(at));
        for press in [Press::Pressed, Press::Released] {
            let button = Button::Left;
            pane.gives(Input::Button { button, press });
        }
    };
    let mut pane = knowing(&COMMANDS);
    key(&mut pane, NamedKey::ArrowUp);
    let card = pane.menu_card().expect("a list");
    let title = Point::new(card.origin.x + 30.0, card.origin.y + 10.0);
    click(&mut pane, title);
    assert_eq!(list(&pane).len(), 4, "the title is no row");
    click(&mut pane, Point::new(title.x, title.y + 50.0));
    assert_eq!((pane.text().as_str(), pane.menu()), ("cargo build", None));
    key(&mut pane, NamedKey::ArrowUp);
    click(&mut pane, Point::new(500.0, 60.0));
    assert_eq!((pane.text().as_str(), pane.menu()), ("ls", None));
}

#[test]
fn the_wheel_goes_through_a_long_one_and_the_box_has_what_is_chosen() {
    let many: Vec<String> = (10..40_u8).map(|nth| format!("c{nth}")).collect();
    let mut pane = knowing(&many.iter().map(String::as_str).collect::<Vec<_>>());
    key(&mut pane, NamedKey::ArrowUp);
    let card = pane.menu_card().expect("a list");
    let inside = Point::new(card.origin.x + 30.0, card.origin.y + 50.0);
    pane.gives(Input::PointerMoved(inside));
    assert!(pane.gives(Input::Wheel(Wheel::Lines { x: 0.0, y: 5.0 })));
    assert_eq!(pane.text(), "c26", "the one under the pointer now");
    assert!(list(&pane).contains(&"*c26".to_owned()));
    key(&mut pane, NamedKey::ArrowUp);
    assert_eq!(pane.text(), "c25", "and the arrows go on from there");
}

// As the box alone says how far a walk is.
#[test]
fn with_no_room_for_it_a_walk_goes_on_and_enter_runs_the_command() {
    let mut pane = knowing(&COMMANDS);
    pane.resizes(Size::new(1000.0, 110.0));
    key(&mut pane, NamedKey::ArrowUp);
    key(&mut pane, NamedKey::ArrowUp);
    assert_eq!(
        (pane.text().as_str(), pane.menu()),
        ("git push origin", None)
    );
    pane.enters();
    assert!(ran(&pane));
}

#[test]
fn a_list_hidden_for_want_of_room_is_shown_again_once_there_is_room() {
    let mut pane = knowing(&COMMANDS);
    key(&mut pane, NamedKey::ArrowUp);
    key(&mut pane, NamedKey::ArrowUp);
    pane.resizes(Size::new(1000.0, 110.0));
    assert_eq!(pane.menu(), None);
    pane.resizes(Size::new(1000.0, 600.0));
    assert_eq!(list(&pane)[2], "*git push origin");
}

#[test]
fn a_window_without_the_keyboard_shows_none_and_has_it_again_where_it_was() {
    let mut pane = knowing(&COMMANDS);
    searches(&mut pane);
    pane.types("cargo");
    pane.gives(Input::FocusLost);
    assert_eq!(pane.menu(), None);
    pane.gives(Input::FocusGained);
    assert_eq!(list(&pane), ["*cargo build"]);
}

// Its rows are under its title: the first is one line down the card.
#[test]
fn the_pointer_on_a_row_chooses_it_and_the_box_has_its_command() {
    let mut pane = knowing(&COMMANDS);
    key(&mut pane, NamedKey::ArrowUp);
    let newest = pane.text();
    let card = pane.menu_card().expect("a list");
    let on_the_first = Point::new(card.origin.x + 30.0, card.origin.y + 42.0);
    assert!(pane.gives(Input::PointerMoved(on_the_first)));
    let rows = list(&pane);
    let chosen = rows.iter().position(|row| row.starts_with('*'));
    assert_eq!(chosen, Some(0), "the oldest: {rows:?}");
    assert_ne!(pane.text(), newest);
    assert_eq!(rows[0], format!("*{}", pane.text()));
    key(&mut pane, NamedKey::ArrowDown);
    let after = list(&pane);
    assert_eq!(after.iter().position(|row| row.starts_with('*')), Some(1));
    assert_eq!(after[1], format!("*{}", pane.text()));
}

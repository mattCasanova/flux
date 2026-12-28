// The menu a Tab opens where several names fit: what opens it, what its keys, a
// press and the wheel do, and what closes it.

use flux_clipboard::Held;
use flux_input::{Button, Composed, Composing, Input, KeyInput, Modifiers, NamedKey, Press, Wheel};
use flux_keys::Action;
use flux_math::{Point, Size};
use flux_notices::SHOWN_FOR;
use flux_testlog::logged;
use flux_testscene::{named, typed};

use crate::box_pane::{Pane, ctrl, ends, opens, replies, runs, runs_line, takes};
use crate::branches::in_folder;
use crate::completion::{asks, asks_in_a_walk, at_work, is_told, shown};
use crate::drive::{every_pane, handed};
use crate::fakes::is_a_submit;

const ROW: f32 = 25.0;
const PAD: f32 = 5.0;

fn key(pane: &mut Pane, key: NamedKey) -> bool {
    pane.presses(named(key), Modifiers::default())
}

fn holds(pane: &mut Pane, key: NamedKey) -> bool {
    let repeated = KeyInput {
        repeat: true,
        ..named(key)
    };
    pane.presses(repeated, Modifiers::default())
}

fn shift_tab(pane: &mut Pane) {
    let shift = Modifiers {
        shift: true,
        ..Modifiers::default()
    };
    pane.presses(named(NamedKey::Tab), shift);
}

// At `ls f`, with a menu of these: two of them share no more than that.
const NAMES: [&str; 4] = ["fig", "fob/", "foo.txt", "food"];

fn opened() -> Pane {
    let mut pane = at_work();
    pane.types("ls f");
    let asked = asks(&mut pane);
    assert!(is_told(&mut pane, &asked, &NAMES));
    pane
}

fn menu(pane: &Pane) -> Vec<String> {
    pane.menu().expect("a menu is open")
}

fn points(pane: &mut Pane, at: Point) -> bool {
    pane.gives(Input::PointerMoved(at))
}

fn clicks(pane: &mut Pane, at: Point) -> bool {
    points(pane, at);
    let press = |press| Input::Button {
        button: Button::Left,
        press,
    };
    let is_drawn = pane.gives(press(Press::Pressed));
    pane.gives(press(Press::Released));
    is_drawn
}

// In the middle of a row, counted from the first in view.
fn on_the_row(pane: &Pane, nth: u8) -> Point {
    let card = pane.menu_card().expect("a menu is open");
    let down = PAD + (f32::from(nth) + 0.5) * ROW;
    Point::new(card.origin.x + 30.0, card.origin.y + down)
}

#[test]
fn it_opens_with_the_first_chosen_folders_first_and_the_line_as_it_was() {
    let pane = opened();
    assert_eq!(menu(&pane), ["*fob/", "fig", "foo.txt", "food"]);
    assert_eq!(shown(&pane), "ls f|");
    assert_eq!(pane.sent(), [b""; 0]);
}

#[test]
fn its_keys_go_round_and_enter_puts_the_name_in_and_runs_nothing() {
    let mut pane = opened();
    for (press, chosen) in [
        (NamedKey::ArrowDown, 1),
        (NamedKey::Tab, 2),
        (NamedKey::ArrowDown, 3),
        (NamedKey::ArrowDown, 0),
        (NamedKey::ArrowUp, 3),
        (NamedKey::ArrowUp, 2),
    ] {
        assert!(key(&mut pane, press));
        let rows = menu(&pane);
        let at = rows.iter().position(|row| row.starts_with('*'));
        assert_eq!(at, Some(chosen));
    }
    shift_tab(&mut pane);
    assert!(menu(&pane)[1].starts_with('*'));
    assert!(key(&mut pane, NamedKey::Enter));
    assert_eq!(shown(&pane), "ls fig|");
    assert_eq!(pane.menu(), None);
    assert_eq!(pane.sent(), [b""; 0], "nothing ran");
    assert_eq!(pane.wanted.asked(), [], "and no Tab asked");
    pane.enters();
    assert!(pane.sent().iter().any(|sent| is_a_submit(sent)));
}

#[test]
fn an_enter_held_runs_nothing_whether_it_picked_a_name_or_not() {
    let mut pane = opened();
    key(&mut pane, NamedKey::Enter);
    assert!(!holds(&mut pane, NamedKey::Enter));
    assert_eq!(shown(&pane), "ls fob/|");
    pane.types("x");
    assert!(!holds(&mut pane, NamedKey::Enter));
    assert_eq!(pane.sent(), [b""; 0]);
    pane.enters();
    let is_run = pane.sent().iter().any(|sent| is_a_submit(sent));
    assert!(is_run, "one that is pressed does");
}

#[test]
fn an_escape_held_closes_the_menu_and_leaves_the_line() {
    let mut pane = at_work();
    pane.types("ls f");
    pane.enters();
    pane.writes(&[takes(2), runs_line("ls f"), ends()].concat());
    key(&mut pane, NamedKey::ArrowUp);
    assert_eq!(shown(&pane), "ls f|");
    let asked = asks_in_a_walk(&mut pane);
    is_told(&mut pane, &asked, &NAMES);
    key(&mut pane, NamedKey::Escape);
    assert_eq!(pane.menu(), None);
    assert!(!holds(&mut pane, NamedKey::Escape));
    assert_eq!(shown(&pane), "ls f|");
}

#[test]
fn a_tab_held_goes_down_an_open_menu_and_asks_nothing() {
    let mut pane = at_work();
    pane.types("ls f");
    assert!(!holds(&mut pane, NamedKey::Tab));
    assert_eq!(pane.wanted.asked(), []);
    let asked = asks(&mut pane);
    assert!(!holds(&mut pane, NamedKey::Tab));
    assert_eq!(pane.wanted.asked(), [], "it is asked once");
    is_told(&mut pane, &asked, &NAMES);
    assert!(holds(&mut pane, NamedKey::Tab));
    assert_eq!(menu(&pane), ["fob/", "*fig", "foo.txt", "food"]);
}

#[test]
fn a_folder_put_in_closes_it_and_the_next_tab_goes_on_into_the_folder() {
    let mut pane = opened();
    key(&mut pane, NamedKey::Enter);
    assert_eq!((shown(&pane).as_str(), pane.menu()), ("ls fob/|", None));
    let inside = asks(&mut pane);
    assert!(is_told(&mut pane, &inside, &["a", "b"]));
    assert_eq!(menu(&pane), ["*a", "b"]);
}

#[test]
fn typing_narrows_it_without_a_look_and_taking_back_widens_it_again() {
    let mut pane = opened();
    key(&mut pane, NamedKey::ArrowUp);
    pane.types("oo");
    assert_eq!(menu(&pane), ["foo.txt", "*food"], "the one chosen stays so");
    pane.types(".");
    assert_eq!(menu(&pane), ["*foo.txt"]);
    for _ in 0..3_u8 {
        key(&mut pane, NamedKey::Backspace);
    }
    assert_eq!(menu(&pane), ["fob/", "fig", "*foo.txt", "food"]);
    assert_eq!(pane.wanted.asked(), []);
    pane.gives(Input::Composed(Composed {
        text: "i".to_owned(),
    }));
    assert_eq!(menu(&pane), ["*fig"], "as an input method types");
    key(&mut pane, NamedKey::Enter);
    assert_eq!(shown(&pane), "ls fig|");
}

type Does = (&'static str, fn(&mut Pane), &'static str);

const CLOSE_IT: [Does; 19] = [
    (
        "Escape",
        |pane| {
            assert!(key(pane, NamedKey::Escape));
        },
        "ls f",
    ),
    ("a name none of them has", |pane| pane.types("x"), "ls fx"),
    ("another word", |pane| pane.types(" "), "ls f"),
    (
        "a folder typed on into",
        |pane| pane.types("ob/"),
        "ls fob/",
    ),
    (
        "the word taken back",
        |pane| {
            for _ in 0..2_u8 {
                key(pane, NamedKey::Backspace);
            }
        },
        "ls",
    ),
    (
        "the start of the line",
        |pane| {
            key(pane, NamedKey::Home);
        },
        "ls f",
    ),
    (
        "an interrupt",
        |pane| {
            pane.presses(typed("c"), ctrl());
        },
        "",
    ),
    (
        "a clear",
        |pane| {
            pane.presses(typed("l"), ctrl());
        },
        "ls f",
    ),
    (
        "a paste",
        |pane| {
            pane.board.hold(Held::Text("o".to_owned()));
            pane.router.run(Action::Paste, handed(pane.now));
        },
        "ls fo",
    ),
    (
        "text half composed",
        |pane| {
            pane.gives(Input::Composing(Composing {
                text: "o".to_owned(),
                marked: None,
            }));
        },
        "ls fo",
    ),
    (
        "another window",
        |pane| {
            pane.gives(Input::FocusLost);
        },
        "ls f",
    ),
    (
        "another tab, and back",
        |pane| {
            pane.router.run(Action::NewTab, handed(pane.now));
            pane.router.run(Action::PrevTab, handed(pane.now));
        },
        "ls f",
    ),
    (
        "another folder",
        |pane| pane.writes(&in_folder("/other")),
        "ls f",
    ),
    (
        "a line typed ahead",
        |pane| pane.writes(&[runs(), ends()].concat()),
        "ls f",
    ),
    (
        "what lay on the shell's line",
        |pane| {
            pane.writes(&ends());
            pane.passes(crate::box_pane::ASKS_AFTER);
            pane.writes(&replies(2, None, "line=x"));
        },
        "xls f",
    ),
    (
        "a press on the output",
        |pane| {
            assert!(clicks(pane, Point::new(500.0, 60.0)));
        },
        "ls f",
    ),
    (
        "a press on the box",
        |pane| {
            assert!(clicks(pane, Point::new(700.0, 590.0)));
        },
        "ls f",
    ),
    (
        "a press on the sidebar",
        |pane| {
            clicks(pane, Point::new(100.0, 300.0));
        },
        "ls f",
    ),
    (
        "a window with no room for it",
        |pane| {
            pane.resizes(Size::new(1000.0, 86.0));
            pane.resizes(crate::drive::WINDOW.size);
        },
        "ls f",
    ),
];

#[test]
fn it_closes_at_anything_else_and_leaves_the_line_to_that() {
    for (what, does, line) in CLOSE_IT {
        let mut pane = opened();
        does(&mut pane);
        assert_eq!(pane.menu(), None, "{what}");
        assert_eq!(pane.text(), line, "{what}");
    }
}

#[test]
fn an_answer_to_an_open_menus_tab_is_no_answer_to_the_menu() {
    let mut pane = at_work();
    pane.types("ls f");
    let first = asks(&mut pane);
    assert_eq!(asks(&mut pane), first, "one question, looked up twice");
    is_told(&mut pane, &first, &NAMES);
    pane.types("oo");
    let narrowed = menu(&pane);
    assert!(!is_told(&mut pane, &first, &["foot"]));
    assert_eq!((menu(&pane), shown(&pane).as_str()), (narrowed, "ls foo|"));
}

#[test]
fn a_press_on_a_row_takes_it_and_one_on_its_edge_does_nothing() {
    let mut pane = opened();
    let card = pane.menu_card().expect("a menu");
    let edge = Point::new(card.origin.x + 30.0, card.origin.y + 2.0);
    assert!(!clicks(&mut pane, edge));
    assert_eq!(menu(&pane).len(), 4);
    let third = on_the_row(&pane, 2);
    assert!(points(&mut pane, third), "it is marked");
    assert!(!points(&mut pane, Point::new(third.x + 1.0, third.y)));
    assert!(clicks(&mut pane, third));
    assert_eq!((shown(&pane).as_str(), pane.menu()), ("ls foo.txt|", None));
    assert_eq!(pane.sent(), [b""; 0]);
}

#[test]
fn a_press_on_a_notice_over_it_picks_nothing_until_the_notice_is_gone() {
    let mut pane = opened();
    pane.resizes(Size::new(530.0, 34.0 + 150.0));
    pane.router.run(Action::SplitRight, handed(pane.now));
    let back = pane.router.theme().ui.notice_bg;
    let list = pane.router.draw_list(handed(pane.now));
    let mut backs = list.rects().filter(|(_, color)| *color == back);
    let (pill, _) = backs.next().expect("it is too narrow to split");
    let card = pane.menu_card().expect("the menu is open still");
    let on_both = Point::new(card.origin.x + 30.0, pill.bottom() - 2.0);
    assert!(card.contains(on_both), "{card:?} {pill:?}");
    clicks(&mut pane, on_both);
    assert_eq!((shown(&pane).as_str(), menu(&pane).len()), ("ls f|", 4));
    pane.passes(SHOWN_FOR);
    clicks(&mut pane, on_both);
    assert_eq!((shown(&pane).as_str(), pane.menu()), ("ls fob/|", None));
}

#[test]
fn the_wheel_over_it_scrolls_a_long_list_and_not_the_pane_under_it() {
    let mut pane = at_work();
    pane.types("ls ");
    let asked = asks(&mut pane);
    let names: Vec<String> = ('a'..='z').map(|letter| format!("{letter}.txt")).collect();
    is_told(
        &mut pane,
        &asked,
        &names.iter().map(String::as_str).collect::<Vec<_>>(),
    );
    assert_eq!(menu(&pane).last().map(String::as_str), Some("1 of 26"));
    let on_it = on_the_row(&pane, 5);
    points(&mut pane, on_it);
    assert!(pane.gives(Input::Wheel(Wheel::Lines { x: 0.0, y: -2.0 })));
    let rows = menu(&pane);
    assert_eq!((rows[0].as_str(), rows[12].as_str()), ("c.txt", "8 of 26"));
    assert_eq!(rows[5], "*h.txt", "the row under the pointer now");
    assert!(clicks(&mut pane, on_it));
    assert_eq!(shown(&pane), "ls h.txt|", "the sixth that is in view");
    assert_eq!(pane.desk.rested(), []);
}

#[test]
fn a_shorter_window_shows_fewer_rows_and_keeps_the_chosen_one_in_view() {
    let mut pane = at_work();
    pane.types("ls ");
    let asked = asks(&mut pane);
    is_told(&mut pane, &asked, &["a", "b", "c", "d", "e", "f", "g", "h"]);
    key(&mut pane, NamedKey::ArrowUp);
    assert_eq!(menu(&pane).len(), 8);
    pane.resizes(Size::new(1000.0, 34.0 + 150.0));
    assert_eq!(menu(&pane), ["f", "g", "*h", "8 of 8"]);
    key(&mut pane, NamedKey::ArrowDown);
    assert_eq!(menu(&pane), ["*a", "b", "c", "1 of 8"]);
}

#[test]
fn of_two_panes_it_is_over_the_one_with_the_keys() {
    let mut pane = opened();
    pane.router.run(Action::SplitRight, handed(pane.now));
    assert_eq!(pane.menu(), None, "the first lost them");
    pane.id = every_pane(&pane.router)[1];
    pane.writes(&[in_folder("/work"), opens()].concat());
    pane.types("cat f");
    let asked = asks(&mut pane);
    is_told(&mut pane, &asked, &NAMES);
    assert_eq!(menu(&pane), ["*fob/", "fig", "foo.txt", "food"]);
    key(&mut pane, NamedKey::Enter);
    assert_eq!(pane.text(), "cat fob/");
    let of_left = pane.lines().iter().map(crate::box_pane::text_of).next();
    assert_eq!(of_left.as_deref(), Some("ls f"));
}

#[test]
fn once_it_ran_the_box_is_empty_and_no_menu_comes_back() {
    let mut pane = opened();
    key(&mut pane, NamedKey::Escape);
    pane.enters();
    pane.writes(&[takes(2), runs(), ends()].concat());
    assert_eq!((pane.text().as_str(), pane.menu()), ("", None));
}

#[test]
fn nothing_of_it_is_in_the_log() {
    let ((), lines) = logged(|| {
        let mut pane = at_work();
        pane.types("ls SECR");
        for _ in 0..2_u8 {
            let asked = asks(&mut pane);
            is_told(&mut pane, &asked, &["SECRETa", "SECRETb"]);
        }
        assert_eq!(menu(&pane).len(), 2);
        key(&mut pane, NamedKey::ArrowDown);
        key(&mut pane, NamedKey::Enter);
    });
    assert!(!format!("{lines:?}").contains("SECR"), "{lines:?}");
}

// One row is marked, the last the pointer or a key went to (Matt,
// 2026-12-28).
#[test]
fn the_pointer_on_a_row_chooses_it_and_the_keys_go_on_from_there() {
    let chosen = |pane: &Pane| menu(pane).iter().position(|row| row.starts_with('*'));
    let mut pane = opened();
    let on_the_third = on_the_row(&pane, 2);
    assert!(points(&mut pane, on_the_third));
    assert_eq!(chosen(&pane), Some(2));
    assert!(!points(&mut pane, on_the_third), "it is chosen already");
    assert!(key(&mut pane, NamedKey::ArrowDown));
    assert_eq!(chosen(&pane), Some(3), "whatever the pointer is over");
    assert!(key(&mut pane, NamedKey::Enter));
    assert_eq!(shown(&pane), "ls food|");
}

#[test]
fn a_menu_that_opens_under_a_pointer_at_rest_has_its_first_row_chosen() {
    let mut pane = opened();
    let on_the_third = on_the_row(&pane, 2);
    assert!(key(&mut pane, NamedKey::Escape));
    points(&mut pane, on_the_third);
    pane.types("o");
    let asked = asks(&mut pane);
    assert!(is_told(&mut pane, &asked, &NAMES));
    let rows = menu(&pane);
    assert_eq!(rows.iter().position(|row| row.starts_with('*')), Some(0));
}

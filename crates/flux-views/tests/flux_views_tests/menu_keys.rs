// The menu by itself: its keys, and what of a long list is in view.

use flux_input::{KeyInput, Modifiers, NamedKey, Press, Wheel};
use flux_testscene::{named, typed};
use flux_views::{Menu, MenuAnswer};

const NONE: Modifiers = Modifiers {
    shift: false,
    control: false,
    alt: false,
    super_key: false,
};
const SHIFT: Modifiers = Modifiers {
    shift: true,
    ..NONE
};
const CTRL: Modifiers = Modifiers {
    control: true,
    ..NONE
};

// The rows in view of so many, by the first and the last that a wheel or a key
// would leave the chosen one at.
fn fitted(chosen: usize, in_view: usize, count: usize) -> Menu {
    let mut menu = Menu::at(chosen);
    menu.fit(in_view, count);
    menu
}

fn turns(menu: &mut Menu, lines: f32, count: usize) -> bool {
    menu.scroll(Wheel::Lines { x: 0.0, y: lines }, count)
}

#[test]
fn up_and_down_and_tab_go_round_and_enter_and_escape_say_so() {
    use MenuAnswer::{Closed, Moved, Nothing, Picked};
    for (chosen, key, held, answer, then) in [
        (0, NamedKey::ArrowDown, NONE, Moved, 1),
        (2, NamedKey::ArrowDown, NONE, Moved, 0),
        (0, NamedKey::Tab, NONE, Moved, 1),
        (2, NamedKey::Tab, NONE, Moved, 0),
        (1, NamedKey::ArrowUp, NONE, Moved, 0),
        (0, NamedKey::ArrowUp, NONE, Moved, 2),
        (0, NamedKey::Tab, SHIFT, Moved, 2),
        (1, NamedKey::Enter, NONE, Picked(1), 1),
        (1, NamedKey::Escape, NONE, Closed, 1),
        (1, NamedKey::Enter, SHIFT, Nothing, 1),
        (1, NamedKey::Tab, CTRL, Nothing, 1),
        (1, NamedKey::ArrowLeft, NONE, Nothing, 1),
        (1, NamedKey::Shift, SHIFT, Nothing, 1),
    ] {
        let mut menu = fitted(chosen, 3, 3);
        assert_eq!(menu.key(&named(key), held, 3), answer, "{key:?} {held:?}");
        assert_eq!(menu.chosen(), then, "{key:?} {held:?}");
    }
}

#[test]
fn a_key_let_go_and_one_that_types_are_none_of_a_menus() {
    let mut menu = fitted(1, 3, 3);
    let let_go = KeyInput {
        press: Press::Released,
        ..named(NamedKey::ArrowDown)
    };
    for key in [let_go, typed("a")] {
        assert_eq!(menu.key(&key, NONE, 3), MenuAnswer::Nothing);
    }
    let enter = named(NamedKey::Enter);
    assert_eq!(menu.key(&enter, NONE, 0), MenuAnswer::Nothing, "no row");
}

#[test]
fn a_key_held_moves_on_and_picks_nothing() {
    for (key, answer) in [
        (NamedKey::ArrowDown, MenuAnswer::Moved),
        (NamedKey::Tab, MenuAnswer::Moved),
        (NamedKey::Enter, MenuAnswer::Nothing),
    ] {
        let mut menu = fitted(1, 3, 3);
        let held = KeyInput {
            repeat: true,
            ..named(key)
        };
        assert_eq!(menu.key(&held, NONE, 3), answer, "{key:?}");
    }
}

#[test]
fn the_wheel_takes_the_row_chosen_along_once_it_would_be_out_of_view() {
    let mut menu = fitted(0, 5, 20);
    assert!(turns(&mut menu, -3.0, 20));
    assert_eq!(menu.chosen(), 3, "the first in view");
    assert!(turns(&mut menu, 1.0, 20));
    assert_eq!(menu.chosen(), 3, "it is in view still");
    assert!(turns(&mut menu, -100.0, 20));
    assert_eq!(menu.chosen(), 15);
    assert!(!turns(&mut menu, -1.0, 20), "there is no more");
    assert!(turns(&mut menu, 100.0, 20));
    assert_eq!(menu.chosen(), 4, "the last in view");
    assert!(!turns(&mut menu, 1.0, 20));
}

#[test]
fn a_trackpads_parts_of_a_row_add_up() {
    let mut menu = fitted(0, 5, 20);
    let tenth = Wheel::Distance { x: 9.0, y: -2.5 };
    let moved: Vec<bool> = (0..20_u8).map(|_| menu.scroll(tenth, 20)).collect();
    assert_eq!(moved.iter().filter(|moved| **moved).count(), 2);
    assert_eq!(menu.chosen(), 2);
}

#[test]
fn a_list_that_is_all_in_view_does_not_scroll() {
    let mut menu = fitted(1, 12, 3);
    assert!(!turns(&mut menu, -5.0, 3));
    assert_eq!(menu.chosen(), 1);
}

#[test]
fn a_row_past_the_end_of_a_shorter_list_is_its_last() {
    assert_eq!(fitted(9, 5, 4).chosen(), 3);
    assert_eq!(fitted(9, 5, 0).chosen(), 0);
}

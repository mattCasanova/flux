// The buttons over the row under the pointer, and the card beside it.

use flux_drawlist::Icon;
use flux_input::Input;
use flux_keys::Action;
use flux_math::Point;
use flux_mux::PaneId;

use crate::branches::{Panes, in_folder, prompt};
use crate::drive::{Drive as _, LEFT_PRESS, every_pane, ids, in_front, with_tabs};

// The rows are 46 points apart from 74 down, and a row's close button is 20
// a side, a point inside the box 3 inside its top right corner at 224.
const ON_THE_FIRST_CLOSE: Point = Point::new(210.0, 88.0);
const ON_THE_SECOND_CLOSE: Point = Point::new(210.0, 134.0);
const ON_THE_SECOND_ROW: Point = Point::new(100.0, 140.0);

fn said(router: &flux_engine::Router) -> Vec<String> {
    let list = router.drawn();
    list.texts().map(|text| text.content.clone()).collect()
}

#[test]
fn a_press_on_a_row_s_close_button_closes_its_tab_and_no_other() {
    let mut router = with_tabs(3);
    let before = ids(&router);
    assert!(router.given(Input::PointerMoved(ON_THE_SECOND_CLOSE)));
    let list = router.drawn();
    assert_eq!(
        list.icons().filter(|(icon, ..)| *icon == Icon::X).count(),
        1
    );
    assert!(router.given(LEFT_PRESS));
    assert_eq!(ids(&router), [before[0], before[2]]);
    assert_eq!(
        in_front(&router),
        [false, true],
        "the one in front stays so"
    );
    assert!(!router.quitting());
}

// The next row comes under the pointer, its button with it.
#[test]
fn a_second_press_where_one_closed_a_tab_closes_none_until_the_pointer_moves() {
    let mut router = with_tabs(4);
    let before = ids(&router);
    assert!(router.given(Input::PointerMoved(ON_THE_FIRST_CLOSE)));
    assert!(router.given(LEFT_PRESS));
    assert_eq!(ids(&router), before[1..]);
    for _ in 0..2_u8 {
        assert!(!router.given(LEFT_PRESS), "nothing is drawn anew");
        assert_eq!(ids(&router), before[1..], "a double click closes one");
    }
    let beside = Point::new(211.0, 88.0);
    let _same_button = router.given(Input::PointerMoved(beside));
    assert!(router.given(LEFT_PRESS));
    assert_eq!(ids(&router), before[2..]);
    // Off the window and back to the very place is a move too.
    let _left = router.given(Input::PointerLeft);
    let _back = router.given(Input::PointerMoved(beside));
    assert!(router.given(LEFT_PRESS));
    assert_eq!(ids(&router), before[3..]);
}

#[test]
fn closing_the_only_tab_by_its_button_quits() {
    let mut router = with_tabs(1);
    assert!(router.given(Input::PointerMoved(ON_THE_FIRST_CLOSE)));
    assert!(router.given(LEFT_PRESS));
    assert!(router.quitting());
}

#[test]
fn a_press_on_the_close_button_takes_the_keys_from_the_search_field() {
    let mut router = with_tabs(2);
    let _on_the_field = router.given(Input::PointerMoved(Point::new(100.0, 51.0)));
    assert!(router.given(LEFT_PRESS), "the field has the keys");
    assert!(router.given(Input::PointerMoved(ON_THE_SECOND_CLOSE)));
    assert!(router.given(LEFT_PRESS));
    assert_eq!(ids(&router).len(), 1);
    // A key typed now is the pane's, and no letter of the field's.
    let before = said(&router);
    let _typed = router.given(Input::Key(flux_testscene::typed("q")));
    let field: Vec<String> = said(&router).into_iter().take(1).collect();
    assert_eq!(field, before[..1], "the field says what it said");
}

fn at_a_prompt_in(panes: &mut Panes, pane: PaneId, folder: &str, branch: &str) {
    let asked = panes.asked_by(pane, &[in_folder(folder), prompt()].concat());
    assert!(panes.answered(&asked, Some(branch)));
}

#[test]
fn the_card_of_a_row_says_its_shell_s_folder_in_full_and_its_branch() {
    let mut panes = Panes::new();
    let first = every_pane(&panes.router)[0];
    at_a_prompt_in(&mut panes, first, "/work/orbit/crates/simulation", "main");
    panes.router.act(Action::NewTab);
    let on_the_first_row = Point::new(100.0, 90.0);
    assert!(panes.router.given(Input::PointerMoved(on_the_first_row)));
    let with_it = said(&panes.router);
    let card: Vec<&str> = with_it.iter().map(String::as_str).rev().take(3).collect();
    assert_eq!(card, ["Terminal", "main", "/work/orbit/crates/simulation"]);
    // Off the rows it goes.
    let on_no_row = Point::new(100.0, 400.0);
    assert!(panes.router.given(Input::PointerMoved(on_no_row)));
    let without = said(&panes.router);
    assert!(
        !without.iter().any(|line| line == "Terminal"),
        "{without:?}"
    );
}

#[test]
fn the_card_of_the_settings_page_s_tab_says_it_is_the_page() {
    let mut router = with_tabs(1);
    router.act(Action::OpenSettings);
    assert!(router.given(Input::PointerMoved(ON_THE_SECOND_ROW)));
    let list = router.drawn();
    let said_last = list.texts().last().map(|text| text.content.clone());
    assert_eq!(said_last.as_deref(), Some("Settings"));
    let icons: Vec<Icon> = list.icons().map(|(icon, ..)| icon).collect();
    assert_eq!(icons.last(), Some(&Icon::Settings));
}

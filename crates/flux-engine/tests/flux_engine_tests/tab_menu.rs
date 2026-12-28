// A tab's menu: let down from the button over its row, or by a right press
// on the row.

use std::rc::Rc;

use flux_config::Config;
use flux_engine::Router;
use flux_input::{Input, NamedKey};
use flux_keys::Action;
use flux_math::{Point, Size};
use flux_mux::Tab;
use flux_testscene::{HOME, HalfItsSize, named, typed};

use crate::branches::{Panes, in_folder, prompt};
use crate::drive::{
    Drive as _, IN_THE_MAIN_AREA, LEFT_PRESS, ON_THE_SEARCH, RIGHT_PRESS, WINDOW, any_moment,
    click, every_pane, ids, noting, noting_with, said, told, with_tabs,
};
use crate::fakes::Board;

// The rows are 46 points apart from 74 down. A row's two buttons are 20 a
// side, a point inside the box 3 inside its top right corner at 224: the
// one for the rest, then the close.
const ON_THE_FIRST_MORE: Point = Point::new(190.0, 88.0);
const ON_THE_SECOND_MORE: Point = Point::new(190.0, 134.0);
const ON_THE_THIRD_MORE: Point = Point::new(190.0, 180.0);
const ON_THE_FIRST_ROW: Point = Point::new(100.0, 96.0);
const ON_THE_SECOND_ROW: Point = Point::new(100.0, 142.0);
const UNDER_THE_ROWS: Point = Point::new(100.0, 500.0);

const BRANCH: &str = "Copy branch";
const TITLE: &str = "Copy pane title";
const FOLDER: &str = "Copy working directory";
const CLOSE: &str = "Close tab";
const OTHERS: &str = "Close other tabs";
const ABOVE: &str = "Close tabs above";
const BELOW: &str = "Close tabs below";
const ALL: [&str; 7] = [BRANCH, TITLE, FOLDER, CLOSE, OTHERS, ABOVE, BELOW];

// What the menu that is open offers, top to bottom. None while none is.
fn offered(router: &Router) -> Vec<String> {
    let said = said(router).into_iter();
    said.filter(|line| ALL.contains(&line.as_str())).collect()
}

fn opened_by_the_button(router: &mut Router, at: Point) {
    assert!(click(router, at), "the menu opens");
}

fn opened_by_a_right_press(router: &mut Router, at: Point) {
    let _moved = router.given(Input::PointerMoved(at));
    assert!(router.given(RIGHT_PRESS), "the menu opens");
}

// A press on the row that says so.
fn pick(router: &mut Router, name: &str) {
    let list = router.drawn();
    let row = list.texts().find(|text| text.content == name);
    let at = row.map(|text| text.origin);
    let at = at.unwrap_or_else(|| panic!("no row says {name}"));
    assert!(click(router, Point::new(at.x + 4.0, at.y + 4.0)));
    assert_eq!(offered(router), [""; 0], "a pick closes it");
}

// In the row that says so.
fn on(router: &Router, name: &str) -> Point {
    let list = router.drawn();
    let row = list.texts().find(|text| text.content == name);
    let at = row.map(|text| text.origin);
    let at = at.unwrap_or_else(|| panic!("no row says {name}"));
    Point::new(at.x + 4.0, at.y + 4.0)
}

// What each row that is marked says.
fn marked(router: &Router) -> Vec<String> {
    let list = router.drawn();
    let mark = router.theme().ui.popup_selected_bg;
    let marks: Vec<_> = list.rects().filter(|(_, color)| *color == mark).collect();
    let rows = list.texts().filter(|text| {
        let is_marked = marks.iter().any(|(rect, _)| rect.contains(text.origin));
        ALL.contains(&text.content.as_str()) && is_marked
    });
    rows.map(|text| text.content.clone()).collect()
}

fn with_a_board(tabs: usize) -> (Router, Rc<Board>) {
    let board = Board::empty();
    let sidebar = Config::default().sidebar;
    let (mut router, _shells) = noting_with(WINDOW, sidebar, &HalfItsSize, &board);
    for _ in 1..tabs {
        router.act(Action::NewTab);
    }
    (router, board)
}

#[test]
fn a_row_s_button_opens_its_tab_s_menu_and_brings_no_tab_in_front() {
    let mut router = with_tabs(3);
    assert_eq!(router.tabs().current(), 2);
    opened_by_the_button(&mut router, ON_THE_SECOND_MORE);
    assert_eq!(
        offered(&router),
        [TITLE, FOLDER, CLOSE, OTHERS, ABOVE, BELOW]
    );
    assert_eq!(router.tabs().current(), 2);
}

#[test]
fn no_tab_is_offered_to_close_where_there_is_none() {
    let mut router = with_tabs(3);
    opened_by_the_button(&mut router, ON_THE_FIRST_MORE);
    assert_eq!(offered(&router), [TITLE, FOLDER, CLOSE, OTHERS, BELOW]);
    let _closed = router.given(Input::Key(named(NamedKey::Escape)));
    opened_by_the_button(&mut router, ON_THE_THIRD_MORE);
    assert_eq!(offered(&router), [TITLE, FOLDER, CLOSE, OTHERS, ABOVE]);
    let mut alone = with_tabs(1);
    opened_by_the_button(&mut alone, ON_THE_FIRST_MORE);
    assert_eq!(offered(&alone), [TITLE, FOLDER, CLOSE]);
}

// Under its button, whose left edge is at 180 and whose foot at 98; and
// right of the pointer and under it.
#[test]
fn it_hangs_under_its_button_or_from_where_a_right_press_was() {
    let top_left = |router: &Router| {
        let list = router.drawn();
        let first = list.texts().find(|text| text.content == TITLE);
        first.map(|text| text.origin)
    };
    let mut router = with_tabs(2);
    opened_by_the_button(&mut router, ON_THE_FIRST_MORE);
    let under = top_left(&router).unwrap_or_else(|| panic!("no menu"));
    assert!(
        (under.x - 193.0).abs() < f32::EPSILON,
        "13 inside, with no icon before it: {under:?}"
    );
    assert!(under.y > 98.0 && under.y < 125.0, "{under:?}");
    let _closed = router.given(Input::Key(named(NamedKey::Escape)));
    opened_by_a_right_press(&mut router, ON_THE_SECOND_ROW);
    let at = top_left(&router).unwrap_or_else(|| panic!("no menu"));
    assert!(at.x > 100.0 && at.x < 150.0, "{at:?}");
    assert!(at.y > 142.0 && at.y < 170.0, "{at:?}");
    assert_eq!(offered(&router), [TITLE, FOLDER, CLOSE, OTHERS, ABOVE]);
}

#[test]
fn a_right_press_off_the_rows_does_nothing() {
    let mut router = with_tabs(2);
    let before = router.drawn();
    for at in [IN_THE_MAIN_AREA, ON_THE_SEARCH, UNDER_THE_ROWS] {
        let _moved = router.given(Input::PointerMoved(at));
        assert!(!router.given(RIGHT_PRESS), "{at:?}");
        assert_eq!(offered(&router), [""; 0], "{at:?}");
    }
    let _back = router.given(Input::PointerLeft);
    assert_eq!(router.drawn(), before);
    assert_eq!(router.tabs().current(), 1);
}

#[test]
fn its_title_and_its_folder_are_copied_whole() {
    let (mut router, board) = with_a_board(2);
    opened_by_the_button(&mut router, ON_THE_FIRST_MORE);
    pick(&mut router, TITLE);
    assert_eq!(board.text().as_deref(), Some("~"));
    opened_by_a_right_press(&mut router, ON_THE_FIRST_ROW);
    pick(&mut router, FOLDER);
    assert_eq!(board.text().as_deref(), Some(HOME));
    assert_eq!(ids(&router).len(), 2, "a copy closes no tab");
}

// Of the tab the menu is of, which is behind: the one in front is at home.
#[test]
fn a_tab_at_a_prompt_in_a_repository_offers_its_branch_and_copies_it() {
    let board = Board::empty();
    let mut panes = Panes::with_a_board(&board);
    let first = every_pane(&panes.router)[0];
    let written = [in_folder("/work/orbit"), prompt()].concat();
    let asked = panes.asked_by(first, &written);
    assert!(panes.answered(&asked, Some("fix/quotes")));
    panes.router.act(Action::NewTab);
    let router = &mut panes.router;
    opened_by_the_button(router, ON_THE_FIRST_MORE);
    assert_eq!(
        offered(router),
        [BRANCH, TITLE, FOLDER, CLOSE, OTHERS, BELOW]
    );
    assert!(said(router).contains(&"fix/quotes".to_owned()));
    pick(router, BRANCH);
    assert_eq!(board.text().as_deref(), Some("fix/quotes"));
    opened_by_the_button(router, ON_THE_FIRST_MORE);
    pick(router, FOLDER);
    assert_eq!(board.text().as_deref(), Some("/work/orbit"));
    opened_by_the_button(router, ON_THE_SECOND_MORE);
    assert_eq!(offered(router), [TITLE, FOLDER, CLOSE, OTHERS, ABOVE]);
}

#[test]
fn a_clipboard_that_cannot_be_written_is_said_and_closes_no_tab() {
    let (mut router, board) = with_a_board(1);
    board.fail("the clipboard is busy");
    opened_by_the_button(&mut router, ON_THE_FIRST_MORE);
    pick(&mut router, FOLDER);
    let said = said(&router);
    assert!(said.iter().any(|line| line.contains("busy")), "{said:?}");
    assert!(!router.quitting());
}

#[test]
fn close_tab_closes_the_menu_s_tab_and_no_other() {
    let mut router = with_tabs(3);
    let before = ids(&router);
    opened_by_the_button(&mut router, ON_THE_SECOND_MORE);
    pick(&mut router, CLOSE);
    assert_eq!(ids(&router), [before[0], before[2]]);
    assert_eq!(router.tabs().current_tab().map(Tab::id), Some(before[2]));
    assert!(!router.quitting());
}

#[test]
fn closing_the_only_tab_from_its_menu_quits() {
    let mut router = with_tabs(1);
    opened_by_a_right_press(&mut router, ON_THE_FIRST_ROW);
    pick(&mut router, CLOSE);
    assert!(router.quitting());
}

#[test]
fn the_others_close_all_or_those_above_or_those_below_and_their_shells_end() {
    let sidebar = Config::default().sidebar;
    for (name, left) in [(OTHERS, 1..2), (ABOVE, 1..4), (BELOW, 0..2)] {
        let (mut router, shells) = noting(WINDOW, sidebar, &HalfItsSize);
        for _ in 1..4_u8 {
            router.act(Action::NewTab);
        }
        let before = ids(&router);
        opened_by_the_button(&mut router, ON_THE_SECOND_MORE);
        pick(&mut router, name);
        assert_eq!(ids(&router), before[left.clone()], "{name}");
        assert_eq!(shells.alive().len(), left.len(), "{name}");
        assert!(!router.quitting(), "{name}");
    }
}

// The tab in front goes with the others, and the menu's comes there.
#[test]
fn the_menu_s_tab_comes_in_front_where_the_one_in_front_closed() {
    let mut router = with_tabs(3);
    let before = ids(&router);
    opened_by_the_button(&mut router, ON_THE_FIRST_MORE);
    pick(&mut router, OTHERS);
    assert_eq!(ids(&router), [before[0]]);
    assert_eq!(router.tabs().current(), 0);
}

#[test]
fn a_press_off_it_closes_it_and_is_no_press_on_what_is_there() {
    let mut router = with_tabs(3);
    opened_by_the_button(&mut router, ON_THE_THIRD_MORE);
    assert!(click(&mut router, ON_THE_FIRST_ROW));
    assert_eq!(offered(&router), [""; 0]);
    assert_eq!(router.tabs().current(), 2, "the row is not pressed");
    // And a right press off it opens no other.
    opened_by_the_button(&mut router, ON_THE_THIRD_MORE);
    let _moved = router.given(Input::PointerMoved(ON_THE_FIRST_ROW));
    assert!(router.given(RIGHT_PRESS));
    assert_eq!(offered(&router), [""; 0]);
}

#[test]
fn a_second_press_on_its_button_closes_it() {
    let mut router = with_tabs(2);
    opened_by_the_button(&mut router, ON_THE_FIRST_MORE);
    assert!(router.given(LEFT_PRESS));
    assert_eq!(offered(&router), [""; 0]);
    assert_eq!(ids(&router).len(), 2);
}

#[test]
fn a_right_press_on_it_picks_nothing_and_leaves_it_open() {
    let mut router = with_tabs(2);
    opened_by_the_button(&mut router, ON_THE_FIRST_MORE);
    let list = router.drawn();
    let close = list.texts().find(|text| text.content == CLOSE);
    let at = close.map_or(Point::new(0.0, 0.0), |text| text.origin);
    let _moved = router.given(Input::PointerMoved(Point::new(at.x + 4.0, at.y + 4.0)));
    assert!(!router.given(RIGHT_PRESS));
    assert_eq!(offered(&router).len(), 5);
    assert_eq!(ids(&router).len(), 2);
}

#[test]
fn the_keys_move_through_it_pick_from_it_and_close_it() {
    let (mut router, board) = with_a_board(2);
    opened_by_the_button(&mut router, ON_THE_FIRST_MORE);
    assert!(router.given(Input::Key(named(NamedKey::ArrowDown))));
    assert!(router.given(Input::Key(named(NamedKey::Enter))));
    assert_eq!(board.text().as_deref(), Some(HOME), "the second row");
    assert_eq!(offered(&router), [""; 0]);
    opened_by_the_button(&mut router, ON_THE_FIRST_MORE);
    assert!(router.given(Input::Key(named(NamedKey::Escape))));
    assert_eq!(offered(&router), [""; 0]);
    assert_eq!(ids(&router).len(), 2);
}

#[test]
fn a_key_typed_while_it_is_open_reaches_no_shell() {
    let sidebar = Config::default().sidebar;
    let (mut router, shells) = noting(WINDOW, sidebar, &HalfItsSize);
    opened_by_the_button(&mut router, ON_THE_FIRST_MORE);
    let _sent_before = shells.sent();
    let _typed = router.given(Input::Key(typed("q")));
    assert_eq!(shells.sent(), []);
    assert_eq!(offered(&router).len(), 3, "and it stays open");
}

#[test]
fn it_closes_as_the_window_loses_the_keyboard_or_changes_its_size() {
    let mut router = with_tabs(2);
    opened_by_the_button(&mut router, ON_THE_FIRST_MORE);
    assert!(router.given(Input::FocusLost));
    assert_eq!(offered(&router), [""; 0]);
    let _back = router.given(Input::FocusGained);
    opened_by_the_button(&mut router, ON_THE_FIRST_MORE);
    router.resize(Size::new(1100.0, 700.0), any_moment());
    assert_eq!(offered(&router), [""; 0]);
}

#[test]
fn it_closes_as_an_action_runs_and_the_action_is_done() {
    let mut router = with_tabs(2);
    opened_by_the_button(&mut router, ON_THE_FIRST_MORE);
    router.act(Action::NewTab);
    assert_eq!(offered(&router), [""; 0]);
    assert_eq!(ids(&router).len(), 3);
}

#[test]
fn it_closes_as_its_tab_s_shell_ends() {
    let sidebar = Config::default().sidebar;
    let (mut router, shells) = noting(WINDOW, sidebar, &HalfItsSize);
    router.act(Action::NewTab);
    let first = every_pane(&router)[0];
    opened_by_the_button(&mut router, ON_THE_FIRST_MORE);
    shells.end(first);
    assert!(told(&mut router, first));
    assert_eq!(ids(&router).len(), 1);
    assert_eq!(offered(&router), [""; 0]);
}

// The other tab's shell ends, and the menu stays for the tab it is of.
#[test]
fn it_stays_as_another_tab_s_shell_ends_and_then_closes_its_own() {
    let sidebar = Config::default().sidebar;
    let (mut router, shells) = noting(WINDOW, sidebar, &HalfItsSize);
    router.act(Action::NewTab);
    let before = ids(&router);
    let first = every_pane(&router)[0];
    opened_by_the_button(&mut router, ON_THE_SECOND_MORE);
    shells.end(first);
    let _redrawn = told(&mut router, first);
    assert_eq!(ids(&router), [before[1]]);
    pick(&mut router, CLOSE);
    assert!(
        router.quitting(),
        "its own tab, now the first, and the last"
    );
}

#[test]
fn the_settings_page_s_tab_has_nothing_to_copy() {
    let mut router = with_tabs(1);
    router.act(Action::OpenSettings);
    opened_by_the_button(&mut router, ON_THE_SECOND_MORE);
    assert_eq!(offered(&router), [CLOSE, OTHERS, ABOVE]);
}

// The first thing said is the field's: its placeholder, or what was typed.
#[test]
fn the_search_field_keeps_the_keys_for_when_it_closes() {
    let mut router = with_tabs(2);
    assert!(click(&mut router, ON_THE_SEARCH), "the field has the keys");
    opened_by_the_button(&mut router, ON_THE_FIRST_MORE);
    assert!(router.given(Input::Key(named(NamedKey::Escape))));
    let _typed = router.given(Input::Key(typed("~")));
    assert_eq!(said(&router).first().map(String::as_str), Some("~"));
}

#[test]
fn one_row_is_marked_the_last_the_pointer_or_a_key_went_to() {
    let mut router = with_tabs(3);
    opened_by_the_button(&mut router, ON_THE_SECOND_MORE);
    assert_eq!(marked(&router), [TITLE]);
    let on_close = on(&router, CLOSE);
    assert!(router.given(Input::PointerMoved(on_close)));
    assert_eq!(marked(&router), [CLOSE]);
    assert!(router.given(Input::Key(named(NamedKey::ArrowDown))));
    assert_eq!(marked(&router), [OTHERS], "whatever the pointer is over");
    assert!(router.given(Input::Key(named(NamedKey::ArrowUp))));
    assert!(router.given(Input::Key(named(NamedKey::ArrowUp))));
    assert_eq!(marked(&router), [FOLDER]);
    let on_below = on(&router, BELOW);
    assert!(router.given(Input::PointerMoved(on_below)));
    assert_eq!(marked(&router), [BELOW], "and the pointer again");
    assert!(router.given(Input::Key(named(NamedKey::Enter))));
    assert_eq!(ids(&router).len(), 2, "the one marked is the one taken");
}

#[test]
fn the_pointer_off_its_rows_leaves_the_mark_where_it_was() {
    let mut router = with_tabs(3);
    opened_by_the_button(&mut router, ON_THE_SECOND_MORE);
    let on_close = on(&router, CLOSE);
    let _moved = router.given(Input::PointerMoved(on_close));
    let _off = router.given(Input::PointerMoved(IN_THE_MAIN_AREA));
    assert_eq!(marked(&router), [CLOSE]);
    assert!(!router.given(Input::PointerMoved(IN_THE_MAIN_AREA)));
}

// 25 from row to row, and nine more where a part ends.
#[test]
fn a_line_parts_its_copies_from_its_closes_and_a_tab_with_no_copies_has_none() {
    let down = |router: &Router, name: &str| on(router, name).y;
    let lines = |router: &Router| {
        let (list, color) = (router.drawn(), router.theme().ui.divider);
        let top = down(router, CLOSE) - 20.0;
        let are_lines = list.rects().filter(|(rect, drawn)| {
            let is_over_it = rect.origin.y > top && rect.origin.y < top + 20.0;
            *drawn == color && rect.size.height <= 1.0 && is_over_it && rect.origin.x > 150.0
        });
        are_lines.count()
    };
    let mut router = with_tabs(2);
    opened_by_the_button(&mut router, ON_THE_FIRST_MORE);
    let (title, folder, close) = (
        down(&router, TITLE),
        down(&router, FOLDER),
        down(&router, CLOSE),
    );
    assert!((folder - title - 25.0).abs() < f32::EPSILON);
    assert!((close - folder - 34.0).abs() < f32::EPSILON);
    assert_eq!(lines(&router), 1);
    let between = down(&router, OTHERS) - close;
    assert!(
        (between - 25.0).abs() < f32::EPSILON,
        "one part, the closes"
    );

    let mut settings = with_tabs(1);
    settings.act(Action::OpenSettings);
    opened_by_the_button(&mut settings, ON_THE_SECOND_MORE);
    assert_eq!(offered(&settings), [CLOSE, OTHERS, ABOVE]);
    assert_eq!(lines(&settings), 0, "no part is over its first row");
}

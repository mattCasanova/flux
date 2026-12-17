//! A pointer that has not moved while the sidebar's rows moved under
//! it. After a press that put something new there, it offers nothing
//! until it moves: no row lit, no close button, no card, and a press
//! there does nothing. After a key, the row now under it is offered
//! at once.

use crate::keys::Action;

use super::test_app::{PROMPT, TestApp};

/// Group 1 open with tabs 0 and 1; group 2 closed below it with tabs
/// 2, 3 and 4, the last in front. Every shell at its prompt, so a
/// close asks nothing. Rows: group 1, tab 0, tab 1, group 2.
fn a_closed_group_below() -> Option<TestApp> {
    let mut t = TestApp::new()?;
    t.act(Action::NewTab);
    t.act(Action::NewGroup);
    t.act(Action::NewTab);
    t.act(Action::NewTab);
    for shell in 1..5 {
        t.feed(shell, PROMPT);
    }
    t.app.select_tab(0);
    assert_eq!(t.group_tabs(), [0..2, 2..5]);
    assert_eq!(t.app.term.mux.groups()[1].front, 4);
    Some(t)
}

impl TestApp {
    /// Press and let go where the pointer is.
    fn press_here(&mut self) {
        self.mouse_down();
        self.mouse_up();
    }

    /// Where row `row`'s close button is drawn when it is a tab's:
    /// level with the row, as far in as the close button of the tab
    /// row `like` (which the pointer goes to, to find it).
    fn close_spot(&mut self, row: usize, like: usize) -> (f64, f64) {
        let (x, _) = self.sidebar_close(like);
        (x, self.sidebar_entry(row).1)
    }

    /// Group 2's tab last in front, and the tab on screen.
    fn fronts(&self) -> (usize, usize) {
        (self.app.term.mux.groups()[1].front, self.current_tab())
    }
}

/// Two presses on group 2's row with the pointer still: the first
/// brings group 2 forward, which puts its second tab where the
/// pointer is. The second selects nothing: group 2's front is still
/// tab 4, and that row is not lit.
#[test]
fn a_second_press_on_a_closed_groups_row_selects_nothing_new() {
    let Some(mut t) = a_closed_group_below() else {
        return;
    };
    let (x, y) = t.sidebar_entry(3);
    t.move_to(x, y);
    t.press_here();
    assert_eq!(t.fronts(), (4, 4), "group 2 came forward");
    assert_eq!(t.app.sidebar.hover, None, "tab 3's row is not lit");
    assert!(t.app.sidebar.last_card.is_none(), "nor its card shown");
    t.press_here();
    assert_eq!(t.fronts(), (4, 4), "tab 3 was not selected");
    assert_eq!(t.app.sidebar.hover, None);
}

/// The same two presses at the row's right end, where tab 3's close
/// button comes: the second closes nothing.
#[test]
fn a_second_press_where_a_close_button_came_closes_nothing() {
    let Some(mut t) = a_closed_group_below() else {
        return;
    };
    let (x, y) = t.close_spot(3, 1);
    t.move_to(x, y);
    t.press_here();
    assert_eq!(t.fronts(), (4, 4), "group 2 came forward");
    assert!(t.sidebar_close_shown(3).is_none(), "no close button");
    t.press_here();
    assert_eq!(t.tabs(), 5, "tab 3 is still there");
    assert_eq!(t.group_tabs(), [0..2, 2..5]);
    assert_eq!(t.fronts(), (4, 4), "and not selected");
}

/// Once the pointer has moved, even back to where it was, the row
/// under it is lit again and a press on it works as ever: tab 3 is
/// shown, and is group 2's front.
#[test]
fn once_the_pointer_moves_a_press_on_that_row_works() {
    let Some(mut t) = a_closed_group_below() else {
        return;
    };
    let (x, y) = t.sidebar_entry(3);
    t.move_to(x, y);
    t.press_here();
    t.move_to(x - 20.0, y);
    assert_eq!(t.app.sidebar.hover, Some(3), "tab 3's row");
    t.move_to(x, y);
    assert_eq!(t.app.sidebar.hover, Some(3), "back where it pressed");
    assert!(t.sidebar_close_shown(3).is_some(), "with its close button");
    t.press_here();
    assert_eq!(t.fronts(), (3, 3));
}

/// A press that leaves under the pointer what was there is no reason
/// to guard it: group 1's row, above the open group, stays where it
/// was when group 1 comes forward, and stays lit.
#[test]
fn a_press_that_leaves_its_row_in_place_keeps_it_lit() {
    let Some(mut t) = a_closed_group_below() else {
        return;
    };
    t.act(Action::Group2);
    let (x, y) = t.sidebar_entry(0);
    t.move_to(x, y);
    t.press_here();
    assert_eq!(t.app.term.mux.open_group(), Some(0));
    assert_eq!(t.app.sidebar.hover, Some(0), "group 1's row, still lit");
}

/// Closing tabs one after another with a pointer that does not move,
/// as in a browser: the row below slides up into the closed one's
/// place, its close button under the pointer, and the next press
/// closes it.
#[test]
fn tabs_close_one_after_another_under_a_still_pointer() {
    let Some(mut t) = a_closed_group_below() else {
        return;
    };
    t.act(Action::Group2);
    let last = t.tab_id(4);
    let (x, y) = t.sidebar_close(2);
    t.click(x, y);
    assert_eq!(t.sidebar_close_shown(2), Some((x, y)), "tab 3's now");
    t.press_here();
    assert_eq!(t.group_tabs(), [0..2, 2..3]);
    assert_eq!(t.tab_id(2), last, "tabs 2 and 3 closed");
}

/// A close that ends the open group brings another forward, whose
/// tab comes under the pointer: the next press there closes nothing.
#[test]
fn a_close_that_ends_the_open_group_closes_nothing_more() {
    let Some(mut t) = a_closed_group_below() else {
        return;
    };
    let (x, y) = t.sidebar_close(1);
    t.click(x, y);
    let (x, y) = t.sidebar_close(1);
    t.click(x, y);
    assert_eq!(t.app.term.mux.groups().len(), 1, "group 1 has gone");
    assert_eq!(t.app.sidebar.hover, None);
    t.press_here();
    assert_eq!(t.tabs(), 3, "nothing more closed");
}

/// A key that brings a group forward puts other rows under a pointer
/// resting on the list, and the row now there is lit at once, with
/// its close button: a key is never the first click of a
/// double-click.
#[test]
fn a_group_key_lights_the_row_now_under_the_pointer() {
    let Some(mut t) = a_closed_group_below() else {
        return;
    };
    t.act(Action::Group2);
    let (x, y) = t.sidebar_entry(4);
    t.move_to(x, y);
    assert_eq!(t.app.sidebar.hover, Some(4), "tab 4's row");
    t.act(Action::Group1);
    assert_eq!(t.app.sidebar.hover, None, "no row there now");
    t.act(Action::NextGroup);
    assert_eq!(t.app.sidebar.hover, Some(4), "tab 4's row again");
    assert!(t.sidebar_close_shown(4).is_some(), "with its close button");
}

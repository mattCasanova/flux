//! A pointer that has not moved while the sidebar's rows moved under
//! it. After a press that put something new there, it offers nothing
//! for as long as a double-click lasts, or until it moves: no row lit,
//! no close button, no card, and a press there does nothing. After a
//! key, the row now under it is offered at once. The clock is held
//! still: "at once" is no time at all, however slow the machine.

use flux_renderer::OverlayHit;
use flux_types::num;

use crate::app::PopupState;
use crate::keys::Action;

use super::shared::fill_scrollback;
use super::test_app::{PROMPT, TestApp};

/// Group 1 open with tabs 0 and 1; group 2 closed below it with tabs
/// 2, 3 and 4, the last in front. Every shell at its prompt, so a
/// close asks nothing. Rows: group 1, tab 0, tab 1, group 2.
fn a_closed_group_below() -> Option<TestApp> {
    let mut t = TestApp::new()?;
    t.stop_clock();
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

/// As [`a_closed_group_below`], with group 2 brought forward by a
/// press on its row: its second tab's row is now where the pointer
/// still is. Where that is.
fn group_2_pressed_forward() -> Option<(TestApp, (f64, f64))> {
    let mut t = a_closed_group_below()?;
    let (x, y) = t.sidebar_entry(3);
    t.move_to(x, y);
    t.press_here();
    assert_eq!(t.fronts(), (4, 4), "group 2 came forward");
    Some((t, (x, y)))
}

/// As [`group_2_pressed_forward`], then the sidebar hidden by its
/// key: the pointer, still where it pressed and still guarded, is over
/// the pane on screen now, full of a finished command's lines. Where
/// it is.
fn a_guard_left_over_a_pane() -> Option<(TestApp, (f64, f64))> {
    let (mut t, (x, y)) = group_2_pressed_forward()?;
    let front = t.current_tab();
    fill_scrollback(&mut t, front);
    t.act(Action::ToggleSidebar);
    assert!(!t.app.on_sidebar(x, y), "the pointer is over the pane");
    assert!(t.app.pointer_is_on_click_guard());
    Some((t, (x, y)))
}

impl TestApp {
    /// Press where the pointer is, drag 300 pixels across and 60 down,
    /// and let go: whether text is selected.
    fn drag_from_here(&mut self, (x, y): (f64, f64)) -> bool {
        self.mouse_down();
        self.move_to(x + 300.0, y + 60.0);
        self.mouse_up();
        let terminal = self.app.term.terminal().unwrap();
        terminal.selection_text().is_some()
    }

    /// Press and let go where the pointer is.
    pub(super) fn press_here(&mut self) {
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
    let Some((mut t, _)) = group_2_pressed_forward() else {
        return;
    };
    assert!(t.app.sidebar.offers_nothing(), "tab 3's row is not lit");
    assert!(t.app.sidebar.last_card.is_none(), "nor its card shown");
    t.press_here();
    assert_eq!(t.fronts(), (4, 4), "tab 3 was not selected");
    assert!(t.app.sidebar.offers_nothing());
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
    let Some((mut t, (x, y))) = group_2_pressed_forward() else {
        return;
    };
    t.move_to(x - 20.0, y);
    assert_eq!(t.app.sidebar.hovered_row(), Some(3), "tab 3's row");
    t.move_to(x, y);
    assert_eq!(
        t.app.sidebar.hovered_row(),
        Some(3),
        "back where it pressed"
    );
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
    assert_eq!(
        t.app.sidebar.hovered_row(),
        Some(0),
        "group 1's row, still lit"
    );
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
    assert!(t.app.sidebar.offers_nothing());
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
    assert_eq!(t.app.sidebar.hovered_row(), Some(4), "tab 4's row");
    t.act(Action::Group1);
    assert!(t.app.sidebar.offers_nothing(), "no row there now");
    t.act(Action::NextGroup);
    assert_eq!(t.app.sidebar.hovered_row(), Some(4), "tab 4's row again");
    assert!(t.sidebar_close_shown(4).is_some(), "with its close button");
}

/// A guard left by a press on the sidebar keeps no overlay opened by
/// key from closing: a press outside it, the pointer still, closes it
/// and goes no further. Only an overlay's rows ask the guard. Fails
/// on a guard asked before the overlay.
#[test]
fn a_guarded_press_outside_an_overlay_still_closes_it() {
    let Some((mut t, (x, y))) = group_2_pressed_forward() else {
        return;
    };
    t.act(Action::CommandPalette);
    // The premise: the pointer is guarded, outside the palette.
    assert!(t.app.pointer_is_on_click_guard());
    let renderer = t.app.view.renderer.as_ref().unwrap();
    let hit = renderer.overlay_hit(num::f32_from_f64(x), num::f32_from_f64(y));
    assert_eq!(hit, OverlayHit::Outside);
    t.press_here();
    assert!(
        matches!(t.app.overlays.popup, PopupState::Hidden),
        "the palette closed"
    );
    assert_eq!(t.fronts(), (4, 4), "and nothing else happened");
}

/// The guard lasts as long as a double-click. A row's press leaves the
/// pointer guarded; the sidebar is hidden by its key, so the pointer
/// rests over a pane. Once a double-click's time has passed, a press
/// and drag there selects, as it would anywhere. Fails on a guard
/// with no age, which eats that press for as long as the pointer
/// rests.
#[test]
fn past_a_double_click_a_press_and_drag_under_a_still_pointer_selects() {
    let Some((mut t, at)) = a_guard_left_over_a_pane() else {
        return;
    };
    t.past_a_double_click();
    assert!(t.drag_from_here(at), "the drag selected");
}

/// The same press and drag inside a double-click's time selects
/// nothing: it is the second click of one.
#[test]
fn inside_a_double_click_a_press_and_drag_there_selects_nothing() {
    let Some((mut t, at)) = a_guard_left_over_a_pane() else {
        return;
    };
    assert!(!t.drag_from_here(at), "the drag selected nothing");
}

/// Under a guarded pointer the row is not lit; once a double-click's
/// time has passed, the next move, however small, lights it.
#[test]
fn past_a_double_click_the_row_under_a_still_pointer_lights() {
    let Some((mut t, (x, y))) = group_2_pressed_forward() else {
        return;
    };
    t.move_to(x + 1.0, y);
    assert!(t.app.sidebar.offers_nothing(), "not lit inside it");
    t.past_a_double_click();
    t.move_to(x, y);
    assert_eq!(t.app.sidebar.hovered_row(), Some(3), "tab 3's row lit");
}

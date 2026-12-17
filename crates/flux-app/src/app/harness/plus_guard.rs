//! The click guard and the plus's menu. A press on the plus guards
//! the pointer, and so does a pick by the mouse: the menu goes from
//! under the pointer, and the second click of a double-click must not
//! land on what is there now, a sidebar row or a pane. A guarded left
//! press picks nothing for as long as a double-click lasts, or until
//! the pointer moves away, the plus included; but with the menu open,
//! a press on the plus closes it. A menu opened by no press guards
//! nothing. The clock is held still: "at once" is no time at all.

use winit::dpi::PhysicalPosition;
use winit::keyboard::NamedKey;

use crate::app::mouse::MULTI_CLICK_WINDOW;
use crate::keys::Action;

use super::shared::fill_scrollback;
use super::test_app::{PROMPT, TestApp};

/// The test app, its clock held still.
fn held_still() -> Option<TestApp> {
    let mut t = TestApp::new()?;
    t.stop_clock();
    Some(t)
}

/// On the rail, New tab picked by the mouse from the menu, which
/// reaches over the panes: the pointer is left over the new tab's
/// pane, full of a finished command's block, and guarded. Where it is.
/// The clock has not moved since the pick: the rail, which never
/// had the time to open, is not waited for, so the guard's age does
/// not hang on how fast the rail travels.
fn picked_over_a_pane() -> Option<(TestApp, (f64, f64))> {
    let mut t = held_still()?;
    t.act(Action::SidebarRail);
    let (x, y) = t.pick_by_mouse(0);
    assert_eq!(t.tabs(), 2);
    // The premise.
    assert!(!t.app.on_sidebar(x, y));
    let pane = t.app.term.pane_at_pixel(PhysicalPosition::new(x, y));
    assert_eq!(pane, t.app.term.mux.focused_pane().map(|pane| pane.id));
    fill_scrollback(&mut t, 1);
    Some((t, (x, y)))
}

/// Two groups, the second in front; then a third opened from the
/// plus's menu by the mouse. Rows: group 1, group 2, group 3, its
/// tab. The pointer is left where the menu's row was, over group 2's
/// row, which a press would bring forward: so a second press there
/// would change what is in front. Where the pointer is.
fn a_third_group_by_mouse(t: &mut TestApp) -> (f64, f64) {
    t.act(Action::NewGroup);
    t.feed(1, PROMPT);
    let (x, y) = t.pick_by_mouse(1);
    assert_eq!(t.group_tabs(), [0..1, 1..2, 2..3], "a third group");
    // The premise.
    let row = t.sidebar_row(1);
    assert!(f64::from(row.y) <= y && y < f64::from(row.y + row.height));
    assert_eq!(t.in_front(), (Some(2), 2));
    (x, y)
}

impl TestApp {
    /// Open the plus's menu and click its row `row`: the pointer is
    /// left where the row was. Where that is.
    fn pick_by_mouse(&mut self, row: usize) -> (f64, f64) {
        self.click_plus();
        let (x, y) = self.overlay_row(row);
        self.click(x, y);
        assert!(!self.plus_menu_open());
        (x, y)
    }

    /// The group in front, and the tab on screen.
    fn in_front(&self) -> (Option<usize>, usize) {
        (self.app.term.mux.open_group(), self.current_tab())
    }

    /// Move away from (x, y) and back: the guard there is gone.
    fn away_and_back(&mut self, x: f64, y: f64) {
        self.move_to(x + 40.0, y + 40.0);
        self.move_to(x, y);
    }
}

/// A click on New group opens a group, and leaves the pointer on
/// group 2's row, which a press would bring forward. A second press
/// there does nothing, nor does a third: a guarded press does not
/// spend the guard. Once the pointer has moved away and back, a press
/// does. Fails on a pick that does not guard the pointer, and on a
/// guard spent by one press.
#[test]
fn a_click_on_a_row_picks_it_and_a_second_or_third_press_there_does_nothing() {
    let Some(mut t) = held_still() else { return };
    let (x, y) = a_third_group_by_mouse(&mut t);
    assert!(t.app.sidebar.offers_nothing(), "nothing is offered");
    t.press_here();
    assert_eq!(t.in_front(), (Some(2), 2), "the second press did nothing");
    t.press_here();
    assert_eq!(t.in_front(), (Some(2), 2), "nor did the third");
    t.away_and_back(x, y);
    t.press_here();
    assert_eq!(t.in_front(), (Some(1), 1), "group 2 came forward");
}

/// On the rail the menu reaches over the panes. After a pick there,
/// the second press lands on the new tab's pane: it selects nothing
/// and loads no block. Moved away and back, a press selects the block
/// under it. Fails on a guard that covers the sidebar and the
/// overlay's rows but not the panes.
#[test]
fn after_a_pick_over_a_pane_the_second_press_reaches_no_pane() {
    let Some((mut t, (x, y))) = picked_over_a_pane() else {
        return;
    };
    t.press_here();
    let terminal = t.app.term.terminal().unwrap();
    assert!(!terminal.has_selection(), "no selection begun");
    assert!(!terminal.has_block_selection(), "no block selected");
    assert_eq!(t.input(), "", "no command loaded");
    t.away_and_back(x, y);
    t.press_here();
    assert!(t.app.term.terminal().unwrap().has_block_selection());
}

/// At 1x the guard's four points are fewer pixels than a double-click
/// may drift. A drift of 4.5 pixels after a pick still counts as the
/// same double-click, so it is still guarded. Fails on a guard of
/// four points alone.
#[test]
fn at_1x_a_drift_a_double_click_allows_is_still_guarded() {
    let Some(mut t) = held_still() else { return };
    t.app.handle_scale_change(1.0);
    t.app.handle_resize(800, 500);
    let (x, y) = a_third_group_by_mouse(&mut t);
    t.move_to(x + 4.5, y);
    t.press_here();
    assert_eq!(t.in_front(), (Some(2), 2), "the drifted press did nothing");
    t.away_and_back(x + 4.5, y);
    t.press_here();
    assert_eq!(t.in_front(), (Some(1), 1), "group 2 came forward");
}

/// A press on the plus opens its menu with the pointer guarded: the
/// second click of a double-click must pick nothing from it. No row
/// of the menu is ever within a double-click's drift of the plus (at
/// 1x and 2x, open or a rail, in any window from 40 to 1,100 pixels
/// high), so the guard is looked at itself here. Fails on a press on
/// the plus that does not guard.
#[test]
fn a_press_on_the_plus_guards_the_pointer() {
    let Some(mut t) = held_still() else { return };
    t.click_plus();
    assert!(t.plus_menu_open());
    assert!(t.app.pointer_is_on_click_guard());
}

/// A menu opened by no press (no key or palette entry opens it
/// today: the open is called as one would call it) leaves the
/// pointer free. Resting where the first row comes, a press with no
/// move picks it. Fails on a menu whose opening guards the pointer.
#[test]
fn a_menu_opened_without_a_press_picks_under_a_resting_pointer() {
    let Some(mut t) = held_still() else { return };
    t.click_plus();
    let (x, y) = t.overlay_row(0);
    t.key(NamedKey::Escape);
    t.move_to(x, y);
    t.app.open_plus_menu();
    t.press_here();
    assert!(!t.plus_menu_open());
    assert_eq!(t.tabs(), 2, "New tab was picked");
}

/// A guarded press on the plus opens no menu; moved away and back,
/// it does. Fails on a plus asked before the guard.
#[test]
fn a_guarded_press_on_the_plus_does_nothing() {
    let Some(mut t) = held_still() else { return };
    let (x, y) = t.plus();
    t.move_to(x, y);
    t.app.guard_pointer();
    t.press_here();
    assert!(!t.plus_menu_open());
    t.away_and_back(x, y);
    t.press_here();
    assert!(t.plus_menu_open());
}

/// After a pick over a pane, a press with the pointer still, once a
/// double-click's time has passed, is a new click: it reaches the
/// pane and selects the block under it. Fails on a guard with no age.
#[test]
fn after_a_pick_over_a_pane_a_press_past_a_double_click_reaches_it() {
    let Some((mut t, _)) = picked_over_a_pane() else {
        return;
    };
    t.past_a_double_click();
    t.press_here();
    assert!(t.app.term.terminal().unwrap().has_block_selection());
}

/// A guarded pointer on the plus does not light it. Once a
/// double-click's time has passed, the next move, however small,
/// lights it. Fails on a plus lit under a guarded pointer.
#[test]
fn past_a_double_click_the_plus_under_a_still_pointer_lights() {
    let Some(mut t) = held_still() else { return };
    let (x, y) = t.plus();
    t.move_to(x, y);
    assert!(t.plus_lit(), "lit under the pointer");
    t.app.guard_pointer();
    t.move_to(x + 1.0, y);
    assert!(!t.plus_lit(), "not lit inside a double-click");
    t.past_a_double_click();
    t.move_to(x, y);
    assert!(t.plus_lit(), "lit once it has passed");
}

/// A press a little short of a double-click's time after the pick
/// is still its second click, and does nothing; once that time is
/// up, a press there is a new click. Fails on a guard that lasts
/// less than a double-click, or longer.
#[test]
fn the_guard_lasts_a_double_click_to_the_moment() {
    let Some(mut t) = held_still() else { return };
    a_third_group_by_mouse(&mut t);
    let a_little = MULTI_CLICK_WINDOW / 10;
    t.app.clock_ahead += a_little * 9;
    t.press_here();
    assert_eq!(t.in_front(), (Some(2), 2), "short of it, nothing");
    t.app.clock_ahead += a_little;
    t.press_here();
    assert_eq!(t.in_front(), (Some(1), 1), "at it, group 2 came forward");
}

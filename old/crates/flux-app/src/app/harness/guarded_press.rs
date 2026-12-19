//! A left press in a pane where the pointer is guarded: it begins
//! nothing, and its release ends nothing. A program that took the
//! mouse hears neither, and a block's header puts no line in the box.
//! On the sidebar's edge or a gap between panes it takes no hold. The
//! clock is held still, so the guard is young until it is run on.

use super::rerun::run;
use super::rerun_ways::header_center;
use super::shared::{fill_scrollback, split_app};
use super::test_app::TestApp;

impl TestApp {
    /// Guard the pointer at `at`, press there and let go, and say
    /// whether `held` saw a hold taken while the button was down;
    /// then the same once a double-click's time has passed.
    fn held_when_guarded_then_aged(
        &mut self,
        at: (f64, f64),
        held: fn(&Self) -> bool,
    ) -> (bool, bool) {
        let press = |t: &mut Self| {
            t.mouse_down();
            let taken = held(t);
            t.mouse_up();
            taken
        };
        self.stop_clock();
        self.move_to(at.0, at.1);
        self.app.guard_pointer();
        let guarded = press(self);
        self.past_a_double_click();
        (guarded, press(self))
    }

    /// Neither text nor a block is selected in the pane on screen.
    fn nothing_selected(&self) -> bool {
        let terminal = self.app.term.terminal().unwrap();
        !terminal.has_selection() && !terminal.has_block_selection()
    }
}

/// A click in a pane selects the block under it. With that let go
/// and the pointer guarded there, a press begins no selection, and
/// its release selects no block (let through, it would take the
/// earlier click for its own and select the block). Fails on a
/// guarded press whose release is let through.
#[test]
fn a_guarded_press_and_its_release_select_nothing() {
    let Some(mut t) = TestApp::new() else { return };
    t.stop_clock();
    fill_scrollback(&mut t, 0);
    let (x, y) = t.in_pane();
    t.click(x, y);
    // The premise: a click there selects a block.
    assert!(t.app.term.terminal().unwrap().has_block_selection());
    t.app.clear_selection();
    t.app
        .term
        .pane_mut()
        .unwrap()
        .terminal
        .clear_block_selection();
    assert!(t.nothing_selected());

    t.app.guard_pointer();
    t.mouse_down();
    assert!(t.nothing_selected(), "the press began nothing");
    t.mouse_up();
    assert!(t.nothing_selected(), "the release ended nothing");
}

/// A program that took the mouse hears nothing of a guarded press or
/// of its release; once the pointer has moved away and back, it hears
/// a press. Fails on a guard that does not cover the panes.
#[test]
fn a_program_that_took_the_mouse_hears_nothing_of_a_guarded_press() {
    let Some(mut t) = TestApp::with_a_mouse_program() else {
        return;
    };
    t.stop_clock();
    let (x, y) = t.in_pane();
    t.move_to(x, y);
    t.app.guard_pointer();
    t.mouse_down();
    assert_eq!(t.written(0), "", "no press sent");
    t.mouse_up();
    assert_eq!(t.written(0), "", "no release sent");

    t.move_to(x + 40.0, y + 40.0);
    t.move_to(x, y);
    t.mouse_down();
    assert!(t.written(0).starts_with("\x1b[<0;"), "a press sent");
}

/// A click on a block's header, and the pointer guarded there: the
/// next press would be a double-click's second, which puts the
/// block's line in the box. Guarded, it reaches no header and the box
/// stays empty. Moved away and back, the same press is that second
/// click, and fills it. Fails on a header asked before the guard.
#[test]
fn a_guarded_press_on_a_blocks_header_puts_no_line_in_the_box() {
    let Some(mut t) = TestApp::new() else { return };
    t.stop_clock();
    run(&mut t, 0, "echo one");
    let (x, y) = header_center(&mut t, "echo one");
    t.click(x, y);
    t.app.guard_pointer();
    t.press_here();
    assert_eq!(t.input(), "", "the guarded press put nothing back");
    t.move_to(x + 40.0, y + 40.0);
    t.move_to(x, y);
    t.press_here();
    assert_eq!(t.input(), "echo one", "unguarded, the second click does");
}

/// A guarded press on the sidebar's edge takes no hold of it; once a
/// double-click's time has passed, the same press does. Fails on a
/// guard asked after the edge.
#[test]
fn a_guarded_press_on_the_sidebars_edge_takes_no_hold() {
    let Some(mut t) = TestApp::new() else { return };
    let edge = (f64::from(t.app.sidebar_width_px()) - 2.0, 500.0);
    let held = |t: &TestApp| t.app.mouse.sidebar_drag().is_some();
    assert_eq!(t.held_when_guarded_then_aged(edge, held), (false, true));
}

/// A guarded press on a gap between panes takes hold of no divider;
/// once a double-click's time has passed, the same press does. Fails
/// on a divider asked before the guard.
#[test]
fn a_guarded_press_on_a_gap_between_panes_takes_no_hold() {
    let Some(mut t) = split_app() else { return };
    let gap = t.on_gap(0);
    assert_eq!(
        t.held_when_guarded_then_aged(gap, TestApp::held),
        (false, true)
    );
}

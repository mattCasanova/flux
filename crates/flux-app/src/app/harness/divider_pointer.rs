//! What the pointer is drawn as on and off a gap, and what a press on
//! one leaves for the presses after it.

use flux_types::NamedKey;
use flux_types::PointerShape;

use crate::keys::Action;

use super::shared::split_app;
use super::test_app::{RUNNING, TestApp};

impl TestApp {
    /// Put the pointer on gap 0, with the palette open over it (or
    /// the quit question): the arrow, as the gap is not offered.
    fn on_a_gap_under(&mut self, quit: bool) {
        if quit {
            self.feed(1, RUNNING);
            self.act(Action::Quit);
            assert!(self.app.asking_to_quit());
        } else {
            self.act(Action::CommandPalette);
            assert!(self.overlay());
        }
        let (x, y) = self.on_gap(0);
        self.move_to(x, y);
        assert_eq!(self.app.mouse.pointer, PointerShape::Arrow, "quit {quit}");
    }
}

/// While the palette or the quit question is up, a gap under the
/// pointer is not offered: the arrow.
#[test]
fn a_gap_under_a_modal_is_not_offered() {
    for quit in [false, true] {
        let Some(mut t) = split_app() else { return };
        t.on_a_gap_under(quit);
    }
}

/// The pointer still on a gap drawn as the arrow (the palette over it
/// was closed by key): a press there takes the divider, and draws the
/// two-way arrow at once.
#[test]
fn a_press_on_a_gap_draws_the_pointer_for_it() {
    let Some(mut t) = split_app() else { return };
    t.on_a_gap_under(false);
    t.key(NamedKey::Escape);
    assert!(!t.overlay());
    // Set-up: no key draws the pointer again.
    assert_eq!(t.app.mouse.pointer, PointerShape::Arrow);
    t.mouse_down();
    assert!(t.held());
    assert_eq!(t.app.mouse.pointer, PointerShape::SplitAcross);
    t.mouse_up();
}

/// The pointer leaves the window from a gap: the arrow, though the
/// last place known is on the gap.
#[test]
fn leaving_the_window_from_a_gap_draws_the_arrow() {
    let Some(mut t) = split_app() else { return };
    let (x, y) = t.on_gap(0);
    t.move_to(x, y);
    assert_eq!(t.app.mouse.pointer, PointerShape::SplitAcross);
    t.app.on_cursor_left();
    assert_eq!(t.app.mouse.pointer, PointerShape::Arrow);
}

/// A double-click on a gap: the second press takes the divider as the
/// first did. A press on a gap changes nothing under the pointer, so
/// it does not guard it.
#[test]
fn each_press_of_a_double_click_on_a_gap_takes_the_divider() {
    let Some(mut t) = split_app() else { return };
    let (x, y) = t.on_gap(0);
    t.move_to(x, y);
    for press in ["first", "second"] {
        t.mouse_down();
        assert!(t.held(), "the {press} press");
        t.mouse_up();
    }
}

/// A press on a gap is a press of its own: after a click on a row of
/// the history panel and a press on a gap, the next press back on the
/// row's place is an ordinary click in the pane, not the second of a
/// double-click on the row.
#[test]
fn a_press_on_a_gap_ends_a_double_click_begun_on_a_row() {
    let Some(mut t) = split_app() else { return };
    for command in ["git pull", "ls -la"] {
        t.app.typing.history.append(command.into());
    }
    t.key(NamedKey::ArrowUp);
    let renderer = t.app.view.renderer.as_ref().unwrap();
    let panel = renderer.history_panel_rect().unwrap();
    let (top, row_h, _) = renderer.history_rows().unwrap();
    let row = (
        f64::from(panel.x + panel.width * 0.5),
        f64::from(top + row_h * 0.5),
    );
    t.click(row.0, row.1);
    assert_eq!(t.input(), "git pull");
    t.take_gap(0);
    t.mouse_up();
    t.move_to(row.0, row.1);
    t.mouse_down();
    assert!(
        !t.app.mouse.swallow_release,
        "taken as the row's second press"
    );
    t.mouse_up();
}

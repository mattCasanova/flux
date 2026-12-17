//! What a program that asked for the mouse is sent: a press, the
//! moves and the release of a drag that is its own, and nothing of
//! one that is not.

use winit::dpi::PhysicalPosition;
use winit::keyboard::ModifiersState;

use super::test_app::{RUNNING, TestApp};

/// Full screen, with presses, drags and releases asked for, written
/// the SGR way.
const TAKES_THE_MOUSE: &[u8] = b"\x1b[?1049h\x1b[?1002h\x1b[?1006h";

impl TestApp {
    /// An app whose one pane runs a program that took the mouse,
    /// with a few lines on its screen.
    pub(super) fn with_a_mouse_program() -> Option<Self> {
        let mut t = Self::new()?;
        t.feed(0, RUNNING);
        t.feed(0, TAKES_THE_MOUSE);
        t.feed(0, b"hello world from the program\r\nsecond line\r\n");
        Some(t)
    }

    /// The cell under a point, as a mouse report names it: column
    /// and row, counted from one.
    fn reported_cell(&self, x: f64, y: f64) -> (usize, usize) {
        let cell = self
            .app
            .pixel_to_cell(PhysicalPosition::new(x, y))
            .expect("the point is on the pane's grid");
        (cell.col + 1, cell.row + 1)
    }

    /// As [`Self::with_a_mouse_program`], with the left button just
    /// gone down in the pane: the press was sent to the program.
    /// With it, the press as the program was told of it.
    pub(super) fn with_a_press_sent() -> Option<(Self, String)> {
        let mut t = Self::with_a_mouse_program()?;
        let (x, y) = t.in_pane();
        let (col, row) = t.reported_cell(x, y);
        t.move_to(x, y);
        t.mouse_down();
        let press = format!("\x1b[<0;{col};{row}M");
        assert_eq!(t.written(0), press);
        Some((t, press))
    }
}

/// A press, a drag and a release in a program that took the mouse
/// reach it as three reports and no more: the press, one move to the
/// new cell, the release there.
#[test]
fn a_forwarded_press_drag_and_release_are_these_bytes() {
    let Some(mut t) = TestApp::with_a_mouse_program() else {
        return;
    };
    let (x, y) = t.in_pane();
    let (to_x, to_y) = (x + 200.0, y + 100.0);
    let (col, row) = t.reported_cell(x, y);
    let (to_col, to_row) = t.reported_cell(to_x, to_y);
    assert_ne!((col, row), (to_col, to_row));
    t.move_to(x, y);
    t.mouse_down();
    t.move_to(to_x, to_y);
    t.mouse_up();
    assert_eq!(
        t.written(0),
        format!("\x1b[<0;{col};{row}M\x1b[<32;{to_col};{to_row}M\x1b[<0;{to_col};{to_row}m")
    );
    assert_eq!(t.app.mouse.drag(), crate::app::mouse::Drag::None);
}

/// Shift+drag selects text in a program that took the mouse, and
/// the program is told nothing of it. With Shift let go before the
/// button, the release is still not the program's: it never saw the
/// press. The drag is over all the same, and what was selected
/// stays selected.
#[test]
fn a_release_whose_press_was_not_sent_is_not_sent() {
    let Some(mut t) = TestApp::with_a_mouse_program() else {
        return;
    };
    let viewport = t.app.term.mux.focused_pane().unwrap().viewport;
    let (x, y) = (f64::from(viewport.x) + 4.0, f64::from(viewport.y) + 4.0);
    t.move_to(x, y);
    t.app.modifiers = ModifiersState::SHIFT;
    t.mouse_down();
    t.move_to(x + 60.0, y);
    assert!(t.app.mouse.dragging());
    t.app.modifiers = ModifiersState::empty();
    t.mouse_up();
    assert_eq!(t.written(0), "", "the program was sent something");
    assert!(!t.app.mouse.dragging(), "the button is up");
    let selected = t.app.term.terminal().unwrap().selection_text();
    assert!(selected.is_some(), "what was selected stays selected");
    // A move with no button held selects nothing more.
    t.move_to(x + 200.0, y + 30.0);
    assert_eq!(t.app.term.terminal().unwrap().selection_text(), selected);
    assert_eq!(t.written(0), "");

    // The next click is the program's, press and release.
    t.click(x, y);
    let (col, row) = t.reported_cell(x, y);
    assert_eq!(
        t.written(0),
        format!("\x1b[<0;{col};{row}M\x1b[<0;{col};{row}m")
    );
}

/// The other way round: the press went to the program, and Shift is
/// held by the time the button comes up. The program is owed the
/// release, or it would go on as if the button were down.
#[test]
fn a_press_that_was_sent_gets_its_release_with_shift_held() {
    let Some((mut t, press)) = TestApp::with_a_press_sent() else {
        return;
    };
    t.app.modifiers = ModifiersState::SHIFT;
    t.mouse_up();
    t.app.modifiers = ModifiersState::empty();
    let release = press.replace('M', "m");
    assert_eq!(t.written(0), format!("{press}{release}"));
    assert_eq!(t.app.mouse.drag(), crate::app::mouse::Drag::None);
    assert!(!t.app.term.terminal().unwrap().has_selection());
}

/// A program that stopped asking for the mouse while the button was
/// down is sent no release, and the drag is over.
#[test]
fn a_program_that_let_go_of_the_mouse_is_sent_no_release() {
    let Some((mut t, press)) = TestApp::with_a_press_sent() else {
        return;
    };
    t.feed(0, b"\x1b[?1002l");
    t.mouse_up();
    assert_eq!(t.written(0), press);
    assert_eq!(t.app.mouse.drag(), crate::app::mouse::Drag::None);
}

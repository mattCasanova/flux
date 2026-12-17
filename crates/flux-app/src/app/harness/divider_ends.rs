//! Every way a drag of a divider ends, and what its release, or
//! another button's, does then.

use flux_mux::SplitAxis;
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::keyboard::NamedKey;
use winit::window::CursorIcon;

use crate::keys::Action;

use super::divider_drag::along;
use super::shared::{fill_scrollback, split_app};
use super::test_app::{RUNNING, TestApp};

impl TestApp {
    /// A press and a release of `button`, not the left one, where the
    /// pointer is.
    fn other_click(&mut self, button: MouseButton) {
        self.app.on_mouse_button(ElementState::Pressed, button);
        self.app.on_mouse_button(ElementState::Released, button);
    }

    /// Whether a block is picked out in the pane in front.
    fn block_picked(&self) -> bool {
        self.app.term.terminal().unwrap().has_block_selection()
    }
}

/// The window loses the keyboard mid-drag, with the pointer past the
/// right pane's floor and so off the gap: the divider is let go where
/// it stopped, and the pointer is the arrow at once. Later moves move
/// nothing, and a release that comes after all is not a click. Back
/// on the gap, the pointer is the two-way arrow again.
#[test]
fn losing_the_window_lets_go_of_a_divider() {
    let Some(mut t) = split_app() else { return };
    a_bare_release_would_pick_a_block(&mut t);
    let press = t.take_gap(0);
    t.move_to(1_500.0, press.1);
    let gap = t.gap(0);
    assert!(f64::from(gap.x + gap.width) < 1_450.0, "{gap:?}");
    assert_eq!(t.app.mouse.pointer, CursorIcon::ColResize, "held");
    t.app.on_window_event(WindowEvent::Focused(false));
    assert!(!t.held());
    assert_eq!(t.app.mouse.pointer, CursorIcon::Default, "off the gap");
    t.move_to(1_450.0, press.1);
    assert_eq!(t.gap(0), gap);
    t.mouse_up();
    assert!(!t.app.mouse.dragging() && !t.held());
    let terminal = t.app.term.terminal().unwrap();
    assert!(
        !terminal.has_block_selection(),
        "the release picked a block"
    );
    t.move_to(f64::from(gap.x) + 6.0, press.1);
    assert_eq!(t.app.mouse.pointer, CursorIcon::ColResize, "on the gap");
}

/// A click in the right pane, which has the focus, and a finished
/// block there: a release with no press of its own would now count as
/// the first of a run and pick the block.
fn a_bare_release_would_pick_a_block(t: &mut TestApp) {
    let (x, y) = t.in_pane();
    t.click(x, y);
    fill_scrollback(t, 1);
}

/// A palette opened by key mid-drag ends it at the next move or at
/// the release, whichever comes first, with the ratio so far kept.
/// Neither the release nor anything after it moves the divider, and
/// the release picks nothing in the palette.
#[test]
fn an_overlay_opening_ends_the_drag() {
    for move_first in [true, false] {
        let Some(mut t) = split_app() else { return };
        let press = t.take_gap(0);
        t.move_to_point(along(press, SplitAxis::Horizontal, 80.0));
        let gap = t.gap(0);
        t.act(Action::CommandPalette);
        if move_first {
            t.move_to_point(along(press, SplitAxis::Horizontal, 200.0));
            assert!(!t.held());
        }
        t.mouse_up();
        assert!(t.overlay(), "the release picked a row of the palette");
        assert!(!t.held());
        t.key(NamedKey::Escape);
        t.move_to_point(along(press, SplitAxis::Horizontal, -100.0));
        assert_eq!(t.gap(0), gap, "moved after the palette opened");
    }
}

/// The drag is cut short with the button still down (the tab zooms
/// by key, and the next move finds no divider), then the button comes
/// up over a block: the release is not a click on it. A right click
/// before the left release leaves it so.
#[test]
fn a_release_after_the_drag_was_cut_short_is_not_a_click() {
    for right_click in [false, true] {
        let Some(mut t) = split_app() else { return };
        a_bare_release_would_pick_a_block(&mut t);
        t.take_gap(0);
        t.act(Action::ZoomPane);
        let (x, y) = t.in_pane();
        t.move_to(x, y);
        assert!(!t.held(), "the zoom left nothing to hold");
        if right_click {
            t.other_click(MouseButton::Right);
        }
        t.mouse_up();
        assert!(
            !t.block_picked(),
            "right click {right_click}: the release picked a block"
        );
    }
}

/// A press elsewhere while a divider is held (its release never came)
/// lets it go where it was, draws the pointer for what is under it,
/// and is a gesture of its own: here a selection, which its release
/// ends.
#[test]
fn a_press_elsewhere_replaces_a_held_divider() {
    let Some(mut t) = split_app() else { return };
    let press = t.take_gap(0);
    t.move_to_point(along(press, SplitAxis::Horizontal, 80.0));
    let (x, y) = t.in_pane();
    t.move_to(x, y);
    let gap = t.gap(0);
    t.mouse_down();
    assert!(!t.held());
    assert!(t.app.mouse.dragging(), "the pane's own drag is under way");
    assert_eq!(
        t.app.mouse.pointer,
        CursorIcon::Default,
        "the arrow, in a pane"
    );
    assert_eq!(t.gap(0), gap);
    t.mouse_up();
    assert!(!t.app.mouse.dragging(), "its release did not end it");
}

/// Esc while a divider is held is not a cancel: the divider goes on
/// following the pointer, and the release lets go of it.
#[test]
fn escape_does_not_undo_a_drag() {
    let Some(mut t) = split_app() else { return };
    let press = t.take_gap(0);
    let start = t.gap(0).x;
    t.move_to_point(along(press, SplitAxis::Horizontal, 80.0));
    t.key(NamedKey::Escape);
    t.move_to_point(along(press, SplitAxis::Horizontal, 120.0));
    assert!(t.held());
    assert!((t.gap(0).x - (start + 120.0)).abs() < 0.5);
    t.mouse_up();
    assert!(!t.held());
}

/// The pointer leaves the window with the button down: the drag goes
/// on, and stops at the floor. The release out there lets go, and the
/// pointer is the arrow.
#[test]
fn the_drag_goes_on_past_the_windows_edge() {
    let Some(mut t) = split_app() else { return };
    let press = t.take_gap(0);
    t.app.on_cursor_left();
    assert!(t.held());
    t.move_to(-3_000.0, press.1);
    assert!(t.held());
    assert_eq!(t.length(0, SplitAxis::Horizontal).1, 20);
    t.app.on_cursor_left();
    t.mouse_up();
    assert!(!t.held());
    assert_eq!(t.app.mouse.pointer, CursorIcon::Default);
}

/// A right click while the drag is held does not let go of it, nor
/// does a middle click; the left release does, and is no click.
#[test]
fn another_buttons_click_mid_drag_does_not_let_go() {
    let Some(mut t) = split_app() else { return };
    a_bare_release_would_pick_a_block(&mut t);
    let press = t.take_gap(0);
    t.move_to_point(along(press, SplitAxis::Horizontal, 30.0));
    for button in [MouseButton::Right, MouseButton::Middle] {
        t.other_click(button);
        assert!(t.held(), "a {button:?} click let go");
    }
    let (x, y) = t.in_pane();
    t.move_to(x, y);
    assert!(t.held());
    t.mouse_up();
    assert!(!t.held() && !t.block_picked());
}

/// A left press that closes the palette, a right click, then the left
/// release over a block: the release is still the closing press's,
/// not a click. A road to the same hole that came before dividers.
#[test]
fn a_right_click_leaves_the_release_of_a_closing_press_eaten() {
    let Some(mut t) = split_app() else { return };
    a_bare_release_would_pick_a_block(&mut t);
    t.act(Action::CommandPalette);
    let pane = t.app.term.mux.focused_pane().unwrap().viewport;
    let (x, y) = (
        f64::from(pane.x + pane.width * 0.5),
        f64::from(pane.y + pane.height * 0.8),
    );
    t.move_to(x, y);
    t.mouse_down();
    assert!(!t.overlay(), "the press outside the palette closed it");
    t.other_click(MouseButton::Right);
    t.mouse_up();
    assert!(!t.block_picked(), "the left release picked a block");
}

/// A palette opened by key, a move (the drag ends), Esc, and then the
/// release over a block: it picks nothing.
#[test]
fn a_release_after_a_palette_came_and_went_picks_nothing() {
    let Some(mut t) = split_app() else { return };
    a_bare_release_would_pick_a_block(&mut t);
    t.take_gap(0);
    t.act(Action::CommandPalette);
    let (x, y) = t.in_pane();
    t.move_to(x, y);
    assert!(!t.held());
    t.key(NamedKey::Escape);
    assert!(!t.overlay());
    t.mouse_up();
    assert!(!t.block_picked(), "the release picked a block");
}

/// The move that finds a drag can go on no longer ends there: a
/// program that hears every move is not told of it with the button
/// still down, nor of the release. A move after that is its own.
#[test]
fn the_move_that_ends_a_drag_goes_no_further() {
    let Some(mut t) = split_app() else { return };
    t.feed(1, RUNNING);
    t.feed(1, b"\x1b[?1049h\x1b[?1003h\x1b[?1006h");
    t.take_gap(0);
    t.act(Action::ZoomPane);
    let heard = t.written(1);
    let (x, y) = t.in_pane();
    t.move_to(x, y);
    assert!(!t.held());
    t.mouse_up();
    assert_eq!(t.written(1), heard, "the program heard of the drag");
    t.move_to(x + 40.0, y);
    assert!(
        t.written(1).len() > heard.len(),
        "the program hears no moves"
    );
}

/// No tab in front while a divider is held should not happen: the
/// drag ends, the log says so, and its release is eaten.
#[test]
fn a_held_divider_with_no_tab_in_front_lets_go_and_says_so() {
    let Some(mut t) = split_app() else { return };
    let press = t.take_gap(0);
    let front = t.app.term.mux.current_tab;
    t.app.term.mux.current_tab = t.app.term.mux.tabs.len();
    let ((), log) =
        flux_testlog::logged(|| t.move_to_point(along(press, SplitAxis::Horizontal, 30.0)));
    t.app.term.mux.current_tab = front;
    let errors = flux_testlog::at(&log, log::Level::Error);
    assert!(
        errors.iter().any(|line| line.contains("no tab in front")),
        "{errors:?}"
    );
    assert!(!t.held());
    assert!(t.app.mouse.swallow_release, "its release would be a click");
}

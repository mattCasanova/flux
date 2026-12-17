//! The pointer over the column: a press focuses it and is its own, the
//! wheel there scrolls no shell, and the divider beside it drags.

use flux_mux::SplitAxis;
use winit::dpi::PhysicalPosition;
use winit::event::MouseScrollDelta;
use winit::window::CursorIcon;

use crate::keys::Action;

use super::super::block_menu::ran;
use super::super::shared::{fill_scrollback, offset};
use super::super::test_app::{RUNNING, TestApp};
use super::column_app;

/// Full screen, with the arrows the wheel sends there.
const FULL_SCREEN: &[u8] = b"\x1b[?1049h";

/// From the shell, a press on the column gives it the focus; a press
/// on the shell takes the focus back.
#[test]
fn a_press_on_the_column_focuses_it_and_a_press_on_the_shell_takes_it_back() {
    let Some(mut t) = column_app() else { return };
    t.act(Action::FocusPaneLeft);
    let shell = t.focused();
    let (x, y) = t.in_column();
    t.click(x, y);
    assert!(t.app.surface_in_focus().is_some(), "the column has it");
    let (x, y) = t.in_shell(0);
    t.click(x, y);
    assert_eq!(t.focused(), shell);
}

/// A press on the column begins no drag; two and three presses there,
/// the last let go over the shell, select nothing in the shell and
/// pick no block. No run of clicks is counted on it: a press on the
/// shell, one on the column, and one on the shell where the first was
/// make a single click, not a double.
#[test]
fn a_press_on_the_column_selects_nothing() {
    let Some(mut t) = column_app() else { return };
    t.stop_clock();
    fill_scrollback(&mut t, 0);
    let (shell, column) = (t.in_shell(0), t.in_column());
    t.move_to(column.0, column.1);
    t.mouse_down();
    assert!(!t.app.mouse.dragging(), "the press began a drag");
    t.mouse_up();
    t.click(column.0, column.1);
    t.mouse_down();
    t.move_to(shell.0, shell.1);
    t.mouse_up();
    let pane = t.app.term.mux.focused_tab().unwrap().root.panes()[0];
    assert!(!pane.terminal.has_selection(), "a selection");
    assert!(!pane.terminal.has_block_selection(), "a block picked");

    t.click(shell.0, shell.1);
    t.click(column.0, column.1);
    t.click(shell.0, shell.1);
    assert!(!t.app.mouse.second_click(), "a run across the column");
}

/// With the shell in focus, the wheel over the column reaches no
/// shell; over the shell it does. The leaf under the pointer decides,
/// not the focus: a shell at its prompt with scrollback is not
/// scrolled, and a program full screen, to which the wheel is arrows,
/// is sent none.
#[test]
fn the_wheel_over_the_column_scrolls_no_shell() {
    let Some(mut t) = column_app() else { return };
    fill_scrollback(&mut t, 0);
    t.act(Action::FocusPaneLeft);
    wheel_over_the_column_then_the_shell(&mut t);
    assert!(offset(&t) > 0, "over the shell");

    let Some(mut t) = column_app() else { return };
    t.act(Action::FocusPaneLeft);
    t.feed(0, RUNNING);
    t.feed(0, FULL_SCREEN);
    wheel_over_the_column_then_the_shell(&mut t);
    assert!(t.written(0).contains("\x1b[A"), "{:?}", t.written(0));
}

/// The wheel up over the column, where shell 0 has no offset and is
/// sent nothing, then over that shell.
fn wheel_over_the_column_then_the_shell(t: &mut TestApp) {
    let up = MouseScrollDelta::LineDelta(0.0, 3.0);
    let (x, y) = t.in_column();
    t.move_to(x, y);
    t.app.on_mouse_wheel(up);
    assert_eq!(
        (offset(t), t.written(0)),
        (0, String::new()),
        "over the column"
    );
    let (x, y) = t.in_shell(0);
    t.move_to(x, y);
    t.app.on_mouse_wheel(up);
}

/// A program that took the mouse has the left button down when the
/// column takes the focus, by Show changes or by a focus key: it is
/// sent the release then, at the cell of the press, and nothing more
/// when the button comes up.
#[test]
fn a_press_sent_to_a_program_is_released_when_the_column_takes_the_focus() {
    for road in [Action::ShowChanges, Action::FocusPaneRight] {
        let Some(mut t) = TestApp::with_a_mouse_program() else {
            return;
        };
        if road == Action::FocusPaneRight {
            t.act(Action::ShowChanges);
            t.act(Action::FocusPaneLeft);
        }
        let (x, y) = t.in_shell(0);
        t.move_to(x, y);
        let before = t.written(0).len();
        t.mouse_down();
        let press = t.written(0).split_off(before);
        assert!(
            press.starts_with("\x1b[<0;") && press.ends_with('M'),
            "{press:?}"
        );
        t.act(road);
        assert!(t.app.surface_in_focus().is_some(), "{road:?}");
        let both = format!("{press}{}", press.replace('M', "m"));
        assert_eq!(t.written(0).split_off(before), both, "{road:?}");
        t.mouse_up();
        let after = t.written(0).split_off(before);
        assert_eq!(after, both, "{road:?}: a second release");
    }
}

/// The gap beside the column shows the resize arrow, and a drag to the
/// left gives the column more room and the shell fewer columns.
#[test]
fn the_divider_beside_the_column_drags() {
    let Some(mut t) = column_app() else { return };
    let (_, was) = t.column().unwrap();
    let (_, cols) = t.length(0, SplitAxis::Horizontal);
    let (x, y) = t.on_gap(0);
    t.move_to(x, y);
    assert_eq!(t.app.mouse.pointer, CursorIcon::ColResize);
    t.take_gap(0);
    t.move_to(x - 200.0, y);
    t.mouse_up();
    let (_, now) = t.column().unwrap();
    assert!(now.width > was.width + 150.0, "{was:?} to {now:?}");
    assert!(t.length(0, SplitAxis::Horizontal).1 < cols);
}

/// A block run in the shell, the column open beside it and the shell
/// in focus, the pointer on the block's header; with where that is.
fn on_a_block_beside_the_column() -> Option<(TestApp, PhysicalPosition<f64>)> {
    let mut t = TestApp::new()?;
    ran(&mut t, 0, "echo old", &["old"]);
    t.act(Action::ShowChanges);
    t.act(Action::FocusPaneLeft);
    t.hover_block("echo old");
    let at = t.app.mouse.last_cursor_pos;
    Some((t, at))
}

/// A right press on the column does nothing, the focus included: a
/// shell with the focus keeps it. On a block of the shell, with the
/// column in focus, the shell takes the focus and the block's menu
/// opens, as a right press on any shell's block does.
#[test]
fn a_right_press_on_the_column_does_nothing_and_on_a_block_opens_its_menu() {
    let Some((mut t, at)) = on_a_block_beside_the_column() else {
        return;
    };
    let (x, y) = t.in_column();
    t.right_click(x, y);
    assert_eq!(t.focused(), Some(t.pane_id(0)), "the shell lost the focus");
    assert_eq!(t.block_menu(), None);
    t.act(Action::ShowChanges);
    t.right_click(at.x, at.y);
    assert_eq!(t.focused(), Some(t.pane_id(0)));
    assert_eq!(t.block_menu(), Some("point"));
}

/// The pointer over the column, level with a block's header in the
/// shell beside it, hovers no block: no block is under the pointer and
/// no dots are painted.
#[test]
fn the_pointer_over_the_column_hovers_no_block() {
    let Some((mut t, header)) = on_a_block_beside_the_column() else {
        return;
    };
    assert!(t.dots().is_some(), "the block in the shell is hovered");
    let (x, _) = t.in_column();
    t.move_to(x, header.y);
    assert!(
        t.app.block_under_pointer().is_none(),
        "a block under the column"
    );
    assert_eq!(t.dots(), None);
}

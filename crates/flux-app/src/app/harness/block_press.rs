//! Presses and a block's menu: a press on the dots is no click on the
//! header; a right press opens the menu at the pointer on a block, and
//! does nothing anywhere else; a program that has the mouse gets its
//! presses as before. Each test names the wrong build it fails on.

use std::time::Duration;

use flux_renderer::OverlayHit;
use flux_types::num;
use winit::keyboard::NamedKey;

use crate::app::MenuAnchor;
use crate::app::mouse::MULTI_CLICK_WINDOW;
use crate::keys::Action;

use super::block_menu::{ran, shell_prints};
use super::shared::split_app;
use super::test_app::{RUNNING, TestApp};

/// Full screen, with presses, drags and releases asked for, written
/// the SGR way.
const TAKES_THE_MOUSE: &[u8] = b"\x1b[?1049h\x1b[?1002h\x1b[?1006h";

/// Whether the focused pane has a block picked out, or text selected.
fn anything_picked(t: &TestApp) -> (bool, Option<String>) {
    let terminal = t.app.term.terminal().unwrap();
    (terminal.has_block_selection(), terminal.selection_text())
}

/// The second press, `later` after the first, at the same place.
fn press_again(t: &mut TestApp, later: Duration) {
    t.app.clock_ahead += later;
    t.mouse_down();
    t.mouse_up();
}

/// A press on the dots and its release pick out no block, select no
/// text, begin no drag; a second press there 100 ms later closes the
/// menu and puts nothing in the box. Nothing goes to the shell through
/// the open, the keys and each copy. Wrong builds: the press taken as a
/// click on the header (the block picked out; the second press a
/// double-click that fills the box).
#[test]
fn a_press_on_the_dots_is_no_click_on_the_header() {
    let Some(mut t) = TestApp::new() else { return };
    t.stop_clock();
    ran(&mut t, 0, "echo one", &["one"]);
    let rows = t.app.term.terminal().unwrap().rows();
    let filler: Vec<String> = (0..rows / 2).map(|i| format!("row {i}")).collect();
    let filler: Vec<&str> = filler.iter().map(String::as_str).collect();
    ran(&mut t, 0, "seq", &filler);
    let written = t.written(0);
    t.press_dots("echo one");
    let opened = (t.block_menu(), anything_picked(&t), t.app.mouse.dragging());
    assert_eq!(opened, (Some("dots"), (false, None), false));
    press_again(&mut t, Duration::from_millis(100));
    assert_eq!(
        (t.popup_up(), anything_picked(&t), t.input()),
        (false, (false, None), String::new())
    );
    t.press_dots("echo one");
    for key in [NamedKey::ArrowDown, NamedKey::ArrowUp, NamedKey::Escape] {
        t.key(key);
    }
    for label in ["Copy", "Copy command", "Copy output"] {
        t.press_dots("echo one");
        t.pick(label);
    }
    assert_eq!(t.written(0), written, "nothing went to the shell");
}

/// In a pane so short that the menu is lifted over the dots, a second
/// press on them closes it, 100 ms later or once the click guard has
/// run out: it is asked before the click guard and the menu's rows.
/// Nothing is copied or put in the box. Wrong builds: the guard asked
/// first (the press 100 ms later dropped, the menu left open); the rows
/// asked first (the later press picks the row over the dots).
#[test]
fn over_a_menu_lifted_onto_the_dots_a_press_on_them_closes_it() {
    let Some(mut t) = TestApp::new() else { return };
    t.stop_clock();
    t.app.handle_resize(1600, 420);
    ran(&mut t, 0, "echo one", &["one"]);
    for later in [Duration::from_millis(100), MULTI_CLICK_WINDOW * 2] {
        t.press_dots("echo one");
        let (x, y) = t.dots_center();
        let renderer = t.app.view.renderer.as_ref().unwrap();
        let over = renderer.overlay_hit(num::f32_from_f64(x), num::f32_from_f64(y));
        assert!(
            matches!(over, OverlayHit::Row(_)),
            "the menu covers the dots: {over:?}"
        );
        press_again(&mut t, later);
        assert_eq!(
            (t.popup_up(), t.copied(), t.input()),
            (false, vec![], String::new()),
            "{later:?} later"
        );
        t.app.clock_ahead += MULTI_CLICK_WINDOW;
    }
}

/// A right press on an output row opens the block's menu where the
/// pointer is; on the waiting prompt, off every block, nothing at all
/// opens. Neither selects text. Wrong builds: the menu hung from the
/// dots; a right press that begins a selection; a menu at the prompt.
#[test]
fn a_right_press_on_a_block_opens_its_menu_at_the_pointer() {
    let Some(mut t) = TestApp::new() else { return };
    ran(&mut t, 0, "echo one", &["one"]);
    let prompt = t.row_of("$ ");
    let prompt = t.row_of("$ echo one").max(prompt) + 2;
    let (x, y) = t.cell_center(prompt, 6);
    t.right_click(x, y);
    assert!(!t.popup_up(), "nothing opens off every block");
    let row = t.row_of("one");
    let (x, y) = t.cell_center(row, 1);
    t.right_click(x, y);
    let at = (
        num::u32_from_f32(num::f32_from_f64(x)),
        num::u32_from_f32(num::f32_from_f64(y)),
    );
    assert!(matches!(t.menu_anchor(), Some(MenuAnchor::Point { at: here, .. }) if here == at));
    assert_eq!(anything_picked(&t), (false, None));
    t.pick("Copy output");
    assert_eq!(t.copied(), ["one"]);
}

/// A right press on a block in the pane without the focus moves the
/// focus there and opens that block's menu (the two panes' blocks are
/// on the same rows). Wrong build: the menu of the focused pane's
/// block, or the focus left where it was.
#[test]
fn a_right_press_in_the_other_pane_moves_the_focus_and_opens_its_blocks_menu() {
    let Some(mut t) = split_app() else { return };
    shell_prints(&mut t, 0, "left", &["from the left"]);
    shell_prints(&mut t, 1, "right", &["from the right"]);
    let (left, _) = t.pane_place(0);
    let row = t.row_of("from the right");
    let (x, y) = t.cell_center_in(left, row, 1);
    t.right_click(x, y);
    let focused = t.app.term.mux.focused_pane().map(|pane| pane.id);
    t.pick("Copy output");
    assert_eq!(
        (focused, t.copied()),
        (Some(left), vec!["from the left".to_string()])
    );
}

/// A right press while a text selection is being dragged does
/// nothing: the drag owns the buttons. Wrong build: a menu over the
/// drag.
#[test]
fn a_right_press_during_a_drag_does_nothing() {
    let Some(mut t) = TestApp::new() else { return };
    ran(&mut t, 0, "echo one", &["one two three"]);
    let row = t.row_of("one two");
    let (x, y) = t.cell_center(row, 0);
    t.move_to(x, y);
    t.mouse_down();
    let (x, y) = t.cell_center(row, 6);
    t.move_to(x, y);
    t.right_click(x, y);
    let open = t.popup_up();
    t.mouse_up();
    assert!(!open, "no menu opened mid-drag");
}

/// A program that asked for the mouse on the main screen, blocks above
/// it: no dots under the pointer, and a right press on a block writes
/// nothing and opens nothing, as before. Wrong build: the dots and the
/// menu offered where the program has the mouse.
#[test]
fn where_a_program_has_the_mouse_a_right_press_opens_nothing() {
    let Some(mut t) = TestApp::new() else { return };
    ran(&mut t, 0, "echo one", &["one"]);
    t.feed(0, RUNNING);
    t.feed(0, b"\x1b[?1002h\x1b[?1006h");
    let written = t.written(0);
    t.hover_block("echo one");
    let dots = t.dots();
    let row = t.row_of("one");
    let (x, y) = t.cell_center(row, 1);
    t.right_click(x, y);
    assert_eq!((dots, t.popup_up(), t.written(0)), (None, false, written));
}

/// A full-screen program that has the mouse in front, a shell beside:
/// a left and a right press on an empty cell of the shell do what they
/// do on master. The left moves the focus there and sends the program
/// nothing; the right does nothing at all, the focus included. Wrong
/// build: a right press that moves the focus.
#[test]
fn presses_by_a_program_that_has_the_mouse_are_as_on_master() {
    let Some(mut t) = split_app() else { return };
    shell_prints(&mut t, 1, "ls", &["a"]);
    t.act(Action::FocusPaneLeft);
    t.feed(0, RUNNING);
    t.feed(0, TAKES_THE_MOUSE);
    let program = t.app.term.mux.focused_pane().unwrap().id;
    let written = t.written(0);
    let (shell, viewport) = t.pane_place(1);
    let (x, y) = (
        f64::from(viewport.x + viewport.width * 0.8),
        f64::from(viewport.y + viewport.height * 0.5),
    );
    t.right_click(x, y);
    let after_right = t.app.term.mux.focused_pane().map(|pane| pane.id);
    t.click(x, y);
    let after_left = t.app.term.mux.focused_pane().map(|pane| pane.id);
    assert_eq!(
        (after_right, after_left, t.popup_up(), t.written(0)),
        (Some(program), Some(shell), false, written)
    );
}

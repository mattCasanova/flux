//! The mouse: clicks on the sidebar and panes, the click that closes
//! an overlay, full-screen programs, and selecting text.

use winit::keyboard::{Key, ModifiersState, NamedKey};

use crate::keys::Action;

use super::shared::fill_scrollback;
use super::test_app::{PROMPT, RUNNING, TestApp};

#[test]
fn clicking_a_sidebar_tab_switches_to_it() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::NewTab);
    t.act(Action::NewTab);
    assert_eq!(t.current_tab(), 2);

    let (x, y) = t.sidebar_entry(0);
    t.click(x, y);
    assert_eq!(t.current_tab(), 0);
    assert_eq!(t.app.sidebar.hover, Some(0));
    assert!(!t.app.mouse.swallow_release, "the release was consumed");
}

/// The press that closes an overlay is consumed; so is its release.
/// A full-screen program that asked for mouse events (vim with
/// `mouse=a`, Claude Code) would otherwise receive a button release
/// it never saw pressed.
#[test]
fn the_click_that_closes_an_overlay_sends_the_program_nothing() {
    let Some(mut t) = TestApp::new() else { return };
    // Alt screen + mouse reporting in SGR encoding.
    t.feed(0, RUNNING);
    t.feed(0, b"\x1b[?1049h\x1b[?1000h\x1b[?1006h");
    assert!(t.app.term.raw_mode());
    let (x, y) = t.in_pane();

    // A plain click is forwarded: press and release.
    t.click(x, y);
    let forwarded = t.written(0);
    assert!(forwarded.contains("\x1b[<0;"), "{forwarded:?}");
    assert!(
        forwarded.ends_with('m'),
        "release is the lower-case m: {forwarded:?}"
    );

    // With an overlay up, the same click closes it and sends nothing
    // — neither the press nor the release.
    t.act(Action::ShowShortcuts);
    assert!(t.overlay());
    t.click(x, y);
    assert!(!t.overlay());
    assert_eq!(t.written(0), forwarded, "something leaked to the program");

    // The next click is forwarded again.
    t.click(x, y);
    assert_eq!(t.written(0).len(), forwarded.len() * 2);
}

#[test]
fn a_click_anywhere_closes_an_overlay_and_does_nothing_else() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::NewTab);
    assert_eq!(t.current_tab(), 1);
    t.act(Action::CommandPalette);

    // Right on tab 0 in the sidebar: it must not switch.
    let (x, y) = t.sidebar_entry(0);
    t.click(x, y);
    assert!(!t.overlay(), "the click closed the palette");
    assert_eq!(t.current_tab(), 1, "and did not reach the sidebar");

    // The next click is an ordinary one.
    t.click(x, y);
    assert_eq!(t.current_tab(), 0);
}

#[test]
fn the_wheel_moves_the_palette_pick_not_the_terminal() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::CommandPalette);
    let first = t.app.overlays.palette.picked();
    t.app
        .on_mouse_wheel(winit::event::MouseScrollDelta::LineDelta(0.0, -2.0));
    assert_eq!(t.app.overlays.palette.selected, 2);
    assert_ne!(t.app.overlays.palette.picked(), first);
    t.app
        .on_mouse_wheel(winit::event::MouseScrollDelta::LineDelta(0.0, 5.0));
    assert_eq!(t.app.overlays.palette.selected, 0, "clamped at the top");
}

#[test]
fn the_sidebar_close_button_closes_that_tab_without_showing_it() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::NewTab);
    t.act(Action::NewTab);
    assert_eq!((t.tabs(), t.current_tab()), (3, 2));

    // Hover tab 0, then click its close button.
    let (x, y) = t.sidebar_close(0);
    t.move_to(x, y);
    assert_eq!(t.app.sidebar.hover, Some(0));
    t.mouse_down();
    t.mouse_up();
    assert_eq!(t.tabs(), 2);
    assert_eq!(
        t.current_tab(),
        1,
        "still on the same tab (it moved up a slot)"
    );
    // The pointer has not moved: the tab now under it is hovered, so
    // a second click closes that one too.
    assert_eq!(t.app.sidebar.hover, Some(0));
    t.mouse_down();
    t.mouse_up();
    assert_eq!(t.tabs(), 1);
}

/// The confirmation belongs to one tab. Armed for a busy tab, it must
/// not be spent on a different busy tab that slid into its slot.
#[test]
fn a_close_confirmation_cannot_be_spent_on_another_tab() {
    let Some(mut t) = TestApp::new() else { return };
    for shell in 1..=3 {
        t.act(Action::NewTab);
        t.feed(shell, PROMPT);
    }
    // Tabs: 0 idle (on screen after the click below), 1 idle, 2 and 3 busy.
    t.feed(2, RUNNING);
    t.feed(3, RUNNING);
    let (x, y) = t.sidebar_entry(0);
    t.click(x, y);

    let (cx, cy) = t.sidebar_close(2);
    t.click(cx, cy);
    assert_eq!(t.tabs(), 4, "busy tab: first click only warns");
    assert!(t.app.notices.asked_about().is_some());

    // Tab 1's shell exits by itself; the other busy tab slides into
    // slot 2, under the armed confirmation's old position.
    t.exit(1);
    assert_eq!(t.tabs(), 3);
    assert!(
        t.app.notices.asked_about().is_some(),
        "still armed, for the old tab"
    );

    t.move_to(cx, cy);
    t.mouse_down();
    t.mouse_up();
    assert_eq!(t.tabs(), 3, "a different tab: it gets its own warning");
    t.mouse_down();
    t.mouse_up();
    assert_eq!(t.tabs(), 2, "and closes on its own second click");
}

/// Closing anything spends an armed confirmation.
#[test]
fn closing_another_tab_disarms_a_pending_confirmation() {
    let Some(mut t) = TestApp::new() else { return };
    for shell in 1..=2 {
        t.act(Action::NewTab);
        t.feed(shell, PROMPT);
    }
    t.feed(2, RUNNING);
    let (x, y) = t.sidebar_entry(0);
    t.click(x, y);

    let (cx, cy) = t.sidebar_close(2);
    t.click(cx, cy);
    assert!(t.app.notices.asked_about().is_some());
    let (bx, by) = t.sidebar_close(1);
    t.click(bx, by);
    assert_eq!(t.tabs(), 2);
    assert!(t.app.notices.asked_about().is_none());
}

#[test]
fn the_pointer_leaving_the_window_clears_the_hover() {
    let Some(mut t) = TestApp::new() else { return };
    let (x, y) = t.sidebar_entry(0);
    t.move_to(x, y);
    assert_eq!(t.app.sidebar.hover, Some(0));
    t.app.on_cursor_left();
    assert_eq!(t.app.sidebar.hover, None);
    // Closing an overlay must not re-hover from the stale position.
    t.act(Action::ShowShortcuts);
    t.key(NamedKey::Escape);
    assert_eq!(t.app.sidebar.hover, None);
}

#[test]
fn clicking_a_pane_focuses_it() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::SplitRight);
    let right = t.app.term.mux.focused_pane().unwrap().id;
    t.act(Action::FocusPaneLeft);
    let left = t.app.term.mux.focused_pane().unwrap().id;
    assert_ne!(left, right);

    // The right pane is the second half of the content area.
    let (x, y) = t.in_pane();
    let right_x = x + f64::from(t.app.term.mux.focused_pane().unwrap().viewport.width);
    t.click(right_x, y);
    assert_eq!(t.app.term.mux.focused_pane().unwrap().id, right);
}

/// In a full-screen program with no mouse reporting the wheel becomes
/// arrow keys (what `less` and `man` expect); with reporting on it is
/// forwarded as wheel events.
#[test]
fn the_wheel_in_a_full_screen_program_becomes_arrows_or_is_forwarded() {
    let Some(mut t) = TestApp::new() else { return };
    t.feed(0, RUNNING);
    t.feed(0, b"\x1b[?1049h\x1b[?1007h");
    t.app
        .on_mouse_wheel(winit::event::MouseScrollDelta::LineDelta(0.0, 2.0));
    assert_eq!(t.written(0), "\x1b[A\x1b[A");

    t.feed(0, b"\x1b[?1000h\x1b[?1006h");
    let (x, y) = t.in_pane();
    t.move_to(x, y);
    t.app
        .on_mouse_wheel(winit::event::MouseScrollDelta::LineDelta(0.0, -1.0));
    let sent = t.written(0);
    assert!(
        sent.contains("\x1b[<65;"),
        "wheel down as SGR button 65: {sent:?}"
    );
}

/// A drag in a mouse-reporting program is forwarded press, motion,
/// release — and ends cleanly.
#[test]
fn a_drag_in_a_mouse_reporting_program_is_forwarded_and_ends() {
    let Some(mut t) = TestApp::new() else { return };
    t.feed(0, RUNNING);
    t.feed(0, b"\x1b[?1049h\x1b[?1002h\x1b[?1006h");
    let (x, y) = t.in_pane();
    t.move_to(x, y);
    t.mouse_down();
    t.move_to(x + 200.0, y + 100.0);
    t.mouse_up();
    let sent = t.written(0);
    assert!(sent.starts_with("\x1b[<0;"), "press: {sent:?}");
    assert!(sent.contains("\x1b[<32;"), "drag motion: {sent:?}");
    assert!(sent.ends_with('m'), "release: {sent:?}");

    // Nothing more is sent for plain motion afterwards.
    let len = sent.len();
    t.move_to(x + 300.0, y);
    assert_eq!(t.written(0).len(), len);
}

#[test]
fn dragging_over_output_selects_text() {
    let Some(mut t) = TestApp::new() else { return };
    fill_scrollback(&mut t, 0);
    let viewport = t.app.term.mux.focused_pane().unwrap().viewport;
    let (x, y) = (
        f64::from(viewport.x) + 4.0,
        f64::from(viewport.y + viewport.height * 0.5),
    );
    t.move_to(x, y);
    t.mouse_down();
    t.move_to(x + 300.0, y);
    t.mouse_up();
    let terminal = t.app.term.terminal().unwrap();
    assert!(terminal.has_selection());
    let text = terminal.selection_text().unwrap();
    assert!(text.starts_with("line "), "{text:?}");
}

/// Presses on the panels are theirs alone: a press on the menu's
/// card or the history panel's title is not a click on the block
/// under it, the second press of a double-click on a row is not
/// either, and a slid-out rail over a panel takes the press itself.
#[test]
fn a_press_on_a_panel_is_not_a_click_on_what_is_under_it() {
    let Some(mut t) = TestApp::new() else { return };
    // Output from top to bottom, so that a block is under any point.
    fill_scrollback(&mut t, 0);
    for command in ["git pull", "cargo build", "ls -la"] {
        t.app.typing.history.append(command.into());
    }
    let block = |t: &TestApp| t.app.term.terminal().unwrap().has_block_selection();
    t.key(NamedKey::ArrowUp);
    let renderer = t.app.view.renderer.as_ref().unwrap();
    let panel = renderer.history_panel_rect().unwrap();
    let (top, row_h, _) = renderer.history_rows().unwrap();
    let x = f64::from(panel.x + panel.width * 0.5);

    // The title row.
    t.click(x, f64::from(panel.y + 4.0));
    assert!(!block(&t), "the block under the title was picked out");
    assert_eq!(t.input(), "ls -la");

    // A double-click on a row: the command is taken once, and the
    // second press does not land on the pane.
    let y = f64::from(top + row_h * 0.5);
    t.click(x, y);
    assert_eq!(t.input(), "git pull");
    assert_eq!(t.app.view.renderer.as_ref().unwrap().history_rows(), None);
    t.click(x, y);
    assert!(!block(&t), "the second press picked out a block");
    assert!(!t.app.mouse.swallow_release, "the release was let through");
    // A later click there is an ordinary one.
    t.app.mouse.took_row = None;
    t.click(x, y);
    assert!(block(&t));
    let pane = t.app.term.pane_mut().unwrap();
    pane.terminal.clear_block_selection();
    t.chord(ModifiersState::CONTROL, Key::Character("c".into()));

    // The rail, slid out over the panel: a press on its blank takes
    // no row.
    t.open_rail();
    t.key(NamedKey::ArrowUp);
    assert_eq!(t.input(), "ls -la");
    let renderer = t.app.view.renderer.as_ref().unwrap();
    let (top, row_h, _) = renderer.history_rows().unwrap();
    let panel = renderer.history_panel_rect().unwrap();
    // The first row is "git pull"; the walk stands on the last.
    let (over, y) = (f64::from(panel.x + 20.0), f64::from(top + row_h * 0.5));
    assert!(
        t.app.on_sidebar(over, y),
        "the open rail covers the panel's edge"
    );
    t.click(over, y);
    assert_eq!(t.input(), "ls -la", "a row under the rail was taken");
    let renderer = t.app.view.renderer.as_ref().unwrap();
    assert!(renderer.history_rows().is_some());
}

/// Shift+drag selects in a program that asked for the mouse. With
/// Shift let go before the button, the release goes to the program,
/// and the selection drag is over all the same: a move with no
/// button held selects nothing more.
#[test]
fn a_release_sent_to_the_program_ends_a_selection_drag() {
    let Some(mut t) = TestApp::new() else { return };
    t.feed(0, RUNNING);
    t.feed(0, b"\x1b[?1049h\x1b[?1000h\x1b[?1006h");
    t.feed(
        0,
        b"hello world from the program\r\nsecond line\r\nthird\r\n",
    );
    let viewport = t.app.term.mux.focused_pane().unwrap().viewport;
    let (x, y) = (f64::from(viewport.x) + 4.0, f64::from(viewport.y) + 4.0);
    t.move_to(x, y);
    t.app.modifiers = ModifiersState::SHIFT;
    t.mouse_down();
    t.move_to(x + 60.0, y);
    assert!(t.app.mouse.dragging());
    t.app.modifiers = ModifiersState::empty();
    t.mouse_up();
    assert!(!t.app.mouse.dragging(), "the button is up");
    let selected = t.app.term.terminal().unwrap().selection_text();
    assert!(selected.is_some(), "what was selected stays selected");
    t.move_to(x + 200.0, y + 30.0);
    assert_eq!(t.app.term.terminal().unwrap().selection_text(), selected);
}

/// A program turns mouse reporting on while text is being selected:
/// the release goes to it, and no drag is left under way.
#[test]
fn a_selection_drag_ends_when_its_release_goes_to_the_program() {
    let Some(mut t) = TestApp::new() else { return };
    fill_scrollback(&mut t, 0);
    let (x, y) = t.in_pane();
    t.move_to(x, y);
    t.mouse_down();
    t.move_to(x + 100.0, y);
    assert!(t.app.mouse.dragging());
    t.feed(0, RUNNING);
    t.feed(0, b"\x1b[?1049h\x1b[?1000h\x1b[?1006h");
    t.mouse_up();
    assert!(!t.app.mouse.dragging());
    assert_eq!(t.app.mouse.drag(), crate::app::mouse::Drag::None);
}

//! A pane whose shell marks no prompt (one Flux has no integration
//! for, such as the `/bin/sh` of last resort): a plain terminal.

use std::sync::atomic::Ordering;

use winit::keyboard::{Key, ModifiersState, NamedKey};

use super::test_app::TestApp;
use crate::keys::Action;

impl TestApp {
    /// An app with one tab whose shell is a plain one, showing `$ `.
    fn with_plain_shell() -> Option<Self> {
        let mut t = Self::bare()?;
        t.plain_shells.store(true, Ordering::SeqCst);
        t.app.new_tab();
        t.feed(0, b"$ ");
        Some(t)
    }

    /// What `press` sends to shell 0.
    pub(super) fn sent_by(&mut self, press: impl FnOnce(&mut Self)) -> String {
        let before = self.written(0).len();
        press(self);
        self.written(0).split_off(before)
    }

    fn rows(&self) -> usize {
        self.app.term.terminal().unwrap().rows()
    }
}

/// Nothing tells Flux when a plain shell is at its prompt, so every
/// key goes to it at once, as in any terminal: Tab completes there,
/// Up walks its history, a letter answers a program that reads one
/// key, Ctrl+C interrupts. Nothing gathers in an input box, where a
/// password would be typed in clear.
#[test]
fn every_key_reaches_a_plain_shell_at_once() {
    let Some(mut t) = TestApp::with_plain_shell() else {
        return;
    };
    assert!(t.app.term.pty_owns_keyboard());
    assert_eq!(t.sent_by(|t| t.key(NamedKey::Tab)), "\t");
    assert_eq!(t.sent_by(|t| t.key(NamedKey::ArrowUp)), "\x1b[A");
    assert_eq!(t.sent_by(|t| t.type_text("y")), "y");
    let ctrl_c = |t: &mut TestApp| t.chord(ModifiersState::CONTROL, Key::Character("c".into()));
    assert_eq!(t.sent_by(ctrl_c), "\x03");
    assert_eq!(t.sent_by(|t| t.key(NamedKey::Enter)), "\r");
    assert_eq!(t.input(), "", "nothing was kept in an input box");

    // A paste goes to the shell too, not into a box.
    t.app.desktop.set_clipboard_text("ls".into());
    assert_eq!(t.sent_by(|t| t.act(Action::Paste)), "ls");
    assert_eq!(t.input(), "");
}

/// A plain shell's pane has no input box: its rows are the grid's,
/// the shell's own cursor is drawn, and none is drawn in a box.
#[test]
fn a_plain_shells_pane_has_no_input_box() {
    let Some(marked) = TestApp::new() else { return };
    let Some(t) = TestApp::with_plain_shell() else {
        return;
    };
    // The box's height is the grid's in the plain shell's pane.
    let renderer = t.app.view.renderer.as_ref().unwrap();
    let (cell, box_h) = (
        renderer.cell_metrics().height,
        renderer.input_bar_measure().height(1),
    );
    let height = t.app.term.mux.focused_pane().unwrap().viewport.height;
    let rows = |room: f32| flux_types::num::usize_from_f32(room / cell);
    assert_eq!(
        (t.rows(), marked.rows()),
        (rows(height), rows(height - box_h))
    );
    let pane = t.app.term.mux.focused_pane().unwrap();
    assert!(pane.plain && pane.boxless());
    assert_eq!(crate::app::display::bar_cursor(pane, true), None);
    assert!(!t.app.view.bar_cursor_drawn);

    // A new tab beside a marked shell's is plain too, and a shell
    // with integration keeps its box.
    let marked_pane = marked.app.term.mux.focused_pane().unwrap();
    assert!(!marked_pane.plain && !marked_pane.boxless());
    assert!(!marked.app.term.pty_owns_keyboard());
}

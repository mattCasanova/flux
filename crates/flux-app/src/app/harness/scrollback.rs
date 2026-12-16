//! Scrollback and find: scroll keys, the wheel, and stepping through
//! matches.

use winit::keyboard::{Key, ModifiersState, NamedKey};

use crate::app::PopupState;
use crate::keys::Action;

use super::shared::{fill_scrollback, offset};
use super::test_app::TestApp;

#[test]
fn scroll_keys_and_the_wheel_move_through_scrollback_and_typing_returns() {
    let Some(mut t) = TestApp::new() else { return };
    fill_scrollback(&mut t, 0);
    assert_eq!(offset(&t), 0);

    t.act(Action::ScrollPageUp);
    let page = offset(&t);
    assert!(page > 0);
    t.act(Action::ScrollLineUp);
    assert_eq!(offset(&t), page + 1);
    t.act(Action::ScrollPageDown);
    t.act(Action::ScrollLineDown);
    assert_eq!(offset(&t), 0);

    t.app
        .on_mouse_wheel(winit::event::MouseScrollDelta::LineDelta(0.0, 3.0));
    assert_eq!(offset(&t), 3, "wheel up goes back in history");

    // Submitting a command snaps back to the live tail.
    t.type_text("ls");
    t.key(NamedKey::Enter);
    assert_eq!(offset(&t), 0);
}

/// With an overlay open the wheel belongs to the overlay: the
/// terminal behind it must not scroll.
#[test]
fn the_wheel_does_not_scroll_the_terminal_behind_an_overlay() {
    let Some(mut t) = TestApp::new() else { return };
    fill_scrollback(&mut t, 0);
    for action in [Action::ShowShortcuts, Action::CommandPalette] {
        t.act(action);
        t.app
            .on_mouse_wheel(winit::event::MouseScrollDelta::LineDelta(0.0, 5.0));
        assert_eq!(offset(&t), 0, "{action:?}");
        t.key(NamedKey::Escape);
    }
}

#[test]
fn search_steps_through_matches_and_escape_closes_it() {
    let Some(mut t) = TestApp::new() else { return };
    fill_scrollback(&mut t, 0);
    t.act(Action::Find);
    t.type_text("line 1");
    let (first, total) = t.app.term.terminal().unwrap().search_status().unwrap();
    assert!(total > 10, "line 1, line 10..19, line 100..199");
    let first = first.expect("a match is focused");

    t.key(NamedKey::Enter);
    let (next, _) = t.app.term.terminal().unwrap().search_status().unwrap();
    assert_ne!(next, Some(first), "Enter moved to another match");
    t.chord(ModifiersState::SHIFT, Key::Named(NamedKey::Enter));
    let (back, _) = t.app.term.terminal().unwrap().search_status().unwrap();
    assert_eq!(back, Some(first), "Shift+Enter went back");

    assert_eq!(t.input(), "", "none of it reached the input box");
    assert_eq!(t.written(0), "");
    t.key(NamedKey::Escape);
    assert!(matches!(t.app.overlays.popup, PopupState::Hidden));
    assert!(!t.app.term.terminal().unwrap().search_active());
}

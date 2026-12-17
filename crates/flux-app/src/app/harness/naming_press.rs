//! A press while a name is typed is spent on the naming, whichever
//! button: on the row being named it does nothing, and anywhere else
//! it keeps the name, ends the naming and does nothing more. Ending a
//! naming can move what lies under the pointer (one group's row goes,
//! a sidebar shown for the naming hides), so a press that went on
//! would land on what was not pressed. The wheel and the pointer's
//! moves reach no program behind the field either.

use winit::event::{ElementState, MouseButton, MouseScrollDelta};
use winit::keyboard::{Key, ModifiersState, NamedKey};

use crate::keys::Action;

use super::rerun::run;
use super::rerun_ways::header_center;
use super::test_app::{PROMPT, RUNNING, TestApp};

/// Every button a press may come by.
const BUTTONS: [MouseButton; 3] = [MouseButton::Left, MouseButton::Right, MouseButton::Middle];

impl TestApp {
    /// A press of `button` at `at`, and its release.
    fn press_by(&mut self, button: MouseButton, at: (f64, f64)) {
        self.move_to(at.0, at.1);
        self.app.on_mouse_button(ElementState::Pressed, button);
        self.app.on_mouse_button(ElementState::Released, button);
    }

    /// Each tab's id, in order.
    fn tab_ids(&self) -> Vec<u64> {
        (0..self.tabs()).map(|index| self.tab_id(index)).collect()
    }

    /// The middle of the titlebar's sidebar toggle.
    fn titlebar_toggle(&self) -> (f64, f64) {
        let renderer = self.app.view.renderer.as_ref().unwrap();
        let (x, y, width, height) = renderer.titlebar_toggle_rect();
        assert!(width > 0.0, "the toggle is drawn");
        (f64::from(x + width * 0.5), f64::from(y + height * 0.5))
    }

    /// A second tab at a prompt, the first on screen again.
    fn and_a_second_tab_behind(&mut self) {
        self.act(Action::NewTab);
        self.feed(1, PROMPT);
        self.act(Action::PrevTab);
    }
}

/// Three tabs in one group with no name, the first on screen, and the
/// group named with nothing typed: its row is shown for the naming,
/// so each tab's row is one down. A press on the first tab's row, at
/// that row's right end (where a close button would be), or on the
/// last tab's row keeps the name (none): the group's row goes and the
/// rows move up under the pointer. So does a press on the first tab's
/// row once a name the group had is emptied (Cmd+Backspace). Each
/// does nothing more: no tab comes on screen or closes. Fails on a
/// press that goes on once the naming has ended.
#[test]
fn a_press_that_ends_a_groups_naming_does_nothing_more() {
    for button in BUTTONS {
        let Some(mut t) = TestApp::new() else { return };
        for shell in 1..3 {
            t.act(Action::NewTab);
            t.feed(shell, PROMPT);
        }
        t.act(Action::PrevTab);
        t.act(Action::PrevTab);
        let (end, _) = t.sidebar_close(0);
        let ids = t.tab_ids();
        for (row, at_end) in [(1, false), (1, true), (3, false)] {
            t.rename(Action::RenameGroup);
            let (x, y) = t.sidebar_entry(row);
            t.press_by(button, (if at_end { end } else { x }, y));
            let state = (t.app.sidebar.is_naming(), t.current_tab(), t.tab_ids());
            assert_eq!(
                state,
                (false, 0, ids.clone()),
                "{button:?} on {row}, {at_end}"
            );
        }
        t.name_by(Action::RenameGroup, "web");
        t.rename(Action::RenameGroup);
        t.chord(ModifiersState::SUPER, Key::Named(NamedKey::Backspace));
        let first = t.sidebar_entry(1);
        t.press_by(button, first);
        assert_eq!(t.group_names(), [None], "{button:?}: the empty name kept");
        assert_eq!((t.current_tab(), t.tab_ids()), (0, ids), "{button:?}");
    }
}

/// The sidebar hidden, and shown for the naming of the tab on screen,
/// whose program took the mouse. A press on the other tab's row, or
/// on the titlebar's toggle, keeps the name and hides the sidebar
/// again, as the naming found it, and does nothing more: the other
/// tab does not come on screen, and the program under the sidebar is
/// sent nothing. Fails on a press that goes on to the pane the
/// sidebar no longer covers, or to the toggle.
#[test]
fn a_press_on_a_sidebar_shown_for_the_naming_reaches_nothing_under_it() {
    for button in BUTTONS {
        let Some(mut t) = TestApp::with_a_mouse_program() else {
            return;
        };
        t.and_a_second_tab_behind();
        t.act(Action::ToggleSidebar);
        let sent = t.written(0);
        for on_toggle in [false, true] {
            t.rename(Action::RenameTab);
            t.type_text("x");
            let at = if on_toggle {
                t.titlebar_toggle()
            } else {
                t.sidebar_entry(1)
            };
            t.press_by(button, at);
            let state = (t.app.sidebar.is_naming(), t.app.sidebar.visible);
            assert_eq!(state, (false, false), "{button:?}, the toggle {on_toggle}");
            assert_eq!(t.current_tab(), 0, "{button:?}, the toggle {on_toggle}");
        }
        assert_eq!(t.written(0), sent, "{button:?}");
        assert_eq!(t.tab_names(), [Some("xx".into()), None], "{button:?}");
    }
}

/// A block's header pressed, the field opened at once by a chord a
/// person has bound, and the header pressed again within a
/// double-click's time: that press keeps the name and is no second
/// click, so the box is not filled with the block's line. Fails on
/// the press that ends a naming counted as a click.
#[test]
fn the_press_that_ends_a_naming_is_no_second_click() {
    let Some(mut t) = TestApp::new() else { return };
    run(&mut t, 0, "echo one");
    t.rebind(&[("rename_tab", "cmd+i")]);
    let (x, y) = header_center(&mut t, "echo one");
    t.stop_clock();
    t.click(x, y);
    t.act(Action::RenameTab);
    t.type_text("n");
    t.click(x, y);
    assert_eq!(t.tab_names(), [Some("n".into())]);
    assert_eq!(t.input(), "", "the box is not filled");
}

/// While a name is typed the wheel does nothing, and the pointer's
/// moves are told to no program: not on the full screen, where the
/// wheel goes as arrow keys, nor to a program that asked for every
/// move and the wheel. Once the field closes, both are sent again.
/// Fails on a wheel or a move that reaches the program behind the
/// field.
#[test]
fn the_wheel_and_the_pointer_reach_no_program_behind_the_field() {
    let modes: [(&[u8], bool); 2] = [
        (b"\x1b[?1049h\x1b[?1007h", false),
        (b"\x1b[?1049h\x1b[?1003h\x1b[?1006h", true),
    ];
    for (mode, every_move) in modes {
        let Some(mut t) = TestApp::new() else { return };
        t.feed(0, RUNNING);
        t.feed(0, mode);
        let (x, y) = t.in_pane();
        for (naming, across) in [(true, 0.0), (false, 60.0)] {
            if naming {
                t.rename(Action::RenameTab);
            }
            let sent = t.written(0);
            t.move_to(x + across, y);
            let moved = t.written(0);
            t.app.on_mouse_wheel(MouseScrollDelta::LineDelta(0.0, 3.0));
            let told = (moved != sent, t.written(0) != moved);
            let wanted = (every_move && !naming, !naming);
            assert_eq!(told, wanted, "every move {every_move}, naming {naming}");
            t.key(NamedKey::Escape);
        }
    }
}

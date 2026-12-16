//! The menu bar: a pick runs its action, once.

use crate::keys::Action;

use super::test_app::{RUNNING, TestApp};

/// A pick in the menu bar reaches the app through its queue and does
/// what the action's key does.
#[test]
fn a_menu_pick_runs_its_action() {
    let Some(mut t) = TestApp::new() else { return };
    let (send, receive) = std::sync::mpsc::channel();
    t.app.menu.actions = Some(receive);
    send.send(Action::NewTab).unwrap();
    send.send(Action::NewTab).unwrap();
    let tabs = t.tabs();
    t.app.run_menu_picks();
    assert_eq!(t.tabs(), tabs + 2);
    // Nothing waiting: nothing happens.
    t.app.run_menu_picks();
    assert_eq!(t.tabs(), tabs + 2);
}

/// A menu item does what its key does, wherever the key would be
/// swallowed, declined or handed on. With a full-screen program
/// running, with the palette open, and at a plain prompt, a pick
/// leaves the app exactly where the key press leaves it.
#[test]
fn a_menu_pick_does_what_its_key_does() {
    type SetUp = fn(&mut TestApp);
    // (what was set up, what is compared)
    let picks = [
        Action::NewTab,
        Action::Paste,
        Action::Undo,
        // In a tab of one pane these decline, and the arrow goes on
        // to the prompt or the program.
        Action::FocusPaneLeft,
        Action::PrevBlock,
        Action::ScrollPageUp,
        Action::CommandPalette,
        Action::ShowShortcuts,
    ];
    let scenes: [(&str, SetUp); 3] = [
        ("at the prompt", |t| t.type_text("hello")),
        ("under a full-screen program", |t| {
            t.feed(0, RUNNING);
            t.feed(0, b"\x1b[?1049h");
        }),
        ("with the palette open", |t| t.act(Action::CommandPalette)),
    ];
    for (scene, set_up) in scenes {
        for action in picks {
            let state = |by_menu: bool| {
                let mut t = TestApp::new()?;
                set_up(&mut t);
                t.app.menu.last_key_action = None;
                if by_menu {
                    t.app.run_menu_action(action, std::time::Instant::now());
                } else {
                    t.act(action);
                }
                let pane = t.app.term.mux.focused_pane().unwrap();
                Some((
                    t.tabs(),
                    format!("{:?}", std::mem::discriminant(&t.app.overlays.popup)),
                    t.written(0),
                    pane.input.cursor(),
                    t.app.modifiers,
                ))
            };
            let (Some(by_key), Some(by_menu)) = (state(false), state(true)) else {
                return;
            };
            assert_eq!(by_menu, by_key, "{action:?} {scene}: menu pick against key");
        }
    }
}

/// An action with no key still runs from its menu item: an overlay
/// is put away first, and the prompt's own actions wait while a
/// program has the keyboard.
#[test]
fn a_menu_pick_of_an_unbound_action_still_runs() {
    let Some(mut t) = TestApp::new() else { return };
    let unbind: std::collections::HashMap<String, String> =
        [("new_tab".to_string(), String::new())].into();
    t.app.prefs.keymap = t.app.prefs.keymap.clone().with_overrides(&unbind);
    assert!(t.app.prefs.keymap.chord_for(Action::NewTab).is_none());
    let now = std::time::Instant::now;
    let tabs = t.tabs();
    t.app.run_menu_action(Action::NewTab, now());
    assert_eq!(t.tabs(), tabs + 1);

    t.act(Action::CommandPalette);
    t.app.menu.last_menu_action = None;
    t.app.run_menu_action(Action::NewTab, now());
    assert!(!t.overlay(), "the overlay was put away");
    assert_eq!(t.tabs(), tabs + 2);
}

/// A chord that is also a menu item's key runs its action once, even
/// if the system hands Flux both the key and the menu pick. Two
/// presses apart in time are two presses.
#[test]
fn a_chord_delivered_as_key_and_menu_pick_runs_once() {
    use std::time::{Duration, Instant};
    let Some(mut t) = TestApp::new() else { return };
    let tabs = t.tabs();

    // Key first, then the menu pick of the same press.
    t.act(Action::NewTab);
    let (_, pressed) = t.app.menu.last_key_action.expect("the key was noted");
    t.app
        .run_menu_action(Action::NewTab, pressed + Duration::from_millis(5));
    assert_eq!(t.tabs(), tabs + 1, "one press, one tab");
    // Another action at the same moment is its own press.
    t.app
        .run_menu_action(Action::SplitRight, pressed + Duration::from_millis(5));
    assert_eq!(
        t.app.term.mux.focused_tab().unwrap().visible_panes().len(),
        2
    );
    // The same item picked later is a second press.
    t.app
        .run_menu_action(Action::NewTab, pressed + Duration::from_millis(400));
    assert_eq!(t.tabs(), tabs + 2);

    // Menu pick first, then the key of the same press: stamped in
    // the future so the key, pressed now, is surely within reach.
    t.app.menu.last_menu_action = Some((Action::NewTab, Instant::now() + Duration::from_secs(5)));
    t.act(Action::NewTab);
    assert_eq!(t.tabs(), tabs + 2, "the key of a press the menu ran");
    // A pick long ago does not eat a key.
    let long_ago = Instant::now().checked_sub(Duration::from_secs(5)).unwrap();
    t.app.menu.last_menu_action = Some((Action::NewTab, long_ago));
    t.act(Action::NewTab);
    assert_eq!(t.tabs(), tabs + 3);
}

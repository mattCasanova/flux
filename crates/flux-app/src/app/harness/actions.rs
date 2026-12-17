//! Every action run straight through `run_action`, as the palette
//! and the menu run it: which ones decline, so that the key that ran
//! them goes on to the prompt or the program, and the arms no other
//! test runs through their action.

use std::sync::Arc;

use winit::keyboard::NamedKey;

use crate::keys::Action;

use super::test_app::{PROMPT, RUNNING, TestApp, finished};

/// At a fresh prompt (one pane in one group, nothing selected, no
/// command run) these have nothing to act on and say so. Every other
/// action takes the key.
const DECLINED: [Action; 10] = [
    Action::FocusPaneLeft,
    Action::FocusPaneRight,
    Action::FocusPaneUp,
    Action::FocusPaneDown,
    Action::CopyBlockOutput,
    Action::Copy,
    Action::NextGroup,
    Action::PrevGroup,
    Action::MoveTabNextGroup,
    Action::MoveTabPrevGroup,
];

#[test]
fn at_a_fresh_prompt_only_what_has_nothing_to_act_on_declines() {
    for action in Action::ALL {
        let Some(mut t) = TestApp::new() else { return };
        // `open_config` hands the file to the desktop: this one
        // takes it and opens nothing.
        t.app.desktop.open_file = Arc::new(|_| Ok(()));
        assert_eq!(
            t.app.run_action(*action),
            !DECLINED.contains(action),
            "{action:?}"
        );
    }
}

/// The focused pane's terminal.
fn terminal(t: &TestApp) -> &flux_terminal::state::TerminalState {
    t.app.term.terminal().unwrap()
}

/// After two commands, Copy block output puts what the last one
/// printed on the clipboard. Next block steps down from the older
/// block to the newer, and Copy puts the block picked out there.
#[test]
fn the_copy_actions_take_the_last_output_and_the_picked_block() {
    let Some(mut t) = TestApp::new() else { return };
    for name in ["one", "two"] {
        t.type_text(&format!("echo {name}"));
        t.key(NamedKey::Enter);
        t.feed(0, RUNNING);
        t.feed(0, format!("\r\n{name} said\r\n").as_bytes());
        t.feed(0, &finished(0));
        t.feed(0, PROMPT);
    }
    let last_output = terminal(&t).last_block_output().unwrap();
    assert!(last_output.contains("two said"), "{last_output:?}");
    assert!(t.app.run_action(Action::CopyBlockOutput));
    assert_eq!(t.copied(), std::slice::from_ref(&last_output));

    assert!(t.app.run_action(Action::PrevBlock));
    assert!(t.app.run_action(Action::PrevBlock));
    let older = terminal(&t).selected_block_text().unwrap();
    assert!(older.contains("one said"), "{older:?}");
    assert!(t.app.run_action(Action::NextBlock));
    let newer = terminal(&t).selected_block_text().unwrap();
    assert!(newer.contains("two said"), "{newer:?}");

    assert!(t.app.run_action(Action::PrevBlock));
    assert!(t.app.run_action(Action::Copy));
    assert_eq!(t.copied(), [last_output, older]);
}

/// With one pane over another, Focus pane above and below move
/// between them.
#[test]
fn focus_above_and_below_move_between_stacked_panes() {
    let Some(mut t) = TestApp::new() else { return };
    let focus = |t: &TestApp| t.app.term.mux.focused_tab().unwrap().focus;
    t.act(Action::SplitDown);
    assert_eq!(focus(&t), 1, "the new pane, below");
    assert!(t.app.run_action(Action::FocusPaneUp));
    assert_eq!(focus(&t), 0);
    assert!(t.app.run_action(Action::FocusPaneDown));
    assert_eq!(focus(&t), 1);
}

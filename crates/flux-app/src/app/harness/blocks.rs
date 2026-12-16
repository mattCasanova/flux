//! Block selection: the block keys, and the arrows while a block is
//! selected.

use winit::keyboard::{Key, ModifiersState, NamedKey};

use crate::keys::Action;

use super::shared::fill_scrollback;
use super::test_app::{PROMPT, RUNNING, TestApp, finished};

#[test]
fn block_keys_select_blocks_and_escape_clears_the_selection() {
    let Some(mut t) = TestApp::new() else { return };
    fill_scrollback(&mut t, 0);
    assert!(!t.app.term.terminal().unwrap().has_block_selection());
    t.act(Action::PrevBlock);
    assert!(t.app.term.terminal().unwrap().has_block_selection());
    t.key(NamedKey::Escape);
    assert!(!t.app.term.terminal().unwrap().has_block_selection());
}

/// With a block selected, plain Up and Down move from block to
/// block and leave the command history alone. Down from the newest
/// block, or typing, gives the arrows back to the input box.
#[test]
fn arrows_move_the_block_selection_while_a_block_is_selected() {
    let Some(mut t) = TestApp::new() else { return };
    for name in ["one", "two", "three"] {
        t.type_text(&format!("echo {name}"));
        t.key(NamedKey::Enter);
        t.feed(0, RUNNING);
        t.feed(0, format!("{name}\r\n").as_bytes());
        t.feed(0, &finished(0));
        t.feed(0, PROMPT);
    }

    the_arrows_walk_the_blocks_and_leave_the_history_alone(&mut t);
    down_from_the_newest_block_gives_the_arrows_back(&mut t);
    typing_lets_go_of_the_block(&mut t);
    with_text_in_the_box_the_arrows_are_the_boxs(&mut t);
    running_a_command_lets_go_of_the_block(&mut t);
}

/// The text of the block picked out, if one is.
fn selected_block(t: &TestApp) -> Option<String> {
    t.app.term.terminal().unwrap().selected_block_text()
}

/// Whether a block is picked out and holds `word`.
fn selected_block_has(t: &TestApp, word: &str) -> bool {
    selected_block(t).is_some_and(|text| text.contains(word))
}

/// With a block picked out and the box empty, Up and Down move from
/// block to block, stop at the oldest, and recall nothing.
fn the_arrows_walk_the_blocks_and_leave_the_history_alone(t: &mut TestApp) {
    t.act(Action::PrevBlock);
    assert!(selected_block_has(t, "three"), "{:?}", selected_block(t));
    t.key(NamedKey::ArrowUp);
    assert!(selected_block_has(t, "two"), "{:?}", selected_block(t));
    assert_eq!(t.input(), "", "the history was not walked");
    t.key(NamedKey::ArrowUp);
    t.key(NamedKey::ArrowUp);
    assert!(selected_block_has(t, "one"), "stops at the oldest");
    t.key(NamedKey::ArrowDown);
    t.key(NamedKey::ArrowDown);
    assert!(selected_block_has(t, "three"));
}

/// Down from the newest: back to the input box.
fn down_from_the_newest_block_gives_the_arrows_back(t: &mut TestApp) {
    t.key(NamedKey::ArrowDown);
    assert_eq!(selected_block(t), None);
    assert_eq!(t.input(), "");
    t.key(NamedKey::ArrowUp);
    assert_eq!(t.input(), "echo three", "the arrows are history's again");
    t.key(NamedKey::Escape);
}

/// Typing lets go of the block too.
fn typing_lets_go_of_the_block(t: &mut TestApp) {
    t.act(Action::PrevBlock);
    t.type_text("l");
    assert_eq!(selected_block(t), None);
    t.key(NamedKey::ArrowUp);
    assert_eq!(t.input(), "echo three");
    t.chord(ModifiersState::CONTROL, Key::Character("c".into()));
}

/// With text in the box the arrows are the box's, block picked out
/// or not: here they move between the lines of a draft.
fn with_text_in_the_box_the_arrows_are_the_boxs(t: &mut TestApp) {
    t.type_text("a");
    t.chord(ModifiersState::SHIFT, Key::Named(NamedKey::Enter));
    t.type_text("b");
    t.act(Action::PrevBlock);
    assert!(selected_block_has(t, "three"));
    t.key(NamedKey::ArrowUp);
    assert!(selected_block_has(t, "three"), "the block did not move");
    assert_eq!(t.app.term.input_ref().unwrap().cursor_line(), 0);
    t.chord(ModifiersState::CONTROL, Key::Character("c".into()));
}

/// Running a command lets go of the block: Up is then history.
fn running_a_command_lets_go_of_the_block(t: &mut TestApp) {
    t.act(Action::PrevBlock);
    assert!(selected_block(t).is_some());
    t.key(NamedKey::Enter);
    assert_eq!(selected_block(t), None);
    t.key(NamedKey::ArrowUp);
    assert_eq!(t.input(), "echo three");
}

//! "Re-run block" by each way in (the menu, the palette, a
//! double-click on a header) and where it does nothing (the find bar
//! open, a program running); and what the box does at a prompt
//! that lets a waiting line go: a key it sends the shell, an empty
//! Enter, a comment. Each test names the wrong build it fails on.

use log::Level;
use winit::keyboard::{Key, ModifiersState, NamedKey};

use crate::keys::Action;

use super::rerun::{run, shell_runs, submit};
use super::test_app::{PROMPT, RUNNING, TestApp, finished};

/// The Edit menu's row and the palette's run it as the key does.
/// Wrong build: an action the menu or palette does not reach.
#[test]
fn the_menu_and_the_palette_put_the_line_back() {
    let Some(mut t) = TestApp::new() else { return };
    run(&mut t, 0, "echo one");
    t.app.run_menu_action(Action::RerunBlock, t.app.now());
    assert_eq!(t.input(), "echo one");

    t.chord(ModifiersState::CONTROL, Key::Character("c".into()));
    assert_eq!(t.input(), "");
    t.act(Action::CommandPalette);
    t.type_text("re-run block");
    t.key(NamedKey::Enter);
    assert!(!t.overlay());
    assert_eq!(t.input(), "echo one");
}

/// With the find bar open the key and the menu row do nothing, as
/// Undo does there. Wrong build: an action that runs over the find
/// bar.
#[test]
fn with_the_find_bar_open_nothing_is_put_back() {
    let Some(mut t) = TestApp::new() else { return };
    run(&mut t, 0, "echo one");
    t.type_text("draft");
    t.act(Action::Find);
    t.act(Action::RerunBlock);
    t.app.run_menu_action(Action::RerunBlock, t.app.now());
    t.key(NamedKey::Escape);
    assert_eq!(t.input(), "draft");
}

/// While a command runs the box is not there to fill: the action
/// says so in the log and does nothing, and takes the key all the
/// same (on Linux a key let go would reach the program as Ctrl+R).
/// Wrong build: filling the hidden box.
#[test]
fn while_a_command_runs_nothing_is_put_back() {
    let Some(mut t) = TestApp::new() else { return };
    run(&mut t, 0, "echo one");
    submit(&mut t, "sleep 9");
    t.feed(0, b"sleep 9\r\n");
    t.feed(0, RUNNING);
    let (took, log) = flux_testlog::logged(|| t.app.run_action(Action::RerunBlock));
    assert!(took);
    assert_eq!(t.input(), "");
    let warned = flux_testlog::at(&log, Level::Warn);
    assert_eq!(warned.len(), 1, "{log:?}");
}

/// The rows of the focused pane's view, as text.
fn rows(t: &mut TestApp) -> Vec<String> {
    let grid = t.app.term.pane_mut().unwrap().terminal.grid_snapshot();
    (0..grid.rows)
        .map(|row| {
            (0..grid.cols)
                .map(|col| grid.get(row, col).character)
                .collect()
        })
        .collect()
}

/// A double-click on a block's header puts back what the action
/// would for that block: its line, or a notice why not with the
/// draft left as it was. On an output row, and while a command
/// runs, it selects a word, as before. Wrong builds: the echo ("echo a echo b"); the echo of a
/// block that kept no line; filling the box a running command hides
/// (asking only whether a full-screen program is up).
#[test]
fn a_double_click_on_a_header_takes_the_actions_road() {
    let Some(mut t) = TestApp::new() else { return };
    t.feed(0, b"\x1b[?2004h");
    run(&mut t, 0, "echo a\necho b");
    shell_runs(&mut t, 0, "make");
    let view = rows(&mut t);
    let find = |start: &str| view.iter().position(|row| row.starts_with(start)).unwrap();
    let (first, make, output) = (find("$ echo a"), find("$ make"), find("done"));

    let (x, y) = t.cell_center(first, 2);
    t.click(x, y);
    t.click(x, y);
    assert_eq!(t.input(), "echo a\necho b");

    t.chord(ModifiersState::CONTROL, Key::Character("c".into()));
    t.type_text("draft");
    let (x, y) = t.cell_center(make, 2);
    t.click(x, y);
    t.click(x, y);
    assert_eq!(
        (t.input(), t.notice_text()),
        ("draft".into(), "Flux kept no line for that command".into())
    );

    let (x, y) = t.cell_center(output, 2);
    t.click(x, y);
    t.click(x, y);
    assert_eq!(t.input(), "draft");
    let terminal = t.app.term.terminal().unwrap();
    assert_eq!(terminal.selection_text().as_deref(), Some("done"));

    t.chord(ModifiersState::CONTROL, Key::Character("c".into()));
    submit(&mut t, "sleep 9");
    t.feed(0, b"sleep 9\r\n");
    t.feed(0, RUNNING);
    let (x, y) = t.cell_center(first, 2);
    t.click(x, y);
    t.click(x, y);
    assert_eq!(t.input(), "");
}

/// A key the box sends the shell at a prompt lets a line waiting
/// for its start go: after Ctrl+C the next command keeps its own
/// line, and a start that comes after Ctrl+O (bash runs a command
/// for it) keeps none, not a line the shell dropped before. Wrong
/// builds: no forgetting (the next block keeps nothing); forgetting
/// at Ctrl+C alone (the Ctrl+O block keeps "!nosuch").
#[test]
fn a_key_the_box_sends_lets_a_waiting_line_go() {
    let Some(mut t) = TestApp::new() else { return };
    submit(&mut t, "echo one");
    t.chord(ModifiersState::CONTROL, Key::Character("c".into()));
    t.feed(0, b"^C\r\n");
    t.feed(0, PROMPT);
    run(&mut t, 0, "echo two");
    t.act(Action::RerunBlock);
    assert_eq!(t.input(), "echo two");
    t.chord(ModifiersState::CONTROL, Key::Character("c".into()));
    t.feed(0, PROMPT);

    submit(&mut t, "!nosuch");
    t.feed(0, b"!nosuch\r\nbash: !nosuch: event not found\r\n");
    t.feed(0, PROMPT);
    t.chord(ModifiersState::CONTROL, Key::Character("o".into()));
    t.feed(0, RUNNING);
    t.feed(0, &finished(0));
    t.feed(0, PROMPT);
    t.act(Action::RerunBlock);
    assert_eq!(
        (t.input(), t.notice_text()),
        (String::new(), "Flux kept no line for that command".into())
    );
}

/// After a line the shell dropped (bash's `!nosuch` draws its prompt
/// again, with no start and no end), a start that follows an empty
/// Enter, a Ctrl+J or a comment from the box keeps no line, and
/// never "!nosuch". Wrong builds: an empty Enter that lets nothing
/// go; a Ctrl+J that lets nothing go; a comment that leaves the line
/// waiting.
#[test]
fn a_start_after_a_dropped_line_keeps_none() {
    type Road = fn(&mut TestApp);
    let roads: [(&str, Road); 3] = [
        ("an empty Enter", |t| t.key(NamedKey::Enter)),
        ("Ctrl+J", |t| {
            t.chord(ModifiersState::CONTROL, Key::Character("j".into()));
        }),
        ("a comment", |t| submit(t, "# note")),
    ];
    for (road, take) in roads {
        let Some(mut t) = TestApp::new() else { return };
        submit(&mut t, "!nosuch");
        t.feed(0, b"!nosuch\r\nbash: !nosuch: event not found\r\n");
        t.feed(0, PROMPT);
        take(&mut t);
        t.feed(0, RUNNING);
        t.feed(0, &finished(0));
        t.feed(0, PROMPT);
        t.act(Action::RerunBlock);
        assert_eq!(
            (t.input(), t.notice_text()),
            (String::new(), "Flux kept no line for that command".into()),
            "{road}"
        );
    }
}

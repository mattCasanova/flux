//! Clearing the pane (Cmd+K): at the prompt the scrollback and the
//! blocks go and the input box keeps what is typed, its undo too;
//! while a program has the keys nothing is cleared; nothing is ever
//! sent to the shell for it.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use accesskit::ActivationHandler;
use flux_types::TerminalGrid;
use winit::keyboard::NamedKey;

use crate::keys::Action;

use super::shared::fill_scrollback;
use super::test_app::{PROMPT, RUNNING, TestApp, finished};

/// The shell ran `command`, which printed `said`, and is at its next
/// prompt: the shell's own bytes alone, nothing typed.
fn shell_ran(t: &mut TestApp, command: &str, said: &str) {
    let (echo, out) = (format!("{command}\r\n"), format!("{said}\r\n"));
    for bytes in [
        echo.as_bytes(),
        RUNNING,
        out.as_bytes(),
        &finished(0),
        PROMPT,
    ] {
        t.feed(0, bytes);
    }
}

/// The focused pane's view as it is painted now.
fn view(t: &mut TestApp) -> TerminalGrid {
    t.app.term.pane_mut().unwrap().terminal.grid_snapshot()
}

/// Every character of the view, row after row.
fn view_text(t: &mut TestApp) -> String {
    view(t).cells.iter().map(|cell| cell.character).collect()
}

/// Every text the box's undo goes back through, newest first. Redo
/// then brings the box back as it was.
fn undo_trail(t: &mut TestApp) -> Vec<String> {
    let editor = t.app.term.input_mut().unwrap();
    let mut trail = Vec::new();
    while editor.undo() {
        trail.push(editor.buffer().to_string());
    }
    while editor.redo() {}
    trail
}

#[test]
fn the_chord_at_the_prompt_clears_the_pane_and_keeps_the_box() {
    let Some(mut t) = TestApp::new() else { return };
    fill_scrollback(&mut t, 0);
    shell_ran(&mut t, "echo old", "old said");
    t.type_text("git sta");
    t.key(NamedKey::Backspace);
    let typed = (t.input(), t.cursor(), undo_trail(&mut t));
    // Undo first puts back the letter rubbed out.
    assert_eq!(
        (&*typed.0, &*typed.2[0]),
        ("git st", "git sta"),
        "{typed:?}"
    );
    assert!(view_text(&mut t).contains("old said"));

    t.act(Action::ClearPane);

    assert_eq!((t.input(), t.cursor(), undo_trail(&mut t)), typed);
    assert_eq!(t.written(0), "", "nothing reached the shell");
    let terminal = t.app.term.terminal().unwrap();
    assert_eq!(terminal.last_block_output(), None);
    assert_eq!(view(&mut t).history_size, 0);
    let shown = view_text(&mut t);
    assert!(shown.chars().all(|c| c == ' '), "{shown:?}");
}

/// With a program in front (`start` brought it), neither the chord
/// nor the action run as the palette runs it clears anything, or
/// sends anything for it; once `end` has had the program go, the
/// blocks are all there, and `end`'s own block with them.
fn not_cleared_under(start: &[u8], end: &[u8], end_said: &str) {
    let Some(mut t) = TestApp::new() else { return };
    fill_scrollback(&mut t, 0);
    shell_ran(&mut t, "echo old", "old said");
    t.feed(0, start);
    assert!(t.app.term.pty_owns_keyboard());
    t.act(Action::ClearPane);
    // Where the chord goes is checked on the Mac alone: a Cmd chord is
    // never a program's, but on Linux the chord is Ctrl+Shift+K, which
    // goes to the program as every key bound to act at the prompt
    // alone does there. The action itself is checked on every
    // platform, below.
    if cfg!(target_os = "macos") {
        assert_eq!(t.written(0), "", "the chord reached the program");
    }
    let before = t.written(0);
    assert!(t.app.run_action(Action::ClearPane), "taken, not handed on");
    assert_eq!(t.written(0), before, "the action sent something");
    t.feed(0, end);
    assert!(view(&mut t).history_size > 0, "the scrollback was cleared");
    assert!(
        view_text(&mut t).contains("old said"),
        "a block was cleared"
    );
    let terminal = t.app.term.terminal().unwrap();
    assert_eq!(terminal.last_block_output().as_deref(), Some(end_said));
}

#[test]
fn under_a_full_screen_program_nothing_is_cleared() {
    let program = b"\x1b[?1049hthe program's own screen";
    not_cleared_under(program, b"\x1b[?1049l", "old said");
}

#[test]
fn while_a_command_runs_nothing_is_cleared() {
    let working = [&b"sleep 9\r\n"[..], RUNNING, b"working\r\n"].concat();
    let ended = [&finished(0)[..], PROMPT].concat();
    not_cleared_under(&working, &ended, "working");
}

/// The shell has printed and marked no prompt (its integration is not
/// up yet): the box is shown, but there is no prompt to keep. Neither
/// the chord nor the action clears anything or sends the shell
/// anything, on any platform: at the box the chord is Flux's own.
#[test]
fn with_no_prompt_marked_nothing_is_cleared() {
    let Some(mut t) = TestApp::bare() else { return };
    t.app.new_tab();
    let banner: Vec<String> = (0..60).map(|i| format!("banner {i}")).collect();
    t.feed(0, format!("{}\r\n$ ", banner.join("\r\n")).as_bytes());
    t.type_text("ls");
    assert!(!t.app.term.pty_owns_keyboard(), "the box is shown");
    let seen = |t: &mut TestApp| (view_text(t), view(t).history_size, t.input());
    let before = seen(&mut t);
    assert!(before.0.contains("banner 59") && before.1 > 0, "{before:?}");

    t.act(Action::ClearPane);
    assert!(t.app.run_action(Action::ClearPane), "taken, not handed on");

    assert_eq!(t.written(0), "", "something reached the shell");
    assert_eq!(seen(&mut t), before);
}

/// A pane whose shell Flux has no integration for, but which marks
/// its prompts itself (nushell does), has no input box: what an
/// accessibility client reads there is the screen. Cleared from the
/// palette, the screen changes with no output to say so, and is read
/// again.
#[test]
fn the_screen_is_read_again_where_it_is_what_a_client_reads() {
    let Some(mut t) = TestApp::bare() else { return };
    t.plain_shells.store(true, Ordering::SeqCst);
    t.app.new_tab();
    t.feed(0, PROMPT);
    shell_ran(&mut t, "echo old", "old said");
    assert!(t.app.term.pty_owns_keyboard());
    let mut client = t.app.access.activation(Arc::new(|| {})).unwrap();
    assert!(client.request_initial_tree().is_some());
    let turn = |t: &mut TestApp| {
        let now = t.app.now();
        t.app.run_timers(now);
        t.app.access.value().unwrap()
    };
    assert!(turn(&mut t).contains("old said"));
    assert!(t.app.run_action(Action::ClearPane));
    let read = turn(&mut t);
    assert!(!read.contains("old said"), "{read:?}");
}

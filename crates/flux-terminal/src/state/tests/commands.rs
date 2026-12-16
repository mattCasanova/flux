//! The commands the shell marks: which finished, with what code, and
//! what the last one was.

use super::*;

#[test]
fn finished_commands_are_counted_from_the_markers_in_order() {
    let mut state = TerminalState::new(80, 24, 100, ResolvedTheme::default());
    assert!(state.take_finished_commands().is_empty());

    // Three commands in ONE batch: fail, succeed, and one still
    // running at the end. Sampling `is_executing` before and after
    // would see "not executing → executing" and miss both ends.
    let mut batch = Vec::new();
    for code in [2, 0] {
        batch.extend_from_slice(A);
        batch.extend_from_slice(B);
        batch.extend_from_slice(C);
        batch.extend_from_slice(b"out\r\n");
        batch.extend_from_slice(&d(code));
    }
    batch.extend_from_slice(A);
    batch.extend_from_slice(B);
    batch.extend_from_slice(C);
    state.process_bytes(&batch);
    assert_eq!(state.take_finished_commands(), [Some(2), Some(0)]);
    assert!(state.take_finished_commands().is_empty(), "handed out once");
    assert!(state.is_executing());

    state.process_bytes(&d(130));
    assert_eq!(state.take_finished_commands(), [Some(130)]);
}

/// Two integrations loaded at once (Flux's and iTerm2's) send
/// every marker twice: still one command, with the first D's code.
#[test]
fn doubled_markers_count_one_finished_command() {
    let mut state = TerminalState::new(80, 24, 100, ResolvedTheme::default());
    for marker in [A, A, B, B, C, C] {
        state.process_bytes(marker);
    }
    state.process_bytes(&d(3));
    state.process_bytes(&d(0));
    assert_eq!(state.take_finished_commands(), [Some(3)]);
}

/// A reset or a screen clear in the middle of a command does not
/// lose its end.
#[test]
fn a_reset_mid_command_keeps_its_end_countable() {
    let mut state = TerminalState::new(80, 24, 100, ResolvedTheme::default());
    state.process_bytes(A);
    state.process_bytes(B);
    state.process_bytes(C);
    state.process_bytes(b"\x1b[2J\x1bc");
    state.process_bytes(&d(1));
    assert_eq!(state.take_finished_commands(), [Some(1)]);
}

/// An empty prompt redrawn sends D with no C: not a command.
#[test]
fn a_command_end_without_a_start_is_not_a_finished_command() {
    let mut state = TerminalState::new(80, 24, 100, ResolvedTheme::default());
    state.process_bytes(A);
    state.process_bytes(B);
    state.process_bytes(&d(0));
    state.process_bytes(A);
    state.process_bytes(&d(1));
    assert!(state.take_finished_commands().is_empty());
}

/// A full-screen program ending still counts: the markers are
/// tracked on any screen.
#[test]
fn a_command_that_ends_on_the_alt_screen_is_counted() {
    let mut state = TerminalState::new(80, 24, 100, ResolvedTheme::default());
    state.process_bytes(A);
    state.process_bytes(B);
    state.process_bytes(C);
    state.process_bytes(b"\x1b[?1049h");
    state.process_bytes(&d(0));
    assert_eq!(state.take_finished_commands(), [Some(0)]);
}

#[test]
fn executing_phase_gates_on_osc_133() {
    let mut state = TerminalState::new(80, 24, 100, ResolvedTheme::default());
    assert!(!state.is_executing(), "no integration yet");
    state.process_bytes(b"\x1b]133;A\x07");
    assert!(!state.is_executing(), "at prompt");
    state.process_bytes(b"\x1b]133;C\x07");
    assert!(state.is_executing(), "command running");
    state.process_bytes(b"\x1b]133;D;0\x07");
    assert!(!state.is_executing(), "command finished");
}

/// The last command is kept as it starts: its text as echoed, then
/// its exit code and time when it ends. It is the newest command,
/// not the first.
#[test]
fn the_last_command_is_kept_with_how_it_went() {
    let mut state = at_prompt(80, 1000);
    assert!(state.last_command().is_none());
    state.process_bytes(b"cargo build\r\n");
    state.process_bytes(C);
    let running = state.last_command().unwrap().clone();
    assert_eq!(running.text, "cargo build");
    assert_eq!(running.finished, None);

    // A second start mark is the same command.
    state.process_bytes(C);
    assert_eq!(state.last_command().unwrap().started, running.started);

    state.process_bytes(b"error\r\n\x1b]133;D;101\x1b\\");
    let (code, _) = state.last_command().unwrap().finished.unwrap();
    assert_eq!(code, Some(101));

    state.process_bytes(A);
    state.process_bytes(b"$ ");
    state.process_bytes(B);
    state.process_bytes(b"ls -la\r\n");
    state.process_bytes(C);
    assert_eq!(state.last_command().unwrap().text, "ls -la");
    // A new prompt with no end mark: the command is over all the same.
    state.process_bytes(A);
    assert!(state.last_command().unwrap().finished.is_some());
}

/// A command that wraps is read as typed; one continued on a second
/// line is joined with a single space; wide characters are not
/// doubled.
#[test]
fn a_long_or_many_line_command_is_read_as_typed() {
    let mut state = at_prompt(20, 1000);
    state.process_bytes(b"echo aaaaaaaaaaaaaaaaaaaaaaaaa\r\n");
    state.process_bytes(C);
    assert_eq!(
        state.last_command().unwrap().text,
        "echo aaaaaaaaaaaaaaaaaaaaaaaaa"
    );
    state.process_bytes(b"\x1b]133;D;0\x1b\\");

    let mut state = at_prompt(80, 1000);
    state.process_bytes("echo 日本 \\\r\n> b\r\n".as_bytes());
    state.process_bytes(C);
    assert_eq!(state.last_command().unwrap().text, "echo 日本 \\ > b");
}

/// Output written over an idle prompt can push the prompt's rows out
/// of the scrollback, or clear them, before the next command starts.
/// Reading the command then must not panic, and must not take the
/// output for the command.
#[test]
fn a_prompt_buried_or_cleared_before_its_command_is_survived() {
    let mut state = at_prompt(80, 100);
    for i in 0..3000 {
        state.process_bytes(format!("background line {i}\r\n").as_bytes());
    }
    state.process_bytes(b"ls\r\n");
    state.process_bytes(C);
    let text = &state.last_command().unwrap().text;
    assert!(text.chars().count() <= 400, "{} chars", text.len());

    let mut state = at_prompt(80, 100);
    for i in 0..60 {
        state.process_bytes(format!("background line {i}\r\n").as_bytes());
    }
    state.process_bytes(b"\x1b[3J");
    state.process_bytes(b"ls\r\n");
    state.process_bytes(C);
    assert!(state.last_command().unwrap().text.chars().count() <= 400);

    // Still on screen, but a long way down: only the first rows of
    // the echo are the command.
    let mut state = at_prompt(80, 10_000);
    for i in 0..500 {
        state.process_bytes(format!("background line {i}\r\n").as_bytes());
    }
    state.process_bytes(C);
    assert!(state.last_command().unwrap().text.chars().count() <= 400);
}

/// A command started while a full-screen program has the screen is
/// still a new command, with no text to show.
#[test]
fn a_command_begun_on_the_alt_screen_is_a_new_command() {
    let mut state = at_prompt(80, 1000);
    state.process_bytes(b"first\r\n");
    state.process_bytes(C);
    state.process_bytes(b"\x1b]133;D;0\x1b\\");
    state.process_bytes(b"\x1b[?1049h");
    state.process_bytes(C);
    let last = state.last_command().unwrap();
    assert_eq!(last.finished, None);
    assert_eq!(last.text, "");
}

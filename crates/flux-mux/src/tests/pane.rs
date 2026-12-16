//! One pane: telling working from waiting, and what reaches the
//! shell on send, paste, submit and resize.

use std::time::Instant;

use super::support::{RUN, done, recording_pane, sent};
use crate::{Activity, ECHO_WINDOW, NAME_SETTLE, QUIET_AFTER, activity};

#[test]
fn activity_needs_all_three_to_call_a_program_waiting() {
    use std::time::Duration;
    let long = Some(QUIET_AFTER + Duration::from_millis(1));
    let short = Some(QUIET_AFTER.checked_sub(Duration::from_millis(1)).unwrap());
    // At a prompt nothing else matters.
    assert_eq!(activity(false, true, long), Activity::AtPrompt);
    // An agent or editor that has gone quiet: waiting.
    assert_eq!(activity(true, true, long), Activity::Waiting);
    assert_eq!(activity(true, true, Some(QUIET_AFTER)), Activity::Waiting);
    assert_eq!(activity(true, true, None), Activity::Waiting);
    // Still talking: working.
    assert_eq!(activity(true, true, short), Activity::Working);
    // A build that prints nothing for a minute is not waiting on
    // you — it never asked for keys.
    assert_eq!(activity(true, false, long), Activity::Working);
    assert_eq!(activity(true, false, None), Activity::Working);
}

#[test]
fn the_sidebar_wakes_for_the_name_then_for_quiet_and_only_while_running() {
    use std::time::Duration;
    let (mut pane, _) = recording_pane(false);
    let now = Instant::now();
    pane.note_output(now);
    assert_eq!(pane.next_sidebar_change(now), None, "at a prompt");

    pane.terminal.process_bytes(RUN, now);
    assert_eq!(pane.next_sidebar_change(now), Some(now + NAME_SETTLE));
    let named = now + NAME_SETTLE + Duration::from_millis(1);
    assert_eq!(pane.next_sidebar_change(named), Some(now + QUIET_AFTER));
    let later = now + QUIET_AFTER + Duration::from_millis(1);
    assert_eq!(pane.next_sidebar_change(later), None, "already quiet");

    // The fake PTY is not in raw mode, so this pane is working.
    assert_eq!(pane.activity(later), Activity::Working);
    pane.terminal.process_bytes(&done(0), later);
    assert_eq!(pane.activity(later), Activity::AtPrompt);

    let (mut fresh, _) = recording_pane(false);
    fresh.terminal.process_bytes(RUN, now);
    assert_eq!(fresh.next_sidebar_change(now), None, "never wrote");
}

/// The everyday case: sit at a prompt, type `sleep 100`, Enter.
/// The shell's "command started" marker comes back as the answer
/// to Enter — not activity, but it must still schedule the look-up
/// that names the program.
#[test]
fn a_silent_command_started_with_enter_still_gets_its_name_looked_up() {
    use std::time::Duration;
    let (mut pane, _) = recording_pane(false);
    let prompt = Instant::now();
    pane.note_output(prompt);

    // Ten seconds at the prompt, then Enter and the shell's answer.
    let enter = prompt + Duration::from_secs(10);
    pane.last_input = Some(enter);
    pane.terminal.process_bytes(RUN, enter);
    let answer = enter + Duration::from_millis(20);
    pane.note_output(answer);

    assert_eq!(pane.last_output, Some(prompt), "the answer is not activity");
    assert_eq!(
        pane.next_sidebar_change(answer),
        Some(answer + NAME_SETTLE),
        "but the name look-up is scheduled"
    );
    let after = answer + NAME_SETTLE + Duration::from_millis(1);
    assert_eq!(pane.next_sidebar_change(after), None);
}

/// Typing into vim or an idle agent must not make it look busy:
/// the echo of your own keys is not the program working.
#[test]
fn output_right_after_input_is_not_activity_for_a_quiet_program() {
    use std::time::Duration;
    let (mut pane, written) = recording_pane(false);
    let start = Instant::now();
    pane.note_output(start);
    assert_eq!(pane.last_output, Some(start));

    // The program has been quiet a while; a key is typed.
    let typed = start + QUIET_AFTER + Duration::from_secs(1);
    pane.last_input = Some(typed);
    pane.note_output(typed + Duration::from_millis(5));
    assert_eq!(pane.last_output, Some(start), "the echo is ignored");
    assert_eq!(pane.last_byte, Some(typed + Duration::from_millis(5)));
    // Output that keeps coming after the window is real work.
    let working = typed + ECHO_WINDOW + Duration::from_millis(1);
    pane.note_output(working);
    assert_eq!(pane.last_output, Some(working));

    // `send` stamps input; the terminal's own replies do not.
    pane.last_input = None;
    assert!(pane.reply(b"\x1b[?1;2c"));
    assert_eq!(pane.last_input, None);
    assert!(pane.send(b"x", working));
    assert_eq!(pane.last_input, Some(working));
    assert_eq!(sent(&written), "\x1b[?1;2cx");

    // A resize provokes a repaint: also an answer.
    pane.last_input = None;
    let resized = working + Duration::from_secs(1);
    pane.resize_grid(90, 30, resized);
    assert_eq!(pane.last_input, Some(resized), "resize stamps input");
}

/// Typing ahead at a program that is streaming must not hide its
/// work: only a program that was quiet can be "just answering".
#[test]
fn typing_at_a_working_program_does_not_hide_its_work() {
    use std::time::Duration;
    let (mut pane, _) = recording_pane(false);
    let start = Instant::now();
    pane.note_output(start);
    // Keys every 100ms while output streams every 100ms.
    let mut now = start;
    for _ in 0..40 {
        now += Duration::from_millis(100);
        pane.last_input = Some(now);
        pane.note_output(now + Duration::from_millis(10));
    }
    assert_eq!(pane.last_output, Some(now + Duration::from_millis(10)));
}

#[test]
fn submit_sends_a_single_line_raw_and_accepts_it() {
    let (mut pane, written) = recording_pane(false);
    pane.terminal.process_bytes(b"\x1b[?2004h", Instant::now());
    assert!(pane.submit("ls -la", Instant::now()));
    assert_eq!(sent(&written), "ls -la\r");
}

#[test]
fn submit_wraps_multi_line_input_only_when_the_shell_asked() {
    let (mut pane, written) = recording_pane(false);
    assert!(pane.submit("for x in 1 2\ndo echo $x\ndone", Instant::now()));
    assert_eq!(sent(&written), "for x in 1 2\ndo echo $x\ndone\r");

    let (mut pane, written) = recording_pane(false);
    pane.terminal.process_bytes(b"\x1b[?2004h", Instant::now());
    assert!(pane.submit("a\nb", Instant::now()));
    assert_eq!(sent(&written), "\x1b[200~a\nb\x1b[201~\r");
}

#[test]
fn paste_wraps_by_the_terminal_mode() {
    let (mut pane, written) = recording_pane(false);
    assert!(pane.paste("one line", Instant::now()));
    assert_eq!(sent(&written), "one line");

    let (mut pane, written) = recording_pane(false);
    pane.terminal.process_bytes(b"\x1b[?2004h", Instant::now());
    assert!(pane.paste("one line", Instant::now()));
    assert_eq!(sent(&written), "\x1b[200~one line\x1b[201~");
}

#[test]
fn a_dead_pty_reports_failure_instead_of_panicking() {
    let (mut pane, written) = recording_pane(true);
    assert!(!pane.send(b"x", Instant::now()));
    assert!(!pane.paste("x", Instant::now()));
    assert!(!pane.submit("x", Instant::now()));
    pane.resize_grid(100, 30, Instant::now());
    assert_eq!(pane.terminal.cols(), 100, "grid still resizes");
    assert!(written.lock().unwrap().is_empty());
}

/// The windows end on the dot: output exactly `ECHO_WINDOW` after a
/// key is no longer its echo, and a moment that has come is not one
/// still ahead.
#[test]
fn the_echo_window_and_the_sidebars_next_change_end_on_the_dot() {
    let (mut pane, _) = recording_pane(false);
    let start = Instant::now();
    pane.terminal.process_bytes(RUN, start);
    pane.note_output(start);
    let ahead = [
        pane.next_sidebar_change(start + NAME_SETTLE),
        pane.next_sidebar_change(start + QUIET_AFTER),
    ];
    assert_eq!(ahead, [Some(start + QUIET_AFTER), None]);

    let typed = start + QUIET_AFTER;
    pane.last_input = Some(typed);
    pane.note_output(typed + ECHO_WINDOW);
    assert_eq!(pane.last_output, Some(typed + ECHO_WINDOW));
}

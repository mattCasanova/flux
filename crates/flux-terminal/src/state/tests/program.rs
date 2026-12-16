//! What the program says and asks: its status reports, the shell's
//! names, and the keyboard modes it sets.

use super::*;

/// The status sequences a real Claude Code turn sent on 2026-12-15
/// (v2.1.x, captured from a pty with the question answered), in
/// order, through the whole terminal: the question is answered once,
/// each report is the pane's status, and a new prompt forgets them.
#[test]
fn a_real_agents_status_reports_are_followed() {
    let mut state = at_prompt(80, 1000);
    state.feed(b"claude\r\n");
    state.feed(C);
    the_status_question_is_answered_once_in_its_place(&mut state);
    each_report_becomes_the_status(&mut state);
    a_blocked_report_carries_its_kind_and_words(&mut state);
    a_report_cut_in_two_is_one_and_a_new_prompt_forgets_all(&mut state);
}

/// What the program here last said it is doing.
fn said(state: &TerminalState) -> Option<crate::status::State> {
    state.program_status().map(|said| said.state)
}

fn the_status_question_is_answered_once_in_its_place(state: &mut TerminalState) {
    use crate::status::ANSWER;
    assert!(state.drain_events().is_empty());
    state.feed(b"\x1b[>0q\x1b[?u\x1b]7501;?\x07\x1b[c");
    // Answered once, and before the answer to "what terminal are
    // you" that was asked after it: a program may take the other
    // order for a no.
    let written: Vec<String> = state
        .drain_events()
        .into_iter()
        .filter_map(|event| match event {
            TermEvent::PtyWrite(text) => Some(text),
            _ => None,
        })
        .collect();
    assert_eq!(written.iter().filter(|text| *text == ANSWER).count(), 1);
    assert_eq!(written.last().map(|text| text.ends_with('c')), Some(true));
    // (The keyboard question asked first is answered first.)
    assert_eq!(written.first().map(String::as_str), Some("\x1b[?0u"));
    assert_eq!(
        written.iter().position(|text| text == ANSWER),
        Some(written.len() - 2),
        "just ahead of the last answer"
    );
    assert_eq!(state.program_status(), None);
    assert!(!state.take_program_status_changed());
}

fn each_report_becomes_the_status(state: &mut TerminalState) {
    use crate::status::State;
    state.feed(b"\x1b]7501;state=idle:app=claude-code\x07");
    assert_eq!(said(state), Some(State::Idle));
    assert!(state.take_program_status_changed());
    assert!(!state.take_program_status_changed());
    state.feed(b"\x1b]7501;state=working:app=claude-code\x07");
    assert_eq!(said(state), Some(State::Working));
    state.feed(b"\x1b]0;Greeting reply\x07");
    state.feed(b"\x1b]7501;state=done:app=claude-code\x07");
    assert_eq!(said(state), Some(State::Done));
    assert_eq!(
        state.program_status().unwrap().app.as_deref(),
        Some("claude-code")
    );
}

/// What Grok's CLI sent at startup the same day: stopped on its
/// "Trust this folder?" question.
fn a_blocked_report_carries_its_kind_and_words(state: &mut TerminalState) {
    use crate::status::State;
    state
        .feed(b"\x1b]7501;state=blocked:kind=permission:app=grok:msg=VHJ1c3QgdGhpcyBmb2xkZXI/\x07");
    let grok = state.program_status().unwrap();
    assert_eq!(grok.state, State::Blocked);
    assert_eq!(grok.kind, Some(crate::status::Kind::Permission));
    assert_eq!(grok.msg.as_deref(), Some("Trust this folder?"));
}

fn a_report_cut_in_two_is_one_and_a_new_prompt_forgets_all(state: &mut TerminalState) {
    // A report cut in two by a read is still one report.
    state.feed(b"\x1b]7501;state=wor");
    state.feed(b"king\x1b\\");
    assert_eq!(said(state), Some(crate::status::State::Working));

    state.feed(b"\x1b]133;D;0\x1b\\");
    state.feed(A);
    assert_eq!(said(state), None, "the shell is back: nothing stands");
    assert!(state.take_program_status_changed());
}

fn answers(state: &TerminalState) -> usize {
    state
        .drain_events()
        .into_iter()
        .filter(|event| matches!(event, TermEvent::PtyWrite(text) if text == crate::status::ANSWER))
        .count()
}

/// The status question is answered for a running command, not at an
/// idle prompt (the answer would land on the command line), and a
/// flood of questions in one read gets one answer. A shell that
/// marks nothing is always answered.
#[test]
fn the_status_question_is_answered_only_where_it_is_safe() {
    let mut state = at_prompt(80, 1000);
    state.feed(b"\x1b]7501;?\x07");
    assert_eq!(answers(&state), 0, "at the prompt");
    state.feed(b"cat x\r\n");
    state.feed(C);
    state.feed(&b"\x1b]7501;?\x07".repeat(500));
    assert_eq!(answers(&state), 1, "one for a flood");
    state.feed(b"\x1b]7501;?\x07");
    assert_eq!(answers(&state), 1, "and again when asked again");

    let mut plain = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    plain.feed(b"\x1b]7501;?\x07");
    assert_eq!(answers(&plain), 1, "no shell marks: answered");
}

/// What a program said stands only for its own command: a report
/// made at the prompt is gone when a command starts, one made by a
/// command is gone when it ends, and a reset forgets all.
#[test]
fn a_programs_word_stands_only_for_its_own_command() {
    let said = |state: &TerminalState| state.program_status().map(|said| said.state);
    let mut state = at_prompt(80, 1000);
    state.feed(b"\x1b]7501;state=blocked\x07");
    assert!(said(&state).is_some());
    state.feed(b"vim\r\n");
    state.feed(C);
    assert_eq!(said(&state), None, "said at the prompt, not by vim");

    state.feed(b"\x1b]7501;state=working\x07");
    state.feed(b"\x1b]133;D;0\x1b\\");
    assert_eq!(said(&state), None, "its command has ended");

    state.feed(b"\x1b]7501;state=working\x07");
    state.feed(b"\x1b[!p");
    assert!(said(&state).is_some(), "a soft reset keeps it");
    state.feed(b"\x1bc");
    assert_eq!(said(&state), None, "a full reset does not");

    state.feed(b"\x1b]7501;state=working\x07");
    state.forget_program_status();
    assert_eq!(said(&state), None);
    assert!(state.take_program_status_changed());
}

/// The shell's integration tells Flux what it can run; each report
/// replaces the last, and a shell that says nothing is known as such.
#[test]
fn the_shells_names_are_kept_as_last_reported() {
    let mut state = at_prompt(80, 1000);
    assert!(state.shell_names().is_none());
    state.feed(b"\x1b]7770;names;git gs  ls\x1b\\");
    let names = state.shell_names().unwrap();
    assert_eq!(names.len(), 3);
    assert!(names.contains("gs") && names.contains("ls"));
    state.feed(b"\x1b]7770;names;git\x07");
    assert_eq!(state.shell_names().unwrap().len(), 1);
    // Not Flux's message: nothing changes.
    state.feed(b"\x1b]7770;other;x y\x07\x1b]7770;names\x07");
    assert_eq!(state.shell_names().unwrap().len(), 1);
    assert!(state.take_shell_names_changed());
    assert!(!state.take_shell_names_changed());
    // An empty list is not a shell's word: every command would look
    // missing.
    state.feed(b"\x1b]7770;names;\x07\x1b]7770;names;   \x07");
    assert_eq!(state.shell_names().unwrap().len(), 1);
    assert!(!state.take_shell_names_changed());
    // An over-long name is passed over.
    let long = format!("\x1b]7770;names;ok {}\x07", "x".repeat(200));
    state.feed(long.as_bytes());
    assert_eq!(state.shell_names().unwrap().len(), 1);
    assert!(state.shell_names().unwrap().contains("ok"));
}

/// A program may ask for the newer keyboard protocol; the terminal
/// keeps its stack of modes short, and takes the modes off when the
/// command ends — a program that died without tidying up must not
/// leave Ctrl+C arriving as a sequence that interrupts nothing.
#[test]
fn the_keyboard_mode_is_bounded_and_ends_with_its_command() {
    let mut state = at_prompt(80, 1000);
    state.feed(b"claude\r\n");
    state.feed(C);
    assert!(!state.keyboard_asked().tell_apart);
    state.feed(b"\x1b[>5u");
    assert!(state.keyboard_asked().tell_apart);
    state.feed(b"\x1b[<u");
    assert!(!state.keyboard_asked().tell_apart, "popped by the program");

    // Thousands of pushes (a hostile file, `cat` to the screen) are
    // survived, and one pop per push kept still unwinds them.
    state.feed(&b"\x1b[>1u".repeat(5000));
    assert!(state.keyboard_asked().tell_apart);
    state.feed(&b"\x1b[<u".repeat(40));
    assert!(
        !state.keyboard_asked().tell_apart,
        "the stack was kept short"
    );

    // Left on by a program that is gone: off at the command's end.
    state.feed(b"\x1b[>1u");
    state.feed(b"\x1b]133;D;137\x1b\\");
    assert!(!state.keyboard_asked().tell_apart);
    // And at a new prompt, when the next command's end is not said.
    state.feed(C);
    state.feed(b"\x1b[>1u");
    state.feed(A);
    assert!(!state.keyboard_asked().tell_apart, "and at a new prompt");

    // A full-screen program's mode is its screen's own: the main
    // screen's is untouched by it.
    state.feed(b"\x1b[?1049h\x1b[>1u");
    assert!(state.keyboard_asked().tell_apart);
    state.feed(b"\x1b[?1049l");
    assert!(!state.keyboard_asked().tell_apart);
    state.feed(b"\x1b[>1u\x1bc");
    assert!(!state.keyboard_asked().tell_apart, "a reset clears it");
}

/// The terminal's events go to a queue the same struct reads, so a
/// closed queue is a bug: each event lost to one is logged as an
/// error, by kind and without its text.
#[test]
fn an_event_lost_to_a_closed_queue_is_logged_as_an_error() {
    use flux_testlog::{at, logged};
    let mut state = at_prompt(80, 1000);
    state.feed(C);
    // Close the queue: the terminal now sends to a receiver that is gone.
    state.event_rx = mpsc::channel().1;

    let ((), log) = logged(|| state.feed(b"\x1b]2;secret title\x07"));
    assert_eq!(
        at(&log, log::Level::Error),
        ["the terminal's own event queue is closed; a title is lost"]
    );

    let ((), log) = logged(|| state.feed(b"\x1b]7501;?\x1b\\"));
    assert_eq!(
        at(&log, log::Level::Error),
        ["the terminal's own event queue is closed; the program's status question goes unanswered"]
    );
}

/// What a program asks for that Flux does not do is named in the
/// log at debug, and nothing is passed on for it.
#[test]
fn a_request_flux_does_not_serve_is_named_in_the_log() {
    use flux_testlog::{at, logged};
    let mut state = at_prompt(80, 1000);
    // OSC 52: put "hi" on the clipboard.
    let ((), log) = logged(|| state.feed(b"\x1b]52;c;aGk=\x07"));
    assert_eq!(
        at(&log, log::Level::Debug),
        ["ignored: a program asking to write the clipboard"]
    );
    assert!(state.drain_events().is_empty(), "nothing is passed on");

    // A title is still passed on, and is not logged.
    let ((), log) = logged(|| state.feed(b"\x1b]2;a title\x07"));
    assert!(at(&log, log::Level::Debug).is_empty(), "{log:?}");
    assert!(matches!(
        state.drain_events().as_slice(),
        [TermEvent::Title(title)] if title == "a title"
    ));
}

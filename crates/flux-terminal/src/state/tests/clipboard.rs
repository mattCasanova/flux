//! A program's requests of the clipboard (OSC 52), from the bytes it
//! prints to the events the pane is handed.

use log::Level;

use super::*;
use crate::clipboard::ClipboardAsk;
use flux_testlog::{at, logged};

/// What the terminal passes on of the clipboard, oldest first.
fn asks(state: &TerminalState) -> Vec<ClipboardAsk> {
    state
        .drain_events()
        .into_iter()
        .filter_map(|event| match event {
            TermEvent::Clipboard(ask) => Some(ask),
            TermEvent::PtyWrite(_) | TermEvent::Bell | TermEvent::Title(_) => None,
        })
        .collect()
}

/// Each request in the output is passed on once, in the order it
/// came, ended by a bell or by `ESC \`, whole or cut between two
/// reads; and nothing is written back to the program.
#[test]
fn each_request_in_the_output_is_passed_on_in_order() {
    let mut state = at_prompt(80, 1000);
    state.feed(b"one\x1b]52;c;Rmx1eA==\x07two\x1b]52;p;?\x1b\\\x1b]52;c;aG");
    assert_eq!(
        asks(&state),
        [ClipboardAsk::Write("Flux".into()), ClipboardAsk::Read]
    );
    state.feed(b"k=\x07\x1b]52;c;!\x07");
    let events = state.drain_events();
    assert_eq!(events.len(), 2, "{events:?}");
    assert!(
        matches!(
            events.as_slice(),
            [
                TermEvent::Clipboard(ClipboardAsk::Write(text)),
                TermEvent::Clipboard(ClipboardAsk::Unreadable(_))
            ] if text == "hi"
        ),
        "{events:?}"
    );
    assert_eq!(state.row_text(0), "$ onetwo", "none of it is shown");
}

/// The terminal library sees the same bytes, and is set to leave
/// them alone: a request is read once, by Flux, and passed on once.
#[test]
fn the_library_leaves_a_request_to_flux() {
    let mut state = at_prompt(80, 1000);
    let ((), log) = logged(|| state.feed(b"\x1b]52;c;aGk=\x07\x1b]52;c;?\x07"));
    assert_eq!(
        at(&log, Level::Debug),
        ["Denied osc52 store", "Denied osc52 load"]
    );
    assert_eq!(
        asks(&state),
        [ClipboardAsk::Write("hi".into()), ClipboardAsk::Read]
    );
}

/// A request lost to a closed queue is an error in the log, named
/// without its text.
#[test]
fn a_request_lost_to_a_closed_queue_is_logged_without_its_text() {
    let mut state = at_prompt(80, 1000);
    state.event_rx = mpsc::channel().1;
    let ((), log) = logged(|| state.feed(b"\x1b]52;c;c2VjcmV0\x07"));
    assert_eq!(
        at(&log, Level::Error),
        ["the terminal's own event queue is closed; a program's request of the clipboard is lost"]
    );
    assert!(
        log.iter().all(|(_, line)| !line.contains("secret")),
        "{log:?}"
    );
}

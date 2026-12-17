//! The header pinned to the top of the view: for which row at the
//! top it is there, and what it says.

use flux_types::StickyHeader;
use log::Level;

use super::*;
use flux_testlog::{at, logged};

/// An OSC 133 mark: `A`, `B`, `C` or `D;code`.
fn mark(what: &str) -> Vec<u8> {
    format!("\x1b]133;{what}\x1b\\").into_bytes()
}

/// Write a prompt, the command typed at it, and `lines` rows of
/// output (`{name}0`, `{name}1`, ..), leaving the command running.
fn run(state: &mut TerminalState, prompt: &str, command: &str, name: &str, lines: usize) {
    state.feed(&mark("A"));
    state.feed(prompt.as_bytes());
    state.feed(&mark("B"));
    state.feed(format!("{command}\r\n").as_bytes());
    state.feed(&mark("C"));
    for i in 0..lines {
        state.feed(format!("{name}{i}\r\n").as_bytes());
    }
}

fn pinned(command: &str, failed: bool, running: bool) -> StickyHeader {
    StickyHeader {
        command: command.to_string(),
        failed,
        running,
        dots: false,
        heading: None,
        lift: 0,
    }
}

/// Two blocks of a header and six rows each, on a screen of six
/// rows: fifteen rows in all, nine of them history. A block's
/// command is pinned while the top row is one of its output rows:
/// not on its own header, and not on the next block's.
#[test]
fn a_command_is_pinned_while_the_top_row_is_in_its_output() {
    let mut state = TerminalState::new(20, 6, 100, ResolvedTheme::default());
    run(&mut state, "$ ", "one", "o", 6);
    state.feed(&mark("D;0"));
    run(&mut state, "$ ", "two", "p", 6);
    state.feed(&mark("D;2"));
    // (scrolled by, what is pinned)
    let cases = [
        (9, None),
        (8, Some(pinned("one", false, false))),
        (3, Some(pinned("one", false, false))),
        (2, None),
        (1, Some(pinned("two", true, false))),
        (0, Some(pinned("two", true, false))),
    ];
    for (scrolled, wanted) in cases {
        assert_eq!(state.sticky_header(scrolled), wanted, "{scrolled}");
    }
}

/// A header of three rows (a prompt of two, and a command that wraps
/// onto a third): nothing is pinned until all three are off the top,
/// and the command is read whole, without the prompt.
#[test]
fn a_header_of_many_rows_is_pinned_once_all_of_it_is_off_the_top() {
    let mut state = TerminalState::new(10, 4, 100, ResolvedTheme::default());
    run(&mut state, "top\r\n$ ", "abcdefghijkl", "q", 6);
    let seen: Vec<Option<StickyHeader>> = [6, 5, 4, 3, 0]
        .into_iter()
        .map(|scrolled| state.sticky_header(scrolled))
        .collect();
    let whole = Some(pinned("abcdefghijkl", false, true));
    assert_eq!(seen, [None, None, None, whole.clone(), whole]);
}

/// A prompt that lines typed at it have pushed off the top is still
/// the prompt: no command has run, and nothing is pinned. Nor is a
/// command of no text.
#[test]
fn a_prompt_and_a_command_of_no_text_are_not_pinned() {
    let mut at_prompt = TerminalState::new(20, 4, 100, ResolvedTheme::default());
    at_prompt.feed(&mark("A"));
    at_prompt.feed(b"$ ");
    at_prompt.feed(&mark("B"));
    for i in 0..10 {
        at_prompt.feed(format!("t{i}\r\n").as_bytes());
    }
    let mut no_text = TerminalState::new(20, 4, 100, ResolvedTheme::default());
    run(&mut no_text, "$ ", "", "q", 10);
    let seen = [
        at_prompt.sticky_header(0),
        at_prompt.sticky_header(5),
        no_text.sticky_header(0),
    ];
    assert_eq!(seen, [None, None, None]);
}

/// A scrollback of four lines under a screen of six. With eight rows
/// of output the header is the oldest line kept, and is read; with
/// nine it is gone, and nothing is pinned (and nothing is amiss).
#[test]
fn a_header_the_scrollback_has_dropped_is_not_pinned() {
    let mut seen = Vec::new();
    for lines in [8, 9] {
        let mut state = TerminalState::new(10, 6, 4, ResolvedTheme::default());
        run(&mut state, "$ ", "cmd", "q", lines);
        let (header, log) = logged(|| state.sticky_header(0));
        seen.push((header, at(&log, Level::Error).len()));
    }
    assert_eq!(seen, [(Some(pinned("cmd", false, true)), 0), (None, 0)]);
}

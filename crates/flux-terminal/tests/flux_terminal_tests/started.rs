use flux_terminal::Terminal;

use crate::helpers::{SIZE, setup};
use crate::marks::{marked, ours};
use crate::strips::{feed, prompt};

fn starts(line: &str) -> String {
    ours("C", &format!("line={line};"))
}

fn started(terminal: &mut Terminal) -> Vec<String> {
    let started = terminal.latest().started;
    let text = |line: &[u8]| String::from_utf8_lossy(line).into_owned();
    started.iter().map(|line| text(line.as_bytes())).collect()
}

#[test]
fn each_command_started_is_given_once_those_that_ended_between_two_takes_among_them() {
    let mut terminal = marked();
    let quick = [&prompt(), "\r\n", &starts("one%0Atwo"), &ours("D;0", "")].concat();
    let runs = [&prompt(), "\r\n", &starts("three")].concat();
    feed(&mut terminal, &[&*quick, &quick, &runs].concat());
    assert!(terminal.has_new_facts());
    assert_eq!(started(&mut terminal), ["one\ntwo", "one\ntwo", "three"]);
    assert!(!terminal.has_new_facts());
    feed(&mut terminal, "it goes on\r\n");
    assert_eq!(started(&mut terminal), [""; 0]);
}

// Its cut waits until the main screen is back, and this does not.
#[test]
fn one_started_with_the_alternate_screen_in_front_is_given_at_once() {
    let mut terminal = marked();
    feed(&mut terminal, &["\x1b[?1049h", &starts("ls")].concat());
    assert_eq!(started(&mut terminal), ["ls"]);
    feed(&mut terminal, "\x1b[?1049l");
    assert_eq!(started(&mut terminal), [""; 0]);
}

#[test]
fn one_whose_line_is_not_said_or_is_broken_is_none_and_so_is_any_with_no_nonce() {
    let mut terminal = marked();
    for no_line in [
        ours("C", ""),
        ours("C", "line-too-long;"),
        starts("%"),
        starts("ls").replace("line", "lne"),
    ] {
        feed(&mut terminal, &[&prompt(), &*no_line].concat());
        assert_eq!(started(&mut terminal), [""; 0], "{no_line:?}");
    }
    let mut plain = Terminal::new(SIZE, setup());
    feed(&mut plain, &starts("ls"));
    assert_eq!(started(&mut plain), [""; 0]);
}

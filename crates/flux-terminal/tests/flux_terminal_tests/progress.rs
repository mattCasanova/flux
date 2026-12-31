// How far a program says its work has got (OSC 9;4, and a status report's
// percent), and its line of what it is doing.

use flux_paneframe::{Facts, Progress, Stands};
use flux_terminal::Terminal;

use crate::helpers::{SIZE, setup};
use crate::marks::{marked, ours};
use crate::strips::{feed, prompt, start};

const GOING: Stands = Stands::Going;
const FAILED: Stands = Stands::Failed;
const PAUSED: Stands = Stands::Paused;

const fn at(stands: Stands, done: u8) -> Progress {
    Progress {
        stands,
        done: Some(done),
    }
}

const fn with_no_percent(stands: Stands) -> Progress {
    Progress { stands, done: None }
}

fn after(terminal: &mut Terminal, bytes: &str) -> Facts {
    let answers = terminal.feed(bytes.as_bytes());
    assert_eq!(answers, b"", "{bytes:?} is answered nothing");
    terminal.latest().facts
}

// ConEmu's report, ended by ST.
fn told(terminal: &mut Terminal, body: &str) -> Option<Progress> {
    after(terminal, &format!("\x1b]9;4;{body}\x1b\\")).progress
}

fn status(terminal: &mut Terminal, body: &str) -> Facts {
    after(terminal, &format!("\x1b]7501;{body}\x1b\\"))
}

// A terminal whose shell sends marks, with a command that runs.
fn running() -> Terminal {
    let mut terminal = marked();
    let _facts = after(&mut terminal, &[prompt(), start()].concat());
    terminal
}

fn ends() -> String {
    [ours("D;0", ""), prompt()].concat()
}

#[test]
fn how_far_the_command_that_runs_says_it_has_got_is_among_the_facts() {
    let mut terminal = running();
    assert_eq!(
        terminal.latest().facts.progress,
        None,
        "it has said nothing"
    );
    for (body, progress) in [
        ("1;40", Some(at(GOING, 40))),
        ("1;0", Some(at(GOING, 0))),
        ("1;100", Some(at(GOING, 100))),
        ("1", Some(at(GOING, 0))),
        ("1;", Some(at(GOING, 0))),
        ("3", Some(with_no_percent(GOING))),
        ("3;55", Some(with_no_percent(GOING))),
        ("2;70", Some(at(FAILED, 70))),
        ("4;25", Some(at(PAUSED, 25))),
        ("0", None),
        ("2", Some(with_no_percent(FAILED))),
        ("0;50", None),
        ("4", Some(with_no_percent(PAUSED))),
    ] {
        assert_eq!(told(&mut terminal, body), progress, "{body:?}");
    }
    let by_a_bell = after(&mut terminal, "\x1b]9;4;1;7\x07").progress;
    assert_eq!(by_a_bell, Some(at(GOING, 7)));
}

#[test]
fn more_than_all_of_it_is_all_of_it_however_long_the_number() {
    let mut terminal = running();
    for body in ["1;101", "1;255", "1;256", "1;99999999999999999999999"] {
        assert_eq!(told(&mut terminal, body), Some(at(GOING, 100)), "{body:?}");
    }
}

// ConEmu has the percent as one a program may leave out there.
#[test]
fn one_that_fails_or_pauses_and_says_no_percent_keeps_the_one_it_had() {
    let mut terminal = running();
    let _going = told(&mut terminal, "1;40");
    assert_eq!(told(&mut terminal, "4"), Some(at(PAUSED, 40)));
    assert_eq!(told(&mut terminal, "2"), Some(at(FAILED, 40)));
    assert_eq!(told(&mut terminal, "2;90"), Some(at(FAILED, 90)));
    assert_eq!(told(&mut terminal, "3"), Some(with_no_percent(GOING)));
    assert_eq!(told(&mut terminal, "2"), Some(with_no_percent(FAILED)));
}

#[test]
fn what_is_not_as_a_report_must_be_changes_nothing() {
    let mut terminal = running();
    let stands = Some(at(GOING, 40));
    assert_eq!(told(&mut terminal, "1;40"), stands);
    for nothing in [
        "5", "9;1", "1;4o", "1;-4", "1;+4", "1; 4", " 1;4", "1;4;", "1;4;5", "", "one", "01;4",
        "1;4.5", "\u{661}",
    ] {
        assert_eq!(told(&mut terminal, nothing), stands, "{nothing:?}");
    }
    // The others of ConEmu's commands, and what is a notice's words.
    for other in [
        "9;1;500", "9;9;/tmp", "9;12", "9;4", "9;40;1", "94;1;50", "9;done",
    ] {
        let facts = after(&mut terminal, &format!("\x1b]{other}\x1b\\"));
        assert_eq!(facts.progress, stands, "{other:?}");
    }
}

// No program says that it has gone: one that dies with its work half
// done leaves no bar behind.
#[test]
fn what_was_said_under_one_command_is_not_said_of_the_next_nor_at_a_prompt() {
    let mut terminal = running();
    assert_eq!(told(&mut terminal, "1;40"), Some(at(GOING, 40)));
    assert_eq!(after(&mut terminal, &ends()).progress, None, "at a prompt");
    assert_eq!(told(&mut terminal, "1;50"), None, "said by no command");
    let next = after(&mut terminal, &start()).progress;
    assert_eq!(next, None, "the next has said nothing");
    assert_eq!(told(&mut terminal, "4"), Some(with_no_percent(PAUSED)));
    assert_eq!(told(&mut terminal, "1;60"), Some(at(GOING, 60)));
}

#[test]
fn a_shell_that_sends_no_marks_has_no_command_to_say_how_far_it_has_got() {
    let mut terminal = Terminal::new(SIZE, setup());
    assert_eq!(told(&mut terminal, "1;40"), None);
    assert_eq!(
        status(&mut terminal, "state=working:progress=40").progress,
        None
    );
}

#[test]
fn a_report_that_comes_a_byte_at_a_time_is_read_as_one_that_comes_whole() {
    let mut terminal = running();
    for byte in "\x1b]9;4;1;40\x1b\\\x1b]7501;state=working:msg=aGVsbG8\x07".bytes() {
        assert_eq!(terminal.feed(&[byte]), b"");
    }
    let facts = terminal.latest().facts;
    assert_eq!(facts.progress, Some(at(GOING, 40)));
    assert_eq!(said(&facts).as_deref(), Some("hello"));
}

#[test]
fn a_report_is_new_facts_as_a_pane_nobody_sees_is_woken_for() {
    let mut terminal = running();
    assert!(!terminal.has_new_facts());
    feed(&mut terminal, "\x1b]9;4;1;40\x07");
    assert!(terminal.has_new_facts());
    assert_eq!(terminal.latest().facts.progress, Some(at(GOING, 40)));
    feed(&mut terminal, "\x1b]9;4;1;40\x07");
    assert!(!terminal.has_new_facts(), "said again, it is no news");
    feed(&mut terminal, "\x1b]9;4;1;41\x07");
    assert!(terminal.has_new_facts());
}

// The Program Status Protocol has a percent of its own, which the old
// Flux drew.
#[test]
fn a_program_at_work_that_says_in_its_status_how_far_it_has_got_is_taken_at_that() {
    let mut terminal = running();
    let working = status(&mut terminal, "state=working:progress=40");
    assert_eq!(working.progress, Some(at(GOING, 40)));
    for (not_at_work, body) in [
        ("blocked", "state=blocked:progress=40"),
        ("done", "state=done:progress=100"),
        ("no percent", "state=working"),
        ("over a hundred", "state=working:progress=101"),
        ("no number", "state=working:progress=+40"),
        ("no number", "state=working:progress=4o"),
        ("cleared", "state=working:progress=40:state=clear"),
    ] {
        let facts = status(&mut terminal, body);
        assert_eq!(facts.progress, None, "{not_at_work}");
    }
}

#[test]
fn a_progress_report_stands_over_the_percent_of_a_status_report() {
    let mut terminal = running();
    let _status = status(&mut terminal, "state=working:progress=40");
    assert_eq!(told(&mut terminal, "2;10"), Some(at(FAILED, 10)));
    let again = status(&mut terminal, "state=working:progress=50");
    assert_eq!(again.progress, Some(at(FAILED, 10)));
    assert_eq!(
        told(&mut terminal, "0"),
        Some(at(GOING, 50)),
        "the status's own"
    );
}

fn said(facts: &Facts) -> Option<String> {
    let doing = facts.doing.as_ref()?;
    Some(String::from_utf8_lossy(doing.as_bytes()).into_owned())
}

// `cnVubmluZyB0ZXN0cw` is "running tests".
#[test]
fn the_line_of_what_a_program_is_doing_is_said_while_it_works_or_waits() {
    let mut terminal = running();
    assert_eq!(said(&terminal.latest().facts), None);
    for (state, line) in [
        ("working", Some("running tests")),
        ("blocked", Some("running tests")),
        ("done", None),
        ("error", None),
        ("idle", None),
    ] {
        let body = format!("state={state}:msg=cnVubmluZyB0ZXN0cw==");
        let facts = status(&mut terminal, &body);
        assert_eq!(said(&facts).as_deref(), line, "{state}");
    }
    let no_line = status(&mut terminal, "state=working");
    assert_eq!(said(&no_line), None, "a report is in the place of the last");
    let ended = [
        status(&mut terminal, "state=working:msg=aGVsbG8"),
        after(&mut terminal, &ends()),
    ];
    assert_eq!(
        ended.map(|facts| said(&facts)),
        [Some("hello".to_owned()), None]
    );
}

// `4oCuYeKAi2I` is a right-to-left override, "a", a zero-width space and
// "b"; `IA` is a space; `YQpi` is "a", a line feed, "b"; `YRtbMzFt` is "a"
// and the start of a color; `/w` is no text.
#[test]
fn a_line_is_shown_without_what_hides_text_and_one_that_is_no_plain_line_voids_its_report() {
    let mut terminal = running();
    let disarmed = status(&mut terminal, "state=working:msg=4oCuYeKAi2I");
    assert_eq!(said(&disarmed).as_deref(), Some("ab"));
    let empty = status(&mut terminal, "state=working:msg=IA");
    assert_eq!(
        said(&empty),
        None,
        "a line of nothing that shows is no line"
    );
    let _line = status(&mut terminal, "state=working:msg=aGVsbG8");
    let too_long = "QUFB".repeat(700);
    for void in ["YQpi", "YRtbMzFt", "/w", "a", "not base64", &too_long] {
        let facts = status(&mut terminal, &format!("state=blocked:msg={void}"));
        assert_eq!(said(&facts).as_deref(), Some("hello"), "{void:?}");
        assert_eq!(
            facts.says,
            Some(flux_paneframe::ProgramSays::Working),
            "{void:?}"
        );
    }
}

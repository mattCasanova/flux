// What a program says it is doing (OSC 7501), and the bells it rings.

use flux_paneframe::{Facts, ProgramSays};
use flux_terminal::Terminal;

use crate::helpers::{SIZE, setup};
use crate::marks::{marked, ours};
use crate::strips::{feed, prompt, start};

const ANSWER: &[u8] =
    b"\x1b]7501;?:states=idle,working,done,blocked,error:kinds=permission,question,auth\x1b\\";

fn report(body: &str) -> String {
    format!("\x1b]7501;{body}\x1b\\")
}

fn after(terminal: &mut Terminal, bytes: &str) -> Facts {
    let answers = terminal.feed(bytes.as_bytes());
    assert_eq!(answers, b"", "a report is answered nothing");
    terminal.latest().facts
}

fn says(terminal: &mut Terminal, body: &str) -> Option<ProgramSays> {
    after(terminal, &report(body)).says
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
fn a_program_that_asks_whether_its_status_is_listened_to_is_answered_in_fixed_words() {
    for (question, ended) in [("\x1b]7501;?\x1b\\", "ST"), ("\x1b]7501; ? \x07", "a bell")] {
        let mut terminal = Terminal::new(SIZE, setup());
        assert_eq!(terminal.feed(question.as_bytes()), ANSWER, "{ended}");
        assert_eq!(terminal.latest().facts.says, None);
    }
}

#[test]
fn what_the_command_that_runs_said_last_is_among_the_facts() {
    let mut terminal = running();
    assert_eq!(terminal.latest().facts.says, None, "it has said nothing");
    for (word, said) in [
        ("working", ProgramSays::Working),
        ("blocked", ProgramSays::Blocked),
        ("done", ProgramSays::Done),
        ("error", ProgramSays::Error),
        ("idle", ProgramSays::Idle),
    ] {
        let body = format!("state={word}:kind=permission:app=claude-code:progress=40");
        assert_eq!(says(&mut terminal, &body), Some(said), "{word}");
    }
    assert_eq!(says(&mut terminal, "state=clear"), None);
}

#[test]
fn the_last_state_of_a_report_wins_and_what_is_not_a_report_changes_nothing() {
    let mut terminal = running();
    let working = Some(ProgramSays::Working);
    assert_eq!(says(&mut terminal, "state=blocked:state=working"), working);
    for nothing in [
        "state=resting",
        "msg=aGVsbG8",
        "state",
        "",
        "state=blocked:id=a//b",
        "state=blocked:id=not an id",
        "averyverylongkeyindeed=1:state=blocked",
        &format!("state=blocked:msg={}", "a".repeat(4096)),
    ] {
        assert_eq!(says(&mut terminal, nothing), working, "{nothing:?}");
    }
}

// An agent's helpers report under its id. The most pressing of them all
// is what the pane says, and a clear takes a record and those under it.
#[test]
fn the_most_pressing_of_the_records_is_said_and_a_clear_takes_one_and_those_under_it() {
    let mut terminal = running();
    let _own = says(&mut terminal, "state=idle");
    let _helper = says(&mut terminal, "state=working:id=agent");
    let blocked = says(&mut terminal, "state=blocked:id=agent/helper");
    assert_eq!(blocked, Some(ProgramSays::Blocked));
    let other = says(&mut terminal, "state=done:id=agents");
    assert_eq!(other, Some(ProgramSays::Blocked));
    let cleared = says(&mut terminal, "state=clear:id=agent");
    assert_eq!(cleared, Some(ProgramSays::Done), "its own and the other's");
    assert_eq!(says(&mut terminal, "state=clear"), None);
}

// No program says that it has gone. What one said stands for the command
// it ran under, and no longer.
#[test]
fn what_was_said_under_one_command_is_not_said_of_the_next_nor_at_a_prompt() {
    let mut terminal = running();
    assert_eq!(
        says(&mut terminal, "state=blocked"),
        Some(ProgramSays::Blocked)
    );
    assert_eq!(after(&mut terminal, &ends()).says, None, "at a prompt");
    assert_eq!(
        says(&mut terminal, "state=working"),
        None,
        "said by no command"
    );
    assert_eq!(
        after(&mut terminal, &start()).says,
        None,
        "the next has said nothing"
    );
    assert_eq!(says(&mut terminal, "state=done"), Some(ProgramSays::Done));
}

#[test]
fn a_shell_that_sends_no_marks_has_no_command_to_say_anything() {
    let mut terminal = Terminal::new(SIZE, setup());
    assert_eq!(says(&mut terminal, "state=blocked"), None);
}

#[test]
fn the_bells_a_program_rings_are_counted_among_the_facts_marks_or_none() {
    for mut terminal in [Terminal::new(SIZE, setup()), marked()] {
        assert_eq!(terminal.latest().facts.rang, 0);
        assert!(!terminal.has_new_facts());
        feed(&mut terminal, "ding\x07");
        assert!(terminal.has_new_facts(), "a pane nobody sees is woken");
        assert_eq!(terminal.latest().facts.rang, 1);
        feed(&mut terminal, "\x07\x1b]2;a title\x07\x07");
        assert_eq!(terminal.latest().facts.rang, 3, "an OSC's end rings none");
    }
}

#[test]
fn a_report_is_new_facts_as_a_pane_nobody_sees_is_woken_for() {
    let mut terminal = running();
    assert!(!terminal.has_new_facts());
    feed(&mut terminal, &report("state=blocked"));
    assert!(terminal.has_new_facts());
    assert_eq!(terminal.latest().facts.says, Some(ProgramSays::Blocked));
    feed(&mut terminal, &report("state=blocked"));
    assert!(!terminal.has_new_facts(), "said again, it is no news");
}

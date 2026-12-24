// A program's title is among the facts for as long as its command runs.

use flux_terminal::Terminal;
use flux_testlog::logged_by;

use crate::helpers::{SIZE, setup};
use crate::marks::{marked, ours};
use crate::strips::{feed, prompt, start};

const KEEP: &str = "\x1b[22;0;0t";
const PUT_BACK: &str = "\x1b[23;0;0t";
const ALTERNATE: &str = "\x1b[?1049h\x1b[H";
const MAIN: &str = "\x1b[?1049l";

pub(crate) fn sets(title: &str) -> String {
    format!("\x1b]2;{title}\x07")
}

fn end() -> String {
    ours("D;0", "")
}

// The title of the command that runs, after this is written.
fn after(terminal: &mut Terminal, written: &[&str]) -> Option<String> {
    feed(terminal, &written.concat());
    let title = terminal.latest().facts.running?.title?;
    Some(String::from_utf8(title.as_bytes().to_vec()).expect("a title is text"))
}

// A prompt whose shell has set a title, as a theme does there and again
// before a command, and that command started.
fn started() -> Terminal {
    let mut terminal = marked();
    let shells = [sets("me@here"), prompt(), sets("vim a.md")].concat();
    assert_eq!(after(&mut terminal, &[&shells, &start()]), None);
    terminal
}

#[test]
fn one_set_before_a_command_is_not_its_own_and_one_set_while_it_runs_goes_with_it() {
    let mut terminal = started();
    let own = after(&mut terminal, &[&sets("a.md")]);
    assert_eq!(own.as_deref(), Some("a.md"));
    let printed = after(&mut terminal, &["more\r\n"]);
    assert_eq!(printed.as_deref(), Some("a.md"));
    assert_eq!(after(&mut terminal, &[&sets("")]), None, "an empty one");
    let another = after(&mut terminal, &[&sets("b.md")]);
    assert_eq!(another.as_deref(), Some("b.md"));
    assert_eq!(after(&mut terminal, &[&end()]), None);
    let shells = [sets("me@here"), prompt(), start()].concat();
    assert_eq!(after(&mut terminal, &[&shells]), None, "of the next");
    let seconds = after(&mut terminal, &[&sets("c.md")]);
    assert_eq!(seconds.as_deref(), Some("c.md"));
}

#[test]
fn a_command_that_sets_the_words_its_shell_had_set_has_them_for_its_own() {
    let mut terminal = started();
    let own = after(&mut terminal, &[&sets("vim a.md")]);
    assert_eq!(own.as_deref(), Some("vim a.md"));
}

// An editor keeps the title it finds and puts it back before it ends: a
// moment before its end is said.
#[test]
fn the_shells_own_put_back_is_no_commands_and_one_of_its_own_put_back_is() {
    let mut terminal = started();
    let own = after(&mut terminal, &[KEEP, &sets("a session")]);
    assert_eq!(own.as_deref(), Some("a session"));
    let inside = after(&mut terminal, &[KEEP, &sets("a.md")]);
    assert_eq!(inside.as_deref(), Some("a.md"));
    let outside = after(&mut terminal, &[PUT_BACK]);
    assert_eq!(outside.as_deref(), Some("a session"));
    assert_eq!(after(&mut terminal, &[PUT_BACK]), None);
}

#[test]
fn one_set_on_the_alternate_screen_is_the_commands_as_on_the_main_one() {
    let mut terminal = started();
    let own = after(&mut terminal, &[ALTERNATE, &sets("a.md")]);
    assert_eq!(own.as_deref(), Some("a.md"));
    let back = after(&mut terminal, &[MAIN]);
    assert_eq!(back.as_deref(), Some("a.md"));
}

// It died there: its shell's title comes before the prompt that puts the
// main screen back, and until then the command is said to run.
#[test]
fn what_a_shell_sets_after_a_command_that_died_on_the_alternate_screen_is_not_its_own() {
    let mut terminal = started();
    let own = after(&mut terminal, &[ALTERNATE, &sets("a.md"), &end()]);
    assert_eq!(own.as_deref(), Some("a.md"));
    let shells = after(&mut terminal, &[&sets("me@here")]);
    assert_eq!(shells.as_deref(), Some("a.md"), "until the prompt");
    assert_eq!(after(&mut terminal, &[&prompt()]), None);
    assert_eq!(after(&mut terminal, &[&start()]), None);
}

#[test]
fn a_command_started_with_the_main_screen_behind_has_the_last_title_it_set_there() {
    let mut terminal = started();
    let both = [ALTERNATE, &end(), &start(), &sets("b"), &sets("c")];
    assert_eq!(after(&mut terminal, &both), None, "it is not begun yet");
    assert_eq!(after(&mut terminal, &[MAIN]).as_deref(), Some("c"));
}

#[test]
fn a_reset_leaves_none() {
    let mut terminal = started();
    let own = after(&mut terminal, &[KEEP, &sets("a.md")]);
    assert_eq!(own.as_deref(), Some("a.md"));
    assert_eq!(after(&mut terminal, &["\x1bc"]), None);
    assert_eq!(after(&mut terminal, &[PUT_BACK]), None);
}

#[test]
fn a_pane_with_no_marks_has_none() {
    let mut plain = Terminal::new(SIZE, setup());
    let written = [prompt(), start(), sets("a.md")].concat();
    assert_eq!(after(&mut plain, &[&written]), None);
}

#[test]
fn another_title_is_a_new_fact_and_the_same_one_again_is_none() {
    let mut terminal = started();
    feed(&mut terminal, &sets("a"));
    assert!(terminal.has_new_facts());
    let _taken = terminal.latest();
    feed(&mut terminal, &sets("a"));
    assert!(!terminal.has_new_facts());
    feed(&mut terminal, &[sets("b"), sets("a")].concat());
    assert!(!terminal.has_new_facts(), "there and back");
    feed(&mut terminal, &sets("b"));
    assert!(terminal.has_new_facts());
}

#[test]
fn a_title_is_answered_nothing_and_no_line_of_the_log_or_fact_printed_holds_it() {
    let mut terminal = started();
    let written = [KEEP, &sets("SECRET"), PUT_BACK, &sets("SECRET")].concat();
    let (facts, lines) = logged_by(|| {
        assert_eq!(terminal.feed(written.as_bytes()), b"");
        terminal.latest().facts
    });
    assert!(
        facts
            .running
            .as_ref()
            .is_some_and(|runs| runs.title.is_some())
    );
    assert!(!format!("{facts:?} {terminal:?}").contains("SECRET"));
    for line in lines {
        assert!(!line.target.starts_with("flux") || !line.text.contains("SECRET"));
    }
}

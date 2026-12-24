use flux_blocks::{Block, CommandLine, End, HiddenBytes, Line, Run};
use flux_terminal::{Prompt, Terminal};

use crate::helpers::{size, terminal};
use crate::marks::{marked, ours};

fn text(bytes: &HiddenBytes) -> String {
    String::from_utf8_lossy(bytes.as_bytes()).into_owned()
}

// One block in a line: what it ran, how that went, and its lines. One
// of no command is its lines alone.
fn said(block: &Block<'_>) -> String {
    let lines: Vec<&str> = block.lines().map(Line::text).collect();
    let lines = lines.join("|");
    let Some(command) = block.command() else {
        return lines;
    };
    let line = match command.line() {
        CommandLine::Said(line) => text(line),
        CommandLine::TooLong => "(too long)".to_owned(),
        CommandLine::NotKnown => "(not known)".to_owned(),
    };
    let folder = command
        .folder()
        .map_or(String::new(), |folder| format!(" in {}", text(folder)));
    let run = match command.run() {
        Run::Running => "running".to_owned(),
        Run::Ended(End::NotKnown) => "ended".to_owned(),
        Run::Ended(End::Known {
            exit_code,
            ran_for: None,
        }) => format!("{exit_code}"),
        Run::Ended(End::Known {
            exit_code,
            ran_for: Some(time),
        }) => format!("{exit_code} after {time:?}"),
    };
    format!("[{line}{folder}: {run}] {lines}")
}

fn blocks(terminal: &Terminal) -> Vec<String> {
    terminal.blocks().map(|block| said(&block)).collect()
}

fn after(bytes: &str) -> Vec<String> {
    let mut terminal = marked();
    assert_eq!(terminal.feed(bytes.as_bytes()), b"");
    blocks(&terminal)
}

fn start(line: &str) -> String {
    ours("C", &format!("line={line};"))
}

fn end(code: i32) -> String {
    ours(&format!("D;{code}"), "")
}

fn prompt() -> String {
    [&ours("A", ""), "> ", &ours("B", "")].concat()
}

const BROKEN_END: &str = "D;x";
// A prompt's block, with none of its rows off the screen.
const ON_SCREEN: &str = "";

// Of a screen of three rows, so `two` leaves by its top.
#[test]
fn each_command_is_a_block_and_so_is_what_lies_between_two_wherever_the_bytes_are_split() {
    let bytes = [
        &ours("F", "folder=/a;"),
        &prompt(),
        "one\r\n",
        &start("one"),
        "1\r\n\r\n3\r\n4\r\n5\r\n",
        &ours("D;0", "ms=12;"),
        "a job's notice\r\n",
        &ours("F", "folder=/b;"),
        &prompt(),
        "two\r\n",
        &ours("C", "line-too-long;"),
        &end(127),
        &prompt(),
        "three\r\n",
        &ours("C", ""),
        "on the screen still",
    ]
    .concat();
    let expected = [
        "> one",
        "[one in /a: 0 after 12ms] 1||3|4|5",
        "a job's notice",
        "> two",
        "[(too long) in /b: 127] ",
        "> three",
        "[(not known) in /b: running] ",
    ];
    let mut whole = marked();
    let _none = whole.feed(bytes.as_bytes());
    assert_eq!(blocks(&whole), expected);
    let ids: Vec<_> = whole.blocks().map(|block| block.id()).collect();
    assert!(ids.is_sorted_by(|one, next| one < next), "{ids:?}");
    for at in 1..bytes.len() {
        let mut split = marked();
        for part in [&bytes.as_bytes()[..at], &bytes.as_bytes()[at..]] {
            assert_eq!(split.feed(part), b"");
        }
        assert_eq!(blocks(&split), expected, "split at {at}");
        assert!(split.blocks().map(|block| block.id()).eq(ids.clone()));
    }
}

#[test]
fn a_mark_that_was_missed_or_broken_still_leaves_each_command_its_own_rows() {
    let (one, two) = (start("one"), start("two"));
    let broken_end = ours(BROKEN_END, "");
    let broken_start = ours("C;x", "");
    for (named, bytes, expected) in [
        (
            "a prompt with no end before it",
            [&one, "1\r\n", &prompt(), "x"].concat(),
            vec!["[one: ended] 1", ON_SCREEN],
        ),
        (
            "a start with no end before it",
            [&one, "1\r\n", &two, "2\r\n", &end(0)].concat(),
            vec!["[one: ended] 1", "[two: 0] 2"],
        ),
        (
            "an end that is broken",
            [&one, "1\r\n", &broken_end, "x\r\n", &two].concat(),
            vec!["[one: ended] 1", "x", "[two: running] "],
        ),
        (
            "a start that is broken",
            ["x\r\n", &broken_start, "1\r\n", &end(3)].concat(),
            vec!["x", "[(not known): 3] 1"],
        ),
        (
            "an end with no start",
            ["1\r\n", &end(0), "2\r\n", &end(1), "3\r\n", &one].concat(),
            vec!["1|2|3", "[one: running] "],
        ),
        (
            "a folder that is broken",
            [
                &ours("F", "folder=/a;"),
                &ours("F", "folder=a;"),
                one.as_str(),
                &end(0),
            ]
            .concat(),
            vec!["[one: 0] "],
        ),
    ] {
        assert_eq!(after(&bytes), expected, "{named}");
    }
}

// A screen as a program that died left it: its shell is on the
// alternate one, and the main one's rows are out of reach.
#[test]
fn marks_on_the_alternate_screen_cut_once_the_main_one_is_back() {
    const ALTERNATE: &str = "\x1b[?1049h";
    const MAIN: &str = "\x1b[?1049l";
    let left_there = [&start("one"), "1\r\n", ALTERNATE, "lost"].concat();
    let ended = [&left_there, &end(9), &prompt(), "two\r\n"].concat();
    for (named, bytes, there, back) in [
        (
            "its end",
            ended.clone(),
            vec!["[one: running] "],
            vec!["[one: 9] 1", ON_SCREEN],
        ),
        (
            "its end and the next start",
            format!("{ended}{}", start("two")),
            vec!["[one: running] "],
            vec!["[one: 9] 1", "", "[two: running] "],
        ),
        (
            "a whole command after it",
            [&ended, &start("two"), "2\r\n", &end(0), &prompt()].concat(),
            vec!["[one: running] "],
            vec!["[one: 9] 1", "", "[two: 0] ", ON_SCREEN],
        ),
        (
            "a prompt with its end missed",
            format!("{left_there}{}", prompt()),
            vec!["[one: running] "],
            vec!["[one: ended] 1", ON_SCREEN],
        ),
        (
            "a start with both missed",
            format!("{left_there}{}", start("two")),
            vec!["[one: running] "],
            vec!["[one: ended] 1", "[two: running] "],
        ),
        (
            "no mark at all",
            left_there,
            vec!["[one: running] "],
            vec!["[one: running] "],
        ),
    ] {
        let mut terminal = marked();
        let _none = terminal.feed(bytes.as_bytes());
        assert_eq!(blocks(&terminal), there, "{named}");
        let _back = terminal.feed(MAIN.as_bytes());
        assert_eq!(blocks(&terminal), back, "{named}, and back");
        let _more = terminal.feed([&end(0), "after\r\n", &start("three")].concat().as_bytes());
        let all = blocks(&terminal);
        assert_eq!(
            all[all.len() - 2..],
            ["after", "[three: running] "],
            "{named}, and marks cut as ever"
        );
    }
}

#[test]
fn a_reset_and_an_erase_of_the_scrollback_leave_the_command_that_runs() {
    let ran = [&start("one"), "1\r\n", &end(0), &start("two"), "2\r\n"].concat();
    let erased = [&ran, "\x1b[2J\x1b[3J\x1b[H", "3\r\n", &end(0)].concat();
    let reset = [&ran, "\x1bc", "3\r\n", &end(0)].concat();
    assert_eq!(after(&erased), ["[two: 0] 3"]);
    assert_eq!(after(&reset), ["[two: 0] 3"]);
}

#[test]
fn a_pane_without_marks_has_all_its_lines_in_one_block_of_no_command() {
    let mut plain = terminal(size(20, 3));
    let bytes = [
        &start("one"),
        "1\r\n2\r\n",
        &end(0),
        &prompt(),
        "3\r\n4\r\n",
    ]
    .concat();
    let _none = plain.feed(bytes.as_bytes());
    assert_eq!(blocks(&plain), ["1|2"], "what has left its screen");
    assert_eq!(plain.prompt(), Prompt::Closed);
}

#[test]
fn the_prompt_is_open_from_its_end_until_a_command_starts() {
    let mut terminal = marked();
    assert_eq!(terminal.prompt(), Prompt::Closed);
    for (mark, prompt) in [
        (ours("A", ""), Prompt::Drawing),
        (ours("B", ""), Prompt::Open),
        // Ctrl+C at a prompt gives another.
        (ours("A", ""), Prompt::Drawing),
        (ours("B", ""), Prompt::Open),
        (start("one"), Prompt::Closed),
        (ours(BROKEN_END, ""), Prompt::Closed),
        (ours("A;x", ""), Prompt::Drawing),
        (ours("B;x", ""), Prompt::Open),
        (ours("C;x", ""), Prompt::Closed),
    ] {
        let _none = terminal.feed(mark.as_bytes());
        assert_eq!(terminal.prompt(), prompt, "after {mark:?}");
    }
}

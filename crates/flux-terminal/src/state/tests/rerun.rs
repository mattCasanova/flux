//! Running a block again: the line each block keeps, whole, through
//! changes of width and the ways blocks go; and which block is run.
//! Each test names the wrong build it fails on.

use log::Level;

use super::*;
use crate::spans::Ran;
use flux_testlog::{at, logged};

/// A prompt, `line` sent to the shell and echoed, `output`, the end.
fn ran(state: &mut TerminalState, line: &str, output: &[&str]) {
    state.feed(A);
    state.feed(b"$ ");
    state.feed(B);
    state.submitted(line);
    state.feed(line.replace('\n', "\r\n").as_bytes());
    state.feed(b"\r\n");
    state.feed(C);
    for row in output {
        state.feed(format!("{row}\r\n").as_bytes());
    }
    state.feed(&d(0));
}

/// A new prompt, waiting.
fn prompt(state: &mut TerminalState) {
    state.feed(A);
    state.feed(b"$ ");
    state.feed(B);
}

fn line(text: &str) -> Rerun {
    Rerun::Line {
        line: text.into(),
        folder: None,
    }
}

fn kept(text: &str) -> Ran {
    Ran::Kept {
        line: text.into(),
        folder: None,
    }
}

/// What each block ran, oldest first, with the text of its first row.
fn blocks(state: &TerminalState) -> Vec<(String, Ran)> {
    state
        .tracker
        .entries()
        .map(|entry| {
            let header = state.debug_row_text_abs(entry.span.prompt_start);
            (header, entry.ran.clone())
        })
        .collect()
}

/// A header row finds what its block ran, as the action does for
/// the block picked out; an output row finds nothing, nor does a
/// blank Enter's header (the waiting prompt is pulled off the
/// screen at the tail). Wrong builds: reading the echo gives "echo
/// one echo two"; a blank Enter's header found as "no block".
#[test]
fn a_header_row_finds_what_its_block_ran() {
    let mut state = TerminalState::new(80, 24, 100, ResolvedTheme::default());
    ran(&mut state, "echo one\necho two", &["one", "two"]);
    prompt(&mut state);
    state.feed(b"\r\n");
    state.feed(&d(0));
    cycle(&mut state, "$ ", "ls", &["a"], 0);
    prompt(&mut state);
    let grid = state.grid_snapshot();
    let found: Vec<(String, Option<Rerun>)> = (0..grid.rows)
        .map(|row| {
            // The row's text, less a duration drawn at its end.
            let text = TerminalState::grid_row_text(&grid, row);
            let text = text.split("  ").next().unwrap().to_string();
            (text, state.block_to_rerun_at_row(row))
        })
        .filter(|(text, _)| !text.is_empty())
        .collect();
    let both = Some(line("echo one\necho two"));
    let want = [
        ("$ echo one", both.clone()),
        ("echo two", both),
        ("one", None),
        ("two", None),
        ("$", None),
        ("$ ls", Some(Rerun::NotKept)),
        ("a", None),
    ];
    let want: Vec<(String, Option<Rerun>)> = want.into_iter().map(|(t, r)| (t.into(), r)).collect();
    assert_eq!(found, want);
}

/// A line longer than the screen shows of a command, and one of two
/// lines, come back exactly as sent, with the folder the shell said
/// it was in. (Fails a build that reads the echo off the screen: it
/// stops at 400 characters and joins lines with a space.)
#[test]
fn a_line_comes_back_whole_and_not_as_the_screen_shows_it() {
    let long = format!("echo {}", "x".repeat(396));
    for sent in [long.as_str(), "echo one\necho two"] {
        let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
        state.feed(b"\x1b]7;file://host/tmp/work\x1b\\");
        ran(&mut state, sent, &["out"]);
        prompt(&mut state);
        let folder = Some(std::path::PathBuf::from("/tmp/work"));
        let want = Rerun::Line {
            line: sent.into(),
            folder,
        };
        assert_eq!(state.block_to_rerun(), want);
    }
}

/// Three blocks, the third's first row the same as the first's: each
/// keeps its own line on its own rows, narrower and wider. (Fails a
/// build that keeps one line for the pane, or that carries the lines
/// through a change of width by order and not with the block.)
#[test]
fn each_block_keeps_its_own_line_through_changes_of_width() {
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    ran(&mut state, "ls", &["a"]);
    ran(&mut state, "pwd", &["/b"]);
    ran(&mut state, "ls\n# again", &["c"]);
    prompt(&mut state);
    let want = |live: bool| {
        let mut want = vec![
            ("$ ls".to_string(), kept("ls")),
            ("$ pwd".to_string(), kept("pwd")),
            ("$ ls".to_string(), kept("ls\n# again")),
        ];
        if live {
            want.push(("$".to_string(), Ran::Nothing));
        }
        want
    };
    assert_eq!(blocks(&state), want(true));
    for cols in [40, 100, 23, 80] {
        state.resize(cols, 24);
        assert_eq!(blocks(&state), want(false), "at {cols} columns");
        prompt(&mut state);
    }
    for (steps, sent) in [(1, "ls\n# again"), (2, "pwd"), (3, "ls")] {
        state.clear_block_selection();
        for _ in 0..steps {
            assert!(state.select_block_step(-1));
        }
        assert_eq!(state.block_to_rerun(), line(sent), "{steps} up");
    }
}

/// A block opened under one still running, whose first row reads as
/// a row of the running block's output, is found on that row after a
/// change of width (as its exit code is). Its line does not go with
/// it: the text there is the running block's. Wrong build: a place
/// taken as certain by the header alone (keeps "ls" there).
#[test]
fn a_block_found_on_a_running_blocks_output_keeps_no_line() {
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    prompt(&mut state);
    state.submitted("make");
    state.feed(b"make\r\n");
    state.feed(C);
    state.feed(b"$ ls\r\nmore\r\n");
    ran(&mut state, "ls", &["x"]);
    state.resize(60, 24);
    let found: Vec<(String, Ran, Option<i32>)> = state
        .tracker
        .entries()
        .map(|entry| {
            let header = state.debug_row_text_abs(entry.span.prompt_start);
            (header, entry.ran.clone(), entry.span.exit_code)
        })
        .collect();
    let make = ("$ make".to_string(), kept("make"), None);
    let ls = ("$ ls".to_string(), Ran::NotKept, Some(0));
    assert_eq!(found, [make, ls]);
    let ls_row = state.tracker.entries().nth(1).unwrap().span.prompt_start;
    assert_eq!(
        state.debug_row_text_abs(ls_row + 1),
        "more",
        "on make's output"
    );
}

/// One read that ends a command and starts the next gives the line to
/// the block it was sent for, and none to the next. (Fails a build
/// that moves the line onto the newest start.) Read by read, each
/// block keeps its own.
#[test]
fn a_line_goes_to_its_own_block_when_two_starts_come_in_one_read() {
    let mut state = at_prompt(80, 1000);
    state.submitted("one");
    let mut read = b"one\r\n".to_vec();
    for part in [C, b"out\r\n", &d(0), A, b"$ ", B, C] {
        read.extend_from_slice(part);
    }
    state.feed(&read);
    let rans: Vec<Ran> = state.tracker.entries().map(|e| e.ran.clone()).collect();
    assert_eq!(rans, [kept("one"), Ran::NotKept]);

    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    ran(&mut state, "one", &["1"]);
    ran(&mut state, "two", &["2"]);
    let rans: Vec<Ran> = state.tracker.entries().map(|e| e.ran.clone()).collect();
    assert_eq!(rans, [kept("one"), kept("two")]);
}

/// A blank Enter leaves a block that ran nothing: the block to run
/// again is the command before it, and is still after a change of
/// width, which gives every block it rebuilds an output row. (Fails
/// a build that takes the newest closed block, or that reads "ran"
/// from the output row.)
#[test]
fn after_a_blank_enter_the_command_before_is_run_again() {
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    ran(&mut state, "make", &["built"]);
    prompt(&mut state);
    state.feed(b"\r\n");
    state.feed(&d(0));
    prompt(&mut state);
    assert_eq!(state.block_to_rerun(), line("make"));
    state.resize(60, 24);
    let blank = state.tracker.spans().last().copied().unwrap();
    assert!(
        blank.output_start.is_some(),
        "the change of width gave it one"
    );
    assert_eq!(state.block_to_rerun(), line("make"));
}

/// A block whose first rows have left the scrollback, its last still
/// there, keeps its line: it is not read off the screen. (Fails a
/// build that reads the echo.)
#[test]
fn a_block_partly_scrolled_away_keeps_its_line() {
    let mut state = TerminalState::new(40, 6, 10, ResolvedTheme::default());
    let rows: Vec<String> = (0..20).map(|i| format!("row {i}")).collect();
    let rows: Vec<&str> = rows.iter().map(String::as_str).collect();
    ran(&mut state, "seq 20", &rows);
    prompt(&mut state);
    let history = num::i32_from_usize(state.term.grid().history_size());
    let left: Vec<String> = (-history..6).map(|l| state.row_text(l)).collect();
    assert_eq!(left.first().map(String::as_str), Some("row 5"), "{left:?}");
    assert_eq!(state.tracker.entries().count(), 2, "the block is there");
    assert_eq!(state.block_to_rerun(), line("seq 20"));
}

/// Blocks lost when the tracking is lost, or when a change of width
/// cannot find one of two, leave nothing of their lines. (Fails a
/// build that keeps lines apart from the blocks.)
#[test]
fn a_lost_block_leaves_nothing_of_its_line() {
    let mut state = TerminalState::new(80, 24, 10, ResolvedTheme::default());
    ran(&mut state, "ls", &["a"]);
    state.feed(&b"\x1b[24S".repeat(80));
    assert_eq!(state.tracker.entries().count(), 0);
    assert_eq!(state.block_to_rerun(), Rerun::NoBlock);

    let mut state = TerminalState::new(80, 10, 10, ResolvedTheme::default());
    let wide = "x".repeat(70);
    ran(&mut state, "one", &[wide.as_str(); 8]);
    ran(&mut state, "two", &["b"]);
    prompt(&mut state);
    assert_eq!(blocks(&state).len(), 3, "both blocks are there");
    state.resize(20, 10);
    assert_eq!(blocks(&state), [("$ two".to_string(), kept("two"))]);
}

/// Which of the user's keys, sent while `sleep 3` runs, cost the
/// command after it its line. Keys on the main screen may sit on
/// the shell's line; Ctrl+C alone throws them away, as the
/// terminal's interrupt key flushes its input; a program on the
/// alternate screen reads its own. Wrong builds: `keys_sent` or
/// `paste_sent` doing nothing (keys typed ahead, a paste); Ctrl+C
/// like any key, or taken as at a prompt (keys then Ctrl+C); Ctrl+C
/// found anywhere in the keys (Ctrl+C with more); the alternate
/// screen not asked (`:wq` under it).
#[test]
fn keys_cost_the_next_command_its_line_unless_thrown_away() {
    type Keys = fn(&mut TerminalState);
    let roads: [(&str, Keys, Rerun); 6] = [
        (
            "keys typed ahead",
            |s| s.keys_sent(b"git st"),
            Rerun::NotKept,
        ),
        ("a paste", TerminalState::paste_sent, Rerun::NotKept),
        (
            "keys then Ctrl+C",
            |s| {
                s.keys_sent(b"git st");
                s.keys_sent(b"\x03");
            },
            line("ls"),
        ),
        (
            "Ctrl+C then a key",
            |s| {
                s.keys_sent(b"\x03");
                s.keys_sent(b"x");
            },
            Rerun::NotKept,
        ),
        (
            "Ctrl+C with more",
            |s| s.keys_sent(b"\x03x"),
            Rerun::NotKept,
        ),
        (
            ":wq under the alternate screen",
            |s| {
                s.feed(b"\x1b[?1049h");
                s.keys_sent(b":wq\r");
                s.paste_sent();
                s.feed(b"\x1b[?1049l");
            },
            line("ls"),
        ),
    ];
    for (road, keys, want) in roads {
        let mut state = TerminalState::new(80, 24, 100, ResolvedTheme::default());
        prompt(&mut state);
        state.submitted("sleep 3");
        state.feed(C);
        keys(&mut state);
        state.feed(&d(0));
        ran(&mut state, "ls", &[]);
        assert_eq!(state.block_to_rerun(), want, "{road}");
    }
}

/// A key from the box at a prompt (Ctrl+P recalls a line the submit
/// is added to) costs the next command its line, and so does one
/// after a line bash dropped (`!nosuch`; Ctrl+O then starts a
/// command). Wrong build: `keys_sent` doing nothing (the blocks keep
/// "two" and "!nosuch").
#[test]
fn a_key_at_the_prompt_costs_the_next_command_its_line() {
    let mut state = TerminalState::new(80, 24, 100, ResolvedTheme::default());
    prompt(&mut state);
    state.keys_sent(b"\x10");
    state.submitted("two");
    state.feed(C);
    assert_eq!(state.tracker.entries().last().unwrap().ran, Ran::NotKept);
    state.feed(&d(0));
    prompt(&mut state);
    state.submitted("!nosuch");
    state.feed(b"!nosuch\r\nevent not found\r\n");
    prompt(&mut state);
    state.keys_sent(b"\x0f");
    state.feed(C);
    state.feed(&d(0));
    prompt(&mut state);
    assert_eq!(state.block_to_rerun(), Rerun::NotKept);
}

/// Ctrl+C from the box at a prompt: the shell throws its line away,
/// a line Ctrl+P recalled with it, and marks that (bash with a start
/// and an end, zsh with an end alone). A line sent before those marks
/// is lost, never kept by bash's start; once they are in, the next
/// line is kept. Wrong builds: Ctrl+C at a prompt letting what waits
/// go, as it does sent to a running command (bash's `^C` block keeps
/// "ls"); Ctrl+C at a prompt taken as any key ("pwd" is not kept).
#[test]
fn ctrl_c_at_a_prompt_waits_for_the_shells_marks() {
    for bash in [true, false] {
        let interrupted = |state: &mut TerminalState| {
            state.feed(b"^C\r\n");
            if bash {
                state.feed(C);
            }
            state.feed(&d(130));
            prompt(state);
        };
        let mut state = TerminalState::new(80, 24, 100, ResolvedTheme::default());
        prompt(&mut state);
        state.keys_sent(b"\x10");
        state.keys_sent(b"\x03");
        state.submitted("ls");
        interrupted(&mut state);
        state.feed(b"ls\r\n");
        state.feed(C);
        state.feed(&d(0));
        let kept_ls = state.tracker.entries().any(|e| e.ran == kept("ls"));
        assert!(!kept_ls, "bash {bash}: {:?}", blocks(&state));
        prompt(&mut state);
        state.keys_sent(b"\x10");
        state.keys_sent(b"\x03");
        interrupted(&mut state);
        state.submitted("pwd");
        state.feed(b"pwd\r\n");
        state.feed(C);
        state.feed(&d(0));
        assert_eq!(state.block_to_rerun(), line("pwd"), "bash {bash}");
    }
}

/// Bash and zsh write a command's end and the folder after it apart:
/// a line submitted between them runs in the new folder, and its
/// block says so. A start before any folder is said keeps its line
/// with none. Wrong build: the folder taken at the submit (the block
/// says "/a").
#[test]
fn a_block_keeps_the_folder_the_shell_said_at_its_start() {
    let mut state = TerminalState::new(80, 24, 100, ResolvedTheme::default());
    ran(&mut state, "pwd", &["?"]);
    assert_eq!(state.block_to_rerun(), line("pwd"));
    state.feed(b"\x1b]7;file://h/a\x1b\\");
    prompt(&mut state);
    state.submitted("cd /b");
    state.feed(C);
    state.feed(&d(0));
    state.submitted("ls");
    state.feed(b"\x1b]7;file://h/b\x1b\\");
    prompt(&mut state);
    state.feed(C);
    state.feed(&d(0));
    let folder = Some(std::path::PathBuf::from("/b"));
    let ls = Rerun::Line {
        line: "ls".into(),
        folder,
    };
    assert_eq!(state.block_to_rerun(), ls);
}

/// The block picked out is the one run again, not the newest.
/// (Fails a build that ignores the pick.)
#[test]
fn the_block_picked_out_is_run_again() {
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    ran(&mut state, "one", &["1"]);
    ran(&mut state, "two", &["2"]);
    prompt(&mut state);
    assert_eq!(state.block_to_rerun(), line("two"));
    assert!(state.select_block_step(-1));
    assert!(state.select_block_step(-1));
    assert_eq!(state.block_to_rerun(), line("one"));
}

/// The newest block that ran and ended decides: one with no line says
/// so, and the action does not reach back past it; a block still
/// running is not one that ended. With no block, there is none to
/// run. (Fails a build that reaches back to an older line, or takes
/// a running block.)
#[test]
fn the_newest_block_that_ended_decides() {
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    assert_eq!(state.block_to_rerun(), Rerun::NoBlock);
    ran(&mut state, "one", &["1"]);
    prompt(&mut state);
    // A comment, which bash starts and ends: a block with no line.
    state.submitted("# note");
    state.feed(C);
    state.feed(&d(0));
    assert_eq!(state.block_to_rerun(), Rerun::NotKept);
    ran(&mut state, "two", &["2"]);
    prompt(&mut state);
    state.submitted("sleep 9");
    state.feed(C);
    assert_eq!(state.block_to_rerun(), line("two"));
}

/// A block picked out that ran nothing (a blank Enter) has nothing
/// to run again; nor has one picked out that has since gone, and the
/// log says so. (Fails a build that falls back to the newest block.)
#[test]
fn a_picked_block_with_nothing_to_run_runs_nothing() {
    let mut state = TerminalState::new(20, 4, 5, ResolvedTheme::default());
    ran(&mut state, "one", &["1"]);
    prompt(&mut state);
    state.feed(b"\r\n");
    state.feed(&d(0));
    prompt(&mut state);
    assert!(state.select_block_step(-1));
    assert_eq!(state.block_to_rerun(), Rerun::NoBlock);

    assert!(state.select_block_step(-1));
    assert_eq!(state.block_to_rerun(), line("one"));
    let rows: Vec<String> = (0..30).map(|i| format!("w{i}")).collect();
    let rows: Vec<&str> = rows.iter().map(String::as_str).collect();
    ran(&mut state, "two", &rows);
    let (found, log) = logged(|| state.block_to_rerun());
    assert_eq!(found, Rerun::NoBlock);
    assert_eq!(at(&log, Level::Warn).len(), 1, "{log:?}");
}

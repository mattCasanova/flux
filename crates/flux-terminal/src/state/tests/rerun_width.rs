//! What each block ran, through a change of width that cuts the
//! oldest header off the top of the scrollback, when headers repeat:
//! each block keeps its own rows and line, or is lost; it never has
//! another's. Each test names the wrong build it fails on.

use std::path::{Path, PathBuf};

use flux_testlog::{at, logged};
use log::Level;

use super::*;
use crate::spans::Ran;

/// Output wider than a narrow screen: three rows at 30 columns.
const WIDE: usize = 70;

/// A block run in `folder`, its prompt of two lines (the folder,
/// then `$ `) or of one, `line` submitted and echoed, and two wide
/// rows of output tagged with `tag`.
fn block(state: &mut TerminalState, folder: &str, two_lines: bool, line: &str, tag: usize) {
    state.feed(format!("\x1b]7;file://host{folder}\x1b\\").as_bytes());
    state.feed(A);
    if two_lines {
        state.feed(format!("{folder} (main)\r\n").as_bytes());
    }
    state.feed(b"$ ");
    state.feed(B);
    state.submitted(line);
    state.feed(format!("{line}\r\n").as_bytes());
    state.feed(C);
    let wide = "x".repeat(WIDE);
    state.feed(format!("out {tag} {wide}\r\nout {tag} {wide}\r\n").as_bytes());
    state.feed(&d(0));
}

/// The waiting prompt.
fn waiting(state: &mut TerminalState, folder: &str, two_lines: bool) {
    state.feed(A);
    if two_lines {
        state.feed(format!("{folder} (main)\r\n").as_bytes());
    }
    state.feed(b"$ ");
    state.feed(B);
}

/// `blocks` run (folder, line), each with its index as its tag, then
/// the screen narrowed to 30 columns: the oldest header leaves the
/// scrollback. Every block's tag (read off its first output row, if
/// it has one) and what it ran.
fn narrowed(two_lines: bool, blocks: &[(&str, &str)]) -> Vec<(Option<usize>, Ran)> {
    narrowed_tagged(two_lines, blocks, |index| index)
}

/// [`narrowed`], each block's output tagged with `tag` of its index.
fn narrowed_tagged(
    two_lines: bool,
    blocks: &[(&str, &str)],
    tag: fn(usize) -> usize,
) -> Vec<(Option<usize>, Ran)> {
    let mut state = TerminalState::new(80, 10, 10, ResolvedTheme::default());
    for (index, (folder, line)) in blocks.iter().enumerate() {
        block(&mut state, folder, two_lines, line, tag(index));
    }
    waiting(&mut state, "/proj", two_lines);
    let before = state.tracker.entries().count();
    assert_eq!(before, blocks.len() + 1, "every block is there");
    state.resize(30, 10);
    let history = state.term.grid().history_size();
    // A row under the screen has no text to read.
    let on_screen = |row: &AbsRow| state.tracker.line(history, *row) < 10;
    state
        .tracker
        .entries()
        .map(|entry| {
            let text = entry
                .span
                .output_start
                .filter(on_screen)
                .map(|row| state.debug_row_text_abs(row));
            let tag =
                text.and_then(|text| text.strip_prefix("out ")?.split(' ').next()?.parse().ok());
            (tag, entry.ran.clone())
        })
        .collect()
}

/// No block keeps a line, or a folder, other than its own: a block
/// that keeps one is on the rows of the block that ran it.
fn never_wrong(found: &[(Option<usize>, Ran)], blocks: &[(&str, &str)]) {
    for (tag, ran) in found {
        let Ran::Kept { line, folder, .. } = ran else {
            continue;
        };
        let own = tag.and_then(|tag| blocks.get(tag));
        let kept = (folder.clone(), line.as_str());
        let want = own.map(|(folder, line)| (Some(PathBuf::from(folder)), *line));
        assert_eq!(Some(kept), want, "{found:?}");
    }
}

/// A prompt of two lines starts the same in one folder: with the
/// oldest header cut off, a search by the first line finds the
/// second block's rows for the first. No block keeps another's line.
/// Wrong build: what a block ran carried to the place its first
/// header line is found (block 2 keeps "make", block 3 "pwd").
#[test]
fn a_two_line_prompt_cut_at_the_top_gives_no_block_anothers_line() {
    let blocks = [("/proj", "make"), ("/proj", "pwd"), ("/proj", "ls")];
    let found = narrowed(true, &blocks);
    assert!(found.len() >= 2, "{found:?}");
    never_wrong(&found, &blocks);
}

/// `ls` in /a and in /b read the same: with the oldest cut off, the
/// block found on /b's rows must not say it ran in /a. Each block's
/// whole header is found, but two blocks with that header ran in two
/// folders, so neither keeps its line. Wrong build: what a block ran
/// carried by its first line (a false "ran in /a"). Here the two
/// printed apart, so the text tells them apart too; where they
/// printed the same, see the test below.
#[test]
fn the_same_line_in_two_folders_gives_no_false_folder() {
    let blocks = [("/a", "ls"), ("/b", "ls"), ("/b", "pwd")];
    let found = narrowed(false, &blocks);
    assert!(found.len() >= 2, "{found:?}");
    never_wrong(&found, &blocks);
}

/// `ls` in /a and in /b that printed the same: with the oldest cut
/// off, a search would find /a's block on /b's rows, on text the
/// same as its own. The count loses /a's block; the look at the
/// others still refuses /b's line, as two blocks with that header
/// ran in two folders. Wrong build: no look at the others, with
/// master's search (the block on /b's rows keeps "ls" in /a).
#[test]
fn the_same_text_in_two_folders_gives_no_false_folder() {
    let blocks = [("/a", "ls"), ("/b", "ls"), ("/b", "pwd")];
    let found = narrowed_tagged(false, &blocks, |_| 0);
    assert!(found.len() >= 2, "{found:?}");
    let in_a = |ran: &Ran| matches!(ran, Ran::Kept { folder: Some(f), .. } if f.as_path() == Path::new("/a"));
    assert!(!found.iter().any(|(_, ran)| in_a(ran)), "{found:?}");
}

/// Three `ls` in one folder, the same text each time: with the
/// oldest cut off, the two left are on their own rows and keep their
/// lines. Wrong builds: a line dropped whenever another block has
/// the same header; every block's text read to the screen's bottom.
#[test]
fn the_same_block_in_one_folder_is_kept() {
    let blocks = [("/proj", "ls"), ("/proj", "ls"), ("/proj", "ls")];
    let found = narrowed_tagged(false, &blocks, |_| 0);
    never_wrong(&found, &blocks);
    let kept = found.iter().filter(|(_, ran)| *ran == ls_in_proj()).count();
    assert_eq!(kept, 2, "{found:?}");
}

/// Three `ls` in one folder that printed three things, the oldest
/// header cut off: the two left are each on their own text, and keep
/// their lines. Wrong build: master's search (each found one place
/// down, on another's text, keeping none).
#[test]
fn the_same_line_on_other_text_keeps_its_own_place() {
    let blocks = [("/proj", "ls"), ("/proj", "ls"), ("/proj", "ls")];
    let found = narrowed(false, &blocks);
    assert_eq!(
        found,
        [(Some(1), ls_in_proj()), (Some(2), ls_in_proj())],
        "{found:?}"
    );
}

fn ls_in_proj() -> Ran {
    Ran::Kept {
        line: "ls".into(),
        folder: Some(PathBuf::from("/proj")),
        git: None,
    }
}

/// `redrawn` prompts drawn again with nothing run (bash, after
/// `!nosuch`), which leave rows with no block; under them a pasted
/// `ls -l` and `git status` (its output `out 5`), then `ls -l` (`out
/// 6`), all in /b under a prompt of two lines; then the waiting
/// prompt.
fn under_redrawn_prompts(redrawn: usize, rows: usize, scrollback: usize) -> TerminalState {
    let mut state = TerminalState::new(80, rows, scrollback, ResolvedTheme::default());
    state.feed(b"\x1b]7;file://host/b\x1b\\");
    for _ in 0..redrawn {
        waiting(&mut state, "/b", true);
        state.feed(b"\r\n");
    }
    for (line, tag) in [("ls -l\ngit status", 5), ("ls -l", 6)] {
        waiting(&mut state, "/b", true);
        state.submitted(line);
        state.feed(format!("{}\r\n", line.replace('\n', "\r\n")).as_bytes());
        state.feed(C);
        state.feed(format!("out {tag}\r\n").as_bytes());
        state.feed(&d(0));
    }
    waiting(&mut state, "/b", true);
    state
}

/// What the block whose output starts on the row `first` keeps, if
/// a block starts its output there.
fn kept_on(state: &TerminalState, first: &str) -> Option<Ran> {
    state
        .tracker
        .entries()
        .find(|entry| {
            entry
                .span
                .output_start
                .is_some_and(|row| state.debug_row_text_abs(row) == first)
        })
        .map(|entry| entry.ran.clone())
}

fn ls_l() -> Ran {
    Ran::Kept {
        line: "ls -l".into(),
        folder: Some(PathBuf::from("/b")),
        git: None,
    }
}

fn paste() -> Ran {
    Ran::Kept {
        line: "ls -l\ngit status".into(),
        folder: Some(PathBuf::from("/b")),
        git: None,
    }
}

/// Under two redrawn prompts (rows of no block that read as a
/// prompt) the paste and `ls -l` each keep their own rows and lines:
/// the count passes over rows of no block. Wrong build: master's
/// search (the paste found on the redrawn prompts' rows, `ls -l` on
/// the paste's, its output starting at "git status").
#[test]
fn rows_of_no_block_above_move_no_block() {
    let mut state = under_redrawn_prompts(2, 24, 100);
    state.resize(60, 24);
    assert_eq!(kept_on(&state, "git status"), None);
    assert_eq!(kept_on(&state, "out 5"), Some(paste()));
    assert_eq!(kept_on(&state, "out 6"), Some(ls_l()));
}

/// The road the generated runs found under master's search, over two
/// changes of width: a redrawn prompt above, then output that pushes
/// it out of the scrollback between the changes. After each, every
/// block left is on its own rows with its own line. The shell marks
/// its waiting prompt again after the first change, as zsh does.
/// Wrong build: master's search (at the first change the paste is
/// found on the redrawn prompt's rows; at the second `ls -l` on the
/// paste's).
#[test]
fn every_block_keeps_its_rows_over_two_changes_of_width() {
    let mut state = under_redrawn_prompts(1, 11, 2);
    state.resize(60, 11);
    assert_eq!(kept_on(&state, "git status"), None, "the paste's rows");
    assert_eq!(kept_on(&state, "out 5"), Some(paste()));
    assert_eq!(kept_on(&state, "out 6"), Some(ls_l()));
    // zsh draws its prompt again: up to its first line, marked.
    state.feed(b"\r\x1b[A");
    waiting(&mut state, "/b", true);
    state.submitted("z");
    state.feed(b"z\r\n");
    state.feed(C);
    state.feed(b"out 7\r\nmore\r\n");
    state.feed(&d(0));
    waiting(&mut state, "/b", true);
    state.resize(50, 11);
    assert_eq!(kept_on(&state, "git status"), None, "the paste's rows");
    assert_eq!(kept_on(&state, "out 6"), Some(ls_l()));
    let z = Ran::Kept {
        line: "z".into(),
        folder: Some(PathBuf::from("/b")),
        git: None,
    };
    assert_eq!(kept_on(&state, "out 7"), Some(z));
}

/// A command still running, its output wider than the screen, with
/// no scrollback above: a wider screen wraps that output into fewer
/// rows and leaves more blank rows under it. It keeps its line, and
/// its text is read to the screen's bottom and no further. Wrong
/// builds: blank rows hashed with the text; reading one line past
/// the screen (an error for a line the grid does not have).
#[test]
fn a_running_block_keeps_its_line_as_its_output_wraps_again() {
    let mut state = TerminalState::new(30, 24, 100, ResolvedTheme::default());
    waiting(&mut state, "/proj", false);
    state.submitted("make");
    state.feed(b"make\r\n");
    state.feed(C);
    state.feed(format!("{}\r\n", "x".repeat(2 * WIDE)).as_bytes());
    let ((), log) = logged(|| {
        for cols in [120, 30, 80] {
            state.resize(cols, 24);
            let ran: Vec<Ran> = state.tracker.entries().map(|e| e.ran.clone()).collect();
            let make = Ran::Kept {
                line: "make".into(),
                folder: None,
                git: None,
            };
            assert_eq!(ran, [make], "at {cols} columns");
        }
    });
    assert!(at(&log, Level::Error).is_empty(), "{log:?}");
}

/// The live prompt half drawn on the screen's last row (the shell
/// had printed its first line when the width changed): no block is
/// put there, the blocks above keep their own rows and lines, and
/// nothing is read past the screen. Wrong builds: master's search
/// (each block found one header down, the newest on the last row,
/// keeping no line); reading one row too far (an error for a row the
/// grid does not have).
#[test]
fn a_half_drawn_prompt_on_the_last_row_takes_no_block() {
    let blocks = [("/proj", "make"), ("/proj", "pwd"), ("/proj", "ls")];
    let mut state = TerminalState::new(80, 10, 10, ResolvedTheme::default());
    for (tag, (folder, line)) in blocks.iter().enumerate() {
        block(&mut state, folder, true, line, tag);
    }
    state.feed(A);
    state.feed(b"/proj (main)");
    let (resized, log) = logged(|| state.resize(30, 10));
    assert!(resized);
    assert!(at(&log, Level::Error).is_empty(), "{log:?}");
    let history = state.term.grid().history_size();
    let found: Vec<(String, Ran, i64)> = state
        .tracker
        .entries()
        .map(|e| {
            let echo = state.debug_row_text_abs(e.span.prompt_start + 1);
            let row = state.tracker.line(history, e.span.prompt_start);
            (echo, e.ran.clone(), row)
        })
        .collect();
    let own = |line: &str| Ran::Kept {
        line: line.into(),
        folder: Some(PathBuf::from("/proj")),
        git: None,
    };
    let echoes: Vec<(&str, &Ran)> = found.iter().map(|(e, r, _)| (e.as_str(), r)).collect();
    assert_eq!(echoes, [("$ pwd", &own("pwd")), ("$ ls", &own("ls"))]);
    assert!(found.iter().all(|(_, _, row)| *row < 9), "{found:?}");
}

//! What each block ran, through a change of width that cuts the
//! oldest header off the top of the scrollback, when headers repeat:
//! a block found on another's rows keeps no line, never that one's.
//! Each test names the wrong build it fails on.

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
        let Ran::Kept { line, folder } = ran else {
            continue;
        };
        let own = tag.and_then(|tag| blocks.get(tag));
        let kept = (folder.clone(), line.as_str());
        let want = own.map(|(folder, line)| (Some(PathBuf::from(folder)), *line));
        assert_eq!(Some(kept), want, "{found:?}");
    }
}

/// A prompt of two lines starts the same in one folder: with the
/// oldest header cut off, the first block's fingerprint finds the
/// second's rows. No block keeps another's line. Wrong build: what
/// a block ran carried to the place its first header line is found
/// (block 2 keeps "make", block 3 "pwd").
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
/// off, /a's block is found on /b's rows, on text the same as its
/// own. Only the look at the others stops a false "ran in /a" there.
/// Wrong build: no look at the others (the block on /b's rows keeps
/// "ls" in /a).
#[test]
fn the_same_text_in_two_folders_gives_no_false_folder() {
    let blocks = [("/a", "ls"), ("/b", "ls"), ("/b", "pwd")];
    let found = narrowed_tagged(false, &blocks, |_| 0);
    assert!(found.len() >= 2, "{found:?}");
    let in_a = |ran: &Ran| matches!(ran, Ran::Kept { folder: Some(f), .. } if f.as_path() == Path::new("/a"));
    assert!(!found.iter().any(|(_, ran)| in_a(ran)), "{found:?}");
}

/// Three `ls` in one folder, the same text each time: the blocks are
/// found one place down, each on text the same as its own, so the
/// lines are kept. Wrong builds: a line dropped whenever another
/// block has the same header; every block's text read to the
/// screen's bottom.
#[test]
fn the_same_block_in_one_folder_is_kept() {
    let blocks = [("/proj", "ls"), ("/proj", "ls"), ("/proj", "ls")];
    let found = narrowed_tagged(false, &blocks, |_| 0);
    never_wrong(&found, &blocks);
    let kept = found.iter().filter(|(_, ran)| *ran == ls_in_proj()).count();
    assert_eq!(kept, 2, "{found:?}");
}

/// Three `ls` in one folder that printed three things: found one
/// place down, no block is on its own text, so none keeps its line.
/// Lost, as the price of the check that stops a wrong one (see
/// [`a_block_found_on_rows_another_left_keeps_no_line`]). Wrong
/// build: a place taken as certain by the header alone (two keep
/// "ls").
#[test]
fn the_same_line_found_on_other_text_is_not_kept() {
    let blocks = [("/proj", "ls"), ("/proj", "ls"), ("/proj", "ls")];
    let found = narrowed(false, &blocks);
    assert!(found.len() >= 2, "{found:?}");
    let kept = found.iter().filter(|(_, ran)| *ran == ls_in_proj()).count();
    assert_eq!(kept, 0, "{found:?}");
}

fn ls_in_proj() -> Ran {
    Ran::Kept {
        line: "ls".into(),
        folder: Some(PathBuf::from("/proj")),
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
    }
}

/// Under two redrawn prompts the paste is found on their rows by its
/// first line, which leaves its own rows with no block; `ls -l`'s
/// block is found there next, its whole header on them. It keeps no
/// line: the text there is the paste's. Wrong build: a place taken as
/// certain by the header alone (the paste's rows keep "ls -l").
#[test]
fn a_block_found_on_rows_another_left_keeps_no_line() {
    let mut state = under_redrawn_prompts(2, 24, 100);
    state.resize(60, 24);
    assert_eq!(kept_on(&state, "git status"), Some(Ran::NotKept));
}

/// The road the generated runs found, over two changes of width. At
/// the first, the paste is found on the one redrawn prompt's rows
/// and keeps no line, its own rows left with no block; `ls -l` is
/// found on its own rows, and keeps its line. Output then pushes the
/// redrawn prompt out of the scrollback. At the second, `ls -l`'s
/// block is found first on the paste's rows, its whole header there:
/// it keeps no line. Wrong build: a place taken as certain by the
/// header alone (the paste's rows keep "ls -l").
#[test]
fn a_line_never_lands_on_rows_a_block_left_at_an_earlier_change() {
    let mut state = under_redrawn_prompts(1, 11, 2);
    state.resize(60, 11);
    assert_eq!(kept_on(&state, "git status"), None, "the paste's rows");
    assert_eq!(kept_on(&state, "out 6"), Some(ls_l()));
    state.submitted("z");
    state.feed(b"z\r\n");
    state.feed(C);
    state.feed(b"out 7\r\nmore\r\n");
    state.feed(&d(0));
    waiting(&mut state, "/b", true);
    state.resize(50, 11);
    assert_eq!(kept_on(&state, "git status"), Some(Ran::NotKept));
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
            };
            assert_eq!(ran, [make], "at {cols} columns");
        }
    });
    assert!(at(&log, Level::Error).is_empty(), "{log:?}");
}

/// A block found on the screen's last row, the rest of its header
/// not drawn yet (the shell had printed its prompt's first line when
/// the width changed): it is not certain, and nothing is read past
/// the screen for it. Wrong build: reading one row too far (an
/// error for a row the grid does not have).
#[test]
fn a_header_on_the_last_row_is_read_no_further() {
    let blocks = [("/proj", "make"), ("/proj", "pwd"), ("/proj", "ls")];
    let mut state = TerminalState::new(80, 10, 10, ResolvedTheme::default());
    for (tag, (folder, line)) in blocks.iter().enumerate() {
        block(&mut state, folder, true, line, tag);
    }
    state.feed(A);
    state.feed(b"/proj (main)");
    let (found, log) = logged(|| {
        state.resize(30, 10);
        let ran: Vec<Ran> = state.tracker.entries().map(|e| e.ran.clone()).collect();
        ran
    });
    assert!(at(&log, Level::Error).is_empty(), "{log:?}");
    assert_eq!(found.last(), Some(&Ran::NotKept), "{found:?}");
}

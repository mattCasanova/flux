//! Long generated runs of blocks and changes of size. Each block
//! ends its output with a token of its own (`t12!`), so its rows can
//! be told after a change. Steps: finished blocks with wide
//! characters, blanks, tabs and 8-bit CSI in their output; changes of
//! width, of rows too one time in four, several in a row with no
//! output between; full-screen programs, the marks apart from the
//! switch and in its read, the size changed under them, a DECRC after
//! one leaves; a cursor waiting to wrap; output with no final newline
//! and zsh's mark; a program that moves the cursor up, past its own
//! start or others', past the text on a row, and erases; the cursor
//! in the left columns of a wrapped continuation over a wrapped line,
//! with history, and a wider screen; two blocks of one header under
//! the cursor; a command that prints the prompt's first line.
//! Prompts of one line and two; scrollback 0 to 200, often full;
//! widths 14 to 160. After every change, `oracle.rs` holds each block
//! to what it was before, and every loss to a named outcome; nothing
//! is logged at error. Each kind of step is counted and held to a
//! floor, so the runs cannot pass by doing little.

mod oracle;
mod steps;

use std::collections::{BTreeMap, HashSet};

use log::Level;

use super::*;
use flux_testlog::{at, logged};
use oracle::{Before, Change, Context, Tally};

/// A small generator of its own (a linear congruential one): the
/// same numbers on every run, so a failure can be run again.
struct Dice(u64);

impl Dice {
    /// A number below `n`, which is not 0.
    fn below(&mut self, n: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        usize::try_from((self.0 >> 33) % u64::try_from(n).unwrap()).unwrap()
    }

    fn pick<T: Copy>(&mut self, from: &[T]) -> T {
        from[self.below(from.len())]
    }
}

const WIDTHS: [usize; 7] = [14, 20, 31, 45, 80, 120, 160];
const HEIGHTS: [usize; 4] = [5, 8, 12, 24];
const ENTER: &[u8] = b"\x1b[?1049h";
const LEAVE: &[u8] = b"\x1b[?1049l";

struct Run {
    dice: Dice,
    state: TerminalState,
    two_lines: bool,
    /// The last block's tag; its exit code and token number.
    tag: usize,
    running: Option<usize>,
    /// The shell's prompt is drawn and waits.
    at_prompt: bool,
    /// Blocks whose prompt began inside a logical line (after zsh's
    /// mark): they have no count, and are lost at a change.
    mid: HashSet<usize>,
    /// The line each tag ran; tag 0 ran nothing.
    ran: Vec<String>,
    counts: BTreeMap<&'static str, usize>,
    tally: Tally,
}

impl Run {
    fn new(seed: u64) -> Self {
        let mut dice = Dice(seed);
        let cols = dice.pick(&WIDTHS);
        let rows = dice.pick(&HEIGHTS);
        let scrollback = dice.pick(&[0, 3, 10, 40, 200]);
        let two_lines = dice.below(2) == 0;
        Self {
            dice,
            state: TerminalState::new(cols, rows, scrollback, ResolvedTheme::default()),
            two_lines,
            tag: 0,
            running: None,
            at_prompt: false,
            mid: HashSet::new(),
            ran: vec![String::new()],
            counts: BTreeMap::new(),
            tally: Tally::default(),
        }
    }

    fn count(&mut self, kind: &'static str) {
        *self.counts.entry(kind).or_default() += 1;
    }

    fn step(&mut self) {
        match self.dice.below(16) {
            0..=4 => self.finished(),
            5 | 6 => self.change(None),
            7 => self.several_changes(),
            8 => self.full_screen(),
            9 => self.waiting_to_wrap(),
            10 => self.no_newline(),
            11 => self.moved_up(),
            12 => self.over_a_wrapped_line(),
            13 => self.same_header_below(),
            _ => self.odd_output(),
        }
    }

    /// Bytes to the terminal; an error logged is a rule broken.
    fn feed(&mut self, bytes: &[u8]) -> Vec<(Level, String)> {
        let ((), log) = logged(|| self.state.feed(bytes));
        self.tally.errors(&log);
        log
    }

    /// The prompt, unless it waits already; a block that starts where
    /// the row above runs on into it is one with no count.
    fn prompt(&mut self) {
        if std::mem::take(&mut self.at_prompt) {
            return;
        }
        let history = self.state.term.grid().history_size();
        let line = i64::from(self.state.term.grid().cursor.point.line.0);
        if line > -num::i64_from_usize(history) && self.state.row_wraps(line - 1) {
            self.mid.insert(self.tag + 1);
        }
        self.feed(&self.prompt_bytes());
    }

    fn prompt_bytes(&self) -> Vec<u8> {
        let first: &[u8] = if self.two_lines {
            b"/p (main)\r\n"
        } else {
            b""
        };
        [A, first, b"$ ", B].concat()
    }

    /// A command submitted, echoed and started: its tag.
    fn start(&mut self, line: Option<&str>) -> usize {
        self.prompt();
        self.tag += 1;
        let line = line.map_or_else(|| format!("c{}", self.tag), str::to_string);
        self.state.submitted(&line);
        self.feed(format!("{line}\r\n").as_bytes());
        self.ran.push(line);
        self.running = Some(self.tag);
        self.feed(C);
        self.tag
    }

    fn end(&mut self, tag: usize) {
        self.feed(&d(i32::try_from(tag).unwrap()));
        self.running = None;
    }

    fn token(&mut self, tag: usize) {
        self.feed(format!("t{tag}!\r\n").as_bytes());
    }

    /// A line of output of a length the width makes telling: wide
    /// characters and blanks among letters.
    fn body(&mut self) -> Vec<u8> {
        let cols = self.state.cols;
        let len = self.dice.pick(&[
            0,
            3,
            cols - 5,
            cols - 1,
            cols,
            cols + 1,
            2 * cols,
            3 * cols - 2,
        ]);
        let mut out = Vec::new();
        let mut width = 0;
        while width < len {
            let (text, cells) = match self.dice.below(8) {
                0 => ("漢", 2),
                1 => (" ", 1),
                _ => ("x", 1),
            };
            out.extend_from_slice(text.as_bytes());
            width += cells;
        }
        out
    }

    fn lines_of_output(&mut self, most: usize) {
        for _ in 0..self.dice.below(most + 1) {
            let body = self.body();
            self.feed(&[body.as_slice(), b"\r\n"].concat());
        }
    }

    fn read(&self) -> Before {
        oracle::record(
            &self.state,
            1 + usize::from(self.two_lines),
            self.running,
            &self.mid,
        )
    }

    fn check(&mut self, before: &Before, change: Change, log: &[(Level, String)]) {
        let context = Context {
            change,
            running: self.running,
            ran: &self.ran,
            log,
        };
        oracle::check(&self.state, before, &context, &mut self.tally);
    }
}

impl Run {
    /// A change of width, wider or narrower as asked, of rows too one
    /// time in four; then the checks. Nothing when no width is left
    /// that way.
    fn change(&mut self, wider: Option<bool>) {
        let cols = self.state.cols;
        let widths: Vec<usize> = WIDTHS
            .into_iter()
            .filter(|&to| to != cols && wider.is_none_or(|wider| (to > cols) == wider))
            .collect();
        if widths.is_empty() {
            return;
        }
        let to = widths[self.dice.below(widths.len())];
        let old_rows = self.state.rows;
        let rows = if self.dice.below(4) == 0 {
            self.dice.pick(&HEIGHTS)
        } else {
            old_rows
        };
        let full = self.state.term.grid().history_size() >= self.state.scrollback_cap;
        let before = self.read();
        let (resized, log) = logged(|| self.state.resize(to, rows));
        assert!(resized);
        self.tally.errors(&log);
        self.check(
            &before,
            if to > cols {
                Change::Wider
            } else {
                Change::Narrower
            },
            &log,
        );
        self.count(if to > cols { "wider" } else { "narrower" });
        if rows != old_rows {
            self.count("rows too");
        }
        if full {
            self.count("history full");
        }
        if self.at_prompt {
            self.redraw_prompt();
        }
    }

    /// Two to four changes in a row, nothing written between.
    fn several_changes(&mut self) {
        for _ in 0..self.dice.below(3) + 2 {
            self.change(None);
        }
        self.count("several changes in a row");
    }

    /// The prompt drawn again where it was, as zle does after a change
    /// of size: its marks with it, for no span is kept for a prompt
    /// still waiting.
    fn redraw_prompt(&mut self) {
        let up: &[u8] = if self.two_lines { b"\x1b[A" } else { b"" };
        self.feed(&[b"\r", up, b"\x1b[J", &self.prompt_bytes()].concat());
        self.count("prompt drawn again");
    }
}

#[test]
fn every_block_keeps_its_rows_or_is_lost_by_a_named_outcome() {
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    let mut tally = Tally::default();
    for seed in 0..200 {
        let mut run = Run::new(seed);
        for _ in 0..60 {
            run.step();
        }
        run.prompt();
        run.change(None);
        for (kind, count) in run.counts {
            *counts.entry(kind).or_default() += count;
        }
        tally.absorb(run.tally, seed);
    }
    println!("REFLOW GENERATED {counts:?}\n{tally:#?}");
    assert!(tally.wrong.is_empty(), "{tally:#?}");
    let floors = [
        ("finished", 3000),
        ("wider", 3000),
        ("narrower", 3000),
        ("rows too", 1200),
        ("history full", 2000),
        ("several changes in a row", 400),
        ("program started in one read", 250),
        ("program left in one read", 250),
        ("DECRC after a program", 100),
        ("prompt drawn again", 40),
        ("waiting to wrap", 500),
        ("no final newline", 500),
        ("CUP", 200),
        ("cursor up", 200),
        ("cursor past the text", 100),
        ("erase", 150),
        ("over a wrapped line, wider, with history", 300),
        ("two of one header under the cursor", 300),
        ("the prompt's first line printed", 150),
        ("tab", 300),
        ("8-bit CSI", 500),
    ];
    for (kind, floor) in floors {
        assert!(
            counts.get(kind).copied().unwrap_or(0) >= floor,
            "{kind}: {counts:?}"
        );
    }
    assert!(
        tally.placed >= 40_000 && tally.placed_below >= 1_000 && tally.whole >= 35_000,
        "{tally:?}"
    );
}

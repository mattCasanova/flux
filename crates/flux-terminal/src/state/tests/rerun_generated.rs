//! Long generated runs of what the pane sends and what a shell does
//! with it: lines, blanks and comments, lines the shell drops,
//! commands that run long and print much, prompts drawn again,
//! Ctrl+C, changes of width. At each command's start, its block
//! keeps the line that ran or none; after every step, a block's line
//! is one that was sent, whole, held by no other block, and on the
//! block whose rows echo it. Each kind of step is counted and held
//! to a floor, so the runs cannot pass by doing little.

use std::collections::{HashSet, VecDeque};

use super::*;
use crate::spans::Ran;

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
}

/// What the pane sent that the shell has not yet dealt with.
enum Sent {
    /// A command.
    Line(String),
    /// A blank line or a comment.
    Nothing(&'static str),
    /// A line the shell drops with no mark (bash's `!nosuch`).
    Dropped(String),
}

/// How often each kind of step was taken, and what the blocks kept.
#[derive(Debug, Default)]
struct Counts {
    lines: usize,
    blanks: usize,
    dropped: usize,
    starts: usize,
    long_runs: usize,
    redraws: usize,
    interrupts: usize,
    widths: usize,
    floods: usize,
    kept: usize,
    not_kept: usize,
    /// Starts that came with no prompt before them.
    headerless: usize,
    /// Blocks whose first row was read against their line.
    headers: usize,
}

impl Counts {
    fn add(&mut self, run: &Self) {
        let pairs = [
            (&mut self.lines, run.lines),
            (&mut self.blanks, run.blanks),
            (&mut self.dropped, run.dropped),
            (&mut self.starts, run.starts),
            (&mut self.long_runs, run.long_runs),
            (&mut self.redraws, run.redraws),
            (&mut self.interrupts, run.interrupts),
            (&mut self.widths, run.widths),
            (&mut self.floods, run.floods),
            (&mut self.kept, run.kept),
            (&mut self.not_kept, run.not_kept),
            (&mut self.headerless, run.headerless),
            (&mut self.headers, run.headers),
        ];
        for (total, more) in pairs {
            *total += more;
        }
    }
}

struct Run {
    state: TerminalState,
    dice: Dice,
    /// Sent, in order, and not yet taken by the shell.
    queue: VecDeque<Sent>,
    /// A command runs: the program has the keys, nothing is sent.
    running: bool,
    /// The shell has started on what was sent and more waits: it
    /// runs the rest back to back, quicker than a person types, so
    /// nothing more is sent until it has.
    draining: bool,
    /// Every line sent.
    sent: HashSet<String>,
    next: usize,
    counts: Counts,
}

const NOTHING: [&str; 4] = ["   ", "# note", "  # c", "\t"];

impl Run {
    fn new(seed: u64) -> Self {
        let mut state = TerminalState::new(60, 12, 40, ResolvedTheme::default());
        state.feed(b"\x1b]7;file://h/tmp\x1b\\");
        let mut run = Self {
            state,
            dice: Dice(seed),
            queue: VecDeque::new(),
            running: false,
            draining: false,
            sent: HashSet::new(),
            next: 0,
            counts: Counts::default(),
        };
        run.prompt();
        run
    }

    fn feed(&mut self, bytes: &[u8]) {
        self.state.feed(bytes);
    }

    fn prompt(&mut self) {
        self.feed(A);
        self.feed(b"$ ");
        self.feed(B);
    }

    /// The prompt drawn again over itself, as zle does.
    fn redraw(&mut self) {
        self.feed(b"\r\x1b[K");
        self.prompt();
    }

    /// One step, picked by the dice; then the blocks are checked.
    fn step(&mut self) {
        match self.dice.below(16) {
            0..=3 => self.send_line(),
            4 => self.send_nothing(),
            5 => self.send_dropped(),
            6..=9 => self.shell_takes_one(),
            10 | 11 => self.command_ends(),
            12 => self.redraw_or_interrupt(),
            13 => self.change_width(),
            _ => self.flood(),
        }
        self.check();
    }

    /// Whether something is sent now: the box has the keys (no
    /// command runs, and the shell is not working through lines sent
    /// before), and mostly what was sent last has been taken.
    fn may_send(&mut self) -> bool {
        !self.running && !self.draining && (self.queue.is_empty() || self.dice.below(4) == 0)
    }

    /// Whether a line is sent now: as [`Self::may_send`], and no
    /// blank or comment waits before it: bash's start for the blank
    /// would take the line (known and left, in `spans/ran.rs`).
    fn may_send_a_line(&mut self) -> bool {
        self.may_send()
            && !self
                .queue
                .iter()
                .any(|sent| matches!(sent, Sent::Nothing(_)))
    }

    /// The pane sends a command, a few words or a line that wraps.
    fn send_line(&mut self) {
        if !self.may_send_a_line() {
            return;
        }
        let line = format!("cmd{}{}", self.next, " y".repeat(self.dice.below(50)));
        self.next += 1;
        self.state.submitted(&line);
        self.sent.insert(line.clone());
        self.queue.push_back(Sent::Line(line));
        self.counts.lines += 1;
    }

    fn send_nothing(&mut self) {
        if !self.may_send() {
            return;
        }
        let text = NOTHING[self.dice.below(NOTHING.len())];
        self.state.submitted(text);
        self.queue.push_back(Sent::Nothing(text));
        self.counts.blanks += 1;
    }

    fn send_dropped(&mut self) {
        if !self.may_send_a_line() {
            return;
        }
        let line = format!("!nosuch{}", self.next);
        self.next += 1;
        self.state.submitted(&line);
        self.sent.insert(line.clone());
        self.queue.push_back(Sent::Dropped(line));
        self.counts.dropped += 1;
    }

    /// The shell takes the oldest thing sent: runs a command (to its
    /// end, or on and on), runs nothing for a blank (as zsh, fish or
    /// bash do), or drops a line with no mark.
    fn shell_takes_one(&mut self) {
        if self.running {
            return;
        }
        let next = self.queue.pop_front();
        self.draining = !self.queue.is_empty();
        match next {
            Some(Sent::Line(line)) => self.start(&line),
            Some(Sent::Nothing(text)) => self.run_nothing(text),
            Some(Sent::Dropped(line)) => {
                self.feed(format!("{line}\r\nevent not found\r\n").as_bytes());
                self.prompt();
            }
            None => {}
        }
    }

    /// The shell echoes `line` and starts it: the block it opens
    /// keeps `line` or none.
    fn start(&mut self, line: &str) {
        self.feed(format!("{line}\r\n").as_bytes());
        self.feed(C);
        self.counts.starts += 1;
        let opened = self.state.tracker.entries().last().unwrap();
        self.counts.headerless += usize::from(opened.span.prompt_end.is_none());
        match &opened.ran {
            Ran::Kept { line: kept, .. } if kept == line => self.counts.kept += 1,
            Ran::NotKept => self.counts.not_kept += 1,
            other => panic!("the block that ran {line:?} keeps {other:?}"),
        }
        self.feed(format!("{line} said\r\n").as_bytes());
        if self.dice.below(3) == 0 {
            self.running = true;
            self.counts.long_runs += 1;
        } else {
            self.end();
        }
    }

    fn end(&mut self) {
        self.feed(&d(0));
        self.prompt();
        self.running = false;
    }

    /// A blank or a comment: zsh closes the prompt with no start
    /// (`D`); fish only draws its prompt again; bash, and zsh for a
    /// comment, start and end a command that is no line sent.
    fn run_nothing(&mut self, text: &str) {
        self.feed(format!("{text}\r\n").as_bytes());
        match self.dice.below(3) {
            0 => self.feed(&d(0)),
            1 => {}
            _ => {
                self.feed(C);
                let ran = &self.state.tracker.entries().last().unwrap().ran;
                assert_eq!(*ran, Ran::NotKept, "the start of {text:?}");
                self.feed(&d(0));
            }
        }
        self.prompt();
    }

    fn command_ends(&mut self) {
        if self.running {
            self.end();
        }
    }

    /// The prompt drawn again where it was (a transient prompt, a
    /// redraw), or Ctrl+C from the box: the shell drops all it was
    /// sent and draws a new prompt, closing the old one (zsh) or not
    /// (fish).
    fn redraw_or_interrupt(&mut self) {
        if self.running {
            return;
        }
        if self.dice.below(2) == 0 {
            self.redraw();
            self.counts.redraws += 1;
            return;
        }
        self.state.forget_submitted();
        self.queue.clear();
        self.draining = false;
        self.feed(b"^C\r\n");
        if self.dice.below(2) == 0 {
            self.feed(&d(130));
        }
        self.prompt();
        self.counts.interrupts += 1;
    }

    /// A new width. At a prompt the shell mostly draws it again;
    /// when it does not, the next command starts with no prompt.
    fn change_width(&mut self) {
        let cols = 20 + self.dice.below(80);
        self.state.resize(cols, 12);
        if !self.running && self.dice.below(4) != 0 {
            self.redraw();
        }
        self.counts.widths += 1;
    }

    /// A running command prints, enough at times to push its first
    /// rows, and older blocks, out of the scrollback.
    fn flood(&mut self) {
        if !self.running {
            return;
        }
        for i in 0..self.dice.below(60) {
            self.feed(format!("row {i}\r\n").as_bytes());
        }
        self.counts.floods += 1;
    }

    /// Every block's line was sent, whole; no two blocks hold one;
    /// and a block whose first row is still there echoes its line.
    fn check(&mut self) {
        let history = self.state.term.grid().history_size();
        let top = -num::i64_from_usize(history);
        let mut held = HashSet::new();
        for entry in self.state.tracker.entries() {
            let Ran::Kept { line, folder } = &entry.ran else {
                continue;
            };
            assert!(self.sent.contains(line), "{line:?} was never sent");
            assert!(held.insert(line), "two blocks hold {line:?}");
            assert_eq!(folder.as_deref(), Some(std::path::Path::new("/tmp")));
            let first = self.state.tracker.line(history, entry.span.prompt_start);
            if entry.span.prompt_end.is_some() && first >= top {
                let header = self.state.logical_line_text(first);
                assert_eq!(header, format!("$ {line}"), "the block that keeps {line:?}");
                self.counts.headers += 1;
            }
        }
    }
}

#[test]
fn a_block_keeps_only_the_line_it_ran() {
    let mut total = Counts::default();
    for seed in 1..=24 {
        let mut run = Run::new(seed);
        for _ in 0..300 {
            run.step();
        }
        total.add(&run.counts);
    }
    let floors = [
        (total.lines, 450),
        (total.blanks, 120),
        (total.dropped, 90),
        (total.starts, 380),
        (total.long_runs, 120),
        (total.redraws, 110),
        (total.interrupts, 110),
        (total.widths, 300),
        (total.floods, 150),
        (total.kept, 200),
        (total.not_kept, 170),
        (total.headerless, 20),
        (total.headers, 5000),
    ];
    for (count, floor) in floors {
        assert!(count >= floor, "{total:?}");
    }
}

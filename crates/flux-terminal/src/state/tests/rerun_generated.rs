//! Long generated runs of a model shell and what the pane sends it.
//! The shell has a line of its own and reads its input when it is
//! ready, so what it runs is that line with what was sent added:
//! keys typed while a command ran, a line Ctrl+P recalled, lines sent
//! raw that run one by one. Blanks and comments start a command in
//! bash and not in zsh or fish; `cd` moves it; prompts are of two
//! lines or one; the same lines come again; the width changes with
//! the scrollback full. Each command prints its own number, so its
//! rows can be told after a change of width. At each start, and
//! after every step, a block that keeps a line holds exactly the
//! line the model shell ran on its rows, in the folder it ran in.
//! Each kind of step is counted and held to a floor, so the runs
//! cannot pass by doing little.
//!
//! Left out, as roads to a wrong line still open: a key from the box
//! sent behind a line the shell has not read, and keys typed after
//! an Enter typed ahead (each outlives the start before it; see
//! `box_key` and `may_type_ahead`); and a line sent between one
//! command's end and the start of a line queued before it (the shell
//! here reads what waits as soon as it draws its prompt).

mod shell;

use std::collections::VecDeque;
use std::path::PathBuf;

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

    fn pick<T: Copy>(&mut self, from: &[T]) -> T {
        from[self.below(from.len())]
    }
}

/// Which shell the model is, for what it marks of a blank line and a
/// Ctrl+C at its prompt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Flavor {
    Bash,
    Zsh,
    Fish,
}

/// What reached the shell's input and has not been read.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Input {
    /// Text typed or sent raw: it goes onto the shell's line.
    Text(String),
    /// A paste the shell takes onto its line whole.
    Paste(String),
    /// Enter: the shell runs its line.
    Enter,
    /// Ctrl+C at the prompt: the shell drops its line.
    Interrupt,
    /// Ctrl+P: the shell's line becomes the last line it ran.
    Recall,
}

/// How often each kind of step was taken, and what the blocks kept.
#[derive(Debug, Default)]
struct Counts {
    submits: usize,
    several_raw: usize,
    several_whole: usize,
    blanks: usize,
    dropped: usize,
    empty_enters: usize,
    box_keys: usize,
    typed_ahead: usize,
    pastes: usize,
    interrupted: usize,
    starts: usize,
    /// Starts whose line was not one submit as sent.
    mixed: usize,
    long_runs: usize,
    redraws: usize,
    widths: usize,
    /// Narrowings with the scrollback full.
    cut: usize,
    floods: usize,
    kept: usize,
    not_kept: usize,
    /// Starts that came with no prompt before them.
    headerless: usize,
    /// Kept blocks read against the run on their rows.
    checked: usize,
}

impl Counts {
    fn fields(&mut self) -> [&mut usize; 21] {
        [
            &mut self.submits,
            &mut self.several_raw,
            &mut self.several_whole,
            &mut self.blanks,
            &mut self.dropped,
            &mut self.empty_enters,
            &mut self.box_keys,
            &mut self.typed_ahead,
            &mut self.pastes,
            &mut self.interrupted,
            &mut self.starts,
            &mut self.mixed,
            &mut self.long_runs,
            &mut self.redraws,
            &mut self.widths,
            &mut self.cut,
            &mut self.floods,
            &mut self.kept,
            &mut self.not_kept,
            &mut self.headerless,
            &mut self.checked,
        ]
    }

    fn add(&mut self, run: &mut Self) {
        for (total, more) in self.fields().into_iter().zip(run.fields()) {
            *total += *more;
        }
    }
}

/// A command the model shell has running.
struct Running {
    /// It reads its input, as `cat` or an editor does: what is typed
    /// goes to it and not to the shell.
    eats: bool,
    /// The folder it moves the shell to when it ends (`cd`).
    moves_to: Option<String>,
}

const SCROLLBACK: usize = 40;
const ROWS: usize = 12;

/// Commands the pane submits: the same ones come again.
const LINES: [&str; 10] = [
    "ls",
    "ls",
    "make",
    "pwd",
    "git status",
    "echo hi",
    "cd /a",
    "cd /b",
    "cd /tmp",
    "ls -l",
];
const NOTHING: [&str; 4] = ["   ", "# note", "  # c", "\t"];
const TYPED: [&str; 4] = ["git st", "ls", "x", "q"];

struct Run {
    state: TerminalState,
    dice: Dice,
    flavor: Flavor,
    two_lines: bool,
    /// The shell asks for pastes bracketed at its prompt.
    bracketed: bool,
    /// Written to the shell and not yet read.
    input: VecDeque<Input>,
    /// The shell's own line, as far as it has read.
    line: String,
    /// The shell's line holds more than one submit as sent.
    line_mixed: bool,
    history: Vec<String>,
    cwd: String,
    running: Option<Running>,
    /// What each command the shell started ran, by its number: the
    /// line and the folder, or `None` for a start that ran no line.
    runs: Vec<Option<(String, PathBuf)>>,
    counts: Counts,
}

impl Run {
    fn new(seed: u64) -> Self {
        let flavor = [Flavor::Bash, Flavor::Zsh, Flavor::Fish][usize::try_from(seed % 3).unwrap()];
        let mut run = Self {
            state: TerminalState::new(60, ROWS, SCROLLBACK, ResolvedTheme::default()),
            dice: Dice(seed),
            flavor,
            two_lines: seed % 2 == 1,
            bracketed: !seed.is_multiple_of(5),
            input: VecDeque::new(),
            line: String::new(),
            line_mixed: false,
            history: Vec::new(),
            cwd: "/tmp".into(),
            running: None,
            runs: Vec::new(),
            counts: Counts::default(),
        };
        run.folder_and_prompt();
        run
    }

    fn feed(&mut self, bytes: &[u8]) {
        self.state.feed(bytes);
    }

    /// One step, picked by the dice; then the blocks are checked.
    fn step(&mut self) {
        let box_has_keys = !self.state.is_executing();
        match (self.dice.below(24), box_has_keys) {
            (0..=5, true) => self.submit_a_command(),
            (6, true) => self.submit_several(),
            (7, true) => self.submit_nothing(),
            (8, true) if self.dice.below(2) == 0 => self.submit_dropped(),
            (9, true) if self.dice.below(2) == 0 => self.empty_enter(),
            (10, true) => self.box_key(),
            (0 | 1, false) => self.type_ahead(),
            (2, false) => self.paste_to_program(),
            (3, false) if self.dice.below(2) == 0 => self.interrupt_program(),
            (4..=6, false) | (15 | 16, _) => self.command_ends(),
            (11..=14, _) => self.shell_reads(),
            (17, _) => self.redraw(),
            (18 | 19, _) => self.change_width(),
            _ => self.flood(),
        }
        self.check();
    }

    /// Whether the person sends more now: mostly once the shell has
    /// read what came before, at times before.
    fn may_send(&mut self) -> bool {
        self.input.is_empty() || (self.input.len() < 4 && self.dice.below(5) == 0)
    }

    /// The box submits `line`, as `Pane::submit` does: one line, or
    /// several in one paste the shell takes whole, is kept; several
    /// sent raw are not.
    fn submit(&mut self, line: &str) {
        let several = line.contains('\n');
        let whole = !several || self.state.is_bracketed_paste();
        if several && whole {
            self.input.push_back(Input::Paste(line.into()));
        } else {
            for (index, part) in line.split('\n').enumerate() {
                if index > 0 {
                    self.input.push_back(Input::Enter);
                }
                self.input.push_back(Input::Text(part.into()));
            }
        }
        self.input.push_back(Input::Enter);
        if whole {
            self.state.submitted(line);
        } else {
            self.state.next_start_unknown();
        }
    }

    fn submit_a_command(&mut self) {
        if !self.may_send() {
            return;
        }
        let line = if self.dice.below(8) == 0 {
            format!("echo{}", " y".repeat(10 + self.dice.below(40)))
        } else {
            self.dice.pick(&LINES).to_string()
        };
        self.submit(&line);
        self.counts.submits += 1;
    }

    fn submit_several(&mut self) {
        if !self.may_send() {
            return;
        }
        let line = format!("{}\n{}", self.dice.pick(&LINES), self.dice.pick(&LINES));
        if self.state.is_bracketed_paste() {
            self.counts.several_whole += 1;
        } else {
            self.counts.several_raw += 1;
        }
        self.submit(&line);
    }

    fn submit_nothing(&mut self) {
        if !self.may_send() {
            return;
        }
        let text = self.dice.pick(&NOTHING);
        self.submit(text);
        self.counts.blanks += 1;
    }

    /// A line the shell drops with no mark (bash's `!nosuch`).
    fn submit_dropped(&mut self) {
        if !self.may_send() {
            return;
        }
        self.submit("!nosuch");
        self.counts.dropped += 1;
    }

    /// Enter on an empty box at a prompt with marks: nothing is sent,
    /// and what waits becomes unknown.
    fn empty_enter(&mut self) {
        self.state.next_start_unknown();
        self.counts.empty_enters += 1;
    }

    /// A control key from the box at a prompt (`Pane::send`): Ctrl+C
    /// or Ctrl+P. Sent only with nothing unread before it: a key
    /// behind a line the shell has not read outlives that line's
    /// start, an open road (H1, sent to the lead).
    fn box_key(&mut self) {
        if !self.input.is_empty() {
            return;
        }
        self.state.next_start_unknown();
        let key = if self.dice.below(2) == 0 {
            Input::Interrupt
        } else {
            Input::Recall
        };
        self.input.push_back(key);
        self.counts.box_keys += 1;
    }

    /// Whether more may be typed to a running command: not after an
    /// Enter typed ahead, whose start would leave the rest on the
    /// shell's line for the next command, an open road (H1, sent to
    /// the lead).
    fn may_type_ahead(&self) -> bool {
        !self.input.contains(&Input::Enter)
    }

    /// Keys typed while a command runs (`Pane::send`): a few letters,
    /// at times with an Enter.
    fn type_ahead(&mut self) {
        if !self.may_type_ahead() {
            return;
        }
        self.state.next_start_unknown();
        self.input
            .push_back(Input::Text(self.dice.pick(&TYPED).into()));
        if self.dice.below(3) == 0 {
            self.input.push_back(Input::Enter);
        }
        self.counts.typed_ahead += 1;
    }

    /// A paste while a command runs (`Pane::paste`): the shell turned
    /// bracketed pastes off to run it, so it goes raw.
    fn paste_to_program(&mut self) {
        if !self.may_type_ahead() {
            return;
        }
        self.state.next_start_unknown();
        self.input
            .push_back(Input::Text(self.dice.pick(&TYPED).into()));
        self.counts.pastes += 1;
    }

    /// Ctrl+C to a running command (`Pane::send`): the signal ends it
    /// and throws away what was typed and not read.
    fn interrupt_program(&mut self) {
        if self.running.is_none() {
            return;
        }
        self.state.next_start_unknown();
        self.input.clear();
        self.feed(b"^C\r\n");
        self.end(130);
        self.counts.interrupted += 1;
    }

    /// A new width. At a prompt with nothing on its line the shell
    /// mostly draws the prompt again; when it does not, the next
    /// command starts with no prompt.
    fn change_width(&mut self) {
        let cols = 20 + self.dice.below(80);
        let full = self.state.term.grid().history_size() >= SCROLLBACK;
        self.counts.cut += usize::from(full && cols < self.state.cols);
        self.state.resize(cols, ROWS);
        if self.dice.below(4) != 0 {
            self.redraw();
        }
        self.counts.widths += 1;
    }

    /// A block that keeps a line holds the line the shell ran on its
    /// rows, in the folder it ran in. Its rows are told by the first
    /// number printed on them; a block whose first row has left the
    /// scrollback is not read.
    fn check(&mut self) {
        let history = self.state.term.grid().history_size();
        let top = -num::i64_from_usize(history);
        let bottom = num::i64_from_usize(ROWS);
        for entry in self.state.tracker.entries() {
            let Ran::Kept { line, folder } = &entry.ran else {
                continue;
            };
            let first = self.state.tracker.line(history, entry.span.prompt_start);
            if first < top {
                continue;
            }
            let last = entry.span.end.map_or(bottom, |end| {
                self.state.tracker.line(history, end).min(bottom)
            });
            let number = (first..last).find_map(|row| {
                let text = self.state.row_text(num::i32_from_i64(row));
                text.strip_prefix("out ")?
                    .split(' ')
                    .next()?
                    .parse::<usize>()
                    .ok()
            });
            let ran = number
                .and_then(|number| self.runs.get(number))
                .cloned()
                .flatten();
            let ran = ran.map(|(line, folder)| (line, Some(folder)));
            let kept = Some((line.clone(), folder.clone()));
            assert_eq!(
                kept, ran,
                "the block on row {first} (run {number:?}) keeps a line the shell did not run there"
            );
            self.counts.checked += 1;
        }
    }
}

#[test]
fn a_block_keeps_only_the_line_the_shell_ran() {
    let mut total = Counts::default();
    for seed in 1..=30 {
        let mut run = Run::new(seed);
        for _ in 0..400 {
            run.step();
        }
        total.add(&mut run.counts);
    }
    let floors = [
        (total.submits, 720),
        (total.several_raw, 25),
        (total.several_whole, 100),
        (total.blanks, 120),
        (total.dropped, 70),
        (total.empty_enters, 170),
        (total.box_keys, 85),
        (total.typed_ahead, 95),
        (total.pastes, 50),
        (total.interrupted, 25),
        (total.starts, 930),
        (total.mixed, 85),
        (total.long_runs, 320),
        (total.redraws, 730),
        (total.widths, 770),
        (total.cut, 300),
        (total.floods, 500),
        (total.kept, 310),
        (total.not_kept, 620),
        (total.headerless, 90),
        (total.checked, 11000),
    ];
    for (count, floor) in floors {
        assert!(count >= floor, "{total:?}");
    }
}

//! Long generated runs of a model shell and what the pane sends it.
//! The shell has a line of its own and reads its input when it is
//! ready, so what it runs is that line with what was sent added:
//! keys typed while a command ran, Enter among them, a line Ctrl+P
//! recalled, lines sent raw that run one by one. Ctrl+C throws away
//! at once what was not read, and the shell's line when the shell
//! next acts, which it marks as each does (`shell.rs`); a line may be
//! submitted before then. Ctrl+L draws the screen again. Some
//! commands are full-screen programs, which read every key. Blanks
//! and comments start a command in bash and not in zsh or fish. `cd`
//! moves the shell, and at times a command's end and the folder
//! said after it come apart, with a line submitted between them.
//! Prompts are of two lines or one; the same lines come again; the
//! width changes with the scrollback full. Each command prints its
//! own number, so its rows can be told after a change of width. At
//! each start, and after every step, a block that keeps a line holds
//! exactly the line the model shell ran on its rows, in the folder
//! it ran in. Each kind of step is counted and held to a floor, so
//! the runs cannot pass by doing little.
//!
//! Left out, by decision, as the one road to a wrong line still
//! open: a line submitted after one command's end and before the
//! shell reads input sent before that end. The shell here reads what
//! waits as soon as it draws its prompt.
//! Left out as known and left: a full-screen program that quits with
//! keys unread, and a terminal whose Ctrl+C is not its interrupt key.

mod pane;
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
    /// Ctrl+C at the prompt: the shell drops its line, and marks it.
    Interrupt,
    /// Ctrl+P: the shell's line becomes the last line it ran.
    Recall,
    /// Ctrl+L: the shell clears the screen and draws its prompt.
    ClearScreen,
}

/// How often each kind of step was taken, and what the blocks kept.
#[derive(Debug, Default)]
struct Counts {
    submits: usize,
    several_raw: usize,
    several_whole: usize,
    blanks: usize,
    /// `!` lines, and of those, lines the shell put back.
    dropped: usize,
    put_back: usize,
    box_keys: usize,
    /// Box keys sent behind input the shell had not read.
    keys_behind: usize,
    typed_ahead: usize,
    /// Keys typed after an Enter typed ahead.
    past_enter: usize,
    pastes: usize,
    interrupted: usize,
    full_screen: usize,
    /// Keys and pastes a full-screen program read.
    eaten: usize,
    clears: usize,
    /// Lines submitted after Ctrl+C at a prompt, before the shell
    /// acted on it.
    behind_interrupt: usize,
    /// Lines submitted between a command's end and the folder said
    /// after it, and of those, after a `cd`.
    before_folder: usize,
    moved_before_folder: usize,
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
    fn fields(&mut self) -> [&mut usize; 29] {
        [
            &mut self.submits,
            &mut self.several_raw,
            &mut self.several_whole,
            &mut self.blanks,
            &mut self.dropped,
            &mut self.put_back,
            &mut self.box_keys,
            &mut self.keys_behind,
            &mut self.typed_ahead,
            &mut self.past_enter,
            &mut self.pastes,
            &mut self.interrupted,
            &mut self.full_screen,
            &mut self.eaten,
            &mut self.clears,
            &mut self.behind_interrupt,
            &mut self.before_folder,
            &mut self.moved_before_folder,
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
    /// It is a full-screen program, on the alternate screen: it
    /// reads every key at once.
    full_screen: bool,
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

/// What the model shell is, for a whole run.
struct Shell {
    flavor: Flavor,
    /// Its prompt has the folder on a line of its own.
    two_lines: bool,
    /// It asks for pastes bracketed at its prompt.
    bracketed: bool,
}

struct Run {
    state: TerminalState,
    dice: Dice,
    shell: Shell,
    /// Written to the shell and not yet read.
    input: VecDeque<Input>,
    /// The shell's own line, as far as it has read.
    line: String,
    /// The shell's line holds more than one submit as sent.
    line_mixed: bool,
    /// A command has ended and the shell has not yet said its folder
    /// and drawn its prompt: bash and zsh write them apart from the
    /// end, and Flux can read them apart.
    prompt_due: bool,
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
            shell: Shell {
                flavor,
                two_lines: seed % 2 == 1,
                bracketed: !seed.is_multiple_of(5),
            },
            input: VecDeque::new(),
            line: String::new(),
            line_mixed: false,
            prompt_due: false,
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
        if self.prompt_due {
            self.prompt_comes();
            self.check();
            return;
        }
        let box_has_keys = !self.state.is_executing();
        match (self.dice.below(24), box_has_keys) {
            (0..=5, true) => self.submit_a_command(),
            (6, true) => self.submit_several(),
            (7, true) => self.submit_nothing(),
            (8, true) if self.dice.below(2) == 0 => self.submit_dropped(),
            (9 | 10, true) if self.dice.below(2) == 0 => self.box_key(),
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

    /// A full-screen program runs.
    fn full_screen(&self) -> bool {
        self.running
            .as_ref()
            .is_some_and(|running| running.full_screen)
    }

    /// A block that keeps a line holds the line the shell ran on its
    /// rows, in the folder it ran in. Its rows are told by the first
    /// number printed on them; a block whose first row has left the
    /// scrollback is not read, nor are the blocks while the alternate
    /// screen hides them.
    fn check(&mut self) {
        if self.state.is_alt_screen() {
            return;
        }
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
        (total.submits, 850),
        (total.several_raw, 30),
        (total.several_whole, 115),
        (total.blanks, 135),
        (total.dropped, 75),
        (total.put_back, 40),
        (total.box_keys, 365),
        (total.keys_behind, 250),
        (total.typed_ahead, 120),
        (total.past_enter, 40),
        (total.pastes, 63),
        (total.interrupted, 24),
        (total.full_screen, 80),
        (total.eaten, 65),
        (total.clears, 90),
        (total.behind_interrupt, 40),
        (total.before_folder, 140),
        (total.moved_before_folder, 15),
        (total.starts, 990),
        (total.mixed, 125),
        (total.long_runs, 325),
        (total.redraws, 780),
        (total.widths, 830),
        (total.cut, 285),
        (total.floods, 510),
        (total.kept, 320),
        (total.not_kept, 670),
        (total.headerless, 113),
        (total.checked, 13500),
    ];
    for (count, floor) in floors {
        assert!(count >= floor, "{total:?}");
    }
}

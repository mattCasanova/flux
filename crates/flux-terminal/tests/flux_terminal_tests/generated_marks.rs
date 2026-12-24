use flux_math::{GridSize, RowsUp};
use flux_paneframe::Latest;
use flux_terminal::Terminal;

use crate::generated::{END_OF_LINE, SEEDS, any_size, written};
use crate::helpers::{Dice, setup};
use crate::marks::{nonce, ours};
use crate::strips::heights;

// The proof that marks change nothing a person sees. The program of
// `generated.rs` is now commands: between them its shell sends marks,
// draws a prompt and echoes a line. One terminal reads the marks and
// takes the rows before each off its screen. The other is fed the same
// bytes with no nonce to read them by. After every write, every new
// size and every scroll the two takes are held equal, and so is each
// frame in them: rows, cursor, and the part of a row off the top.
//
// The shell is one that ends its command's last line, as zsh does. The
// cases where the two rightly differ are in `marks_view.rs`.

const SPLITS: u64 = 0x5911_7000;

struct Two {
    marked: Terminal,
    plain: Terminal,
    size: GridSize,
    // Whether the cursor's row goes on from the row above it, as the
    // last frame had it, or may.
    goes_on: bool,
    behind: bool,
    // Whether a command runs, as its marks say it. Those sent with the
    // main screen behind the other are followed once it is back.
    runs: bool,
    waits: Vec<bool>,
    splits: Dice,
    steps: Vec<String>,
}

impl Two {
    fn new(size: GridSize, seed: u64) -> Self {
        Self {
            marked: Terminal::new(size, setup().with_nonce(nonce())),
            plain: Terminal::new(size, setup()),
            size,
            goes_on: false,
            behind: false,
            runs: false,
            waits: Vec::new(),
            splits: Dice::new(seed ^ SPLITS),
            steps: vec![format!("seed {seed}, {size:?}")],
        }
    }

    // The shell sends a prompt. With the main screen behind the other one
    // it is put back for it, and nothing puts back the one of the pane
    // that reads no marks.
    fn prompt(&mut self, bytes: &[u8]) {
        if self.behind {
            assert_eq!(self.plain.feed(MAIN), b"");
            self.main_is_back();
        }
        self.runs = false;
        self.write(bytes);
    }

    fn start(&mut self, typed: &str) {
        self.a_command_runs(true);
        self.write([typed, &ours("C", "")].concat().as_bytes());
    }

    fn end(&mut self) {
        self.a_command_runs(false);
        self.write(ours("D;1", "ms=5;").as_bytes());
    }

    fn a_command_runs(&mut self, runs: bool) {
        if self.behind {
            self.waits.push(runs);
        } else {
            self.runs = runs;
        }
    }

    fn alternate(&mut self) {
        self.behind = true;
        self.write(b"\x1b[?1049h\x1b[Hdrawn\r\nthere");
    }

    fn main(&mut self) {
        self.main_is_back();
        self.write(MAIN);
    }

    fn main_is_back(&mut self) {
        self.behind = false;
        self.runs = self.waits.drain(..).next_back().unwrap_or(self.runs);
    }

    fn write(&mut self, bytes: &[u8]) {
        let at = self.splits.roll(bytes.len() + 1);
        for part in [&bytes[..at], &bytes[at..]] {
            assert_eq!(self.marked.feed(part), b"");
            assert_eq!(self.plain.feed(part), b"");
        }
        let text = String::from_utf8_lossy(bytes).into_owned();
        self.steps.push(format!("{text:?}"));
        self.are_alike();
    }

    // Not the library's own case, a cursor's row joined above the
    // screen's first (`library.rs`): there the line is ended first.
    fn resize(&mut self, size: GridSize) {
        if self.goes_on && size.columns > self.size.columns {
            self.write(END_OF_LINE);
        }
        self.size = size;
        let sevenths = u8::try_from(self.splits.roll(7)).expect("under seven");
        let over = f32::from(sevenths) / 7.0;
        self.marked.resize_in_pane(size, heights(over, 0.0));
        self.plain.resize_in_pane(size, heights(over, 0.0));
        self.steps.push(format!("{size:?} and {over}"));
        self.are_alike();
    }

    fn scroll(&mut self, dice: &mut Dice) {
        let quarters = u16::try_from(dice.roll(80)).expect("under 80");
        let rows = f32::from(quarters) / 4.0 - 8.0;
        self.marked.scroll(RowsUp::new(rows));
        self.plain.scroll(RowsUp::new(rows));
        self.steps.push(format!("(scrolled {rows})"));
        self.are_alike();
    }

    fn rest(&mut self) {
        self.marked.rest();
        self.plain.rest();
        self.steps.push("(at rest)".to_owned());
        self.are_alike();
    }

    fn are_alike(&mut self) {
        let steps = self.steps.join(" ");
        let plain = self.plain.latest();
        let marked = self.marked.latest();
        let newest = self
            .marked
            .blocks()
            .filter(|block| block.command().is_some())
            .last()
            .map(|block| block.id());
        let runs = newest.filter(|_| self.runs);
        assert_eq!(runs.is_some(), self.runs, "{steps}");
        assert_eq!(marked.running, runs, "{steps}");
        // The one thing only marks tell.
        let marked = Latest {
            running: None,
            ..marked
        };
        assert_eq!(marked, plain, "{steps}");
        let Some(frame) = plain.frame else {
            return;
        };
        self.goes_on = frame.cursor().is_none_or(|cursor| {
            usize::from(cursor.row())
                .checked_sub(1)
                .is_none_or(|above| frame.rows()[above].wraps())
        });
    }
}

const TYPED: [&str; 4] = ["ls", "a longer line of words", "\u{6f22}\u{6f22}x", "v"];
const CLEAR: &str = "\x1b[H\x1b[2J";
const MAIN: &[u8] = b"\x1b[?1049l";

// The command that runs ends, and a line is typed at a prompt, with
// what may come between: a job's notice, Ctrl+C, Ctrl+L, a new size.
// Then what it runs starts.
fn next_command(two: &mut Two, dice: &mut Dice) {
    two.write(END_OF_LINE);
    two.end();
    if dice.roll(4) == 0 {
        two.write(b"[1]  + done\r\n");
    }
    let prompt = [&ours("A", ""), "\x1b[m> ", &ours("B", ""), "typed"].concat();
    two.prompt(prompt.as_bytes());
    match dice.roll(6) {
        0 => two.prompt(["\r\n", &prompt].concat().as_bytes()),
        1 => two.write([CLEAR, "> typed"].concat().as_bytes()),
        2 => two.resize(any_size(dice)),
        _ => {}
    }
    let typed = TYPED[dice.roll(TYPED.len())];
    two.start(&[typed, "\r\n"].concat());
}

// It draws on the alternate screen, and now and then dies there: then
// its end is sent with the main one behind, and the prompt after it puts
// that back. Now and then no prompt comes between it and the next start.
fn on_the_alternate_screen(two: &mut Two, dice: &mut Dice) {
    two.write(END_OF_LINE);
    two.alternate();
    match dice.roll(4) {
        0..=1 => next_command(two, dice),
        2 => {
            two.end();
            two.start("");
        }
        _ => {}
    }
    if dice.roll(2) == 0 {
        two.resize(any_size(dice));
    }
    two.main();
}

fn run(seed: u64) -> usize {
    let mut dice = Dice::new(seed);
    let mut two = Two::new(any_size(&mut dice), seed);
    for _ in 0..=dice.roll(16) {
        match dice.roll(10) {
            0..=2 => two.resize(any_size(&mut dice)),
            3..=5 => next_command(&mut two, &mut dice),
            6 => on_the_alternate_screen(&mut two, &mut dice),
            _ => two.write(written(&mut dice).as_bytes()),
        }
        if dice.roll(2) == 0 {
            two.scroll(&mut dice);
        }
        if dice.roll(3) == 0 {
            two.rest();
        }
    }
    two.write(END_OF_LINE);
    two.start("");
    two.write(b"last words\r\n");
    two.end();
    let last = two.marked.blocks().last().and_then(|block| {
        let line = block.lines().last()?;
        block.command().map(|_| line.text().to_owned())
    });
    assert_eq!(last.as_deref(), Some("last words"), "lifted at its end");
    let commands = |terminal: &Terminal| {
        terminal
            .blocks()
            .filter(|block| block.command().is_some())
            .count()
    };
    assert_eq!(commands(&two.plain), 0);
    commands(&two.marked)
}

#[test]
fn a_pane_whose_shell_sends_marks_shows_what_one_without_them_does() {
    let commands: usize = (0..SEEDS).map(run).sum();
    assert!(commands > 500, "{commands} were cut");
}

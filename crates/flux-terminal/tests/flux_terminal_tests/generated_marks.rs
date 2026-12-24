use std::time::Duration;

use flux_blocks::{BlockId, End, Ended};
use flux_math::{GridSize, RowsUp};
use flux_paneframe::{Facts, Latest};
use flux_terminal::{Prompt, Terminal};

use crate::generated::{END_OF_LINE, SEEDS, any_size, written};
use crate::helpers::{Dice, setup};
use crate::marks::{nonce, ours};
use crate::strips::heights;
use crate::titles::sets;

// The proof that marks change nothing a person sees. The program of
// `generated.rs` is now commands: between them its shell sends marks,
// draws a prompt and echoes a line. One terminal reads the marks and
// takes the rows before each off its screen. The other is fed the same
// bytes with no nonce to read them by. After every write, every new
// size and every scroll the two takes are held equal, and so is each
// frame in them: rows, cursor, and the part of a row off the top.
//
// What only marks tell, the facts of a take, is held to what was sent, and
// the title of the command that runs with it.
//
// The shell is one that ends its command's last line, as zsh does. The
// cases where the two rightly differ are in `marks_view.rs`.

const SPLITS: u64 = 0x5911_7000;
const RAN_FOR: Duration = Duration::from_millis(5);

// What the marks sent so far say of a command.
#[derive(Clone, Copy, Default)]
struct Sent {
    // The number of the title it has set, where one runs.
    title: Option<usize>,
    runs: bool,
    started: usize,
    // Which of those started it was, and how it ended.
    last_ended: Option<(usize, End)>,
    last_failed: Option<usize>,
    at_a_prompt: bool,
    // The shell has said that it took a line there.
    line_taken: bool,
}

#[derive(Clone, Copy)]
enum Mark {
    Prompt,
    Start,
    // With its code.
    End(i32),
    // No mark, but told in order with them. Each is another.
    Title(usize),
}

impl Sent {
    // One that runs when a prompt or a start comes had its end missed.
    const fn and(self, mark: Mark) -> Self {
        if let Mark::Title(number) = mark {
            return Self {
                title: if self.runs { Some(number) } else { None },
                ..self
            };
        }
        let how = match mark {
            Mark::End(exit_code) => End::Known {
                exit_code,
                ran_for: Some(RAN_FOR),
            },
            Mark::Prompt | Mark::Start | Mark::Title(_) => End::NotKnown,
        };
        let is_a_start = matches!(mark, Mark::Start);
        Self {
            title: None,
            runs: is_a_start,
            started: if is_a_start {
                self.started + 1
            } else {
                self.started
            },
            last_ended: if self.runs {
                Some((self.started, how))
            } else {
                self.last_ended
            },
            last_failed: match mark {
                Mark::End(1..) if self.runs => Some(self.started),
                _ => self.last_failed,
            },
            at_a_prompt: matches!(mark, Mark::Prompt),
            line_taken: false,
        }
    }
}

struct Two {
    marked: Terminal,
    plain: Terminal,
    size: GridSize,
    // Whether the cursor's row goes on from the row above it, as the
    // last frame had it, or may.
    goes_on: bool,
    behind: bool,
    // The marks sent with the main screen behind the other are followed
    // once it is back.
    sent: Sent,
    waits: Vec<Mark>,
    // How often the shell sent its folder: each is another.
    folders: usize,
    titles: usize,
    // How many ends it sent: each has its number for a code.
    ends: i32,
    prompted: bool,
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
            sent: Sent::default(),
            waits: Vec::new(),
            folders: 0,
            titles: 0,
            ends: 0,
            prompted: false,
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
        self.is_sent(Mark::Prompt);
        self.prompted = true;
        self.write(bytes);
    }

    fn goes_elsewhere(&mut self) {
        self.folders += 1;
        let folder = format!("folder={};", self.folder());
        self.write(ours("F", &folder).as_bytes());
    }

    fn folder(&self) -> String {
        format!("/{}", self.folders)
    }

    fn start(&mut self, typed: &str) {
        self.is_sent(Mark::Start);
        self.write([typed, &ours("C", "")].concat().as_bytes());
    }

    fn end(&mut self) {
        self.ends += 1_i32;
        self.is_sent(Mark::End(self.ends));
        self.write(ours(&format!("D;{}", self.ends), "ms=5;").as_bytes());
    }

    fn is_titled(&mut self) {
        self.titles += 1;
        // Nothing there is out of its reach, unless a mark waits before it.
        if self.waits.is_empty() {
            self.sent = self.sent.and(Mark::Title(self.titles));
        } else {
            self.waits.push(Mark::Title(self.titles));
        }
        self.write(sets(&self.titles.to_string()).as_bytes());
    }

    fn is_sent(&mut self, mark: Mark) {
        if self.behind {
            self.waits.push(mark);
        } else {
            self.sent = self.sent.and(mark);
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
        self.sent = self.waits.drain(..).fold(self.sent, Sent::and);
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

    fn newest(&self, is_a_command: bool) -> Option<BlockId> {
        self.marked
            .blocks()
            .filter(|block| block.command().is_some() == is_a_command)
            .last()
            .map(|block| block.id())
    }

    fn are_the_facts_sent(&self, facts: &Facts, steps: &str) {
        let command = self.newest(true);
        let runs = command.filter(|_| self.sent.runs);
        assert_eq!(runs.is_some(), self.sent.runs, "{steps}");
        let running = facts.running.as_ref().map(|running| running.block);
        assert_eq!(running, runs, "{steps}");
        let title = facts.running.as_ref().and_then(|one| one.title.clone());
        let sent = self
            .sent
            .title
            .map(|number| number.to_string().into_bytes());
        assert_eq!(title, sent.map(Into::into), "{steps}");
        let command_of = |count: usize| {
            let mut commands = self
                .marked
                .blocks()
                .filter(|block| block.command().is_some());
            commands.nth(count - 1).expect("none has gone").id()
        };
        let last_ended = self.sent.last_ended.map(|(count, how)| {
            let block = command_of(count);
            Ended { block, how }
        });
        assert_eq!(facts.last_ended, last_ended, "{steps}");
        let last_failed = self.sent.last_failed.map(command_of);
        assert_eq!(facts.last_failed, last_failed, "{steps}");
        let folder = (self.folders > 0).then(|| self.folder().into_bytes().into());
        assert_eq!(facts.folder, folder, "{steps}");
        assert_eq!(facts.prompt.is_some(), self.prompted, "{steps}");
        let open = self.sent.at_a_prompt && !self.sent.line_taken;
        assert_eq!(self.marked.prompt() == Prompt::Open, open, "{steps}");
        assert!(!facts.box_is_open, "it is told of none: {steps}");
        // A job's notice may be newer, and is no command's either.
        let prompt = facts.prompt.as_ref().map(|prompt| prompt.block);
        assert!(prompt <= self.newest(false), "{steps}");
        if self.sent.at_a_prompt {
            assert!(prompt > command, "{steps}");
        }
    }

    fn are_alike(&mut self) {
        let steps = self.steps.join(" ");
        let plain = self.plain.latest();
        let marked = self.marked.latest();
        self.are_the_facts_sent(&marked.facts, &steps);
        let marked = Latest {
            facts: Facts::NONE,
            started: Vec::new(),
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
    if two.titles.is_multiple_of(2) {
        two.is_titled();
    }
    if dice.roll(4) == 0 {
        two.write(b"[1]  + done\r\n");
    }
    if two.folders < dice.roll(8) {
        two.goes_elsewhere();
    }
    let prompt = [&ours("A", ""), "\x1b[m> ", &ours("B", ""), "typed"].concat();
    two.prompt(prompt.as_bytes());
    match dice.roll(6) {
        0 => two.prompt(["\r\n", &prompt].concat().as_bytes()),
        1 => two.write([CLEAR, "> typed"].concat().as_bytes()),
        2 => two.resize(any_size(dice)),
        // By a job in the background.
        3 => {
            two.alternate();
            two.main();
        }
        4 => {
            two.sent.line_taken = true;
            two.write(ours("S", "").as_bytes());
        }
        _ => {}
    }
    let typed = TYPED[dice.roll(TYPED.len())];
    if two.titles.is_multiple_of(3) {
        two.is_titled();
    }
    two.start(&[typed, "\r\n"].concat());
    if two.ends % 4_i32 != 0_i32 {
        two.is_titled();
    }
}

// It draws on the alternate screen, and now and then dies there: then
// its end is sent with the main one behind, and the prompt after it puts
// that back. Now and then no prompt comes between it and the next start.
fn on_the_alternate_screen(two: &mut Two, dice: &mut Dice) {
    two.write(END_OF_LINE);
    two.alternate();
    two.is_titled();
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

use std::convert::Infallible;
use std::env;
use std::ffi::OsString;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::thread;
use std::time::{Duration, Instant};

use flux_cells::{Lifted, Row};
use flux_color::Color;
use flux_marks::{CommandLine, Nonce, Replied, Reply, ShellBytes, ShellMark, read};
use flux_math::{GridSize, PaneHeights, RowsTall};
use flux_palette::Palette;
use flux_paneframe::PaneFrame;
use flux_pty::{Pty, PtyReader, PtySize, PtyWriter, Start, StartError, Started, start};
use flux_screenbuffer::{Batch, Cleared, Happened, Screen, ScreenBuffer, Title};
use flux_shell::{Known, Launch, LineKeys, Marks, Scripts, WrittenScripts, launch};
use flux_terminal::{Terminal, TerminalSetup};
use flux_testdir::Scratch;
use flux_testpty::or_skip;

const ZSH: &str = "/bin/zsh";
const HOME: &str = "home";
pub(crate) const SIZE: GridSize = GridSize {
    columns: 80,
    rows: 24,
};
// Far longer than anything here takes: only a state that never comes
// waits this long.
pub(crate) const DEADLINE: Duration = Duration::from_secs(20);
// After which an interrupt is taken as lost.
const LOST: Duration = Duration::from_secs(5);
// How long bytes are gathered before a pane is looked at again.
const SOON: Duration = Duration::from_millis(5);
// As at the default font: a row and a part of one.
const STRIP_HEIGHT: RowsTall = RowsTall::new(1.3);
const BOX_HEIGHT: RowsTall = RowsTall::new(2.8);
pub(crate) const STRIP: &str = "-----";
// A `.zshrc` for a test that turns on none of its own.
pub(crate) const PLAIN: &str = "unset HISTFILE\nPS1='> '\n";

pub(crate) fn nonce() -> Nonce {
    Nonce::new([0x5e; 16])
}

// One mark, and the screen as it was at the mark's last byte.
#[derive(Debug)]
pub(crate) struct Moment {
    pub(crate) mark: ShellMark,
    pub(crate) screen: Vec<String>,
    pub(crate) column: usize,
    pub(crate) row: usize,
    pub(crate) in_front: Screen,
    // How many rows had left the screen's top by then.
    pub(crate) lifted: usize,
    pub(crate) in_a_batch: bool,
}

impl Moment {
    pub(crate) fn shows(&self, text: &str) -> bool {
        self.screen.iter().any(|row| row.contains(text))
    }

    // The row the cursor is on, as far as the cursor. A row is read
    // as far as its last cell that is not blank.
    pub(crate) fn up_to_the_cursor(&self) -> String {
        format!("{:<1$.1$}", self.screen[self.row], self.column)
    }
}

pub(crate) struct How<'a> {
    pub(crate) program: &'a str,
    // Whether its line editor asks for pastes to be told of once it reads
    // keys, as zsh's and fish's do. A bash before 4.4 never asks.
    pub(crate) asks_for_pastes: bool,
    pub(crate) files: &'a [(&'a str, &'a str)],
    pub(crate) login: bool,
    // As the person has it, a folder of the home's by its name.
    pub(crate) zdotdir: Option<&'a str>,
    // With Flux's script, or as any terminal starts a shell.
    pub(crate) marked: bool,
    // Set beside what every test sets, and in its place.
    pub(crate) set: &'a [(&'a str, &'a str)],
    // Run in the home by a zsh that reads no file, before the shell
    // is started.
    pub(crate) first: &'a str,
}

pub(crate) const HOW: How<'_> = How {
    program: ZSH,
    asks_for_pastes: true,
    files: &[(".zshrc", PLAIN)],
    login: false,
    zdotdir: None,
    marked: true,
    set: &[],
    first: "",
};

// A zsh's line as Flux's box hands it over, and an ask for the shell's own:
// for a test that sends either by itself.
pub(crate) fn submit_bytes(number: u32, line: &[u8], awaited: Option<u32>) -> Vec<u8> {
    LineKeys::of(Path::new(ZSH)).submit(number, line, awaited)
}

pub(crate) fn hand_back_bytes(number: u32, awaited: Option<u32>) -> Vec<u8> {
    LineKeys::of(Path::new(ZSH)).hand_back(number, awaited)
}

// The name its many tests of zsh know it by.
pub(crate) type Zsh = Shell;

pub(crate) struct Shell {
    // None only once the shell is being ended.
    pty: Option<Pty>,
    writer: PtyWriter,
    program: String,
    // The two keys this shell takes a line by.
    pub(crate) keys: LineKeys,
    // What its pane's terminal would answer it, were anything written
    // back: no shell is to ask it anything at a prompt.
    pub(crate) answers: Vec<u8>,
    asks_for_pastes: bool,
    chunks: Receiver<Vec<u8>>,
    screen: ScreenBuffer,
    // A pane's own, told the same: what a person sees.
    pub(crate) pane: Terminal,
    // The last it gave.
    frame: Option<PaneFrame>,
    pub(crate) bytes: Vec<u8>,
    pub(crate) moments: Vec<Moment>,
    pub(crate) cleared: Vec<(Cleared, usize)>,
    // Each title set, and how many marks came before it.
    pub(crate) titles: Vec<(String, usize)>,
    // The names it said it can run, each time, and how many other marks came
    // before.
    pub(crate) names: Vec<(ShellBytes, usize)>,
    // Rows that left the screen's top, oldest first.
    pub(crate) lifted: Vec<String>,
    in_a_batch: bool,
    pub(crate) ended: bool,
    // Last, as the shell has ended before its home is removed.
    test: Scratch,
}

fn texts(rows: &[Row]) -> Vec<String> {
    rows.iter()
        .map(|row| row.cells().iter().map(|cell| cell.character()).collect())
        .collect()
}

// What a lift gave, as text: a row given as its text says it itself.
fn lifted_texts(rows: &[Lifted]) -> Vec<String> {
    rows.iter()
        .flat_map(|row| match row {
            Lifted::Row(row) => texts(std::slice::from_ref(row)),
            Lifted::Text(row) => vec![row.text().to_owned()],
        })
        .collect()
}

// No PTY opens, or this machine has no zsh, which many a Linux has
// not.
fn cannot_here(error: &StartError) -> bool {
    matches!(error, StartError::NoPty(_) | StartError::NoProgram(_))
}

fn write(path: &Path, contents: &str) {
    fs::create_dir_all(path.parent().expect("a folder")).expect("a folder is made");
    fs::write(path, contents).expect("a file is written");
}

// The shell's home, made with these files, and what starts it there.
// Flux's own files are beside the home and not in it, as a test may
// look at all that is there.
fn launch_of(how: &How<'_>, test: &Path) -> (Launch, Vec<(OsString, OsString)>) {
    let home = test.join(HOME);
    fs::create_dir_all(&home).expect("a home is made");
    for (name, contents) in how.files {
        write(&home.join(name), contents);
    }
    let zdotdir = how.zdotdir.map(|name| home.join(name));
    // With no zsh here the start says so, and the test is skipped.
    if !how.first.is_empty() && Path::new(ZSH).exists() {
        let ran = Command::new(ZSH)
            .args(["-f", "-c", how.first])
            .env_clear()
            .current_dir(&home)
            .status();
        assert!(ran.expect("a zsh runs").success(), "{}", how.first);
    }
    let written: Result<WrittenScripts, Infallible> =
        Scripts::under(&test.join("flux")).write(|file| {
            write(&file.path, file.contents);
            Ok(())
        });
    let launch = launch(Known {
        program: Path::new(how.program),
        login: how.login,
        folder: Some(&home),
        term: "xterm-256color",
        colorterm: "truecolor",
        term_program: "Flux",
        term_program_version: "1.2.3",
        marks: how.marked.then_some(Marks {
            nonce: nonce().as_text(),
            scripts: &written.expect("a file that is not written has panicked"),
            zdotdir: zdotdir.as_deref().map(Path::as_os_str),
        }),
    })
    .expect("a shell with a name");
    let mut set = vec![
        (OsString::from("HOME"), home.into()),
        ("PATH".into(), "/usr/bin:/bin:/usr/sbin:/sbin".into()),
        ("LANG".into(), "en_US.UTF-8".into()),
    ];
    set.extend(
        how.set
            .iter()
            .map(|(name, value)| (OsString::from(name), OsString::from(value))),
    );
    // As the shell Flux itself was started from would have it: what
    // the launch sets comes after.
    set.extend(zdotdir.map(|folder| ("ZDOTDIR".into(), folder.into())));
    set.extend(launch.set.iter().cloned());
    (launch, set)
}

const fn pty_size(size: GridSize) -> PtySize {
    PtySize {
        columns: size.columns,
        rows: size.rows,
        cell_width: 0,
        cell_height: 0,
    }
}

// The terminal of a pane, given the shell's nonce.
fn pane(strip_height: RowsTall, input_box: RowsTall) -> Terminal {
    let palette = Palette::new(Color::BLACK, Color::BLACK);
    let setup = TerminalSetup::new(palette).with_nonce(nonce());
    let heights = PaneHeights {
        strip: strip_height,
        input_box,
        ..PaneHeights::NONE
    };
    Terminal::in_pane(SIZE, heights, setup)
}

fn read_on_a_thread(mut reader: PtyReader) -> Receiver<Vec<u8>> {
    let (sender, chunks) = channel();
    thread::spawn(move || {
        let mut buffer = [0; 4096];
        // The channel closes at the shell's end, which is how the
        // test is told of it. A test that has ended reads no more.
        while let Ok(count @ 1..) = reader.read(&mut buffer) {
            let _gone = sender.send(buffer[..count].to_vec());
        }
    });
    chunks
}

impl Shell {
    // None where no PTY opens here: the test has said SKIPPED.
    pub(crate) fn start(how: &How<'_>) -> Option<Self> {
        let test = Scratch::for_this_test(&[]);
        let (launch, set) = launch_of(how, test.path());
        let everything: Vec<OsString> = env::vars_os().map(|(name, _)| name).collect();
        let started = or_skip(
            start(&Start {
                program: &launch.program,
                arg0: launch.arg0.as_deref(),
                arguments: &launch.arguments,
                unset: &everything,
                set: &set,
                folder: launch.folder.as_deref(),
                size: pty_size(SIZE),
            }),
            cannot_here,
        )?;
        let Started {
            pty,
            reader,
            writer,
        } = started
            .unwrap_or_else(|error| panic!("a PTY opens, so {} must start: {error}", how.program));
        Some(Self {
            pty: Some(pty),
            writer,
            program: how.program.to_owned(),
            keys: launch.keys,
            answers: Vec::new(),
            asks_for_pastes: how.asks_for_pastes,
            chunks: read_on_a_thread(reader),
            screen: ScreenBuffer::new(SIZE),
            pane: pane(RowsTall::NONE, RowsTall::NONE),
            frame: None,
            bytes: Vec::new(),
            moments: Vec::new(),
            cleared: Vec::new(),
            titles: Vec::new(),
            names: Vec::new(),
            lifted: Vec::new(),
            in_a_batch: false,
            ended: false,
            test,
        })
    }

    // As `at_a_prompt`, in a pane with room above each prompt.
    pub(crate) fn under_strips(zshrc: &str) -> Option<Self> {
        Self::in_a_pane(zshrc, RowsTall::NONE)
    }

    // And with the box a line is typed in at its foot.
    pub(crate) fn over_a_box(zshrc: &str) -> Option<Self> {
        Self::in_a_pane(zshrc, BOX_HEIGHT)
    }

    fn in_a_pane(zshrc: &str, input_box: RowsTall) -> Option<Self> {
        let mut zsh = Self::start(&How {
            files: &[(".zshrc", zshrc)],
            ..HOW
        })?;
        zsh.pane = pane(STRIP_HEIGHT, input_box);
        zsh.until_prompts(1);
        Some(zsh)
    }

    // A marked shell with this `.zshrc`, at its first prompt.
    pub(crate) fn at_a_prompt(zshrc: &str) -> Option<Self> {
        let mut zsh = Self::start(&How {
            files: &[(".zshrc", zshrc)],
            ..HOW
        })?;
        zsh.until_prompts(1);
        Some(zsh)
    }

    pub(crate) fn home(&self) -> PathBuf {
        self.test.path().join(HOME)
    }

    pub(crate) fn read_home(&self, name: &str) -> String {
        fs::read_to_string(self.home().join(name)).unwrap_or_default()
    }

    pub(crate) fn send(&mut self, bytes: impl AsRef<[u8]>) {
        self.writer
            .write_all(bytes.as_ref())
            .expect("the shell takes what is typed");
    }

    // One line, and all until the prompt after it.
    pub(crate) fn run(&mut self, line: &str) {
        let prompts = self.prompts();
        self.send(format!("{line}\r"));
        self.until_prompts(prompts + 1);
    }

    // One line as Flux's box hands it over, and all until the prompt after.
    // That it is taken is the first thing said, and is not kept.
    pub(crate) fn submit(&mut self, line: &str) {
        let (marks, prompts) = (self.moments.len(), self.prompts());
        self.send(self.keys.submit(0, line.as_bytes(), None));
        self.until_prompts(prompts + 1);
        assert_eq!(word(&self.moments.remove(marks).mark), "R 0 taken");
    }

    // The shell is asked for its line, and replies.
    pub(crate) fn ask(&mut self, number: u32) {
        self.send(self.keys.hand_back(number, None));
        self.until_replied(number);
    }

    pub(crate) fn until_replied(&mut self, number: u32) {
        self.until("a reply", |zsh| {
            zsh.moments.iter().any(
                |moment| matches!(moment.mark, ShellMark::Reply(Reply { to: Some(to), .. }) if to == number),
            )
        });
    }

    // As a terminal pastes to a program that asked to be told of it.
    pub(crate) fn paste(&mut self, text: &str) {
        self.send(format!("\x1b[200~{text}\x1b[201~"));
    }

    // As a pane does: its screen first, and then the shell's PTY.
    pub(crate) fn resize(&mut self, size: GridSize) {
        let _past = self.screen.resize(size);
        self.pane.resize(size);
        let pty = self.pty.as_ref().expect("the shell runs");
        pty.resize(pty_size(size)).expect("a shell is told a size");
    }

    pub(crate) fn prompts(&self) -> usize {
        self.moments
            .iter()
            .filter(|moment| moment.mark == ShellMark::PromptEnd)
            .count()
    }

    // So many prompts have ended, and the line editor reads keys: it
    // asks for bracketed paste once its hooks have run, and until
    // then an interrupt would stop those and not a line. A shell that
    // never asks has said where typing starts last of all.
    pub(crate) fn until_prompts(&mut self, count: usize) {
        self.until("a prompt", |shell| {
            shell.prompts() >= count
                && (!shell.asks_for_pastes || shell.screen.modes().bracketed_paste)
        });
    }

    pub(crate) fn until_ended(&mut self) {
        self.until("the shell's end", |zsh| zsh.ended);
    }

    pub(crate) fn until_shown(&mut self, text: &str) {
        self.until(text, |zsh| zsh.rows().iter().any(|row| row.contains(text)));
    }

    // What a person sees: the pane's rows, and its cursor's column and
    // row.
    pub(crate) fn shown_in_the_pane(&mut self) -> (Vec<String>, (u16, u16)) {
        // Nothing is fed to have a frame: it would fall in the middle of
        // what the shell writes.
        if let Some(frame) = self.pane.latest().frame {
            self.frame = Some(frame);
        }
        let frame = self.frame.as_ref().expect("a first take is a frame");
        let cursor = frame.cursor().expect("a pane's shell has a cursor");
        (texts(frame.rows()), (cursor.column(), cursor.row()))
    }

    pub(crate) fn more_comes(&mut self) {
        let _some = self.comes(SOON, |_| false);
    }

    pub(crate) fn until_shown_in_the_pane(
        &mut self,
        named: &str,
        state: impl Fn(&[String], (u16, u16)) -> bool,
    ) {
        let start = Instant::now();
        loop {
            let (rows, cursor) = self.shown_in_the_pane();
            if state(&rows, cursor) {
                return;
            }
            assert!(
                start.elapsed() < DEADLINE && !self.ended,
                "never shown: {named}: {rows:#?}, the cursor at {cursor:?}"
            );
            let _some = self.comes(SOON, |_| false);
        }
    }

    // An interrupt of what is typed, and the prompt after it. zsh 5.9
    // loses one that comes just as it goes back to waiting for a key,
    // about once in 500 times, with Flux's script and with none: it
    // is sent again.
    pub(crate) fn interrupt(&mut self) {
        let prompts = self.prompts();
        for _ in 0..3_u8 {
            self.send("\x03");
            if self.comes(LOST, |zsh| zsh.prompts() > prompts) {
                self.until_prompts(prompts + 1);
                return;
            }
        }
        panic!("no prompt after an interrupt: {self}");
    }

    pub(crate) fn until(&mut self, named: &str, state: impl Fn(&Self) -> bool) {
        assert!(self.comes(DEADLINE, &state), "never came: {named}: {self}");
    }

    // Whether a state comes in this long, before the shell ends.
    fn comes(&mut self, within: Duration, state: impl Fn(&Self) -> bool) -> bool {
        let start = Instant::now();
        while !state(self) {
            if self.ended {
                return false;
            }
            let left = within.saturating_sub(start.elapsed());
            match self.chunks.recv_timeout(left) {
                Ok(bytes) => self.feed(&bytes),
                Err(RecvTimeoutError::Disconnected) => self.ended = true,
                Err(RecvTimeoutError::Timeout) => return false,
            }
        }
        true
    }

    // The same, down to the last with anything on it, and a strip as
    // `STRIP`.
    pub(crate) fn shown_with_strips(&mut self) -> Vec<String> {
        let (shown, _) = self.shown_in_the_pane();
        let mut rows: Vec<String> = shown.iter().map(|row| row.trim_end().to_owned()).collect();
        let last = rows.iter().rposition(|row| !row.is_empty());
        rows.truncate(last.map_or(0, |last| last + 1));
        let frame = self.frame.as_ref().expect("a frame was just shown");
        for strip in frame.strips().iter().rev() {
            rows.resize(rows.len().max(strip.above_row), String::new());
            rows.insert(strip.above_row, STRIP.to_owned());
        }
        rows
    }

    pub(crate) fn rows(&self) -> Vec<String> {
        texts(&self.screen.rows())
    }

    fn feed(&mut self, bytes: &[u8]) {
        let nonce = nonce();
        self.bytes.extend_from_slice(bytes);
        let answers = self.pane.feed(bytes);
        self.answers.extend(answers);
        let mut feed = self.screen.feed(bytes);
        while let Some(happened) = feed.step() {
            // Lifted at each thing told, so what has left the screen
            // by a mark is known at the mark.
            self.lifted.extend(lifted_texts(&feed.lift()));
            match happened {
                Happened::Osc { payload, .. } => {
                    let mark = read(&payload, &nonce)
                        .unwrap_or_else(|error| panic!("{error:?} in {:?}", payload.len()));
                    let mark = match mark {
                        Some(ShellMark::Names(names)) => {
                            self.names.push((names, self.moments.len()));
                            None
                        }
                        other => other,
                    };
                    if let Some(mark) = mark {
                        let screen = feed.screen();
                        self.moments.push(Moment {
                            mark,
                            screen: texts(&screen.rows()),
                            column: usize::from(screen.cursor().column()),
                            row: usize::from(screen.cursor().row()),
                            in_front: screen.in_front(),
                            lifted: self.lifted.len(),
                            in_a_batch: self.in_a_batch,
                        });
                    }
                }
                Happened::Batch(batch) => self.in_a_batch = batch == Batch::Began,
                Happened::Cleared(what) => self.cleared.push((what, self.moments.len())),
                Happened::OscNotWhole(why) => panic!("an OSC did not come whole: {why:?}"),
                Happened::Titled(Title::Set(title)) => {
                    let title = title.unwrap_or_default();
                    self.titles.push((title, self.moments.len()));
                }
                Happened::Titled(Title::PutBack(_))
                | Happened::Reset
                | Happened::Switched(_)
                | Happened::Replied(_)
                | Happened::RowsWait
                | Happened::RowsGoNext => {}
            }
        }
    }

    // Each mark in a word, with what it says: "C ls", "D 1".
    pub(crate) fn told(&self) -> Vec<String> {
        self.moments
            .iter()
            .map(|moment| word(&moment.mark))
            .collect()
    }

    // What the last line run told: from its start mark, or from its
    // prompt's start if it ran nothing.
    pub(crate) fn told_since(&self, count: usize) -> Vec<String> {
        self.told().split_off(count)
    }

    pub(crate) fn last(&self, is: impl Fn(&ShellMark) -> bool) -> &Moment {
        self.moments
            .iter()
            .rfind(|moment| is(&moment.mark))
            .unwrap_or_else(|| panic!("no such mark: {self}"))
    }
}

pub(crate) const fn is_start(mark: &ShellMark) -> bool {
    matches!(mark, ShellMark::CommandStart(_))
}

pub(crate) const fn is_end(mark: &ShellMark) -> bool {
    matches!(mark, ShellMark::CommandEnd { .. })
}

pub(crate) fn is_prompt_end(mark: &ShellMark) -> bool {
    *mark == ShellMark::PromptEnd
}

fn word(mark: &ShellMark) -> String {
    match mark {
        ShellMark::PromptStart => "A".to_owned(),
        ShellMark::PromptEnd => "B".to_owned(),
        ShellMark::CommandStart(CommandLine::Said(line)) => {
            format!("C {}", String::from_utf8_lossy(line.as_bytes()))
        }
        ShellMark::CommandStart(CommandLine::TooLong) => "C too long".to_owned(),
        ShellMark::CommandStart(CommandLine::NotSaid) => "C not said".to_owned(),
        ShellMark::CommandEnd { exit_code, .. } => format!("D {exit_code}"),
        ShellMark::Folder(folder) => format!("F {}", String::from_utf8_lossy(folder.as_bytes())),
        ShellMark::LineGoesOn => "S".to_owned(),
        ShellMark::Names(_) => "N".to_owned(),
        ShellMark::Reply(Reply { to, last, said }) => {
            if *said == Replied::Taken {
                assert_eq!(to, last, "the one taken is the last taken");
            }
            let to = to.map_or_else(|| "?".to_owned(), |to| to.to_string());
            match said {
                Replied::Line(line) => {
                    format!("R {to} line {}", String::from_utf8_lossy(line.as_bytes()))
                }
                Replied::LineTooLong => format!("R {to} too long"),
                Replied::Taken => format!("R {to} taken"),
                Replied::Cut => format!("R {to} cut"),
                Replied::NotAtAPrompt => format!("R {to} not at a prompt"),
            }
        }
    }
}

impl std::fmt::Display for Shell {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let Self { program, .. } = self;
        write!(
            f,
            "{program}: marks {:?}, screen {:#?}",
            self.told(),
            self.rows()
        )
    }
}

// Hung up, and read to its end: a shell of a test's is gone before
// its home is, and none is left running.
impl Drop for Shell {
    fn drop(&mut self) {
        drop(self.pty.take());
        while self.chunks.recv_timeout(DEADLINE).is_ok() {}
    }
}

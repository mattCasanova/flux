// Clippy counts only what is under `#[cfg(test)]` as test code:
// without it, it refuses these tests and the panics they use.
#![cfg(test)]

// Every test here starts a real shell on a real PTY: `/bin/sh`,
// with a made-up home and prompt and none of the person's own
// files. Where no PTY opens they are skipped (`flux-testpty`).
//
// A test waits for a state it names, woken by the session's own
// wake, and fails at a deadline if the state never comes: none
// sleeps for a while and hopes.

use std::ffi::OsString;
use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::thread;
use std::time::{Duration, Instant};

use flux_color::Color;
use flux_marks::Nonce;
use flux_math::{GridSize, PaneHeights, PixelSize, RowPart, RowsTall, RowsUp, TerminalSize};
use flux_palette::Palette;
use flux_paneframe::{End, Facts};
use flux_shell::{Known, LineKeys, launch};
use flux_shellsession::{
    COLORTERM, ShellSession, StartError, TERM, TERM_PROGRAM, TERM_PROGRAM_VERSION,
};
use flux_terminal::TerminalSetup;
use flux_testdir::Scratch;
use flux_testlog::logged;
use flux_testpty::{
    BACKGROUND_SAID, BACKGROUND_SCRIPT, NO_PERL, WINDOW_SIZE_FILE, WINDOW_SIZE_SCRIPT, or_skip,
};
use log::Level;

const SH: &str = "/bin/sh";
const PROMPT: &str = "flux-session-test>";
// Far longer than anything here takes: only a state that never
// comes waits this long.
const DEADLINE: Duration = Duration::from_secs(20);
const POLL: Duration = Duration::from_millis(10);
const TAKES: u32 = 1_000;
// Menlo's cell at 14 points on a plain screen, as a made-up one: its
// two sides are not the same number.
const CELL: PixelSize = PixelSize {
    width: 8,
    height: 17,
};
const SIZE: TerminalSize = of(80, 24);
// Some 190,000 bytes, three steps of the reader's at least, and
// then a file that says the shell has written them all.
const FLOOD: &str = "i=0; while [ $i -lt 3000 ]; do echo \"$i of a flood, each line some sixty characters long, as these are\"; i=$((i+1)); done; : > flooded";
const LAST_OF_THE_FLOOD: &str =
    "2999 of a flood, each line some sixty characters long, as these are";
// Takes whole lines, echoed, until the file `go` is there, and then reads
// each key itself. Each file is written after `stty` is done.
const COOKED_THEN_RAW: &str = "stty sane; : > cooked; until [ -e go ]; do sleep 0.05; done; stty -icanon -echo; : > raw; sleep 30";
// A batch (mode 2026) begun and written in, and ended only once the
// file `go` is there.
const BATCH_HELD_OPEN: &str = "printf '\\033[?2026hheld open\\r\\n'; until [ -e go ]; do sleep 0.05; done; printf '\\033[?2026lended\\r\\n'";
const FLOOD_WITHOUT_END: &str = "trap '' HUP; while :; do echo a flood that does not end; done";
const DEAF_FLOOD_WITHOUT_END: &str =
    "trap '' HUP; stty raw -echo; while :; do echo a deaf flood that does not end; done";
// Asks where the cursor is and reads the six bytes of the answer,
// with the terminal neither echoing them nor waiting for a line.
// (`set +m`: see `flux-testpty`'s `BACKGROUND_SCRIPT`.)
const ASK: &str = "set +m; stty raw -echo; printf '\\033[6n'; answer=$(dd bs=1 count=6 2>/dev/null); stty sane; echo \"got=${answer#?}\"\n";
// Asks the terminal its screen's size in pixels and reads the answer
// a byte at a time as far as the `t` it ends with, as it is no fixed
// length.
const ASK_THE_PIXELS: &str = "set +m; stty raw -echo; printf '\\033[14t'; answer=; while :; do byte=$(dd bs=1 count=1 2>/dev/null); answer=\"$answer$byte\"; [ \"$byte\" = t ] && break; done; stty sane; echo \"pixels=${answer#?}\"\n";
// Asks one of the 256 and ends the question with ST, so the answer
// ends with the two bytes of one, 28 in all. They are shown as
// letters: an `echo` may read a backslash as the start of something.
const ASK_A_GRAY: &str = "set +m; stty raw -echo; printf '\\033]4;232;?\\033\\\\'; answer=$(dd bs=1 count=28 2>/dev/null); stty sane; printf '%s\\n' \"got=${answer#?}\" | tr '\\033\\\\' 'ES'\n";
// Asks 3000 times and reads no answer: some 20,000 bytes of
// answers, where a PTY holds a thousand or so unread.
const ASKS: &str = "stty raw -echo; i=0; while [ $i -lt 3000 ]; do printf '\\033[6n'; i=$((i+1)); done; printf 'asked-all\\r\\n'\n";

// Reads nothing, with the terminal raw: a PTY then holds a
// kilobyte or so of what is sent and takes no more, where one that
// waits for a line would drop what came past its fill. The job
// says its own process id as it starts, in a file that is there
// only once it is whole, and then is `sleep`.
const DEAF: &str = "stty raw -echo; sh -c 'echo $$ > writing; mv writing deaf; exec sleep 600'";
// More than a PTY holds unread, so the first of them is never
// written to its end.
const SEND_BYTES: usize = 8 * 1024;
// Four mebibytes in all, four times what may wait.
const SENDS: usize = 512;
const TYPED_REFUSED: &str = "a shell's program is not reading what is typed, and too much waits to be written to it: what is typed now is dropped";
// Reads nothing, with the terminal raw, until the test makes the
// file `go`. Then it asks where the cursor is and reads all it was
// sent up to the answer's last letter, an R, which nothing typed
// to it here is.
const ASKS_BEHIND: &str = "stty raw -echo; : > deaf; until [ -e go ]; do sleep 0.05; done; printf '\\033[6n'; awk 'BEGIN { RS = \"R\" } { exit }'; : > answered\n";

struct Running {
    session: ShellSession,
    wakes: Receiver<()>,
    rows: Vec<String>,
    ended: bool,
    facts: Facts,
    // Held for its drop, which removes the made-up home.
    home: Scratch,
}

impl Running {
    // Takes what is new, and where the state is not there yet waits
    // for the session to wake it. A wake that never came would leave
    // this waiting to its deadline: every test that waits here is
    // also a test that the session wakes for what it has.
    fn until<S: Fn(&Self) -> bool>(&mut self, named: &str, state: S) {
        let start = Instant::now();
        loop {
            self.take();
            if state(self) {
                return;
            }
            let left = DEADLINE.saturating_sub(start.elapsed());
            match self.wakes.recv_timeout(left) {
                Ok(()) => {}
                Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => panic!(
                    "never came: {named}; ended: {}; rows: {:#?}",
                    self.ended,
                    self.written()
                ),
            }
        }
    }

    fn take(&mut self) -> bool {
        let latest = self.session.latest();
        self.ended = latest.ended;
        self.facts = latest.facts;
        let new = latest.frame.is_some();
        if let Some(frame) = latest.frame {
            self.rows = frame
                .rows()
                .iter()
                .map(|row| row.cells().iter().map(|cell| cell.character()).collect())
                .collect();
        }
        new
    }

    fn written(&self) -> Vec<&String> {
        self.rows.iter().filter(|row| !row.is_empty()).collect()
    }

    fn until_row(&mut self, row: &str) {
        self.until(&format!("a row that is {row:?}"), |running| {
            running.rows.iter().any(|shown| shown == row)
        });
    }

    fn until_prompt(&mut self) {
        self.until("the prompt on the last written row", |running| {
            running.written().last().is_some_and(|row| *row == PROMPT)
        });
    }

    fn typed(&self, line: &str) {
        let _sent = self.session.send(format!("{line}\n").into_bytes());
    }

    fn waiting_wakes(&self) -> usize {
        self.wakes.try_iter().count()
    }

    fn until_woken(&self, named: &str) {
        assert_eq!(
            self.wakes.recv_timeout(DEADLINE),
            Ok(()),
            "never woken: {named}"
        );
    }

    // Not shown, and with no wake left from before: one sent as it
    // was hidden may still be on its way, so the shell is first
    // asked for a file, and by the time that is there any such wake
    // has long come. Then a take, as the loop's answer to it, and
    // from here a wake is one sent while not shown.
    fn hide(&mut self) {
        self.session.show(false);
        self.typed(": > hidden");
        self.until_file("hidden");
        self.take();
        let _from_before = self.waiting_wakes();
    }

    fn until_file(&self, name: &str) -> String {
        let file = self.home.path().join(name);
        let start = Instant::now();
        loop {
            if let Ok(text) = fs::read_to_string(&file) {
                return text;
            }
            assert!(start.elapsed() < DEADLINE, "never came: the file {name}");
            thread::sleep(POLL);
        }
    }

    // The size the system has for the shell's terminal, as a
    // program started now reads it: "rows columns across down",
    // the last two the whole screen's pixels.
    fn window_size(&mut self) -> String {
        self.typed(". ./ask-the-window-size");
        let size = self.until_file(WINDOW_SIZE_FILE);
        assert_ne!(
            size, NO_PERL,
            "this test reads a PTY's size in pixels with perl, and there is none here"
        );
        fs::remove_file(self.home.path().join(WINDOW_SIZE_FILE)).expect("the file just read");
        self.until_prompt();
        size
    }

    // The system's word and then the terminal's own, asked one after
    // the other of the same size.
    fn reads_pixels(&mut self, system: &str, terminal: &str, named: &str) {
        assert_eq!(self.window_size(), system, "{named}");
        self.typed(". ./ask-the-pixels");
        self.until_row(&format!("pixels=[4;{terminal}t"));
        self.until_prompt();
    }

    // Its process id, which it is asked for: the session gives none.
    fn pid(&mut self) -> String {
        self.typed("echo pid=$$");
        self.until("the shell's process id", |running| {
            running.rows.iter().any(|row| row.starts_with("pid="))
        });
        self.rows
            .iter()
            .find_map(|row| row.strip_prefix("pid="))
            .expect("a process id")
            .to_owned()
    }
}

fn alive(pid: &str) -> bool {
    Command::new("/bin/kill")
        .args(["-0", pid])
        .stderr(Stdio::null())
        .status()
        .expect("/bin/kill runs")
        .success()
}

fn until_gone(pid: &str) {
    let start = Instant::now();
    while alive(pid) {
        assert!(start.elapsed() < DEADLINE, "never came: process {pid} gone");
        thread::sleep(POLL);
    }
}

// The reader holds the wake to its end, and with the session
// dropped nothing else does: once it has ended, no wake can come.
// Those sent before the drop are still there to be heard first.
fn until_the_reader_ends(wakes: &Receiver<()>) {
    loop {
        match wakes.recv_timeout(DEADLINE) {
            Ok(()) => {}
            Err(RecvTimeoutError::Disconnected) => return,
            Err(RecvTimeoutError::Timeout) => panic!("never came: the reader's end"),
        }
    }
}

fn is_no_pty(error: &StartError) -> bool {
    matches!(error, StartError::Pty(flux_pty::StartError::NoPty(_)))
}

// None where no PTY opens here: the test has said SKIPPED. The
// shell is `launch`'s, with what every test's shell needs besides,
// the person's own taken out: a home with nothing in it but the
// files asked for, a fixed prompt, and no file named to read at
// the start.
const fn of(columns: u16, rows: u16) -> TerminalSize {
    TerminalSize {
        grid: GridSize { columns, rows },
        cell_pixels: CELL,
        heights: PaneHeights::NONE,
    }
}

fn started(size: TerminalSize, files: &[(&str, &str)]) -> Option<Running> {
    started_with(TerminalSetup::new(palette()), size, files)
}

fn started_with(
    setup: TerminalSetup,
    size: TerminalSize,
    files: &[(&str, &str)],
) -> Option<Running> {
    let home = Scratch::for_this_test(files);
    let mut launch = launch(Known {
        program: Path::new(SH),
        login: false,
        folder: Some(home.path()),
        term: TERM,
        colorterm: COLORTERM,
        term_program: TERM_PROGRAM,
        term_program_version: TERM_PROGRAM_VERSION,
        marks: None,
    })
    .expect("a shell with a name");
    launch.set.extend([
        (OsString::from("HOME"), home.path().into()),
        (OsString::from("PS1"), OsString::from(format!("{PROMPT} "))),
        // Else the shell writes what was typed to a file in its
        // home as it ends, while the test removes that home.
        (OsString::from("HISTFILE"), OsString::from("/dev/null")),
    ]);
    launch
        .unset
        .extend(["ENV", "BASH_ENV", "PROMPT_COMMAND"].map(OsString::from));
    let (wake, wakes) = channel();
    let session = or_skip(
        ShellSession::start(&launch, size, setup, move || {
            // A test that has ended hears no more wakes.
            let _gone = wake.send(());
        }),
        is_no_pty,
    )?
    .unwrap_or_else(|error| panic!("a PTY opens here, so {SH} must start: {error}"));
    Some(Running {
        session,
        wakes,
        rows: Vec::new(),
        ended: false,
        facts: Facts::NONE,
        home,
    })
}

// No theme's colors, and no two channels of one alike, so an answer
// read back can only be of the palette the session was started
// with.
fn palette() -> Palette {
    Palette::new(
        Color::from_rgb(0x12, 0x34, 0x56),
        Color::from_rgb(0xab, 0xcd, 0xef),
    )
    .with_cursor(Color::from_rgb(0xfe, 0xdc, 0xba))
    .with_sixteen([Color::from_rgb(0x01, 0x23, 0x45); 16])
}

fn nonce() -> Nonce {
    Nonce::new([0x5e; 16])
}

fn mark(before: &str, after: &str) -> String {
    let so_far = format!("133;{before};flux={};{after}", nonce().as_text());
    format!("\x1b]{so_far}{}\x07", so_far.len())
}

fn shell() -> Option<Running> {
    let mut running = started(
        SIZE,
        &[
            ("ask", ASK),
            ("ask-the-background", BACKGROUND_SCRIPT),
            ("ask-a-gray", ASK_A_GRAY),
            ("ask-the-pixels", ASK_THE_PIXELS),
            ("asks", ASKS),
            ("asks-behind", ASKS_BEHIND),
            ("ask-the-window-size", WINDOW_SIZE_SCRIPT),
        ],
    )?;
    running.until_prompt();
    Some(running)
}

// What started it said which two keys its shell takes a line by, and
// whoever holds it sends by those: here the keys of another shell than
// the one started, which only the launch can have said.
#[test]
fn a_session_takes_a_line_by_the_keys_its_launch_names() {
    let keys = LineKeys::of(Path::new("/usr/bin/fish"));
    assert_ne!(keys, LineKeys::of(Path::new(SH)));
    let mut launch = launch(Known {
        program: Path::new(SH),
        login: false,
        folder: None,
        term: TERM,
        colorterm: COLORTERM,
        term_program: TERM_PROGRAM,
        term_program_version: TERM_PROGRAM_VERSION,
        marks: None,
    })
    .expect("a shell with a name");
    launch.keys = keys;
    let setup = TerminalSetup::new(palette());
    let Some(session) = or_skip(ShellSession::start(&launch, SIZE, setup, || {}), is_no_pty) else {
        return;
    };
    let session = session.expect("a PTY opens here, so the shell starts");
    assert_eq!(session.line_keys(), keys);
}

#[test]
fn the_shells_prompt_is_on_the_first_row_of_what_is_taken() {
    let Some(running) = shell() else { return };
    assert_eq!(running.rows.first().map(String::as_str), Some(PROMPT));
    assert_eq!(running.rows.len(), usize::from(SIZE.grid.rows));
    assert!(!running.ended);
}

#[test]
fn what_is_sent_is_typed_to_the_shell_and_what_it_prints_is_taken() {
    let Some(mut running) = shell() else { return };
    running.typed("echo one-$((40 + 2))");
    running.until_row("one-42");
    running.until_prompt();
    assert_eq!(
        running.written(),
        [&format!("{PROMPT} echo one-$((40 + 2))"), "one-42", PROMPT]
    );
}

// The shell has written it all when the file is there, and a PTY
// holds little unread, so nearly all of it has been read: in many
// reads, as one read takes 64 KiB at most. Nothing was taken since
// the prompt, so all of them are one wake. The prompt's own may be
// still on its way beside it: a wake is called after its bytes are
// fed, so a take between the two has the prompt before its wake comes.
#[test]
fn a_flood_read_in_many_reads_is_one_wake_until_what_is_new_is_taken() {
    let Some(mut running) = shell() else { return };

    running.typed(FLOOD);
    running.until_file("flooded");
    running.until_woken("the flood");
    let besides = running.waiting_wakes();
    assert!(besides <= 1, "the prompt's at most, and not {besides}");

    running.until_row(LAST_OF_THE_FLOOD);
    running.until_prompt();
    running.typed(": > taken; echo after");
    running.until_file("taken");
    running.until_woken("what came once the flood was taken");
}

// The flood's last 23 lines and the prompt are the screen. Ten
// rows up, the view's first row is the line ten before the
// screen's first, from the lines the terminal keeps, and the
// prompt is ten rows under its foot.
#[test]
fn a_view_scrolled_up_is_taken_as_lines_that_left_the_screen_and_at_rest_as_the_screen_again() {
    let Some(mut running) = shell() else { return };
    running.typed(FLOOD);
    running.until_row(LAST_OF_THE_FLOOD);
    running.until_prompt();
    let of_the_flood = |number: u16| {
        format!("{number} of a flood, each line some sixty characters long, as these are")
    };
    assert_eq!(running.rows.first(), Some(&of_the_flood(2977)));

    running.session.scroll(RowsUp::new(10.0));
    assert!(running.take(), "a view that moved is a frame");
    assert_eq!(running.rows.first(), Some(&of_the_flood(2967)));
    assert_eq!(running.rows.last(), Some(&of_the_flood(2990)));

    running.session.scroll(RowsUp::new(0.0));
    assert!(!running.take(), "a view that did not move is none");

    running.session.rest();
    assert!(running.take(), "and so is a view put back at rest");
    assert_eq!(running.rows.first(), Some(&of_the_flood(2977)));
    assert_eq!(
        running.written().last().map(|row| row.as_str()),
        Some(PROMPT)
    );
}

#[test]
fn a_shell_that_is_not_shown_wakes_for_no_flood_and_once_when_it_is_shown_again() {
    let Some(mut running) = shell() else { return };
    running.hide();

    running.typed(FLOOD);
    running.until_file("flooded");
    assert_eq!(running.waiting_wakes(), 0, "not shown, so not woken");

    running.session.show(true);
    running.until_woken("shown again with a screen that changed");
    assert_eq!(running.waiting_wakes(), 0, "once");
    running.until_row(LAST_OF_THE_FLOOD);
}

// Nobody is woken for what a shell not shown writes: the count is how its
// holder knows of it all the same, and the modes how it knows a program
// that reads each key from one that only runs.
#[test]
fn what_a_program_writes_is_counted_shown_or_not_and_it_is_known_to_read_keys() {
    let Some(mut running) = shell() else { return };
    running.hide();
    let before = running.session.reads();
    running.typed(FLOOD);
    running.until_file("flooded");
    assert!(running.session.reads() > before);
    assert_eq!(running.waiting_wakes(), 0, "and nobody was woken");

    running.typed(COOKED_THEN_RAW);
    running.until_file("cooked");
    assert!(!running.session.reads_keys());
    fs::write(running.home.path().join("go"), "").expect("a file in the made-up home");
    running.until_file("raw");
    assert!(running.session.reads_keys());
}

// The marks are files the shell prints, as this one signs none itself.
#[test]
fn a_shell_that_is_not_shown_wakes_for_new_facts_and_for_no_flood_after_them() {
    let moves = mark("F", "folder=/somewhere;");
    let (starts, ends) = (mark("C", ""), mark("D;3", ""));
    let Some(mut running) = started_with(
        TerminalSetup::new(palette()).with_nonce(nonce()),
        SIZE,
        &[("moves", &moves), ("starts", &starts), ("ends", &ends)],
    ) else {
        return;
    };
    running.until_prompt();
    running.hide();

    running.typed("cat moves");
    running.until_woken("another folder");
    assert!(running.take());
    assert_eq!(running.facts.folder, Some(b"/somewhere".to_vec().into()));

    running.typed("cat starts");
    running.until_woken("a command's start");
    running.take();
    assert!(running.facts.running.is_some());

    running.typed("cat ends");
    running.until_woken("a command's end");
    running.typed(FLOOD);
    running.until_file("flooded");
    assert_eq!(running.waiting_wakes(), 0, "merged until a take");
    running.take();
    running.take();
    let ended = End::Known {
        exit_code: 3_i32,
        ran_for: None,
    };
    assert_eq!(running.facts.last_ended.map(|last| last.how), Some(ended));
    assert_eq!(running.facts.running, None);

    running.typed(&format!("{FLOOD}-again"));
    running.until_file("flooded-again");
    assert_eq!(running.waiting_wakes(), 0, "no fact is new");
}

#[test]
fn exit_typed_ends_the_shell_which_is_said_with_a_wake() {
    let Some(mut running) = shell() else { return };
    running.typed("exit");
    running.until("the shell has ended", |running| running.ended);
    assert!(running.session.latest().ended, "and at every take after");
}

// Not shown, it is woken for nothing its shell prints: the wake
// here is the end's own.
#[test]
fn a_shell_that_is_not_shown_still_wakes_when_it_ends() {
    let Some(mut running) = shell() else { return };
    running.hide();
    running.typed("exit");
    running.until_woken("the end of a shell that is not shown");
    assert!(running.session.latest().ended);
}

#[test]
fn a_new_size_is_the_screens_and_the_shell_is_told_it() {
    let Some(mut running) = shell() else { return };
    running
        .session
        .resize(of(97, 31))
        .expect("a shell that runs takes a size");
    running.typed("stty size");
    running.until_row("31 97");
    assert_eq!(running.rows.len(), 31);
}

// The program's side of it: what the system says the terminal's
// size is, pixels and all, at the start and after each new size.
// The screen's pixels are its cells times one cell's, across by the
// width and down by the height, which the PTY works out. A new
// scale with the same cells is a new size, and so is a cell too
// large to tell, which is told as not known both ways.
//
// A program that asks the terminal itself (`CSI 14 t`) reads the
// same pixels each time, the height first.
#[test]
fn the_shells_program_reads_the_screens_pixels_at_the_start_and_at_each_new_size() {
    let Some(mut running) = shell() else { return };
    running.reads_pixels("24 80 640 408\n", "408;640", "80 by 8, 24 by 17");

    let on_retina = TerminalSize {
        cell_pixels: PixelSize {
            width: 17,
            height: 34,
        },
        ..SIZE
    };
    running
        .session
        .resize(on_retina)
        .expect("a shell that runs takes a size");
    running.reads_pixels("24 80 1360 816\n", "816;1360", "the same cells");
    assert_eq!(running.rows.len(), 24, "and the same screen");

    let smaller = TerminalSize {
        grid: GridSize {
            columns: 100,
            rows: 30,
        },
        heights: PaneHeights::NONE,
        cell_pixels: PixelSize {
            width: 13,
            height: 25,
        },
    };
    running
        .session
        .resize(smaller)
        .expect("a shell that runs takes a size");
    running.reads_pixels("30 100 1300 750\n", "750;1300", "both at once");

    let too_large = TerminalSize {
        cell_pixels: PixelSize {
            width: 65_536,
            height: 25,
        },
        ..smaller
    };
    running
        .session
        .resize(too_large)
        .expect("a shell that runs takes a size");
    running.reads_pixels("30 100 0 0\n", "0;0", "not known");
}

// A program that draws by the window's pixels asks again when the
// system sends it the signal that says the window changed, and it
// sends one for a size that differs in a cell's pixels alone. The
// shell runs what it was told to at a signal before its next
// command, so a command is typed, and has run, before the file is
// asked for.
#[test]
fn a_new_size_that_differs_in_a_cells_pixels_alone_signals_the_program() {
    let Some(mut running) = shell() else { return };
    running.typed("trap 'echo changed >> signals' WINCH; : > trapped");
    running.until_file("trapped");
    let on_retina = TerminalSize {
        cell_pixels: PixelSize {
            width: 17,
            height: 34,
        },
        ..SIZE
    };
    running
        .session
        .resize(on_retina)
        .expect("a shell that runs takes a size");
    running.typed(": > nudged");
    running.until_file("nudged");
    running.typed("mv signals signalled");
    assert_eq!(running.until_file("signalled"), "changed\n");
}

// The pane's own height is no size of the program's: told the size it
// has, the system signals nobody. The size after it does.
#[test]
fn a_new_size_that_differs_in_its_panes_heights_alone_signals_nothing() {
    let Some(mut running) = shell() else { return };
    running.typed("trap 'echo changed >> signals' WINCH; : > trapped");
    running.until_file("trapped");
    for tenths in 1_u8..10 {
        let heights = PaneHeights {
            over: RowPart::new(f32::from(tenths) / 10.0),
            strip: RowsTall::new(1.0 + f32::from(tenths) / 10.0),
            input_box: RowsTall::new(2.0 + f32::from(tenths) / 10.0),
            box_grows: RowsTall::of_rows(tenths.into()),
        };
        let told = running.session.resize(TerminalSize { heights, ..SIZE });
        told.expect("a shell that runs takes a size");
    }
    running.typed(": > nudged");
    running.until_file("nudged");
    running.typed("ls signals > found 2> /dev/null; mv found looked");
    assert_eq!(running.until_file("looked"), "");
    let told = running.session.resize(of(80, 25));
    told.expect("a shell that runs takes a size");
    running.typed(": > again");
    running.until_file("again");
    running.typed("mv signals signalled");
    assert_eq!(running.until_file("signalled"), "changed\n");
}

// The reader holds the lock for a step of bytes it has, never while
// it waits for bytes: with the shell silent at its prompt, a take
// comes back at once, again and again. The takes are on a thread of
// their own, so that a reader that held the lock across its read
// fails this test at the deadline and does not hang it.
#[test]
fn with_the_shell_silent_a_take_comes_back_at_once_again_and_again() {
    let Some(running) = shell() else { return };
    let Running {
        mut session,
        home: _home,
        wakes: _wakes,
        ..
    } = running;
    let (told, hears) = channel();
    thread::spawn(move || {
        let frames = (0..TAKES)
            .filter(|_| session.latest().frame.is_some())
            .count();
        // Sent with the session, which the test then drops: a
        // thread that ended holding it would hang the shell up
        // while the test still waits.
        told.send((frames, session)).expect("a test that waits");
    });
    let (frames, _session) = hears
        .recv_timeout(DEADLINE)
        .expect("the takes came back: the reader does not hold the lock while it waits");
    // The prompt's last bytes may have come since the take that saw
    // it; nothing comes after them.
    assert!(frames <= 1, "{frames} of {TAKES} takes gave a frame");
}

// A screen holds two columns at least, and the shell must draw for
// the screen there is: it is told two, not the one asked for.
#[test]
fn the_shell_is_told_the_size_its_screen_really_took() {
    let tiny = of(1, 1);
    let Some(mut running) = started(tiny, &[]) else {
        return;
    };
    // Written under one name and moved to the other, so the file
    // waited for is never there half-written.
    running.typed("stty size > writing; mv writing at-start");
    assert_eq!(running.until_file("at-start"), "1 2\n");

    running
        .session
        .resize(tiny)
        .expect("a shell that runs takes a size");
    running.typed("stty size > writing; mv writing resized");
    assert_eq!(running.until_file("resized"), "1 2\n");
}

// The screen's answer is written to the shell by the session: the
// cursor is at the start of the row under the command.
#[test]
fn a_program_that_asks_where_the_cursor_is_reads_the_answer() {
    let Some(mut running) = shell() else { return };
    running.typed(". ./ask");
    running.until_row("got=[2;1R");
}

// The colors are the session's own, handed in where it started: the
// program reads the background it was started with, ended by a
// bell as it asked, and a gray of the 256, ended by ST.
#[test]
fn a_program_that_asks_what_a_color_is_reads_the_palettes() {
    let Some(mut running) = shell() else { return };
    running.typed(". ./ask-the-background");
    running.until_row(&format!("{BACKGROUND_SAID}abab/cdcd/efef"));
    // Typed before the shell is back at its prompt, the next line is
    // read late and its answer is written after the prompt, on that
    // row: so on Linux once, in CI.
    running.until_prompt();
    running.typed(". ./ask-a-gray");
    running.until_row("got=]4;232;rgb:0808/0808/0808ES");
}

// The answers wait in the PTY, unread, until it holds no more, and
// whoever writes the next one waits with them. Were that the
// reader, it would read no more of what the program prints, and
// the program would stop at its next full PTY, never to say it had
// asked them all.
#[test]
fn a_program_that_asks_and_reads_no_answer_does_not_stop_the_reader() {
    let Some(mut running) = shell() else { return };
    running.typed(". ./asks");
    running.until("the program has asked them all", |running| {
        running.rows.iter().any(|row| row.contains("asked-all"))
    });
}

#[test]
fn dropping_the_session_ends_the_shell_and_its_reader() {
    let Some(mut running) = shell() else { return };
    let pid = running.pid();
    assert!(alive(&pid));
    let Running { session, wakes, .. } = running;

    drop(session);

    until_gone(&pid);
    until_the_reader_ends(&wakes);
}

// The shell ignores the hang-up and floods without end. A drop
// that waited for the shell, or for the reader, which ends only
// when the shell does, would return with the shell gone: it
// returns with the shell still there, to be killed a moment later.
#[test]
fn the_drop_waits_for_neither_a_shell_that_floods_nor_its_reader() {
    let Some(mut running) = shell() else { return };
    let pid = running.pid();
    running.typed(FLOOD_WITHOUT_END);
    running.until_row("a flood that does not end");
    let Running { session, wakes, .. } = running;

    drop(session);

    assert!(alive(&pid), "the drop waited for the shell to end");
    until_gone(&pid);
    until_the_reader_ends(&wakes);
}

// The worst a closed pane can hold: a shell that ignores the
// hang-up, prints without end and reads nothing, with more typed
// to it than its PTY holds, so the write of it waits. It is killed,
// and on a Mac it cannot finish ending while its PTY holds what
// nobody reads: the reader reads on until it has.
#[test]
fn a_dropped_shell_that_floods_and_reads_nothing_still_ends() {
    let Some(mut running) = shell() else { return };
    let pid = running.pid();
    running.typed(DEAF_FLOOD_WITHOUT_END);
    running.until("the flood", |running| {
        running
            .rows
            .iter()
            .any(|row| row.contains("a deaf flood that does not end"))
    });
    let _sent = running.session.send(vec![b'x'; 1 << 20]);
    let Running { session, wakes, .. } = running;

    drop(session);

    until_gone(&pid);
    until_the_reader_ends(&wakes);
}

// Megabytes are sent to a job that reads none of them. The sends
// and the takes are on a thread of their own, so that one that
// waited on the write fails this test at the deadline and does not
// hang it. Past what may wait the sends are refused, which is the
// warning: with no bound there is none. Then the pane is closed
// with all of that still waiting, its writer held in a write: the
// drop comes back, as it waits for no thread, and the shell, its
// job and its reader all end.
#[test]
fn megabytes_sent_to_a_job_that_reads_nothing_wait_on_no_write_and_are_refused_past_the_bound() {
    let Some(mut running) = shell() else { return };
    let pid = running.pid();
    running.typed(DEAF);
    let job = running.until_file("deaf");
    let Running {
        mut session,
        wakes,
        home: _home,
        ..
    } = running;

    let (told, hears) = channel();
    thread::spawn(move || {
        let ((), lines) = logged(|| {
            for _ in 0..SENDS {
                let _sent = session.send(vec![b'x'; SEND_BYTES]);
                let _latest = session.latest();
            }
        });
        // Sent with the session, which the test then drops.
        told.send((lines, session)).expect("a test that waits");
    });
    let (lines, handed_back) = hears
        .recv_timeout(DEADLINE)
        .expect("every send and every take came back: neither waits on the write");

    // The one warning, and no word that sends are taken again:
    // the job reads nothing, so what waits never falls to half.
    assert_eq!(lines, [(Level::Warn, TYPED_REFUSED.to_owned())]);

    let (dropped, hears_dropped) = channel();
    thread::spawn(move || {
        drop(handed_back);
        dropped.send(()).expect("a test that waits");
    });
    hears_dropped
        .recv_timeout(DEADLINE)
        .expect("the drop came back: it waits for no write and no thread");

    until_gone(&pid);
    until_gone(job.trim());
    until_the_reader_ends(&wakes);
}

// What is typed fills its bound, unread, and more of it is
// refused. The program then asks where the cursor is and waits for
// the answer: it is taken, as answers have a bound of their own,
// and comes after all that was typed before it. With one bound for
// both it would be refused, and the program would wait for ever.
#[test]
fn a_program_with_a_megabyte_typed_to_it_unread_still_gets_the_answer_it_asks_for() {
    let Some(running) = shell() else { return };
    running.typed(". ./asks-behind");
    running.until_file("deaf");

    let ((), lines) = logged(|| {
        for _ in 0..SENDS / 2 {
            let _sent = running.session.send(vec![b'x'; SEND_BYTES]);
        }
    });
    assert_eq!(lines, [(Level::Warn, TYPED_REFUSED.to_owned())]);

    fs::write(running.home.path().join("go"), "").expect("a file in the made-up home");
    running.until_file("answered");
}

// The program writes nothing after its batch's first line, and does
// not end it: the wake for that line, and the frame it is in, are
// the reader's doing once it has waited as long as it will.
#[test]
fn a_batch_its_program_leaves_open_is_shown_all_the_same() {
    let Some(mut running) = shell() else { return };
    running.typed(BATCH_HELD_OPEN);
    running.until_row("held open");
    assert!(!running.home.path().join("go").exists());
    fs::write(running.home.path().join("go"), "").expect("the made-up home takes a file");
    running.until_row("ended");
}

// The session's own lines, on the thread that holds it; the
// reader's are held to the same by the tests at the foot of
// `reader.rs`.
#[test]
fn no_line_of_the_log_holds_what_was_typed_or_printed() {
    let (skipped, lines) = logged(|| {
        let Some(mut running) = shell() else {
            return true;
        };
        running.typed("echo TYPED''SECRET");
        running.until_row("TYPEDSECRET");
        running.typed("exit");
        running.until("the shell has ended", |running| running.ended);
        false
    });
    if skipped {
        return;
    }
    assert!(
        lines
            .iter()
            .any(|(_, line)| line == "a shell started: /bin/sh, 80 by 24, each cell 8 by 17 pixels"),
        "{lines:?}"
    );
    for (level, line) in &lines {
        assert!(!line.contains("SECRET"), "{level}: {line}");
        assert!(!line.contains(PROMPT), "{level}: {line}");
    }
}

use flux_drawlist::{CellText, DrawList, Item};
use flux_engine::{EngineShell, MakeShell, NoShell, Router, ShellStart};
use flux_keys::Keymap;
use flux_math::{GridSize, Size, TerminalSize};
use flux_paneframe::{Latest, Modes};
use flux_terminal::Terminal;
use flux_testlog::{at, logged};
use log::Level;

use crate::drive::{Drive as _, WINDOW, any_moment, every_pane, plain, start_with};

const NOTHING_NEW: Latest = Latest {
    frame: None,
    ended: false,
    modes: Modes { app_cursor: false },
};

// A shell with no thread and no lock: the terminal itself behind
// what the engine asks of a shell, so a test feeds it bytes and
// reads what the engine draws.
#[derive(Debug)]
struct Threadless(Terminal);

impl EngineShell for Threadless {
    fn resize(&mut self, size: TerminalSize) {
        self.0.resize(size.grid);
    }

    fn show(&mut self, _shown: bool) {}

    fn latest(&mut self) -> Latest {
        self.0.latest()
    }

    fn send(&mut self, _: Vec<u8>) {}
}

// Makes each pane a terminal already fed these bytes. The engine
// takes a shell's frame when the shell is made and at each new size,
// and at no other time until a shell can wake it.
#[derive(Debug)]
struct Fed(&'static [u8]);

impl MakeShell for Fed {
    fn make(&mut self, start: ShellStart<'_>) -> Result<Box<dyn EngineShell>, NoShell> {
        let mut terminal = Terminal::new(start.size.grid);
        // No program is there to be answered.
        let _answers = terminal.feed(self.0);
        Ok(Box::new(Threadless(terminal)))
    }
}

fn router_of(shells: Box<dyn MakeShell>) -> Router {
    let sidebar = flux_config::Config::default().sidebar;
    let start = start_with(WINDOW, Keymap::defaults(), sidebar, shells);
    Router::new(start, any_moment())
}

// Each row drawn in a grid and what it says, with a space where it
// has no cell.
pub(crate) fn lines(list: &DrawList) -> Vec<(u16, String)> {
    let mut lines = Vec::new();
    for (item, _) in list.clipped() {
        let Item::CellGrid(grid) = item else {
            continue;
        };
        for row in &grid.rows {
            let mut line = String::new();
            for cell in &row.cells {
                while line.chars().count() < usize::from(cell.column) {
                    line.push(' ');
                }
                match &cell.text {
                    CellText::Char(character) => line.push(*character),
                    CellText::Cluster(cluster) => line.push_str(cluster),
                }
            }
            lines.push((row.row, line));
        }
    }
    lines
}

pub(crate) fn line(row: u16, says: &str) -> (u16, String) {
    (row, says.to_owned())
}

// A wide character has its own column and leaves the next empty, so
// the letter after it is two columns on.
#[test]
fn bytes_fed_to_a_shell_with_no_thread_are_the_cells_its_pane_draws() {
    let written = "$ ls\r\nsrc  \u{6f22}x\x1b[5;3Hdeep".as_bytes();
    let router = router_of(Box::new(Fed(written)));
    assert_eq!(
        lines(&router.drawn()),
        [
            line(0, "$ ls"),
            line(1, "src  \u{6f22} x"),
            line(4, "  deep")
        ]
    );
}

#[test]
fn a_shell_with_no_thread_gives_a_frame_once_for_each_change_and_then_says_nothing_new() {
    let size = GridSize {
        columns: 20,
        rows: 4,
    };
    let mut terminal = Terminal::new(size);
    let _answers = terminal.feed(b"$ ");
    let mut shell: Box<dyn EngineShell> = Box::new(Threadless(terminal));
    let first = shell.latest();
    assert_eq!(first.frame.map(|frame| frame.size()), Some(size));
    assert_eq!(shell.latest(), NOTHING_NEW);
    assert_eq!(shell.latest(), NOTHING_NEW);
    let taller = GridSize {
        columns: 20,
        rows: 6,
    };
    shell.resize(plain(taller));
    assert_eq!(shell.latest().frame.map(|frame| frame.size()), Some(taller));
    assert_eq!(shell.latest(), NOTHING_NEW);
}

// The main area of the default window holds 35 rows of 16 points,
// and of one 246 points shorter, 20. A shorter screen keeps the
// cursor's row by letting rows go off its top: ten of them here.
#[test]
fn a_shell_with_no_thread_is_told_the_windows_new_size_and_the_frame_it_then_gives_is_drawn() {
    let mut router = router_of(Box::new(Fed(b"top\x1b[30;1Hlow")));
    assert_eq!(lines(&router.drawn()), [line(0, "top"), line(29, "low")]);
    router.resize(Size::new(1000.0, 354.0), any_moment());
    assert_eq!(lines(&router.drawn()), [line(19, "low")]);
}

// What `ls` printed and the prompt after it, with one name too long
// for a narrow pane.
const AFTER_LS: &[u8] =
    b"$ ls\r\nCargo.toml\r\ncrates\r\na-name-that-is-too-long-for-a-narrow-pane.txt\r\n$ ";

// The owner's own case: `ls`, and the window's corner dragged in and
// out again. The pane is 96 columns by 35 rows, then 21 by 3, where
// the long name is wrapped and all but the last rows are off the
// top, then 96 by 35 again.
#[test]
fn what_ls_printed_is_drawn_again_after_the_window_is_made_smaller_and_as_large_as_it_was() {
    let mut router = router_of(Box::new(Fed(AFTER_LS)));
    let printed = [
        line(0, "$ ls"),
        line(1, "Cargo.toml"),
        line(2, "crates"),
        line(3, "a-name-that-is-too-long-for-a-narrow-pane.txt"),
        line(4, "$"),
    ];
    assert_eq!(lines(&router.drawn()), printed);
    router.resize(Size::new(400.0, 82.0), any_moment());
    assert_eq!(
        lines(&router.drawn()),
        [
            line(0, "ng-for-a-narrow-pane."),
            line(1, "txt"),
            line(2, "$")
        ]
    );
    router.resize(WINDOW.size, any_moment());
    assert_eq!(lines(&router.drawn()), printed);
}

#[derive(Debug)]
struct NeverAFrame;

impl EngineShell for NeverAFrame {
    fn resize(&mut self, _: TerminalSize) {}

    fn show(&mut self, _: bool) {}

    fn latest(&mut self) -> Latest {
        NOTHING_NEW
    }

    fn send(&mut self, _: Vec<u8>) {}
}

#[derive(Debug)]
struct NoFrames;

impl MakeShell for NoFrames {
    fn make(&mut self, _: ShellStart<'_>) -> Result<Box<dyn EngineShell>, NoShell> {
        Ok(Box::new(NeverAFrame))
    }
}

// A shell owes a frame at its first take. One that gives none is a
// bug in the shell, and the pane has nothing to draw.
#[test]
fn a_shell_with_no_frame_at_its_first_take_is_drawn_empty_and_is_an_error_in_the_log() {
    let (router, logged) = logged(|| router_of(Box::new(NoFrames)));
    let pane = every_pane(&router)[0];
    assert_eq!(
        at(&logged, Level::Error),
        [format!(
            "the shell made for {pane:?} gave no frame at its first take: the pane is drawn empty"
        )]
    );
    assert_eq!(lines(&router.drawn()), []);
}

// A frame at its first take and never again, whatever it is told.
#[derive(Debug)]
struct OneFrame(Terminal);

impl EngineShell for OneFrame {
    fn resize(&mut self, _: TerminalSize) {}

    fn show(&mut self, _: bool) {}

    fn latest(&mut self) -> Latest {
        self.0.latest()
    }

    fn send(&mut self, _: Vec<u8>) {}
}

#[derive(Debug)]
struct OneFrameEach;

impl MakeShell for OneFrameEach {
    fn make(&mut self, start: ShellStart<'_>) -> Result<Box<dyn EngineShell>, NoShell> {
        let mut terminal = Terminal::new(start.size.grid);
        let _answers = terminal.feed(b"kept");
        Ok(Box::new(OneFrame(terminal)))
    }
}

// A shell owes a frame at the take after a new size too.
#[test]
fn a_shell_with_no_frame_after_a_new_size_keeps_the_frame_it_had_and_is_an_error_in_the_log() {
    let mut router = router_of(Box::new(OneFrameEach));
    let pane = every_pane(&router)[0];
    let ((), logged) = logged(|| router.resize(Size::new(1000.0, 354.0), any_moment()));
    assert_eq!(
        at(&logged, Level::Error),
        [format!(
            "the shell of {pane:?}, told it is GridSize {{ columns: 96, rows: 20 }}, gave no frame at the take after: the pane keeps the frame it had"
        )]
    );
    assert_eq!(lines(&router.drawn()), [line(0, "kept")]);
}

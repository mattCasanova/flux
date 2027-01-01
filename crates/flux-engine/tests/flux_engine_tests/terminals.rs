use flux_drawlist::{Cell as Drawn, CellGrid, CellRow, CellText, DrawList, Fill, Item};
use flux_engine::{EngineShell, MakeShell, NoShell, Router, Sent, ShellStart, Signs, StateStart};
use flux_keys::Keymap;
use flux_math::{GridSize, RowsUp, Size, TerminalSize};
use flux_paneframe::{
    BlockId, BlockOffers, BlockPart, BlockText, BranchTold, ChangesTold, Facts, Latest, Modes,
    Mouse, NoClear, Picking, Replied, Reply, Screen, Selecting,
};
use flux_shell::LineKeys;
use flux_terminal::{Terminal, TerminalSetup};
use flux_testlog::{at, logged};
use flux_testscene::{TERMINAL_FONT, default_theme};
use flux_views::TerminalStyle;
use log::Level;

use crate::drive::{Drive as _, WINDOW, any_moment, every_pane, plain, start_with};

const NOTHING_NEW: Latest = Latest {
    frame: None,
    ended: false,
    modes: Modes {
        app_cursor: false,
        in_front: Screen::Main,
        mouse: Mouse::NotAsked,
        mouse_sgr: false,
        alternate_scroll: true,
        bracketed_paste: false,
        focus_reports: false,
    },
    facts: Facts::NONE,
    replies: Vec::new(),
    started: Vec::new(),
    names: None,
    copies: Vec::new(),
};

// A shell with no thread and no lock: the terminal itself behind
// what the engine asks of a shell, so a test feeds it bytes and
// reads what the engine draws.
#[derive(Debug)]
struct Threadless(Terminal);

impl EngineShell for Threadless {
    fn resize(&mut self, size: TerminalSize) {
        self.0.resize_in_pane(size.grid, size.heights);
    }

    fn show(&mut self, _shown: bool) {}

    fn latest(&mut self) -> Latest {
        self.0.latest()
    }

    fn branch_is(&mut self, told: BranchTold) {
        self.0.branch_is(told);
    }

    fn changes_are(&mut self, told: ChangesTold) {
        self.0.changes_are(told);
    }

    fn send(&mut self, _: Vec<u8>) -> Sent {
        Sent::Taken
    }

    fn line_keys(&self) -> LineKeys {
        LineKeys::PLAIN
    }

    fn scroll(&mut self, by: RowsUp) {
        self.0.scroll(by);
    }

    fn rest(&mut self) {
        self.0.rest();
    }

    fn select(&mut self, what: Selecting) {
        self.0.select(what);
    }

    fn selected_text(&self) -> Option<String> {
        self.0.selected_text()
    }

    fn block_offers(&self, prompt: BlockId) -> Option<BlockOffers> {
        self.0.block_offers(prompt)
    }

    fn block_text(&self, prompt: BlockId, part: BlockPart) -> Option<BlockText> {
        self.0.block_text(prompt, part)
    }

    fn pick(&mut self, what: Picking) {
        self.0.pick(what);
    }

    fn last_ended_block(&self) -> Option<BlockId> {
        self.0.last_ended_block()
    }

    fn clear(&mut self) -> Result<(), NoClear> {
        self.0.clear()
    }

    fn signs(&self) -> Signs {
        Signs::default()
    }
}

// Makes each pane a terminal already fed these bytes. The engine
// takes a shell's frame when the shell is made and at each new size,
// and at no other time until a shell can wake it.
#[derive(Debug)]
struct Fed(&'static [u8]);

impl MakeShell for Fed {
    fn make(&mut self, start: ShellStart<'_>) -> Result<Box<dyn EngineShell>, NoShell> {
        let mut terminal =
            Terminal::in_pane(start.size.grid, start.size.heights, start.setup.clone());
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

// Red text, then bold text on a blue bar that an erase runs to the
// pane's edge, 96 columns along.
#[test]
fn the_colors_a_program_asked_for_are_the_colors_of_the_cells_and_the_fills_its_pane_draws() {
    let written = b"\x1b[31mred\x1b[m \x1b[1;44mbar\x1b[K\x1b[m\r\nplain";
    let router = router_of(Box::new(Fed(written)));
    let theme = router.theme();
    let list = router.drawn();
    let grids: Vec<&CellGrid> = list
        .items()
        .iter()
        .filter_map(|item| match item {
            Item::CellGrid(grid) => Some(grid),
            Item::Rect { .. } | Item::Shadow { .. } | Item::Text(_) | Item::Icon { .. } => None,
        })
        .collect();
    assert_eq!(grids.len(), 1);
    let (red, blue, ink) = (theme.ansi[1], theme.ansi[4], theme.foreground);
    let bold = theme.ui.bold_text;
    assert_eq!(
        grids[0].rows,
        [
            CellRow {
                row: 0,
                cells: vec![
                    Drawn::new(0, 'r', red),
                    Drawn::new(1, 'e', red),
                    Drawn::new(2, 'd', red),
                    Drawn::new(4, 'b', bold).bold(),
                    Drawn::new(5, 'a', bold).bold(),
                    Drawn::new(6, 'r', bold).bold(),
                ],
            },
            CellRow {
                row: 1,
                cells: "plain"
                    .chars()
                    .zip(0..)
                    .map(|(letter, column)| Drawn::new(column, letter, ink))
                    .collect(),
            },
        ]
    );
    assert_eq!(
        grids[0].fills,
        [
            Fill::new(0, 4..96, blue),
            Fill::new(1, 5..6, theme.ui.cursor)
        ],
        "the bar, and the cursor after `plain`"
    );
}

// `[theme] bold_is_bright`, as the state is handed it.
#[test]
fn bold_red_is_drawn_in_bright_red_where_the_settings_say_so_and_in_red_where_they_do_not() {
    let color_with = |bold_is_bright: bool| {
        let sidebar = flux_config::Config::default().sidebar;
        let shells = Box::new(Fed(b"\x1b[1;31mx"));
        let start = StateStart {
            terminal: TerminalStyle::new(TERMINAL_FONT).with_bold_is_bright(bold_is_bright),
            ..start_with(WINDOW, Keymap::defaults(), sidebar, shells)
        };
        let router = Router::new(start, any_moment());
        let list = router.drawn();
        let drawn = list.items().iter().find_map(|item| match item {
            Item::CellGrid(grid) => grid.rows.first().and_then(|row| row.cells.first().cloned()),
            Item::Rect { .. } | Item::Shadow { .. } | Item::Text(_) | Item::Icon { .. } => None,
        });
        let theme = router.theme();
        (drawn.map(|cell| cell.color), theme.ansi[1], theme.ansi[9])
    };
    let (on, _, bright) = color_with(true);
    assert_eq!(on, Some(bright));
    let (off, red, _) = color_with(false);
    assert_eq!(off, Some(red));
}

#[test]
fn a_shell_with_no_thread_gives_a_frame_once_for_each_change_and_then_says_nothing_new() {
    let size = GridSize {
        columns: 20,
        rows: 4,
    };
    let mut terminal = Terminal::new(size, TerminalSetup::new(default_theme().palette()));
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

// A hundred lines in a pane of 35 rows and a part of one: all but the
// last 34 have left the screen's top, and are lines Flux keeps, and a
// part of the last of those is in view. A window 160 points taller has
// a pane of ten rows more, and the screen no rows to fill them with:
// the pane draws the ten lines before those it showed, above them.
#[test]
fn lines_that_left_the_screen_are_drawn_above_it_once_the_window_is_taller() {
    const LINES: u16 = 100;
    let written: Vec<u8> = (0..LINES)
        .flat_map(|number| format!("line {number}\r\n").into_bytes())
        .collect();
    let numbered = |from: u16, rows: u16| -> Vec<(u16, String)> {
        (0..rows)
            .map(|row| (row, format!("line {}", from + row)))
            .collect()
    };
    let mut router = router_of(Box::new(Fed(written.leak())));
    assert_eq!(lines(&router.drawn()), numbered(LINES - 35, 35));
    let taller = Size::new(WINDOW.size.width, WINDOW.size.height + 160.0);
    router.resize(taller, any_moment());
    assert_eq!(
        lines(&router.drawn()),
        numbered(LINES - 45, 45),
        "and the cursor's row, with nothing on it, is the pane's last"
    );
    router.resize(WINDOW.size, any_moment());
    assert_eq!(lines(&router.drawn()), numbered(LINES - 35, 35));
}

#[derive(Debug)]
struct NeverAFrame;

impl EngineShell for NeverAFrame {
    fn resize(&mut self, _: TerminalSize) {}

    fn show(&mut self, _: bool) {}

    fn latest(&mut self) -> Latest {
        NOTHING_NEW
    }

    fn branch_is(&mut self, _: BranchTold) {}

    fn changes_are(&mut self, _: ChangesTold) {}

    fn send(&mut self, _: Vec<u8>) -> Sent {
        Sent::Taken
    }

    fn line_keys(&self) -> LineKeys {
        LineKeys::PLAIN
    }

    fn scroll(&mut self, _: RowsUp) {}

    fn rest(&mut self) {}

    fn select(&mut self, _: Selecting) {}

    fn selected_text(&self) -> Option<String> {
        None
    }

    fn block_offers(&self, _prompt: BlockId) -> Option<BlockOffers> {
        None
    }

    fn block_text(&self, _prompt: BlockId, _part: BlockPart) -> Option<BlockText> {
        None
    }

    fn pick(&mut self, _: Picking) {}

    fn last_ended_block(&self) -> Option<BlockId> {
        None
    }

    fn clear(&mut self) -> Result<(), NoClear> {
        Err(NoClear::NoShell)
    }

    fn signs(&self) -> Signs {
        Signs::default()
    }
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

// A frame at its first take and never again, whatever it is told, and a
// reply to what nobody sent.
#[derive(Debug)]
struct OneFrame(Terminal, Vec<Reply>);

impl EngineShell for OneFrame {
    fn resize(&mut self, _: TerminalSize) {}

    fn show(&mut self, _: bool) {}

    fn latest(&mut self) -> Latest {
        Latest {
            replies: std::mem::take(&mut self.1),
            started: Vec::new(),
            names: None,
            ..self.0.latest()
        }
    }

    fn branch_is(&mut self, _: BranchTold) {}

    fn changes_are(&mut self, _: ChangesTold) {}

    fn send(&mut self, _: Vec<u8>) -> Sent {
        Sent::Taken
    }

    fn line_keys(&self) -> LineKeys {
        LineKeys::PLAIN
    }

    fn scroll(&mut self, _: RowsUp) {}

    fn rest(&mut self) {}

    fn select(&mut self, _: Selecting) {}

    fn selected_text(&self) -> Option<String> {
        None
    }

    fn block_offers(&self, _prompt: BlockId) -> Option<BlockOffers> {
        None
    }

    fn block_text(&self, _prompt: BlockId, _part: BlockPart) -> Option<BlockText> {
        None
    }

    fn pick(&mut self, _: Picking) {}

    fn last_ended_block(&self) -> Option<BlockId> {
        None
    }

    fn clear(&mut self) -> Result<(), NoClear> {
        Err(NoClear::NoShell)
    }

    fn signs(&self) -> Signs {
        Signs::default()
    }
}

#[derive(Debug)]
struct OneFrameEach;

impl MakeShell for OneFrameEach {
    fn make(&mut self, start: ShellStart<'_>) -> Result<Box<dyn EngineShell>, NoShell> {
        let mut terminal =
            Terminal::in_pane(start.size.grid, start.size.heights, start.setup.clone());
        let _answers = terminal.feed(b"kept");
        let said = Replied::Line(b"secret".to_vec().into());
        Ok(Box::new(OneFrame(
            terminal,
            vec![Reply {
                to: Some(1),
                last: None,
                said,
            }],
        )))
    }
}

#[test]
fn a_reply_to_what_nobody_sent_is_dropped_and_only_the_log_says_so() {
    let (router, logged) = logged(|| router_of(Box::new(OneFrameEach)));
    let pane = every_pane(&router)[0];
    let said = format!("the shell of {pane:?} replies to what was not sent, and it is dropped");
    assert!(
        at(&logged, Level::Debug).contains(&said.as_str()),
        "{logged:?}"
    );
    assert_eq!(lines(&router.drawn()), [line(0, "kept")]);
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

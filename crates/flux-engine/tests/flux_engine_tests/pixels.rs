use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;

use flux_config::Config;
use flux_engine::{
    EngineShell, Handed, MakeShell, News, NoShell, Router, Sent, ShellStart, Signs, WindowShape,
};
use flux_font::CellSize;
use flux_input::Input;
use flux_keys::{Action, Keymap};
use flux_math::{GridSize, PaneHeights, PixelSize, RowsTall, RowsUp, Scale, Size, TerminalSize};
use flux_paneframe::{
    BlockId, BlockOffers, BlockPart, BlockText, BranchTold, ChangesTold, Latest, NoClear, Picking,
    Selecting,
};
use flux_shell::LineKeys;
use flux_terminal::Terminal;
use flux_testlog::{at, logged};
use flux_testscene::{CELL_PIXELS, HalfItsSize, STRIP_HEIGHT, WithCell, WithPixels};
use flux_window::App as _;
use log::Level;

use crate::drive::{
    DATE, Drive as _, WINDOW, any_moment, cells, every_pane, in_whole_rows, noting, start_with,
};
use crate::engine::{SIZE, running_on};
use crate::fakes::{NotingShells, ShellsRecord, cell_at, pixels_at};
use crate::terminals::{line, lines};

// What a shell's PTY is told a cell is, in pixels. The engine asks
// its renderer and hands the answer on: every size here is made up,
// and none is what another works out to, so a build that turned
// points into pixels itself, or swapped the two sides, or left the
// pixels out, tells a shell something else.

const fn pixels(width: u32, height: u32) -> PixelSize {
    PixelSize { width, height }
}

// The made-up cell's points on a Retina screen: twice the pixels.
const RETINA: PixelSize = pixels(16, 32);

const fn sized(columns: u16, rows: u16, cell_pixels: PixelSize) -> TerminalSize {
    TerminalSize {
        grid: GridSize { columns, rows },
        cell_pixels,
        heights: PaneHeights {
            strip: STRIP_HEIGHT,
            ..PaneHeights::NONE
        },
    }
}

// On a screen where the made-up cell is `cell` pixels.
fn on(cell: &WithPixels) -> Handed<'_> {
    Handed {
        text: &HalfItsSize,
        pixels: cell,
        now: Instant::now(),
        date: DATE,
        zoom: 1.0,
    }
}

fn noting_on(cell: WithPixels) -> (Router, Rc<ShellsRecord>) {
    let (shells, record) = NotingShells::new();
    let sidebar = Config::default().sidebar;
    let start = start_with(WINDOW, Keymap::defaults(), sidebar, Box::new(shells));
    (Router::new(start, on(&cell)), record)
}

// The last is more than a PTY keeps: that is the shell's to say, and
// the engine hands it on like any other.
#[test]
fn a_shell_is_started_with_the_cell_s_pixels_exactly_as_they_were_said() {
    for cell in [
        pixels(8, 17),
        pixels(13, 25),
        pixels(17, 34),
        pixels(70_000, 3),
    ] {
        let screen = WithPixels(cell);
        let (mut router, shells) = noting_on(screen);
        assert_eq!(shells.made()[0].size, sized(96, 35, cell), "the first");
        router.run(Action::SplitRight, on(&screen));
        assert_eq!(shells.made()[1].size, sized(47, 35, cell), "the split's");
        assert_eq!(
            shells.told(),
            [(every_pane(&router)[0], sized(47, 35, cell))],
            "and the pane it cut"
        );
    }
}

#[test]
fn a_new_size_in_cells_is_told_with_the_cell_s_pixels_of_that_moment() {
    let plain = WithPixels(CELL_PIXELS);
    let (mut router, shells) = noting_on(plain);
    let pane = every_pane(&router)[0];
    for cell in [pixels(8, 17), pixels(13, 25), pixels(17, 34)] {
        // 800 by 500, and back: 570 by 466 is 71 columns and 29 rows.
        router.resize(Size::new(800.0, 500.0), on(&WithPixels(cell)));
        assert_eq!(shells.told(), [(pane, sized(71, 29, cell))]);
        router.resize(WINDOW.size, on(&WithPixels(cell)));
        assert_eq!(shells.told(), [(pane, sized(96, 35, cell))]);
    }
}

// The window dragged from a plain screen to a Retina one where the
// cell is the same points: each pane holds the cells it held, and
// its shell is told once, the same cells and the new pixels. The
// first tab has two panes and is in front; the second is behind.
#[test]
fn a_new_scale_that_leaves_the_cells_tells_each_shell_on_screen_once_with_the_new_pixels() {
    let (mut router, shells) = noting(WINDOW, Config::default().sidebar, &HalfItsSize);
    router.act(Action::NewTab);
    router.act(Action::PrevTab);
    router.act(Action::SplitRight);
    let panes = every_pane(&router);
    let (left, right, behind) = (panes[0], panes[1], panes[2]);
    let _so_far = shells.told();

    let retina = WithPixels(RETINA);
    assert!(
        router.input(Input::Scale(Scale(2.0)), on(&retina)),
        "it is drawn again"
    );
    assert_eq!(
        shells.told(),
        [
            (left, sized(47, 35, RETINA)),
            (right, sized(47, 35, RETINA))
        ],
        "one telling each"
    );
    assert_eq!(shells.size_of(behind), Some(cells(96, 35)), "untold");

    let _drawn_again = router.input(Input::Scale(Scale(2.0)), on(&retina));
    router.resize(WINDOW.size, on(&retina));
    assert_eq!(shells.told(), [], "the same size and pixels tell nothing");

    router.run(Action::NextTab, on(&retina));
    assert_eq!(
        shells.told(),
        [(behind, sized(96, 35, RETINA))],
        "told when it comes in front"
    );
    router.run(Action::PrevTab, on(&retina));
    assert_eq!(shells.told(), [], "the others were told already");
}

// A cell of 10 points by 22 and 20 pixels by 44: the room holds
// other cells, and they are other pixels. One telling says both.
#[test]
fn a_new_scale_that_changes_the_cells_too_tells_each_shell_both_at_once() {
    let (mut router, shells) = noting(WINDOW, Config::default().sidebar, &HalfItsSize);
    let pane = every_pane(&router)[0];
    let cell = pixels(20, 44);
    let larger = WithCell(CellSize {
        width: 10.0,
        height: 22.0,
    });
    let on_the_new_screen = Handed {
        text: &larger,
        pixels: &WithPixels(cell),
        now: Instant::now(),
        date: DATE,
        zoom: 1.0,
    };
    assert!(router.input(Input::Scale(Scale(2.0)), on_the_new_screen));
    let told = TerminalSize {
        heights: PaneHeights {
            strip: RowsTall::ROW,
            ..PaneHeights::NONE
        },
        ..sized(77, 25, cell)
    };
    assert_eq!(shells.told(), [(pane, told)]);
}

// The renderer says the pixels and the engine hands them on. The
// stand-in's cell is the same points at scales 1 and 3 and other
// pixels, and at scale 2 both are others.
#[test]
fn through_the_engine_each_shell_is_told_the_pixels_its_renderer_says_at_each_scale() {
    let window = WindowShape {
        size: SIZE,
        ..WINDOW
    };
    let (router, shells) = noting(window, Config::default().sidebar, &HalfItsSize);
    let pane = every_pane(&router)[0];
    let mut running = running_on(router);

    running.engine.input(Input::Scale(Scale(3.0)));
    assert_eq!(
        shells.told(),
        [(pane, sized(96, 35, pixels_at(Scale(3.0))))],
        "the same cells, the new screen's pixels"
    );
    running.engine.input(Input::Scale(Scale(3.0)));
    assert_eq!(shells.told(), [], "once");

    running.window.size.set(Size::new(800.0, 500.0));
    running.engine.resized(PixelSize {
        width: 2400,
        height: 1500,
    });
    assert_eq!(
        shells.told(),
        [(pane, sized(71, 29, pixels_at(Scale(3.0))))],
        "a new size on that screen"
    );

    running.engine.pick(Action::NewTab);
    assert_eq!(
        shells.made().last().map(|made| made.size),
        Some(sized(71, 29, pixels_at(Scale(3.0)))),
        "a shell started on that screen"
    );

    running.engine.input(Input::Scale(Scale(2.0)));
    let grid = cell_at(Scale(2.0)).fit(Size::new(570.0, 466.0));
    assert_eq!(
        shells.told(),
        [(
            every_pane_of(&shells)[1],
            TerminalSize {
                grid,
                cell_pixels: pixels_at(Scale(2.0)),
                heights: PaneHeights {
                    strip: RowsTall::new(22.0 / cell_at(Scale(2.0)).height),
                    ..PaneHeights::NONE
                },
            }
        )],
        "the tab in front; the one behind waits"
    );
}

fn every_pane_of(shells: &ShellsRecord) -> Vec<flux_mux::PaneId> {
    shells.made().iter().map(|made| made.pane).collect()
}

// The terminal itself behind what the engine asks of a shell, each
// telling handed on as it comes and noted: whether one gives a
// frame is the terminal's own rule, as it is a real shell's.
#[derive(Debug)]
struct Bare {
    terminal: Terminal,
    told: Rc<RefCell<Vec<TerminalSize>>>,
}

impl EngineShell for Bare {
    fn resize(&mut self, size: TerminalSize) {
        self.told.borrow_mut().push(in_whole_rows(size));
        self.terminal.resize_in_pane(size.grid, size.heights);
    }

    fn show(&mut self, _: bool) {}

    fn latest(&mut self) -> Latest {
        self.terminal.latest()
    }

    fn branch_is(&mut self, _: BranchTold) {}

    fn changes_are(&mut self, _: ChangesTold) {}

    fn send(&mut self, _: Vec<u8>) -> Sent {
        Sent::Taken
    }

    fn line_keys(&self) -> LineKeys {
        LineKeys::PLAIN
    }

    fn scroll(&mut self, by: RowsUp) {
        self.terminal.scroll(by);
    }

    fn rest(&mut self) {
        self.terminal.rest();
    }

    fn select(&mut self, what: Selecting) {
        self.terminal.select(what);
    }

    fn selected_text(&self) -> Option<String> {
        self.terminal.selected_text()
    }

    fn block_offers(&self, prompt: BlockId) -> Option<BlockOffers> {
        self.terminal.block_offers(prompt)
    }

    fn block_text(&self, prompt: BlockId, part: BlockPart) -> Option<BlockText> {
        self.terminal.block_text(prompt, part)
    }

    fn pick(&mut self, what: Picking) {
        self.terminal.pick(what);
    }

    fn last_ended_block(&self) -> Option<BlockId> {
        self.terminal.last_ended_block()
    }

    fn clear(&mut self) -> Result<(), NoClear> {
        self.terminal.clear()
    }

    fn signs(&self) -> Signs {
        Signs::default()
    }
}

#[derive(Debug)]
struct Bares(Rc<RefCell<Vec<TerminalSize>>>);

impl MakeShell for Bares {
    fn make(&mut self, start: ShellStart<'_>) -> Result<Box<dyn EngineShell>, NoShell> {
        let mut terminal =
            Terminal::in_pane(start.size.grid, start.size.heights, start.setup.clone());
        let _answers = terminal.feed(b"kept");
        Ok(Box::new(Bare {
            terminal,
            told: Rc::clone(&self.0),
        }))
    }
}

// A router of one pane with a terminal in it, on the plain screen,
// and each size that terminal is told.
fn with_a_bare_terminal() -> (Router, Rc<RefCell<Vec<TerminalSize>>>) {
    let told = Rc::new(RefCell::new(Vec::new()));
    let sidebar = Config::default().sidebar;
    let shells = Box::new(Bares(Rc::clone(&told)));
    let start = start_with(WINDOW, Keymap::defaults(), sidebar, shells);
    (Router::new(start, any_moment()), told)
}

// A shell owes a frame at the take after a new size in cells. A size
// that differs in a cell's pixels alone changes no row, so none is
// owed, a terminal gives none, and that is no error: the pane keeps
// the frame it had. The same shell given other cells does give one.
#[test]
fn a_shell_told_new_pixels_and_the_same_cells_owes_no_frame() {
    let (mut router, told) = with_a_bare_terminal();
    let retina = WithPixels(RETINA);
    let (changed, said) = logged(|| router.input(Input::Scale(Scale(2.0)), on(&retina)));
    assert!(
        changed,
        "a new scale is drawn again, whatever the panes show"
    );
    assert_eq!(*told.borrow(), [sized(96, 35, RETINA)], "told once");
    assert_eq!(at(&said, Level::Error), Vec::<&str>::new());
    assert_eq!(at(&said, Level::Warn), Vec::<&str>::new());
    assert_eq!(lines(&router.drawn()), [line(0, "kept")]);

    let ((), of_new_cells) = logged(|| router.resize(Size::new(1000.0, 354.0), on(&retina)));
    assert_eq!(told.borrow().len(), 2);
    assert_eq!(at(&of_new_cells, Level::Error), Vec::<&str>::new());
    assert_eq!(lines(&router.drawn()), [line(0, "kept")]);
}

// What a keep says changed is what a pane shows. A pane told the
// cells it had, of other pixels, shows what it did: the shell is
// told, for its PTY, and no frame is asked for on that account. The
// call here is news of a pane with nothing new, which by itself
// draws nothing, so what it gives back is the keep's word alone.
#[test]
fn a_telling_of_new_pixels_alone_changes_nothing_drawn() {
    let (mut router, told) = with_a_bare_terminal();
    let pane = every_pane(&router)[0];
    let retina = WithPixels(RETINA);
    assert!(!router.hear(News::Shell(pane), any_moment()), "nothing new");

    assert!(!router.hear(News::Shell(pane), on(&retina)));
    assert_eq!(*told.borrow(), [sized(96, 35, RETINA)], "and it was told");
    assert!(!router.hear(News::Shell(pane), on(&retina)));
    assert_eq!(told.borrow().len(), 1, "the same size tells nothing");

    let smaller = WithCell(CellSize {
        width: 16.0,
        height: 32.0,
    });
    let other_cells = Handed {
        text: &smaller,
        pixels: &retina,
        now: Instant::now(),
        date: DATE,
        zoom: 1.0,
    };
    assert!(
        router.hear(News::Shell(pane), other_cells),
        "new cells are a new frame"
    );
    assert_eq!(told.borrow().len(), 2);
}

// A pane that shows why it has no shell is laid out by its cells: of
// other pixels, it is as it was, and nothing is drawn again for it.
#[test]
fn a_pane_with_no_shell_told_new_pixels_alone_changes_nothing_drawn() {
    let (shells, record) = NotingShells::new();
    record.fail("no shell starts in this test");
    let sidebar = Config::default().sidebar;
    let start = start_with(WINDOW, Keymap::defaults(), sidebar, Box::new(shells));
    let mut router = Router::new(start, any_moment());
    let pane = every_pane(&router)[0];
    let before = lines(&router.drawn());
    assert!(!before.is_empty(), "the reason is drawn");

    assert!(!router.hear(News::Shell(pane), on(&WithPixels(RETINA))));
    assert_eq!(lines(&router.drawn()), before);
}

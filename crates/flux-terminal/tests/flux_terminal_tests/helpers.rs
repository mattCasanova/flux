use flux_cells::{Cell, CellKind, Row};
use flux_color::Color;
use flux_math::GridSize;
use flux_palette::Palette;
use flux_paneframe::{Facts, Latest};
use flux_screenbuffer::ScreenBuffer;
use flux_terminal::{Terminal, TerminalSetup};

pub(crate) const SIZE: GridSize = GridSize {
    columns: 20,
    rows: 3,
};

pub(crate) const FOREGROUND: Color = Color::from_rgb(0x12, 0x34, 0x56);
pub(crate) const BACKGROUND: Color = Color::from_rgb(0xab, 0xcd, 0xef);
pub(crate) const CURSOR: Color = Color::from_rgb(0xfe, 0xdc, 0xba);

// No theme's colors: no two of them alike, and no color with two
// channels alike, so one answered in another's place, or with its
// channels out of order, is seen. The sixteen go from 01/21/41 up
// by 10/11/12 a color, so the last is f1/c6/f5.
pub(crate) fn palette() -> Palette {
    let mut sixteen = [Color::BLACK; 16];
    for (number, color) in (0_u8..).zip(&mut sixteen) {
        *color = Color::from_rgb(
            0x01 + number * 0x10,
            0x21 + number * 0x0b,
            0x41 + number * 0x0c,
        );
    }
    Palette::new(FOREGROUND, BACKGROUND)
        .with_cursor(CURSOR)
        .with_sixteen(sixteen)
}

// What a terminal of these tests is made with: the made-up palette,
// and as many lines kept as a terminal keeps where nobody says,
// which is more than any of them writes. The tests of the bound
// itself set their own.
pub(crate) fn setup() -> TerminalSetup {
    TerminalSetup::new(palette())
}

// Dice with a seed, so a test that fails fails again.
#[derive(Debug)]
pub(crate) struct Dice(u64);

impl Dice {
    pub(crate) const fn new(seed: u64) -> Self {
        Self(seed)
    }

    pub(crate) fn roll(&mut self, sides: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        usize::try_from(self.0 >> 33).expect("31 bits") % sides
    }
}

pub(crate) const fn size(columns: u16, rows: u16) -> GridSize {
    GridSize { columns, rows }
}

pub(crate) fn terminal(size: GridSize) -> Terminal {
    Terminal::new(size, setup())
}

// The rows of the frame a terminal gives now, and its cursor's
// column and row. Something is fed first that changes nothing, as a
// take with nothing new gives no frame.
pub(crate) fn shown(terminal: &mut Terminal) -> (Vec<Row>, (u16, u16)) {
    let answered = terminal.feed(b"\x1b[m");
    assert_eq!(answered, b"");
    let frame = terminal.latest().frame.expect("a frame after a feed");
    let cursor = frame.cursor().expect("a terminal's frame has a cursor");
    (frame.rows().to_vec(), (cursor.column(), cursor.row()))
}

// All but what a pane with no marks never says.
pub(crate) fn with_no_word_of_marks(latest: Latest) -> Latest {
    Latest {
        started: Vec::new(),
        names: None,
        facts: Facts::NONE,
        frame: latest.frame.map(|frame| frame.with_typed(Vec::new())),
        ..latest
    }
}

pub(crate) fn rows<const N: usize>(texts: [&str; N]) -> Vec<Row> {
    texts.into_iter().map(Row::from).collect()
}

pub(crate) const WIDE: char = '\u{6f22}';

// A wide character with one cell, its second erased.
pub(crate) const CUT: Cell = Cell::new(WIDE).of_kind(CellKind::Wide);

// A screen fed what a program wrote, with nobody told what happened
// in it and nothing lifted from it.
pub(crate) fn write(screen: &mut ScreenBuffer, bytes: &[u8]) {
    let mut feed = screen.feed(bytes);
    while feed.step().is_some() {}
}

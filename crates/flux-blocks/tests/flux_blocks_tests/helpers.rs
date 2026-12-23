use flux_cells::{Ansi, Cell, CellColor, CellKind, Mark, Row};

pub(crate) const WIDE: char = '\u{6f22}';

// A wide character as a screen holds it: its cell, and the blank
// that is its second.
pub(crate) fn wide(character: char) -> [Cell; 2] {
    [
        Cell::new(character).of_kind(CellKind::Wide),
        Cell::BLANK.of_kind(CellKind::WideSpacer),
    ]
}

pub(crate) const EDGE: Cell = Cell::BLANK.of_kind(CellKind::EdgeSpacer);

pub(crate) fn cells(text: &str) -> Vec<Cell> {
    text.chars().map(Cell::new).collect()
}

// A row of plain text that says its line goes on.
pub(crate) fn wrapping(text: &str) -> Row {
    Row::new(cells(text)).wrapping()
}

pub(crate) fn red_bold(character: char) -> Cell {
    Cell::new(character)
        .with_foreground(Ansi::Red.color())
        .with(Mark::Bold)
}

pub(crate) fn on_blue(character: char) -> Cell {
    Cell::new(character).with_background(CellColor::Indexed(21))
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

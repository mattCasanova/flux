use crate::cell::Cell;

// One row of a screen, left to right: the cell at `n` is column `n`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Row {
    cells: Vec<Cell>,
}

impl Row {
    #[must_use]
    pub const fn new(cells: Vec<Cell>) -> Self {
        Self { cells }
    }

    #[must_use]
    pub fn cells(&self) -> &[Cell] {
        &self.cells
    }
}

// A cell for each character, in order.
impl From<&str> for Row {
    fn from(text: &str) -> Self {
        Self::new(text.chars().map(Cell::new).collect())
    }
}

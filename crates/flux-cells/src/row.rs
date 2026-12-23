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

    // As far as the last cell that is not blank: what a program
    // wrote on a line, and none of the screen's empty room after
    // it. A colored bar that runs to the screen's edge is kept
    // whole, as its spaces are not blank.
    #[must_use]
    pub fn trimmed(cells: &[Cell]) -> Self {
        let kept = cells
            .iter()
            .rposition(|cell| !cell.is_blank())
            .map_or(0, |last| last + 1);
        Self::new(cells.iter().take(kept).copied().collect())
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

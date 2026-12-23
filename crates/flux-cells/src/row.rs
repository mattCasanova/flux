use crate::cell::Cell;
use crate::kind::CellKind;

// One row of a screen, left to right: the cell at `n` is column `n`.
// A line of what a program wrote is one row, or several where the
// screen was too narrow for it: each of those but the last says its
// line goes on in the row after it (`wraps`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Row {
    cells: Vec<Cell>,
    wraps: bool,
}

impl Row {
    // A row that ends its line.
    #[must_use]
    pub const fn new(cells: Vec<Cell>) -> Self {
        Self {
            cells,
            wraps: false,
        }
    }

    // The row as one whose line goes on in the row after it. Such
    // a row is made of every cell it has, from the first column to
    // the screen's last, and none trimmed: a blank at its end is a
    // space of the line, between what this row holds of it and what
    // the next does, and its width is the width the line was
    // wrapped at.
    #[must_use]
    pub fn wrapping(self) -> Self {
        Self {
            wraps: true,
            ..self
        }
    }

    // A row that ends its line, as far as the last cell that is
    // not blank: what a program wrote on a line, and none of the
    // screen's empty room after it. A colored bar that runs to the
    // screen's edge is kept whole, as its spaces are not blank.
    //
    // The blank after a wide character is kept with it though it is
    // the last: it is half of what the program wrote, and a row's
    // cells do not turn on what color that half is in.
    #[must_use]
    pub fn trimmed(cells: &[Cell]) -> Self {
        let written = cells
            .iter()
            .rposition(|cell| !cell.is_blank())
            .map_or(0, |last| last + 1);
        let ends_wide = written
            .checked_sub(1)
            .and_then(|last| cells.get(last))
            .is_some_and(|last| last.kind() == CellKind::Wide);
        let spacer = cells
            .get(written)
            .is_some_and(|after| after.kind() == CellKind::WideSpacer);
        let kept = written + usize::from(ends_wide && spacer);
        Self::new(cells.iter().take(kept).copied().collect())
    }

    #[must_use]
    pub fn cells(&self) -> &[Cell] {
        &self.cells
    }

    // Whether its line goes on in the row after it.
    #[must_use]
    pub const fn wraps(&self) -> bool {
        self.wraps
    }
}

// A cell for each character, in order.
impl From<&str> for Row {
    fn from(text: &str) -> Self {
        Self::new(text.chars().map(Cell::new).collect())
    }
}

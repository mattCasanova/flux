use alacritty_terminal::grid::Dimensions;
use flux_math::GridSize;

use crate::constants::{LEAST_COLUMNS, LEAST_ROWS};

// A size the library can hold: a size under its least is held at
// its least, as a pane may be narrower than two cells and the
// library may not.
pub(crate) fn held(asked: GridSize) -> GridSize {
    GridSize {
        columns: asked.columns.max(LEAST_COLUMNS),
        rows: asked.rows.max(LEAST_ROWS),
    }
}

// A size as the library asks for one.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Lines(pub(crate) GridSize);

impl Dimensions for Lines {
    fn total_lines(&self) -> usize {
        self.screen_lines()
    }

    fn screen_lines(&self) -> usize {
        usize::from(self.0.rows)
    }

    fn columns(&self) -> usize {
        usize::from(self.0.columns)
    }
}

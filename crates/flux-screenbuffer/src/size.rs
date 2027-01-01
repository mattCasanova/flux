use flux_math::GridSize;

use crate::constants::LEAST_ROWS;

// A size the screen can hold: a size under its least is held at
// its least, as a pane may be narrower than two cells and the
// screen may not.
pub(crate) fn held(asked: GridSize) -> GridSize {
    GridSize {
        columns: asked.columns.max(GridSize::LEAST_COLUMNS),
        rows: asked.rows.max(LEAST_ROWS),
    }
}

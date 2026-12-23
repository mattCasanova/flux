use flux_math::num::floor_u16;
use flux_math::{GridSize, Size};

use crate::constants::FIT_SLACK;

// One character's room in the terminal, in points: a whole number of
// pixels each way at the scale it was measured at, so every cell's
// edge is on a pixel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CellSize {
    pub width: f32,
    pub height: f32,
}

impl CellSize {
    // A room smaller than one cell holds none, and so does any room
    // when the cell has no size: never a wrap, never a division by
    // nothing.
    #[must_use]
    pub fn fit(self, room: Size) -> GridSize {
        GridSize {
            columns: whole_cells(room.width, self.width),
            rows: whole_cells(room.height, self.height),
        }
    }
}

fn whole_cells(room: f32, cell: f32) -> u16 {
    if !(cell.is_finite() && cell > 0.0) {
        return 0;
    }
    floor_u16(room / cell + FIT_SLACK)
}

use flux_math::RowsDown;

use crate::block::BlockId;
use crate::place::Place;

// Where the top of a view is: in the row that starts at a place, or in
// a strip above that row, and how much of the one it is in is off it.
// The strip is told by its block, as more than one may stand above a
// row and those above it come and go. One in the blank over what a view
// rests on is so far above that row, less than none.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ViewTop {
    pub(crate) place: Place,
    pub(crate) strip: Option<BlockId>,
    pub(crate) off: RowsDown,
}

impl ViewTop {
    // The row's, also where the top is in a strip above it.
    #[must_use]
    pub const fn place(self) -> Place {
        self.place
    }
}

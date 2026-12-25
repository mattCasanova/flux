use flux_math::RowsDown;

// Room with nothing in it, over all that a view at rest shows, where that is
// shorter than the view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blank {
    // Counted from the first row in view, as a strip's is. It is over the
    // strips of that row.
    pub above_row: usize,
    // Down from the view's top.
    pub foot: RowsDown,
}

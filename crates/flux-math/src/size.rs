use crate::rows::{RowPart, RowsTall};

// How far something reaches across and down, in points.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Size {
    pub width: f32,
    pub height: f32,
}

impl Size {
    #[must_use]
    pub const fn new(width: f32, height: f32) -> Self {
        Self { width, height }
    }
}

// The window's drawing area, or a texture, in whole pixels: only the
// window and the renderer, the two layers that meet pixels, use it,
// but for one thing, the terminal's cell in a `TerminalSize`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PixelSize {
    pub width: u32,
    pub height: u32,
}

// How many whole cells a grid is across and down: the terminal's
// columns and rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GridSize {
    pub columns: u16,
    pub rows: u16,
}

impl GridSize {
    // The fewest a terminal has, and a line is wrapped at: its library needs
    // two for a wide character, and says of fewer that they "can cause all
    // kind of bugs" (`MIN_COLUMNS`, `term/mod.rs`). A pane may be narrower.
    pub const LEAST_COLUMNS: u16 = 2;

    // How tall a pane of these rows and the part of one over is.
    #[must_use]
    pub fn room(self, over: RowPart) -> RowsTall {
        RowsTall::new(f32::from(self.rows) + over.get())
    }
}

// How much of a row a pane has past its screen's whole ones, how tall the
// strip above each prompt in it is, and how tall the box a line is typed
// in at its foot, in rows of its cell: so the same points are another
// height in another cell. A view of the pane is laid out by them, and no
// program is told any.
//
// The box's is that of a box of one row, which it has while a command runs.
// `box_grows` is how much taller it is at an open prompt, for the rows of
// what is typed in it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PaneHeights {
    pub over: RowPart,
    pub strip: RowsTall,
    pub input_box: RowsTall,
    pub box_grows: RowsTall,
}

impl PaneHeights {
    // Its screen's own rows, no strips and no box.
    pub const NONE: Self = Self {
        over: RowPart::NONE,
        strip: RowsTall::NONE,
        input_box: RowsTall::NONE,
        box_grows: RowsTall::NONE,
    };
}

// How large a terminal is, as whoever runs a shell is told it: its
// cells, one cell's size in whole pixels, and its pane's heights. They
// are one value, so whoever is told one is told the others, at once,
// and a change of any is a change. The cell is the one pixel value that
// leaves the renderer: it is the number the renderer draws a cell with,
// carried to the shell's PTY as it is. Nothing on the way does
// arithmetic on it, and nothing that lays out or draws reads it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TerminalSize {
    pub grid: GridSize,
    pub cell_pixels: PixelSize,
    pub heights: PaneHeights,
}

use crate::rows::RowsTall;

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

// How large a terminal is, as whoever runs a shell is told it: its
// cells, one cell's size in whole pixels, and the room above each
// prompt. They are one value, so whoever is told one is told the
// others, at once, and a change of any is a change. The cell is the one pixel value that leaves the
// renderer: it is the number the renderer draws a cell with, carried
// to the shell's PTY as it is. Nothing on the way does arithmetic on
// it, and nothing that lays out or draws reads it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TerminalSize {
    pub grid: GridSize,
    pub cell_pixels: PixelSize,
    // The same points are another height in rows of another cell. No
    // program is told it: its screen has the whole pane's rows.
    pub strip_height: RowsTall,
}

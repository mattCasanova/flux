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

// How large a terminal is, as a shell's program is told it: its
// cells, and one cell's size in whole pixels. The two are one value,
// so whoever is told one is told the other, and a change of either
// is a change. The cell is the one pixel value that leaves the
// renderer: it is the number the renderer draws a cell with, carried
// to the shell's PTY as it is. Nothing on the way does arithmetic on
// it, and nothing that lays out or draws reads it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TerminalSize {
    pub grid: GridSize,
    pub cell_pixels: PixelSize,
}

//! Shared types for the Flux terminal emulator.
//!
//! This crate defines data types used across flux-renderer, flux-terminal,
//! and flux-input. No GPU or terminal-specific logic lives here — just
//! plain data structures.

use bitflags::bitflags;

pub mod num;
mod selection;
mod theme;
pub use selection::CellPos;
pub use theme::{ResolvedTheme, UiColors, contrast};

/// Platform-agnostic RGBA color.
/// All color values are 0.0 to 1.0.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct Color {
    /// Red, 0.0 to 1.0.
    pub r: f32,
    /// Green, 0.0 to 1.0.
    pub g: f32,
    /// Blue, 0.0 to 1.0.
    pub b: f32,
    /// Alpha, 0.0 (clear) to 1.0 (opaque).
    pub a: f32,
}

impl Color {
    /// Create a color from 0.0-1.0 float values.
    #[must_use]
    pub const fn new(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    /// Create a color from 0-255 integer values.
    #[must_use]
    pub fn from_rgb(r: u8, g: u8, b: u8) -> Self {
        Self {
            r: f32::from(r) / 255.0,
            g: f32::from(g) / 255.0,
            b: f32::from(b) / 255.0,
            a: 1.0,
        }
    }

    /// Parse a hex color string like "#7aa2f7" or "#7aa2f7ff".
    /// Anything else is `None`: other lengths, signs, and any
    /// character that is not a hex digit.
    #[must_use]
    pub fn from_hex(hex: &str) -> Option<Self> {
        let hex = hex.strip_prefix('#').unwrap_or(hex);
        if !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return None;
        }
        let pair = |at: usize| u8::from_str_radix(hex.get(at..at + 2)?, 16).ok();
        match hex.len() {
            6 => Some(Self::from_rgb(pair(0)?, pair(2)?, pair(4)?)),
            8 => Some(Self::new(
                f32::from(pair(0)?) / 255.0,
                f32::from(pair(2)?) / 255.0,
                f32::from(pair(4)?) / 255.0,
                f32::from(pair(6)?) / 255.0,
            )),
            _ => None,
        }
    }
}

impl Color {
    /// The color as a theme file spells it: `#rrggbb`, or `#rrggbbaa`
    /// when it is not fully opaque. `from_hex` reads it back.
    #[must_use]
    pub fn to_hex(self) -> String {
        let byte = |v: f32| num::u8_from_f32((v.clamp(0.0, 1.0) * 255.0).round());
        let (r, g, b, a) = (byte(self.r), byte(self.g), byte(self.b), byte(self.a));
        if a == 255 {
            format!("#{r:02x}{g:02x}{b:02x}")
        } else {
            format!("#{r:02x}{g:02x}{b:02x}{a:02x}")
        }
    }
}

impl Default for Color {
    fn default() -> Self {
        Self::new(1.0, 1.0, 1.0, 1.0)
    }
}

bitflags! {
    /// Cell rendering flags.
    #[derive(Debug, Copy, Clone, PartialEq, Eq, Hash)]
    pub struct CellFlags: u32 {
        /// Bold text.
        const BOLD       = 0b0000_0001;
        /// Italic text.
        const ITALIC     = 0b0000_0010;
        /// Underlined: the program asked for it, or the cell is in a link.
        const UNDERLINE  = 0b0000_0100;
        /// The cursor is on this cell. Nothing sets it today: the grid's
        /// `cursor` field says where the cursor is.
        const CURSOR     = 0b0000_1000;
        /// Cell is inside the text selection.
        const SELECTION  = 0b0001_0000;
        /// Cell holds a character two cells wide.
        const WIDE_CHAR  = 0b0010_0000;
        /// Dim (faint) text.
        const DIM        = 0b0100_0000;
        /// Hidden text (SGR 8): there, but not to be shown.
        const HIDDEN     = 0b1000_0000;
        /// Cell is inside a search match.
        const SEARCH_MATCH = 0b0001_0000_0000;
        /// Cell is inside the focused (current) search match.
        const SEARCH_FOCUS = 0b0010_0000_0000;
    }
}

/// Data for a single terminal cell. No GPU concepts — just what to render.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct CellData {
    /// The character to draw; a space for an empty cell.
    pub character: char,
    /// Text color, already resolved from the theme.
    pub fg: Color,
    /// Background color, already resolved from the theme.
    pub bg: Color,
    /// How to draw the cell: bold, selected, in a search match, and so on.
    pub flags: CellFlags,
}

impl Default for CellData {
    fn default() -> Self {
        Self {
            character: ' ',
            fg: Color::default(),
            bg: Color::new(0.0, 0.0, 0.0, 1.0),
            flags: CellFlags::empty(),
        }
    }
}

/// The floating block header (#28): shown along the pane's top edge
/// while the block's own header rows are scrolled off above.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StickyHeader {
    /// The block's command line, as the header shows it. Never empty.
    pub command: String,
    /// The command exited nonzero.
    pub failed: bool,
    /// Block still executing (no exit yet).
    pub running: bool,
}

/// A grid of cells — the renderer's input.
#[derive(Debug)]
pub struct TerminalGrid {
    /// Every cell, row by row: `cols * rows` of them, the cell at
    /// (row, col) at index `row * cols + col`.
    pub cells: Vec<CellData>,
    /// Width of the grid in cells.
    pub cols: usize,
    /// Height of the grid in cells.
    pub rows: usize,
    /// Cursor position (col, row) — the shell's cursor, or the row the
    /// renderer should bottom-anchor on when the live prompt is hidden.
    /// None if off-viewport / nothing to anchor.
    pub cursor: Option<(usize, usize)>,
    /// True when the program hid its cursor (DECTCEM off) — the
    /// renderer must not draw a block at `cursor` even in raw mode.
    pub cursor_hidden: bool,
    /// Scrollback offset in lines. 0 = tailing live output; positive =
    /// the viewport is scrolled that many lines up into history. The
    /// cells above already reflect the offset — this field exists so
    /// consumers (selection math in F12) can map screen rows back to
    /// absolute scrollback lines without another terminal round-trip.
    pub display_offset: usize,
    /// Lines of scrollback history above the live screen — the extent
    /// `display_offset` can reach. Drives the scrollbar.
    pub history_size: usize,
    /// Floating header for the block whose output spans the viewport
    /// top (its own header rows scrolled off above). Renderer overlay.
    pub sticky_header: Option<StickyHeader>,
    /// The links on show: URLs found in the text, and links a
    /// program marked itself (OSC 8). Their cells are underlined.
    pub links: Vec<GridLink>,
}

/// A link in a grid: the cells it covers, in reading order (it may
/// run on over a wrapped line), and where it leads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GridLink {
    /// (row, col) of each cell.
    pub cells: Vec<(usize, usize)>,
    /// Where the link leads: the URL or other target to open.
    pub target: String,
}

impl TerminalGrid {
    /// The link on the cell at (`row`, `col`), if there is one.
    #[must_use]
    pub fn link_at(&self, row: usize, col: usize) -> Option<&GridLink> {
        self.links
            .iter()
            .find(|link| link.cells.contains(&(row, col)))
    }

    /// A grid of `cols` by `rows` blank cells, with no cursor, no
    /// scrollback and no links.
    #[must_use]
    pub fn new(cols: usize, rows: usize) -> Self {
        Self {
            cells: vec![CellData::default(); cols * rows],
            cursor: None,
            cursor_hidden: false,
            cols,
            rows,
            display_offset: 0,
            history_size: 0,
            sticky_header: None,
            links: Vec::new(),
        }
    }

    /// Get a cell at (row, col). A place outside the grid is a bug
    /// in the caller: it is written to the log as an error and a
    /// blank cell is given.
    #[must_use]
    pub fn get(&self, row: usize, col: usize) -> &CellData {
        /// What a place outside the grid reads as: the same as
        /// `CellData::default()`.
        static BLANK: CellData = CellData {
            character: ' ',
            fg: Color::new(1.0, 1.0, 1.0, 1.0),
            bg: Color::new(0.0, 0.0, 0.0, 1.0),
            flags: CellFlags::empty(),
        };
        let cell = (col < self.cols)
            .then(|| self.cells.get(row * self.cols + col))
            .flatten();
        cell.unwrap_or_else(|| {
            self.outside("read", row, col);
            &BLANK
        })
    }

    /// Set a cell at (row, col). A place outside the grid is a bug
    /// in the caller: it is written to the log as an error and
    /// nothing is set.
    pub fn set(&mut self, row: usize, col: usize, cell: CellData) {
        let cols = self.cols;
        let place = (col < cols)
            .then(|| self.cells.get_mut(row * cols + col))
            .flatten();
        if let Some(place) = place {
            *place = cell;
        } else {
            self.outside("set", row, col);
        }
    }

    /// Log that a cell outside the grid was asked for. Kept out of
    /// line: `get` and `set` run for every cell of every frame.
    #[cold]
    #[inline(never)]
    fn outside(&self, what: &str, row: usize, col: usize) {
        log::error!(
            "a cell was {what} at row {row}, column {col} of a grid of {} rows by {} columns that holds {} cells",
            self.rows,
            self.cols,
            self.cells.len()
        );
    }
}

/// A rectangle in pixel coordinates.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct Rect {
    /// Left edge, in pixels.
    pub x: f32,
    /// Top edge, in pixels; y grows downward.
    pub y: f32,
    /// Width in pixels.
    pub width: f32,
    /// Height in pixels.
    pub height: f32,
}

impl Rect {
    /// A rectangle from its top-left corner and its size, in pixels.
    #[must_use]
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

/// A place in pixel coordinates; y grows downward.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct Point {
    /// In pixels from the left.
    pub x: f32,
    /// In pixels from the top.
    pub y: f32,
}

impl Point {
    /// The place `x` pixels from the left and `y` from the top.
    #[must_use]
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn from_hex_takes_six_or_eight_hex_digits_and_nothing_else() {
        assert_eq!(Color::from_hex("#ff0000"), Some(Color::from_rgb(255, 0, 0)));
        assert_eq!(Color::from_hex("00ff00"), Some(Color::from_rgb(0, 255, 0)));
        assert_eq!(Color::from_hex("#0000ff80").map(|c| c.a > 0.5), Some(true));
        // Six and eight bytes long, but not hex digits. Some used to
        // panic (a slice inside a character); `+f` used to parse.
        for bad in [
            "a\u{e9}123",
            "ab\u{20ac}123",
            "#+f+f+f",
            "#12",
            "tomato",
            "",
            "#",
            "#gggggg",
        ] {
            assert_eq!(Color::from_hex(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn a_cell_outside_the_grid_reads_blank_and_is_not_set() {
        let mut grid = TerminalGrid::new(2, 2);
        let mark = CellData {
            character: 'x',
            ..CellData::default()
        };
        grid.set(1, 1, mark);
        assert_eq!(grid.get(1, 1).character, 'x');
        assert_eq!(*grid.get(2, 0), CellData::default());
        // A column past the row's end is outside too: it is not the
        // next row's first cell.
        grid.set(1, 0, mark);
        assert_eq!(*grid.get(0, 2), CellData::default());
        grid.set(0, 2, CellData::default());
        assert_eq!(grid.get(1, 0).character, 'x', "written over from row 0");
        grid.set(5, 5, mark);
        assert_eq!(grid.cells.len(), 4);
        assert_eq!(grid.cells.iter().filter(|c| c.character == 'x').count(), 2);
    }
}

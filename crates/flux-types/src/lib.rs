//! Shared types for the Flux terminal emulator.
//!
//! This crate defines data types used across flux-renderer, flux-terminal,
//! and flux-input. No GPU or terminal-specific logic lives here — just
//! plain data structures.

use bitflags::bitflags;

pub mod cells;
mod changes;
mod control;
mod footer;
mod gap;
mod heading;
mod input;
mod joined;
mod notice;
pub mod num;
mod overlay;
mod page;
mod scene;
mod selection;
mod sticky;
mod theme;
pub use changes::{ChangeMark, ChangesHit, ChangesLook, ChangesView, ColumnRow, LineKind};
pub use control::Control;
pub use footer::{Chip, ChipKind, FooterLook, FooterView};
pub use gap::Gap;
pub use heading::{GitState, Heading};
pub use input::{Button, Key, Modifiers, NamedKey, Node, Place, PointerShape, Press, Wheel};
pub use notice::NoticeTone;
pub use overlay::{OverlayHit, OverlayPanel, OverlayRow, OverlaySection};
pub use page::{PageHit, PageRow, PageView, RowPart};
pub use scene::{FooterStrip, Scene};
pub use selection::CellPos;
pub use sticky::StickyHeader;
pub use theme::{ResolvedTheme, UiColors, contrast, dimmed, is_light, tinted};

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
        /// Struck through (SGR 9): a line through the middle of the text.
        const STRIKE     = 0b0000_1000;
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
        /// The second cell of a character two cells wide: it holds
        /// nothing of its own, and is drawn with the cell before it.
        const WIDE_SPACER  = 0b0100_0000_0000;
        /// More code points follow the cell's character and are
        /// drawn with it (an accent, a variation selector): the
        /// grid keeps them, see `TerminalGrid::joined_at`.
        const JOINED       = 0b1000_0000_0000;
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
    /// The shell's cursor, as (col, row); None when it is not in
    /// view (scrolled off, or on the hidden live prompt).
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
    /// The rows of history the view can be scrolled through: the
    /// extent `display_offset` can reach. Drives the scrollbar.
    pub history_size: usize,
    /// The empty band shown among the rows, and where: at the tail it
    /// is over all of them, so the last of them sits on the input box.
    pub gap: Gap,
    /// Floating header for the block whose output spans the viewport
    /// top (its own header rows scrolled off above). Renderer overlay.
    pub sticky_header: Option<StickyHeader>,
    /// The row whose right end shows the hovered block's dots (its
    /// menu), drawn as an icon; the dots on the sticky header are its
    /// own.
    pub dots: Option<usize>,
    /// The headings of the blocks in view, which Flux draws over
    /// their commands.
    pub headings: Vec<Heading>,
    /// The links on show: URLs found in the text, and links a
    /// program marked itself (OSC 8). Their cells are underlined.
    pub links: Vec<GridLink>,
    /// The few cells that hold more than one code point, by (row,
    /// col): the cell's character and those that follow it, as one
    /// text. Kept beside the cells so that a cell stays small. Read
    /// with [`Self::joined_at`], written with [`Self::join`].
    pub(crate) joined: std::collections::HashMap<(usize, usize), String>,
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
            gap: Gap::NONE,
            sticky_header: None,
            dots: None,
            headings: Vec::new(),
            links: Vec::new(),
            joined: std::collections::HashMap::new(),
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

    #[test]
    fn a_color_from_bytes_is_each_byte_over_255() {
        let cases = [
            (
                Color::from_rgb(51, 102, 153),
                Color::new(0.2, 0.4, 0.6, 1.0),
            ),
            (Color::from_rgb(255, 0, 255), Color::new(1.0, 0.0, 1.0, 1.0)),
        ];
        for (got, want) in cases {
            assert_eq!(got, want);
        }
        // Eight digits: the last pair is how opaque it is.
        assert_eq!(
            Color::from_hex("#336699cc"),
            Some(Color::new(0.2, 0.4, 0.6, 0.8))
        );
        assert_eq!(
            Color::from_hex("ff00ff00"),
            Some(Color::new(1.0, 0.0, 1.0, 0.0))
        );
    }

    #[test]
    fn a_color_is_spelled_as_a_theme_file_spells_it() {
        let cases = [
            (Color::new(0.2, 0.4, 0.6, 1.0), "#336699"),
            (Color::new(0.2, 0.4, 0.6, 0.8), "#336699cc"),
            (Color::new(0.0, 0.0, 0.0, 0.0), "#00000000"),
            // Half way rounds up; what is outside 0 to 1 is held to it.
            (Color::new(2.0, -1.0, 0.5, 1.0), "#ff0080"),
            (Color::new(1.0, 1.0, 1.0, 7.0), "#ffffff"),
        ];
        for (color, want) in cases {
            assert_eq!(color.to_hex(), want, "{color:?}");
        }
        // And `from_hex` reads back what `to_hex` wrote.
        let color = Color::new(0.2, 0.4, 0.6, 0.8);
        assert_eq!(Color::from_hex(&color.to_hex()), Some(color));
    }

    #[test]
    fn the_link_at_a_cell_is_the_one_that_covers_it() {
        let mut grid = TerminalGrid::new(4, 2);
        let link = |cells: &[(usize, usize)], target: &str| GridLink {
            cells: cells.to_vec(),
            target: target.to_string(),
        };
        grid.links = vec![
            link(&[(0, 2), (0, 3), (1, 0)], "https://a.example"),
            link(&[(1, 2)], "https://b.example"),
        ];
        let cases = [
            ((0, 2), Some("https://a.example")),
            ((1, 0), Some("https://a.example")),
            ((1, 2), Some("https://b.example")),
            ((0, 1), None),
            // Row and column are not swapped: (2, 0) is no cell of a link.
            ((2, 0), None),
            ((1, 3), None),
        ];
        for ((row, col), want) in cases {
            let got = grid.link_at(row, col).map(|link| link.target.as_str());
            assert_eq!(got, want, "row {row}, column {col}");
        }
    }

    #[test]
    fn a_cell_asked_for_outside_the_grid_is_an_error_in_the_log() {
        use flux_testlog::{at, logged};
        let mut grid = TerminalGrid::new(3, 2);
        let ((), log) = logged(|| {
            grid.set(1, 2, CellData::default());
            let _inside = grid.get(1, 2);
        });
        assert!(log.is_empty(), "inside the grid: {log:?}");
        let mark = CellData {
            character: 'x',
            ..CellData::default()
        };
        let before = grid.cells.clone();
        let (read, log) = logged(|| {
            let read = *grid.get(2, 0);
            grid.set(0, 3, mark);
            read
        });
        assert_eq!(read, CellData::default(), "outside reads blank");
        assert_eq!(grid.cells, before, "the refused set changed the grid");
        // One error for each, and each names the place asked for.
        let errors = at(&log, log::Level::Error);
        let places = ["row 2, column 0", "row 0, column 3"];
        assert_eq!(errors.len(), places.len(), "{errors:?}");
        for (line, place) in errors.iter().zip(places) {
            assert!(line.contains(place), "{line}");
        }
    }
}

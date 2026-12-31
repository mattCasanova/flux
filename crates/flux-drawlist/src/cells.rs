use std::ops::Range;
use std::sync::Arc;

use flux_color::Color;
use flux_font::{Slant, Weight};
use flux_math::Point;

// A cluster is the code points that draw as one: a letter and its
// accent, a sign and the selector that asks for its emoji. It is
// shared, so a copy of a cell's text (the view's of the terminal's,
// the renderer's of what it has shaped) copies no letters.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum CellText {
    Char(char),
    Cluster(Arc<str>),
}

impl From<char> for CellText {
    fn from(character: char) -> Self {
        Self::Char(character)
    }
}

// One code point is a character however it was handed over, so the
// same letter is the same text.
impl From<&str> for CellText {
    fn from(text: &str) -> Self {
        let mut characters = text.chars();
        match (characters.next(), characters.next()) {
            (Some(only), None) => Self::Char(only),
            (Some(_), Some(_)) | (None, _) => Self::Cluster(text.into()),
        }
    }
}

// A cell that draws nothing is not made: a row holds only the cells
// with something in them, each saying which column it is.
#[derive(Clone, Debug, PartialEq)]
pub struct Cell {
    pub column: u16,
    pub text: CellText,
    pub color: Color,
    pub weight: Weight,
    pub slant: Slant,
    // How many columns, from its own, its ink shows in. None for a
    // letter, which may lean past its cell as its font draws it.
    pub within: Option<u16>,
}

impl Cell {
    // Regular and upright, as most of a terminal's text is; a cell
    // that is not says so after (`bold`, `italic`). A cell is made
    // here and not field by field, so a field a later step adds
    // changes no cell already written.
    #[must_use]
    pub fn new<T: Into<CellText>>(column: u16, text: T, color: Color) -> Self {
        Self {
            column,
            text: text.into(),
            color,
            weight: Weight::Regular,
            slant: Slant::Upright,
            within: None,
        }
    }

    // A character two columns wide is within its two, and one that
    // has lost its second is cut to its first: only whoever wrote
    // the cell knows which.
    #[must_use]
    pub fn within(self, columns: u16) -> Self {
        Self {
            within: Some(columns),
            ..self
        }
    }

    #[must_use]
    pub fn bold(self) -> Self {
        Self {
            weight: Weight::Bold,
            ..self
        }
    }

    #[must_use]
    pub fn italic(self) -> Self {
        Self {
            slant: Slant::Italic,
            ..self
        }
    }
}

// A row that draws nothing is not made either: a grid holds only the
// rows with a cell in them, each saying which row it is.
#[derive(Clone, Debug, PartialEq)]
pub struct CellRow {
    pub row: u16,
    pub cells: Vec<Cell>,
}

// Which part of its cells a fill colors. A cursor is the first to
// need more than the whole of them: a block is the whole, an
// underline the foot, a bar the left edge, and a cursor where
// nobody is typing the border. A line says how thick it is, in
// points as every length of a draw list is: how thick is a look,
// and so its view's to say. Whoever draws it makes that whole
// pixels, one at least, and no more of them than its cells have.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FillKind {
    Whole,
    // A line along the foot of its cells.
    Foot { thickness: f32 },
    // A line down the left edge of the first of them.
    LeftEdge { thickness: f32 },
    // The four sides of its cells taken together, just inside them.
    Border { thickness: f32 },
    // A line under the text of its cells, and one through the
    // middle of its small letters. Where a letter's foot is in its
    // cell is the font's to say, and so the renderer's to find.
    UnderText { thickness: f32, style: LineStyle },
    ThroughText { thickness: f32 },
}

// How a line under text is made. Its pieces are placed by the grid
// and not by the fill, so two fills side by side on one row make
// one line with no break in its beat.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LineStyle {
    Solid,
    // Two, the second a line's thickness under the first.
    Double,
    // Squares a line's thickness wide, as far apart as they are wide.
    Dotted,
    // A piece to a cell, over its first half.
    Dashed,
    // A wave, one crest and one trough to a cell.
    Curly,
}

// A color on some cells of one row: a cell's background, a
// cursor, and later a selection. It is the grid's and not a rect of
// the view's, as only the renderer knows which pixels a cell is.
// Made by `new`, the whole of its cells, so that a field a later
// step adds changes no fill already written; one that colors a part
// of them says so after (`of_kind`), and so does one drawn over the
// grid's characters and not under them (`over_text`). Which of the
// two is the view's to say, and turns on no kind. Fills on one side of the characters are drawn in
// the order they are in their grid, so a cursor after a cell's
// background is over it.
#[derive(Clone, Debug, PartialEq)]
pub struct Fill {
    pub row: u16,
    pub columns: Range<u16>,
    pub color: Color,
    pub kind: FillKind,
    pub over_text: bool,
}

impl Fill {
    #[must_use]
    pub const fn new(row: u16, columns: Range<u16>, color: Color) -> Self {
        Self {
            row,
            columns,
            color,
            kind: FillKind::Whole,
            over_text: false,
        }
    }

    #[must_use]
    pub const fn of_kind(self, kind: FillKind) -> Self {
        Self { kind, ..self }
    }

    #[must_use]
    pub const fn over_text(self) -> Self {
        Self {
            over_text: true,
            ..self
        }
    }
}

// A terminal's cells, as one thing: the origin is the top left of
// row 0, column 0, and a cell is a whole number of pixels, so only
// the grid as a whole can be put on the screen's pixels. Rows handed
// over one by one, each with a place in points, could not be kept a
// whole cell apart by a view, which does not know the scale. The
// font is the terminal's face at `size` points, and each cell is as
// large as the measurer says a cell of that size is: a character is
// drawn in its column's cell, however far the font would have moved
// the pen. The fills under the text are drawn first, then every
// character, then the fills over it.
#[derive(Clone, Debug, PartialEq)]
pub struct CellGrid {
    pub origin: Point,
    pub size: f32,
    pub rows: Vec<CellRow>,
    pub fills: Vec<Fill>,
}

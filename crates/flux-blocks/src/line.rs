use std::fmt;

use flux_cells::{Cell, CellKind, Row, Style};

use crate::constants::{ORDINARY_CELLS, WIDE_CELLS};

// A whole line as a program wrote it, and no row of a screen: its
// text, and how the text looks as spans, each a look held by some
// characters side by side. A screen row is sixteen bytes a cell; a line
// of plain text is its bytes and one span. It is at no width: it is
// wrapped at one when it is to be drawn (`wrap`).
//
// A line is open while its rest has not come: its last row said it
// goes on, and the rows after that one are still on the screen, or
// wait above it. What comes next is joined onto it (`join`).
#[derive(Clone, PartialEq, Eq)]
pub struct Line {
    text: String,
    spans: Vec<Span>,
    cells: usize,
    open: bool,
}

// Characters side by side that look alike and are as wide as each
// other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    characters: usize,
    wide: bool,
    style: Style,
}

impl Span {
    #[must_use]
    pub const fn characters(self) -> usize {
        self.characters
    }

    // Whether each of its characters takes two cells.
    #[must_use]
    pub const fn is_wide(self) -> bool {
        self.wide
    }

    #[must_use]
    pub const fn style(self) -> Style {
        self.style
    }

    pub(crate) const fn cells_each(self) -> usize {
        if self.wide {
            WIDE_CELLS
        } else {
            ORDINARY_CELLS
        }
    }
}

impl Line {
    // No row of it has come yet, so it is open.
    pub(crate) const fn begun() -> Self {
        Self {
            text: String::new(),
            spans: Vec::new(),
            cells: 0,
            open: true,
        }
    }

    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    #[must_use]
    pub fn spans(&self) -> &[Span] {
        &self.spans
    }

    // How many cells wide it is on a screen wide enough for all of
    // it: a wide character counts two.
    #[must_use]
    pub const fn cells(&self) -> usize {
        self.cells
    }

    // Whether its rest has not come yet.
    #[must_use]
    pub const fn is_open(&self) -> bool {
        self.open
    }

    // Each character with the span it is of, in order.
    pub(crate) fn characters(&self) -> impl Iterator<Item = (char, Span)> {
        let spans = self
            .spans
            .iter()
            .flat_map(|span| std::iter::repeat_n(*span, span.characters));
        self.text.chars().zip(spans)
    }

    // The next row of it. A wide character is one character of two
    // cells, and the blank after it is its second cell and no
    // character. The blank a screen left at a row's edge, where a
    // wide character did not fit, is the wrap's own: it is at no
    // other width, so it is no part of the line. The row says
    // whether the line goes on after it.
    //
    // A spacer with nothing before it to be the spacer of is what
    // an overwritten half of a wide character leaves. It is kept as
    // the blank it is, so every cell after it stays in its column.
    pub(crate) fn take(&mut self, row: &Row) {
        for (cell, wide) in own(row) {
            self.push(cell, wide);
        }
        self.open = row.wraps();
        if !self.open {
            self.text.shrink_to_fit();
            self.spans.shrink_to_fit();
        }
    }

    fn push(&mut self, cell: Cell, wide: bool) {
        self.text.push(cell.character());
        let style = cell.style();
        match self.spans.last_mut() {
            Some(span) if span.wide == wide && span.style == style => span.characters += 1,
            _ => self.spans.push(Span {
                characters: 1,
                wide,
                style,
            }),
        }
        self.cells += if wide { WIDE_CELLS } else { ORDINARY_CELLS };
    }
}

// The cells of a row that are its line's own, each with whether it
// is a wide character: the rule `take` joins a row by, and the one
// a row's place in its line is counted by, so the two agree.
fn own(row: &Row) -> impl Iterator<Item = (Cell, bool)> {
    let cells = match row.cells().split_last() {
        Some((last, before)) if row.wraps() && last.kind() == CellKind::EdgeSpacer => before,
        _ => row.cells(),
    };
    let mut after_wide = false;
    cells.iter().filter_map(move |cell| {
        let wide = match cell.kind() {
            CellKind::Wide => Some(true),
            CellKind::WideSpacer if after_wide => None,
            CellKind::Ordinary | CellKind::WideSpacer | CellKind::EdgeSpacer => Some(false),
        };
        after_wide = cell.kind() == CellKind::Wide;
        wide.map(|wide| (*cell, wide))
    })
}

// How many of its line's cells a row holds, as `Line::cells` counts
// them: how far into the line the row after it starts.
pub(crate) fn cells_in(row: &Row) -> usize {
    own(row)
        .map(|(_, wide)| if wide { WIDE_CELLS } else { ORDINARY_CELLS })
        .sum()
}

// How long it is, and none of its text: a line is what a program
// printed, and no line of the log may hold that. A test that needs
// the text asks for it (`text`).
impl fmt::Debug for Line {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Line")
            .field("characters", &self.text.chars().count())
            .field("cells", &self.cells)
            .field("spans", &self.spans.len())
            .field("open", &self.open)
            .finish()
    }
}

// A line of plain text that has ended, each character one cell: for
// whoever writes a line by hand.
impl From<&str> for Line {
    fn from(text: &str) -> Self {
        let mut line = Self::begun();
        line.take(&Row::from(text));
        line
    }
}

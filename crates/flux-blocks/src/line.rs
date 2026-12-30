use std::{fmt, iter, mem};

use flux_cells::{Cell, CellKind, Lifted, Row, RowText, Style, is_whole};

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

// Characters side by side that look alike and take their cells
// alike.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    characters: usize,
    takes: Takes,
    style: Style,
}

// What a character takes of a row, and what it asks of one. A cut
// character is a wide one that has lost its second cell: it has one,
// and what follows it stands in the next. It was written with room
// for two, so it still asks for two, as the terminal's library has
// it do: where one column is left in a row it goes to the next. One
// that was the last of its row may have had no more room than its
// one, and asks for no more.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Takes {
    OneCell,
    TwoCells,
    OneOfItsTwo,
    TheLastOfItsRow,
}

impl Takes {
    const fn cells(self) -> usize {
        match self {
            Self::OneCell | Self::OneOfItsTwo | Self::TheLastOfItsRow => ORDINARY_CELLS,
            Self::TwoCells => WIDE_CELLS,
        }
    }

    const fn room(self) -> usize {
        match self {
            Self::OneCell | Self::TheLastOfItsRow => ORDINARY_CELLS,
            Self::TwoCells | Self::OneOfItsTwo => WIDE_CELLS,
        }
    }
}

impl Span {
    #[must_use]
    pub const fn characters(self) -> usize {
        self.characters
    }

    // Whether each of its characters takes two cells.
    #[must_use]
    pub const fn is_wide(self) -> bool {
        matches!(self.takes, Takes::TwoCells)
    }

    // Whether each is a wide character with one cell, its second
    // lost.
    #[must_use]
    pub const fn is_cut(self) -> bool {
        matches!(self.takes, Takes::OneOfItsTwo | Takes::TheLastOfItsRow)
    }

    #[must_use]
    pub const fn style(self) -> Style {
        self.style
    }

    pub(crate) const fn cells_each(self) -> usize {
        self.takes.cells()
    }

    // How many columns a row must have left for one of them.
    pub(crate) const fn room_each(self) -> usize {
        self.takes.room()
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
    // it: a wide character counts two, and a cut one its one.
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
            .flat_map(|span| iter::repeat_n(*span, span.characters));
        self.text.chars().zip(spans)
    }

    // The same from the character that holds the cell so many cells
    // into the line, with none before it made: a line may be a
    // million characters, and those of its text are passed over as
    // bytes.
    pub(crate) fn characters_from(&self, cells: usize) -> impl Iterator<Item = (char, Span)> {
        let mut passed: usize = 0;
        let mut whole: usize = 0;
        let mut left = cells;
        for span in &self.spans {
            let in_span = span.characters * span.cells_each();
            if left < in_span {
                break;
            }
            left -= in_span;
            passed += span.characters;
            whole += 1;
        }
        let into = self
            .spans
            .get(whole)
            .map_or(0, |span| left / span.cells_each());
        let spans = self
            .spans
            .iter()
            .skip(whole)
            .enumerate()
            .flat_map(move |(index, span)| {
                let gone = if index == 0 { into } else { 0 };
                iter::repeat_n(*span, span.characters - gone)
            });
        self.text.chars().skip(passed + into).zip(spans)
    }

    // The next row of it. A wide character is one character of two
    // cells, and the blank after it is its second cell and no
    // character. One that is cut is a character of one cell, and
    // stays so: given its second back when the line is wrapped, it
    // would move every cell after it a column on. The blank a screen
    // left at a row's edge, where a wide character did not fit, is
    // the wrap's own: it is at no other width, so it is no part of
    // the line. The row says whether the line goes on after it.
    //
    // A spacer with nothing before it to be the spacer of is what
    // an overwritten half of a wide character leaves. It is kept as
    // the blank it is, so every cell after it stays in its column.
    pub(crate) fn take(&mut self, row: &Row) {
        // Most lines are one row of plain text in one look: given that
        // much room at once, such a line has none to give back (`end`).
        if self.text.is_empty() {
            self.text.reserve_exact(row.cells().len());
            self.spans.reserve_exact(1);
        }
        for (cells, takes) in own(row) {
            let Some(first) = cells.first() else {
                continue;
            };
            self.text.extend(cells.iter().map(|cell| cell.character()));
            self.spanned(cells.len(), takes, first.style());
        }
        if !row.wraps() {
            self.end();
        }
    }

    // The next row of it given as its text: each character has a cell
    // of its own, and the line goes on after it. The line is as its
    // cells would have made it (`take`).
    pub(crate) fn take_text(&mut self, row: &RowText) {
        self.text.push_str(row.text());
        for run in row.runs() {
            self.spanned(run.characters(), Takes::OneCell, run.style());
        }
    }

    pub(crate) fn end(&mut self) {
        if self.open {
            self.open = false;
            self.text.shrink_to_fit();
            self.spans.shrink_to_fit();
        }
    }

    // Its text has so many characters more, side by side, that look
    // alike and each take as much.
    fn spanned(&mut self, characters: usize, takes: Takes, style: Style) {
        match self.spans.last_mut() {
            Some(span) if span.takes == takes && span.style == style => {
                span.characters += characters;
            }
            _ => self.spans.push(Span {
                characters,
                takes,
                style,
            }),
        }
        self.cells += takes.cells() * characters;
    }
}

// What a line is joined from, a row at a time.
pub(crate) trait Joined {
    fn onto(&self, line: &mut Line);
}

impl Joined for Row {
    fn onto(&self, line: &mut Line) {
        line.take(self);
    }
}

impl Joined for Lifted {
    fn onto(&self, line: &mut Line) {
        match self {
            Self::Row(row) => line.take(row),
            Self::Text(row) => line.take_text(row),
        }
    }
}

// The cells of a row that are its line's own, with what each one's
// character takes of the row: the rule `take` joins a row by, and
// the one a row's place in its line is counted by, so the two agree.
// They are given as many at a time as stand side by side, look alike
// and each take one cell, which is most of any row at once: to join a
// row a cell at a time was a fifth of what a flood of long lines
// cost. A wide character is given alone.
fn own(row: &Row) -> impl Iterator<Item = (&[Cell], Takes)> {
    let (mut left, to_the_edge) = match row.cells().split_last() {
        Some((last, before)) if row.wraps() && last.kind() == CellKind::EdgeSpacer => {
            (before, false)
        }
        _ => (row.cells(), true),
    };
    let mut first = true;
    iter::from_fn(move || {
        let cell = left.first()?;
        // One in the row's first column has another beside it.
        let is_first = mem::replace(&mut first, false);
        let (alike, takes) = match cell.kind() {
            CellKind::Wide if is_whole(left) => (1, Takes::TwoCells),
            CellKind::Wide if left.len() == 1 && to_the_edge && !is_first => {
                (1, Takes::TheLastOfItsRow)
            }
            CellKind::Wide => (1, Takes::OneOfItsTwo),
            CellKind::Ordinary | CellKind::WideSpacer | CellKind::EdgeSpacer => {
                let style = cell.style();
                let alike = left
                    .iter()
                    .take_while(|one| one.kind() != CellKind::Wide && one.style() == style)
                    .count();
                (alike, Takes::OneCell)
            }
        };
        let (cells, _) = left.split_at_checked(alike)?;
        left = left.get(alike * takes.cells()..)?;
        Some((cells, takes))
    })
}

// How many of its line's cells a row holds, as `Line::cells` counts
// them: how far into the line the row after it starts.
pub(crate) fn cells_in(row: &Row) -> usize {
    own(row)
        .map(|(cells, takes)| takes.cells() * cells.len())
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

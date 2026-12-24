use std::ops::Range;

use flux_cells::{Cell, CellKind};

use super::InputBox;

// As much of a box's line as its columns show.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Laid {
    pub(super) cells: Vec<Cell>,
    // None where an input method has its own, or shows none.
    pub(super) caret: Option<u16>,
    pub(super) composing: Option<Composed>,
}

// The columns of text an input method is putting together, and those of the
// part it marks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Composed {
    pub(super) all: Range<u16>,
    pub(super) marked: Range<u16>,
}

// A line longer than its columns is shown as far as its end, with a
// column for a caret there, and from its caret on where that is further
// back: the caret is always in view, and there is no blank while there
// is text. Only the text that could be in view is laid.
pub(super) fn laid(input_box: &InputBox, columns: u16) -> Laid {
    let InputBox { line, cells_of, .. } = input_box;
    let wide = usize::from(columns.max(1));
    let parts = line.composing();
    let text = |part: Option<&String>| part.map_or_default(|text| cells_of(text));
    let mut cells = cells_of(last(line.before_caret(), 2 * wide));
    let start = cells.len();
    cells.extend(text(parts.map(|parts| &parts.before)));
    let marked = cells.len();
    cells.extend(text(parts.map(|parts| &parts.marked)));
    let caret = cells.len();
    cells.extend(text(parts.map(|parts| &parts.after)));
    let end = cells.len();
    cells.extend(cells_of(first(line.after_caret(), wide)));

    let off = caret.min((cells.len() + 1).saturating_sub(wide));
    let column = |cell: usize| column(cell.saturating_sub(off).min(wide));
    let composing = parts.map(|_| Composed {
        all: column(start)..column(end),
        marked: column(marked)..column(caret),
    });
    let has_caret = parts.is_none_or(|parts| parts.caret);
    let caret = has_caret.then(|| column(caret));
    cells.drain(..off);
    cells.truncate(wide);
    // Half of one whose other half is out of view.
    if let Some(cell) = cells
        .first_mut()
        .filter(|cell| is(**cell, CellKind::WideSpacer))
    {
        *cell = Cell::BLANK;
    }
    if let Some(cell) = cells
        .get_mut(wide - 1)
        .filter(|cell| is(**cell, CellKind::Wide))
    {
        *cell = Cell::BLANK;
    }
    Laid {
        cells,
        caret,
        composing,
    }
}

fn is(cell: Cell, kind: CellKind) -> bool {
    cell.kind() == kind
}

// Never more than a pane's columns.
fn column(cell: usize) -> u16 {
    u16::try_from(cell).unwrap_or(u16::MAX)
}

fn last(text: &str, characters: usize) -> &str {
    let start = characters
        .checked_sub(1)
        .and_then(|nth| text.char_indices().rev().nth(nth));
    start.map_or(text, |(at, _)| text.split_at(at).1)
}

fn first(text: &str, characters: usize) -> &str {
    let end = text.char_indices().nth(characters);
    end.map_or(text, |(at, _)| text.split_at(at).0)
}

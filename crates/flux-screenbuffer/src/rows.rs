use alacritty_terminal::grid::{Dimensions as _, Grid, Row as LibraryRow};
use alacritty_terminal::index::Line;
use alacritty_terminal::term::cell::{Cell as LibraryCell, Flags};
use alacritty_terminal::vte::ansi::{Color, NamedColor};
use flux_cells::{Cell, CellKind, Lifted, Row, RowText};

use crate::constants::{CELLS_AT_A_TIME, KINDS, TAB};
use crate::style::{Unasked, styled};

// The screen's rows from its row `first` down, top first. A cell holds its character, its
// colors, its marks and what it is of a wide character: a mark that
// combines with the character is left in the library's cell, and
// the second cell of a wide character is the blank the library
// keeps there, so a cell's place in its row is still its column.
pub(crate) fn rows_from(grid: &Grid<LibraryCell>, unasked: &Unasked, first: usize) -> Vec<Row> {
    let first = first.min(grid.screen_lines());
    span(grid, unasked, Line(0) + first, grid.screen_lines() - first)
}

// `count` rows from `first` down, which is under nought for a row
// above the screen.
pub(crate) fn span(
    grid: &Grid<LibraryCell>,
    unasked: &Unasked,
    first: Line,
    count: usize,
) -> Vec<Row> {
    let mut cells = Vec::with_capacity(grid.columns());
    (0..count)
        .map(|down| row(&grid[first + down], unasked, &mut cells))
        .collect()
}

// `count` rows from `first` down as a lift gives them, to be kept as
// lines and read as nothing else.
pub(crate) fn lifted(
    grid: &Grid<LibraryCell>,
    unasked: &Unasked,
    first: Line,
    count: usize,
) -> Vec<Lifted> {
    let mut cells = Vec::with_capacity(grid.columns());
    (0..count)
        .map(|down| {
            let theirs = &grid[first + down];
            text(theirs, unasked).map_or_else(
                || Lifted::Row(row(theirs, unasked, &mut cells)),
                Lifted::Text,
            )
        })
        .collect()
}

// A row as its text and no cell of Flux's made, where that says all
// of it (`RowText`). Cells side by side that the library holds alike
// look alike, so each such run is given its look once.
fn text(theirs: &LibraryRow<LibraryCell>, unasked: &Unasked) -> Option<RowText> {
    if !wraps(theirs) {
        return None;
    }
    let mut text = RowText::with_room(theirs.len());
    let alike = |one: &LibraryCell, next: &LibraryCell| {
        one.flags == next.flags && one.fg == next.fg && one.bg == next.bg
    };
    for run in theirs[..].chunk_by(alike) {
        if let Some(first) = run.first() {
            // A run's cells hold the same flags, so what its first is
            // they all are: the row is not read through once more to
            // ask each.
            if kind(first.flags) != CellKind::Ordinary {
                return None;
            }
            let look = styled(Cell::BLANK, first, unasked).style();
            text.push(run.iter().map(character), look);
        }
    }
    Some(text)
}

// One row of the library's as Flux's own, whether it is on the
// screen or has left its top. A row that ends its line is given as
// far as its last cell that is not blank. One whose line goes on in
// the next is given whole: a blank at its end is a space of the
// line, and trimmed it would be gone from the middle of it. `cells`
// is room to work in, handed in so that a screen's rows are not an
// allocation each beyond the row's own.
pub(crate) fn row(
    theirs: &LibraryRow<LibraryCell>,
    unasked: &Unasked,
    cells: &mut Vec<Cell>,
) -> Row {
    if wraps(theirs) {
        // Every cell of it is kept, so each is made where it stays
        // and none is copied there after.
        let whole = theirs.into_iter().map(|one| cell(one, unasked)).collect();
        return Row::new(whole).wrapping();
    }
    cells.clear();
    cells.extend(touched(theirs).iter().map(|one| cell(one, unasked)));
    Row::trimmed(cells)
}

// The row without the empty room at its end, which `trimmed` would
// only take off again once every cell of it was made. Most lines are
// far shorter than the screen is wide.
fn touched(theirs: &LibraryRow<LibraryCell>) -> &[LibraryCell] {
    let mut left = &theirs[..];
    // Some at a time and each one looked at, with no branch between
    // them, which the compiler makes into a few wide steps.
    while let Some((before, some)) = left.split_last_chunk::<CELLS_AT_A_TIME>() {
        if !some.iter().fold(true, |all, one| all & is_untouched(one)) {
            break;
        }
        left = before;
    }
    while let Some((last, before)) = left.split_last() {
        if !is_untouched(last) {
            break;
        }
        left = before;
    }
    left
}

// Whether a cell is as the screen makes one before anything is
// written there. Each such cell is blank (`Cell::is_blank`); one that
// is not such may be too, and is left for `trimmed` to say.
const fn is_untouched(theirs: &LibraryCell) -> bool {
    (theirs.c == Cell::BLANK.character())
        & theirs.flags.is_empty()
        & matches!(theirs.fg, Color::Named(NamedColor::Foreground))
        & matches!(theirs.bg, Color::Named(NamedColor::Background))
}

// Whether a row's line goes on in the row under it. The library
// says so in the row's last cell and reads it nowhere else, when it
// wraps the lines again at a new width (`grow_columns` and
// `shrink_columns`, `grid/resize.rs`): what is asked here is what
// it then does.
pub(crate) fn wraps(theirs: &LibraryRow<LibraryCell>) -> bool {
    theirs
        .last()
        .is_some_and(|last| last.flags.contains(Flags::WRAPLINE))
}

fn cell(theirs: &LibraryCell, unasked: &Unasked) -> Cell {
    styled(Cell::new(character(theirs)), theirs, unasked).of_kind(kind(theirs.flags))
}

const fn character(theirs: &LibraryCell) -> char {
    if theirs.c == TAB {
        Cell::BLANK.character()
    } else {
        theirs.c
    }
}

fn kind(flags: Flags) -> CellKind {
    KINDS
        .iter()
        .find(|(flag, _)| flags.contains(*flag))
        .map_or(CellKind::Ordinary, |(_, kind)| *kind)
}

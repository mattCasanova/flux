use flux_cells::{Cell, CellKind, Lifted, Row, RowText};
use flux_core_screenbuffer::{Cell as CoreCell, Kind, ScreenBuffer as Core};

use crate::constants::TAB;
use crate::grid::{cells, held, on_screen, wraps};
use crate::style::{Unasked, styled};

// The screen's rows from its row `first` down, top first. A cell holds its character, its
// colors, its marks and what it is of a wide character: a mark that
// combines with the character is not kept, and the second cell of a
// wide character is the blank the core keeps there, so a cell's
// place in its row is still its column.
pub(crate) fn rows_from(core: &Core, unasked: &Unasked, first: usize) -> Vec<Row> {
    let first = first.min(on_screen(core));
    span(core, unasked, held(core) + first, on_screen(core) - first)
}

// `count` rows from `first` down, counted from the oldest row held.
pub(crate) fn span(core: &Core, unasked: &Unasked, first: usize, count: usize) -> Vec<Row> {
    let mut room = Vec::with_capacity(core.rows().columns());
    (first..first + count)
        .map(|at| row(cells(core, at), unasked, &mut room))
        .collect()
}

// `count` rows from `first` down as a lift gives them, to be kept as
// lines and read as nothing else.
pub(crate) fn lifted(core: &Core, unasked: &Unasked, first: usize, count: usize) -> Vec<Lifted> {
    let mut room = Vec::with_capacity(core.rows().columns());
    (first..first + count)
        .map(|at| {
            let theirs = cells(core, at);
            text(theirs, unasked).map_or_else(
                || Lifted::Row(row(theirs, unasked, &mut room)),
                Lifted::Text,
            )
        })
        .collect()
}

// A row as its text and no cell of Flux's made, where that says all
// of it (`RowText`). Cells side by side that the core holds alike
// look alike, so each such run is given its look once. The cell
// that says its row wraps is a run of its own, as it ever was.
fn text(theirs: &[CoreCell], unasked: &Unasked) -> Option<RowText> {
    if !wraps(theirs) {
        return None;
    }
    let mut text = RowText::with_room(theirs.len());
    let alike = |one: &CoreCell, next: &CoreCell| {
        one.looks_like(*next) && one.kind() == next.kind() && one.wraps() == next.wraps()
    };
    for run in theirs.chunk_by(alike) {
        if let Some(first) = run.first() {
            if first.kind() != Kind::Ordinary {
                return None;
            }
            let look = styled(Cell::BLANK, *first, unasked).style();
            text.push(run.iter().map(|one| character(*one)), look);
        }
    }
    Some(text)
}

// One row of the core's as Flux's own, whether it is on the screen
// or has left its top. A row that ends its line is given as far as
// its last cell that is not blank. One whose line goes on in the
// next is given whole: a blank at its end is a space of the line,
// and trimmed it would be gone from the middle of it. `room` is
// room to work in, handed in so that a screen's rows are not an
// allocation each beyond the row's own.
pub(crate) fn row(theirs: &[CoreCell], unasked: &Unasked, room: &mut Vec<Cell>) -> Row {
    if wraps(theirs) {
        let whole = theirs.iter().map(|one| cell(*one, unasked)).collect();
        return Row::new(whole).wrapping();
    }
    room.clear();
    room.extend(touched(theirs).iter().map(|one| cell(*one, unasked)));
    Row::trimmed(room)
}

// The row without the room at its end that nothing was written to,
// which `trimmed` would only take off again once every cell of it
// was made. Most lines are far shorter than the screen is wide.
fn touched(theirs: &[CoreCell]) -> &[CoreCell] {
    let kept = theirs
        .iter()
        .rposition(|one| !one.is_empty())
        .map_or(0, |last| last + 1);
    theirs.get(..kept).unwrap_or(theirs)
}

fn cell(theirs: CoreCell, unasked: &Unasked) -> Cell {
    styled(Cell::new(character(theirs)), theirs, unasked).of_kind(kind(theirs.kind()))
}

const fn character(theirs: CoreCell) -> char {
    match theirs.character() {
        Some(TAB) | None => Cell::BLANK.character(),
        Some(character) => character,
    }
}

const fn kind(theirs: Kind) -> CellKind {
    match theirs {
        Kind::Ordinary => CellKind::Ordinary,
        Kind::Wide => CellKind::Wide,
        Kind::WideSpare => CellKind::WideSpacer,
        Kind::EdgeSpare => CellKind::EdgeSpacer,
    }
}

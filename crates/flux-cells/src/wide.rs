use std::ops::Range;

use crate::cell::Cell;
use crate::kind::CellKind;

// Whether the first of `cells` is a wide character with its second
// cell after it. One whose second was erased, or was pushed past the
// screen's edge, is a wide character that has only its own cell: it
// is cut. The one place that says so.
#[must_use]
pub fn is_whole(cells: &[Cell]) -> bool {
    matches!(cells, [first, second, ..]
        if first.kind() == CellKind::Wide && second.kind() == CellKind::WideSpacer)
}

// The columns of the character over `column` of a row that starts
// with `cells`: both of a whole wide one's, from either of them, and
// else the one. A column past the last cell is one of its own.
#[must_use]
pub fn columns_of(cells: &[Cell], column: u16) -> Range<u16> {
    let whole_from = |first: u16| cells.get(usize::from(first)..).is_some_and(is_whole);
    let first = column
        .checked_sub(1)
        .filter(|before| whole_from(*before))
        .unwrap_or(column);
    let columns = if whole_from(first) { 2 } else { 1 };
    first..first.saturating_add(columns)
}

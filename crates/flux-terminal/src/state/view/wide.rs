//! A character two cells wide is one thing: what marks either of its
//! cells marks both.

use flux_types::{CellData, CellFlags, TerminalGrid};

/// The marks a wide character carries on both its cells when either
/// has one: the selection and a search match.
const SHARED: CellFlags = CellFlags::SELECTION
    .union(CellFlags::SEARCH_MATCH)
    .union(CellFlags::SEARCH_FOCUS);

/// Give both cells of each wide character the marks of either. A
/// selection is kept by the column, so one that starts on a second
/// half, or ends on a first, marks half the character; every reader
/// of the grid then sees the whole character marked, as the copied
/// text already has it whole.
pub(super) fn share_marks_of_wide_pairs(grid: &mut TerminalGrid) {
    for row in 0..grid.rows {
        for col in 1..grid.cols {
            let (first, second) = (*grid.get(row, col - 1), *grid.get(row, col));
            let pair = first.flags.contains(CellFlags::WIDE_CHAR)
                && second.flags.contains(CellFlags::WIDE_SPACER);
            let marks = first.flags.union(second.flags).intersection(SHARED);
            if !pair || marks.is_empty() {
                continue;
            }
            let marked = |cell: CellData| CellData {
                flags: cell.flags | marks,
                ..cell
            };
            grid.set(row, col - 1, marked(first));
            grid.set(row, col, marked(second));
        }
    }
}

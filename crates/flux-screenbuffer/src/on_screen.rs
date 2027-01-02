use flux_cells::Row;
use flux_core_screenbuffer::ScreenBuffer as Core;

use crate::grid::{held, on_screen};
use crate::rows::span;
use crate::style::Unasked;

// How far down the screen its rows are lifted.
#[derive(Clone, Copy)]
pub(crate) enum DownTo {
    // The cursor's row, which stays and becomes the first.
    Cursor,
    // The row a shell's prompt starts on, so many down the screen: it
    // stays and becomes the first.
    Prompt(usize),
    // The last row a program has come to: the lower of the cursor's
    // and the last with anything on it. None stays.
    LastWritten,
}

// Takes the rows that wait above the main screen and then the
// screen's own, oldest first, and moves what stays to the screen's
// top. The main screen is in front.
//
// The rows are read where they are, and the core then lets go of
// them: those that wait and the screen's first so many, with what
// stays moved up and empty rows at the foot. Both cursors go up
// with their rows, and one whose row was taken is held at the first
// row and owes no wrap.
//
// The caller's line ends where the last row given does, though the
// core wrapped it onto a row that stays.
pub(crate) fn lift_on_screen(core: &mut Core, unasked: &Unasked, down_to: DownTo) -> Vec<Row> {
    let count = match down_to {
        DownTo::Cursor => core.cursor().row,
        DownTo::Prompt(row) => row.min(on_screen(core)),
        DownTo::LastWritten => core.last_written(),
    };
    let mut rows = span(core, unasked, 0, held(core) + count);
    if let Some(last) = rows.last_mut() {
        *last = Row::trimmed(last.cells());
    }
    core.take_from_the_top(count, |_| {});
    if matches!(down_to, DownTo::LastWritten) {
        // The rows not taken draw nothing, and may still hold a tab
        // or a color no blank shows.
        core.leave_empty();
    }
    rows
}

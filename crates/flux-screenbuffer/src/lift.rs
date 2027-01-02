use flux_cells::{Lifted, Row};
use flux_core_screenbuffer::ScreenBuffer as Core;

use crate::bound::Bound;
use crate::constants::LINE_ROWS_HELD;
use crate::grid::{held, row_wraps};
use crate::rows::{lifted, span};
use crate::style::Unasked;

// Takes out of the core every row above the main screen that a
// lift may take, oldest first, and gives them as Flux's own. To
// lift is to move: the core holds none of them after, so no row
// is in two stores. The main screen is in front. `most` is how many
// may be taken, whatever else could be.
pub(crate) fn lift(core: &mut Core, unasked: &Unasked, most: usize) -> Vec<Lifted> {
    let taken = liftable(core).min(most);
    // Most lifts find nothing to take, as one follows every feed.
    if taken == 0 {
        return Vec::new();
    }
    let rows = lifted(core, unasked, 0, taken);
    core.let_go(taken);
    rows
}

// The rows above the main screen past the bound, oldest first,
// taken out of it: what a new size gives back. Where they end is
// where the bound fell, which may be in the middle of a line.
pub(crate) fn past_the_bound(core: &mut Core, bound: &Bound, unasked: &Unasked) -> Vec<Row> {
    let past = bound.rows_past(core);
    if past == 0 {
        return Vec::new();
    }
    let rows = span(core, unasked, 0, past);
    core.let_go(past);
    rows
}

// The newest rows above the main screen, `most` of them at most,
// oldest first, read and left where they are: what waits there
// after a lift is the start of the line that goes on onto the
// screen, and whoever draws the screen with what is above it draws
// these between the two.
pub(crate) fn above(core: &Core, unasked: &Unasked, most: usize) -> Vec<Row> {
    let waiting = held(core);
    let count = waiting.min(most);
    span(core, unasked, waiting - count, count)
}

// How many of the rows above the main screen a lift takes, counted
// from the oldest. Every row of a line whose last row is there is
// taken. The rows of the line that goes on onto the screen stay, so
// that the core wraps that line again, with the screen, at a new
// width: all of them while they are fewer than `LINE_ROWS_HELD`,
// and past that as many as are left over when they are counted off
// by that many from the line's first, so that what is taken of such
// a line does not turn on when it was asked.
fn liftable(core: &Core) -> usize {
    let waiting = held(core);
    let unfinished = (1..=waiting)
        .take_while(|above| row_wraps(core, waiting - *above))
        .count();
    waiting - unfinished % LINE_ROWS_HELD
}

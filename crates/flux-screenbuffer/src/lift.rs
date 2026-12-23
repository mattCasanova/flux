use alacritty_terminal::Term;
use alacritty_terminal::grid::{Dimensions as _, Grid};
use alacritty_terminal::index::Line;
use alacritty_terminal::term::cell::Cell as LibraryCell;
use flux_cells::Row;

use crate::bound::Bound;
use crate::constants::LINE_ROWS_HELD;
use crate::listener::Listener;
use crate::rows::{row, wraps};
use crate::style::Unasked;

// Takes out of the library every row above the main screen that a
// lift may take, oldest first, and gives them as Flux's own. To
// lift is to move: the library holds none of them after, so no row
// is in two stores. The main screen is in front.
pub(crate) fn lift(term: &mut Term<Listener>, bound: &Bound, unasked: &Unasked) -> Vec<Row> {
    let taken = liftable(term.grid());
    oldest(term, bound, unasked, taken)
}

// The rows above the main screen past the library's bound, oldest
// first, taken out of it: what a new size gives back. Where they
// end is where the bound fell, which may be in the middle of a
// line.
pub(crate) fn past_the_bound(
    term: &mut Term<Listener>,
    bound: &Bound,
    unasked: &Unasked,
) -> Vec<Row> {
    let past = bound.rows_past(term);
    oldest(term, bound, unasked, past)
}

fn oldest(term: &mut Term<Listener>, bound: &Bound, unasked: &Unasked, count: usize) -> Vec<Row> {
    // Most lifts find nothing to take, as one follows every feed:
    // the library is then told nothing.
    if count == 0 {
        return Vec::new();
    }
    let grid = term.grid();
    let first = grid.topmost_line();
    let mut cells = Vec::with_capacity(grid.columns());
    let rows = (0..count)
        .map(|above| row(&grid[first + above], unasked, &mut cells))
        .collect();
    bound.let_go_of_the_oldest(term, count);
    rows
}

// The newest rows above the main screen, `most` of them at most,
// oldest first, read and left where they are: what waits there
// after a lift is the start of the line that goes on onto the
// screen, and whoever draws the screen with what is above it draws
// these between the two.
pub(crate) fn above(grid: &Grid<LibraryCell>, unasked: &Unasked, most: usize) -> Vec<Row> {
    let mut cells = Vec::with_capacity(grid.columns());
    (1..=grid.history_size().min(most))
        .rev()
        .map(|above| row(&grid[Line(0) - above], unasked, &mut cells))
        .collect()
}

// How many of the rows above the main screen a lift takes, counted
// from the oldest. Every row of a line whose last row is there is
// taken. The rows of the line that goes on onto the screen stay, so
// that the library wraps that line again, with the screen, at a new
// width: all of them while they are fewer than `LINE_ROWS_HELD`,
// and past that as many as are left over when they are counted off
// by that many from the line's first, so that what is taken of such
// a line does not turn on when it was asked.
fn liftable(grid: &Grid<LibraryCell>) -> usize {
    let waiting = grid.history_size();
    let unfinished = (1..=waiting)
        .take_while(|above| wraps(&grid[Line(0) - *above]))
        .count();
    waiting - unfinished % LINE_ROWS_HELD
}

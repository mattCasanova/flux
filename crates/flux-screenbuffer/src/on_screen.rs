use alacritty_terminal::Term;
use alacritty_terminal::grid::{Cursor, Dimensions as _, Grid};
use alacritty_terminal::index::{Line, Point};
use alacritty_terminal::term::cell::Cell as LibraryCell;
use flux_cells::Row;

use crate::bound::Bound;
use crate::listener::Listener;
use crate::rows::{row, span};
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
// The rows are read where they are and blanked, and the library lets
// go of those that wait. While it keeps no row above the screen, its
// own scroll of the whole screen (`Grid::scroll_up`, `grid/mod.rs`)
// moves up what stays, as it does on the alternate screen: so no
// row taken is ever in its history, and the bound on that has no
// part in this. The scroll is the grid's and not `CSI S`, which goes
// by the program's scroll region.
//
// The caller's line ends where the last row given does, though the
// library wrapped it onto a row that stays.
pub(crate) fn lift_on_screen(
    term: &mut Term<Listener>,
    bound: &Bound,
    unasked: &Unasked,
    down_to: DownTo,
) -> Vec<Row> {
    let grid = term.grid();
    let (first, waiting) = (grid.topmost_line(), grid.history_size());
    let count = match down_to {
        DownTo::Cursor => above_the_cursor(grid),
        DownTo::Prompt(row) => row.min(grid.screen_lines()),
        DownTo::LastWritten => written(grid, unasked),
    };
    let mut rows = span(grid, unasked, first, waiting + count);
    if let Some(last) = rows.last_mut() {
        *last = Row::trimmed(last.cells());
    }
    blank(term.grid_mut(), first, waiting + count);
    bound.with_no_row_above(term, |emptied| match down_to {
        DownTo::Cursor | DownTo::Prompt(_) => move_what_stays_up(emptied, count),
        DownTo::LastWritten => leave_empty(emptied),
    });
    move_up(&mut term.grid_mut().saved_cursor, count);
    rows
}

fn move_what_stays_up(grid: &mut Grid<LibraryCell>, count: usize) {
    let end = Line(0) + grid.screen_lines();
    grid.scroll_up(&(Line(0)..end), count);
    blank(grid, end - count, count);
    move_up(&mut grid.cursor, count);
}

// The rows not taken draw nothing, and may still hold a tab or a
// color no blank shows.
fn leave_empty(grid: &mut Grid<LibraryCell>) {
    blank(grid, Line(0), grid.screen_lines());
    grid.cursor.point = Point::default();
    grid.cursor.input_needs_wrap = false;
}

// Every cell is written, as the library's own blanking of a row is
// not enough. It is in the colors a program has set, and it stops at
// the last cell written since the blanking before (`Row::reset`,
// `grid/row.rs`): so a row blanked in a color and then made wider
// keeps that color. A row the library has let go of comes back at
// the screen's foot later, blanked in that way and no other.
fn blank(grid: &mut Grid<LibraryCell>, first: Line, rows: usize) {
    for down in 0..rows {
        for cell in &mut grid[first + down] {
            *cell = LibraryCell::default();
        }
    }
}

pub(crate) fn above_the_cursor(grid: &Grid<LibraryCell>) -> usize {
    (0..grid.screen_lines())
        .take_while(|row| grid.cursor.point.line > *row)
        .count()
}

// A cursor at the first column of a row with nothing on it has only
// come to where the next thing goes: that row is not one written.
fn written(grid: &Grid<LibraryCell>, unasked: &Unasked) -> usize {
    let mut cells = Vec::with_capacity(grid.columns());
    let with_anything = (0..grid.screen_lines())
        .rev()
        .find(|down| {
            !row(&grid[Line(0) + *down], unasked, &mut cells)
                .cells()
                .is_empty()
        })
        .map_or(0, |last| last + 1);
    let come_to = above_the_cursor(grid) + usize::from(grid.cursor.point.column > 0);
    with_anything.max(come_to)
}

// A cursor stays on its row, which went up `count` rows. One whose
// row was taken is held at the first row, in its column, and owes
// no wrap: the character it stood after is gone.
fn move_up(cursor: &mut Cursor<LibraryCell>, count: usize) {
    if cursor.point.line >= count {
        cursor.point.line -= count;
    } else {
        cursor.point.line = Line(0);
        cursor.input_needs_wrap = false;
    }
}

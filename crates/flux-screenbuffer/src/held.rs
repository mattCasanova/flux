use alacritty_terminal::Term;
use alacritty_terminal::grid::{Dimensions as _, Grid};
use alacritty_terminal::index::Line;
use alacritty_terminal::term::cell::Cell as LibraryCell;
use flux_math::GridSize;

use crate::bound::Bound;
use crate::constants::{CELLS_HELD, LINE_ROWS_HELD, ROWS_HELD};
use crate::listener::Listener;
use crate::prompt::Prompt;
use crate::room::Limits;
use crate::rows::wraps;

// The rows above the main screen, for whoever leaves them there from
// one feed to the next and makes lines of them only when a line is
// asked for. Such a one must know how many lines wait, to hold its
// scrollback to its length by count, and must be able to let the
// oldest go unmade: to read a row is most of what a flood costs, and
// nobody reads a row that is gone before anyone scrolls to it.
//
// The lines are counted once: a row that waits is looked at when it
// is first asked about and not again, so a flood is counted a read's
// rows at a time, however many wait. What is counted is forgotten
// whenever the rows that wait may be other than those counted, plus
// what has left the screen since (`ScreenBuffer` says where).

// The most rows left waiting above a screen of this size from one
// feed to the next, where any are. Never fewer than a lift may leave
// there of one line.
fn most(size: GridSize) -> usize {
    (CELLS_HELD / usize::from(size.columns).max(1)).clamp(LINE_ROWS_HELD, ROWS_HELD)
}

// What waits above the main screen, counted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Waiting {
    rows: usize,
    lines: usize,
    unfinished: usize,
    most: usize,
}

impl Waiting {
    // How many lines end among them. Each would be a line kept, were
    // they lifted, and the rows after the last are the start of the
    // line that goes on onto the screen.
    #[must_use]
    pub const fn lines(&self) -> usize {
        self.lines
    }

    // Whether leaving them there can save anything, where `kept`
    // lines are kept of all that leaves the screen. It can where so
    // many lines, as long as these are, may all wait: then the lines
    // before them are never made. Where they could not, each will be
    // made in its turn, and is best made now. A line still being
    // written that has `LINE_ROWS_HELD` rows is lifted in pieces,
    // which is `lift`'s to do.
    #[must_use]
    pub const fn are_worth_leaving(&self, kept: usize) -> bool {
        let whole = self.rows - self.unfinished;
        self.unfinished < LINE_ROWS_HELD
            && whole.saturating_mul(kept)
                <= self
                    .most
                    .saturating_sub(self.unfinished)
                    .saturating_mul(self.lines)
    }

    // Whether they are no more than may wait.
    #[must_use]
    pub const fn may_stay(&self) -> bool {
        self.rows <= self.most
    }
}

// Of the oldest `rows` rows that wait, how many end a line; and
// whether rows are left waiting above this screen at all
// (`ScreenBuffer::with_rows_waiting`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Counted {
    left: bool,
    rows: usize,
    ends: usize,
}

impl Counted {
    pub(crate) const fn new(left: bool) -> Self {
        Self {
            left,
            rows: 0,
            ends: 0,
        }
    }

    pub(crate) const fn forget(&mut self) {
        *self = Self::new(self.left);
    }

    pub(crate) fn limits(&self, size: GridSize) -> Limits {
        Limits::leaving(self.most(size))
    }

    fn most(&self, size: GridSize) -> usize {
        if self.left { most(size) } else { 0 }
    }

    // The main screen is in front. A shell that has `drawn` a prompt
    // writes over rows that wait and ends a line among them, so what
    // was counted is no count of those.
    pub(crate) fn waiting(
        &mut self,
        grid: &Grid<LibraryCell>,
        size: GridSize,
        drawn: bool,
    ) -> Waiting {
        let rows = grid.history_size();
        if rows < self.rows && !drawn {
            // Whatever takes a row from above the screen says so
            // (`forget`): this is one that did not.
            log::error!(
                "{rows} rows wait above the screen where {} were counted: they are counted again",
                self.rows
            );
        }
        if drawn || rows < self.rows {
            self.forget();
        }
        let ends = (self.rows..rows)
            .filter(|row| !wraps(&grid[nth_oldest(rows, *row)]))
            .count();
        self.rows = rows;
        self.ends += ends;
        let unfinished = (1..=rows)
            .take_while(|above| wraps(&grid[Line(0) - *above]))
            .count();
        Waiting {
            rows,
            lines: self.ends,
            unfinished,
            most: self.most(size),
        }
    }

    // Has the library let go of the oldest lines that wait, `lines`
    // of them at most and none of a prompt's that a lift would leave
    // (`Prompt::may_go`), and gives how many went. A line goes whole:
    // what is left begins a line.
    pub(crate) fn let_go(
        &mut self,
        term: &mut Term<Listener>,
        bound: &Bound,
        lines: usize,
        prompt: Option<&mut Prompt>,
    ) -> usize {
        let grid = term.grid();
        let waiting = grid.history_size();
        let may = prompt.as_ref().map_or(waiting, |it| it.may_go(waiting));
        let mut gone = Gone::default();
        for row in 0..may.min(waiting) {
            if gone.lines == lines {
                break;
            }
            if !wraps(&grid[nth_oldest(waiting, row)]) {
                gone = Gone {
                    rows: row + 1,
                    lines: gone.lines + 1,
                };
            }
        }
        if gone.rows == 0 {
            return 0;
        }
        bound.let_go_of_the_oldest(term, gone.rows);
        if let Some(prompt) = prompt {
            prompt.oldest_went(gone.rows);
        }
        if self.rows == waiting {
            self.rows -= gone.rows;
            self.ends -= gone.lines;
        } else {
            self.forget();
        }
        gone.lines
    }
}

#[derive(Clone, Copy, Default)]
struct Gone {
    rows: usize,
    lines: usize,
}

// The row that many down from the oldest of `waiting`.
fn nth_oldest(waiting: usize, nth: usize) -> Line {
    Line(0) - (waiting - nth)
}

#[cfg(test)]
mod tests {
    use flux_math::GridSize;

    use super::most;

    fn of(columns: u16) -> usize {
        most(GridSize { columns, rows: 24 })
    }

    #[test]
    fn a_wide_screen_has_as_many_cells_left_above_it_and_so_fewer_rows() {
        assert_eq!(of(2), 18_000);
        assert_eq!(of(133), 18_000);
        assert_eq!(of(134), 17_865);
        assert_eq!(of(266), 9_000);
        assert_eq!(of(2_394), 1_000);
        assert_eq!(of(u16::MAX), 1_000, "what a lift may leave of one line");
    }
}

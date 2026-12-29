use alacritty_terminal::Term;
use alacritty_terminal::grid::{Dimensions as _, Grid};
use alacritty_terminal::term::Config;
use alacritty_terminal::term::cell::Cell as LibraryCell;

use crate::constants::NO_BOUND;
use crate::listener::Listener;

// The library's bound on the rows it keeps above the main screen,
// and the one thing that tells the library of it. The bound is
// where it stands (`rows`), or out of the way (`NO_BOUND`) for a
// call that may move more rows off the top than there is room for,
// so that they are there to be lifted and not gone.
//
// It is told one way, the library's settings (`Term::set_options`,
// `term/mod.rs`): that reaches the main screen's grid whichever
// screen is in front, and the grid's own `update_history` reaches
// only the one in front. The library takes its settings whole, so
// the screen's are kept here and told again with each bound. The
// title the library sends its listener at each telling is the one it
// had, and is forgotten before the next byte (`ScreenBuffer::show`).
pub(crate) struct Bound {
    settings: Config,
    // Where it stands while it is not out of the way: `HISTORY_ROWS`,
    // or more for a screen that rows are left waiting above
    // (`Limits`).
    rows: usize,
    out_of_the_way: bool,
}

impl Bound {
    pub(crate) const fn new(settings: Config, rows: usize) -> Self {
        Self {
            settings,
            rows,
            out_of_the_way: false,
        }
    }

    // The settings a screen is made with: the bound in its place.
    pub(crate) fn at_the_start(&self) -> Config {
        self.settings_with(self.rows)
    }

    // Where it stands from the next time it is put back: for a new
    // size, told with the bound out of the way.
    pub(crate) const fn stands_at(&mut self, rows: usize) {
        self.rows = rows;
    }

    pub(crate) fn move_out_of_the_way(&mut self, term: &mut Term<Listener>) {
        self.out_of_the_way = true;
        self.tell(term, NO_BOUND);
    }

    // The rows past the bound go, oldest first, as they would have
    // at once had it stood. How many went is given back: they are
    // rows nobody lifted, kept nowhere from here on.
    pub(crate) fn put_back(&mut self, term: &mut Term<Listener>) -> usize {
        if !self.out_of_the_way {
            return 0;
        }
        let past = self.rows_past(term);
        self.out_of_the_way = false;
        self.tell(term, self.rows);
        past
    }

    // How many rows above the screen in front are past the bound:
    // none while it stands. Asked only with the main screen in
    // front, as the alternate one keeps no row.
    pub(crate) fn rows_past(&self, term: &Term<Listener>) -> usize {
        if self.out_of_the_way {
            term.grid().history_size().saturating_sub(self.rows)
        } else {
            0
        }
    }

    // Has the library let go of the oldest `count` rows above the
    // main screen, which is in front. The library has no verb that
    // takes its oldest rows, and its bound has one: told a lower
    // bound, the history lets go of its oldest rows down to it
    // (`Grid::update_history`, `grid/mod.rs`, by `shrink_lines`,
    // which is how the library itself empties the history). So the
    // bound is told the rows that stay, and then what it was.
    pub(crate) fn let_go_of_the_oldest(&self, term: &mut Term<Listener>, count: usize) {
        let stay = term.grid().history_size().saturating_sub(count);
        self.tell(term, stay);
        self.tell(term, self.now());
    }

    // Has the library let go of every row above the main screen,
    // which is in front, and keep none that leaves its top while
    // `change` works on the screen's grid: whoever calls has read
    // what goes. The bound is then what it was.
    pub(crate) fn with_no_row_above(
        &self,
        term: &mut Term<Listener>,
        change: impl FnOnce(&mut Grid<LibraryCell>),
    ) {
        self.tell(term, 0);
        change(term.grid_mut());
        self.tell(term, self.now());
    }

    const fn now(&self) -> usize {
        if self.out_of_the_way {
            NO_BOUND
        } else {
            self.rows
        }
    }

    fn tell(&self, term: &mut Term<Listener>, rows: usize) {
        term.set_options(self.settings_with(rows));
    }

    fn settings_with(&self, rows: usize) -> Config {
        Config {
            scrolling_history: rows,
            ..self.settings.clone()
        }
    }
}

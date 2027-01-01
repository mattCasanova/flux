use flux_core_screenbuffer::ScreenBuffer as Core;

use crate::grid::held;

// The bound on the rows kept above the main screen. The core drops
// no row itself, so the bound is kept here: it is where it stands
// (`rows`), or out of the way for a call that may move more rows
// off the top than there is room for, so that they are there to be
// lifted and not gone. Whoever feeds the screen shows it no more
// than there is room for while the bound stands (`room.rs`).
pub(crate) struct Bound {
    // Where it stands while it is not out of the way: `HISTORY_ROWS`,
    // or more for a screen that rows are left waiting above
    // (`Limits`).
    rows: usize,
    out_of_the_way: bool,
}

impl Bound {
    pub(crate) const fn new(rows: usize) -> Self {
        Self {
            rows,
            out_of_the_way: false,
        }
    }

    // Where it stands from the next time it is put back: for a new
    // size, told with the bound out of the way.
    pub(crate) const fn stands_at(&mut self, rows: usize) {
        self.rows = rows;
    }

    pub(crate) const fn move_out_of_the_way(&mut self) {
        self.out_of_the_way = true;
    }

    // The rows past the bound go, oldest first, as they would have
    // at once had it stood. How many went is given back: they are
    // rows nobody lifted, kept nowhere from here on.
    pub(crate) fn put_back(&mut self, core: &mut Core) -> usize {
        if !self.out_of_the_way {
            return 0;
        }
        let past = self.rows_past(core);
        self.out_of_the_way = false;
        core.let_go(past)
    }

    // How many rows above the screen in front are past the bound:
    // none while it stands. Asked only with the main screen in
    // front, as the alternate one keeps no row.
    pub(crate) fn rows_past(&self, core: &Core) -> usize {
        if self.out_of_the_way {
            held(core).saturating_sub(self.rows)
        } else {
            0
        }
    }

    // Rows past a bound that stands, which nothing should leave: the
    // feed shows no more than there is room for. They go, and it is
    // said. The main screen is in front.
    pub(crate) fn holds(&self, core: &mut Core) -> usize {
        if self.out_of_the_way {
            return 0;
        }
        let past = held(core).saturating_sub(self.rows);
        if past > 0 {
            log::error!(
                "{past} rows went past the bound of {} while it stood: they are let go unread",
                self.rows
            );
            return core.let_go(past);
        }
        0
    }
}

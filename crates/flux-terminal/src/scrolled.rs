use flux_blocks::{Column, Place, Scrollback, ViewTop};
use flux_cells::{Cursor, Row};
use flux_math::GridSize;
use flux_paneframe::PaneFrame;
use flux_screenbuffer::ScreenBuffer;

use crate::frame::room;

// A view scrolled off its rest, and where the rest is.
//
// All there is to scroll through is one column: every line kept,
// under the floor or not, wrapped at the screen's width; then the
// rows that wait above the screen; then the screen, down to the
// lower of the cursor's row and its last row with anything on it.
// A view at rest shows what `frame.rs` says: its top is the floor
// where all that is over the floor fits in the pane, and else its
// foot is the column's foot. A view scrolled has its top at a
// place above that, and the floor is no bar to it: what a program
// erased is a scroll away.
//
// So the rest is said twice, and the two must agree. `frame.rs`
// says it by the room: the screen, and above it as many of the
// newest rows as its empty rows hold. `Under::rest` says it by the
// place: the floor, or the pane's rows up from the column's foot.
// A view scrolled is drawn from the second and a view at rest by
// the first, so where they differed a view a row above its rest
// would not be the rest's rows a row down. The tests that hold
// them to one: `generated.rs`, which holds every frame, at rest
// and scrolled to any quarter row, to the one column of a second
// screen and one rest in it, after each write and each new size;
// and `scrolling.rs`, for the floor (`scrolling_reaches_the_lines_
// under_the_floor`) and a part of a row above the rest.
//
// The rows of the column that are not lines kept yet: those that
// wait above the screen, then the screen's own that are live.
pub(crate) struct Under {
    rows: Vec<Row>,
    // How many of them wait above the screen: the screen's first
    // row is the row after.
    waiting: usize,
    size: GridSize,
    cursor: Cursor,
}

impl Under {
    pub(crate) fn of(screen: &ScreenBuffer) -> Self {
        let size = screen.size();
        let cursor = screen.cursor();
        let mut live = screen.rows();
        let empty = room(size, &live, cursor);
        live.truncate(usize::from(size.rows.saturating_sub(empty)));
        let mut rows = screen.above(usize::MAX);
        let waiting = rows.len();
        rows.append(&mut live);
        Self {
            rows,
            waiting,
            size,
            cursor,
        }
    }

    pub(crate) fn column<'a>(&'a self, kept: &'a Scrollback) -> Column<'a> {
        kept.column(&self.rows, self.size.columns)
    }

    // Where a view at rest has its top: at the floor, or as many
    // rows above the column's foot as the pane has, whichever is
    // lower.
    pub(crate) fn rest(&self, kept: &Scrollback, column: &Column<'_>) -> Place {
        let floor = kept.floor();
        let from_foot = column.top_of_last(usize::from(self.size.rows));
        if column.is_above(from_foot, floor) {
            floor
        } else {
            from_foot
        }
    }

    pub(crate) fn top_at_rest(&self, kept: &Scrollback) -> Place {
        self.rest(kept, &self.column(kept))
    }

    // The view's top where it is scrolled there, and none where
    // that is no longer above the rest: a view is scrolled only
    // while its first row is above where it rests.
    pub(crate) fn scrolled_to(column: &Column<'_>, top: ViewTop, rest: Place) -> Option<ViewTop> {
        column.is_above(top.place(), rest).then_some(top)
    }

    // What a pane shows with its top there: the rows from its
    // place, as many as a frame with that part of its first row
    // off its top draws (`PaneFrame::rows_drawn`). Where the
    // column ends sooner, the rows under it are empty. The cursor
    // is in the frame only where its row is in view, on its row of
    // the frame.
    pub(crate) fn frame(&self, column: &Column<'_>, top: ViewTop) -> PaneFrame {
        let part = top.part();
        let pane = usize::from(self.size.rows);
        let most = usize::from(PaneFrame::rows_drawn(self.size.rows, part));
        let view = column.rows_from(top.place(), most);
        let cursor_row = view
            .row_of_under(self.waiting.saturating_add(usize::from(self.cursor.row())))
            .and_then(|row| u16::try_from(row).ok());
        let mut rows = view.into_rows();
        if rows.len() < pane {
            rows.resize_with(pane, Row::default);
        }
        let frame = PaneFrame::new(self.size, rows).with_scrolled_off(part);
        match cursor_row {
            Some(row) => frame.with_cursor(self.cursor.on_row(row)),
            None => frame,
        }
    }
}

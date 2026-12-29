use std::ops::Range;

use flux_blocks::{BlockId, Column, Place, Scrollback, ViewTop};
use flux_cells::{Cursor, Row};
use flux_math::{GridSize, RowsTall};
use flux_paneframe::PaneFrame;
use flux_screenbuffer::ScreenBuffer;

use crate::input_box::Laid;
use crate::shown::Shown;

// What a pane shows of its main screen, at rest and scrolled.
//
// A pane draws one column: the lines kept, wrapped at the screen's
// width; then the rows that wait above the screen, the start of the
// line that goes on onto it; then the screen, down to the lower of the
// cursor's row and the last row with anything on it. The screen's
// empty rows under that are no part of it. Above each prompt a strip
// stands, where strips have a height.
//
// Where the box a line is typed in has room at the pane's foot, all this
// ends above it, and stands on it: what is over the floor and does not reach
// the pane's top has a blank above it, which goes down with it as the view is
// scrolled to what is under the floor. With nothing under that there is
// nothing to scroll. The prompt that is open there is headed by the box, and has
// no strip; its rows are part of the column down to the last with
// anything on it, which is most often none: a job's words, or what was
// typed before the box was there, are not hidden.
//
// At rest a view has its foot at the column's foot, so what is newest
// is in view, but starts no further up than the floor: where all that
// is over the floor fits, that is at the pane's top, or at the top of the
// blank over a box. The pane may be a
// part of a row taller than its screen: a full screen is then at the
// pane's foot, under that part of the row above it, or at its top where
// the floor is. A screen made taller has blank rows at its foot, as the
// terminal's library has no row above to take back: the frame then
// shows that many more kept rows above, and what was at the pane's foot
// stays there. A view scrolled has its top at a place above that, and
// the floor is no bar to it: what a program erased is a scroll away.
//
// These are the rows of the column that are not lines kept yet: those
// that wait above the screen, then the screen's own that are live.
pub(crate) struct Under {
    rows: Vec<Row>,
    // How many of them wait above the screen: the screen's first
    // row is the row after.
    waiting: usize,
    size: GridSize,
    room: RowsTall,
    // None where the box has the caret.
    cursor: Option<Cursor>,
    laid: Laid,
}

impl Under {
    pub(crate) fn of(screen: &ScreenBuffer, laid: Laid) -> Self {
        Self::with_waiting(screen, laid, usize::MAX)
    }

    // A frame at rest, with no more of the rows that wait read than it
    // could show: a long line still being written may have hundreds.
    // Where some are left out those read cover the pane, and
    // the screen has one: so the view begins under the first of them,
    // and what is above that, which would be out of its place, is not in
    // it.
    pub(crate) fn frame_at_rest(
        screen: &ScreenBuffer,
        laid: Laid,
        kept: &Scrollback,
        taken: Option<&Range<Place>>,
    ) -> Shown {
        let most = usize::from(screen.size().rows) + 1;
        let under = Self::with_waiting(screen, laid, most);
        let column = under.column(kept);
        under.frame(&column, under.rest(&column), taken)
    }

    fn with_waiting(screen: &ScreenBuffer, laid: Laid, most: usize) -> Self {
        let size = screen.size();
        let cursor = screen.cursor();
        let mut live = screen.rows();
        let prompt = laid.at_a_prompt.then(|| screen.prompt_row()).flatten();
        live.truncate(match prompt {
            Some(row) => row.max(written_rows(&live)),
            None => live_rows(&live, cursor),
        });
        let mut rows = screen.above(most);
        let waiting = rows.len();
        rows.append(&mut live);
        Self {
            rows,
            waiting,
            size,
            room: laid.room(screen),
            // Before the first prompt the box is open and the caret is
            // its own, but a shell that asks a question then still needs
            // its cursor: whoever draws hides this one while the box has
            // the keys.
            cursor: (!laid.is_open() || !laid.at_a_prompt).then_some(cursor),
            laid,
        }
    }

    pub(crate) fn column<'a>(&'a self, kept: &'a Scrollback) -> Column<'a> {
        let column = kept
            .column(&self.rows, self.size.columns)
            .with_strips(self.laid.heights.strip)
            .but_for(self.headed_by_the_box());
        if self.laid.input_box.is_some() {
            column.on_the_foot(self.room)
        } else {
            column
        }
    }

    fn headed_by_the_box(&self) -> Option<BlockId> {
        let room = self.laid.input_box.as_ref();
        room.filter(|_| self.laid.at_a_prompt)
            .and_then(|room| room.heads.as_ref())
            .map(|heads| heads.prompt.block)
    }

    pub(crate) fn rest(&self, column: &Column<'_>) -> ViewTop {
        column.rest(self.room)
    }

    // The view's top where it is scrolled there, and none where
    // that is no longer above the rest: a view is scrolled only
    // while its top is above where it rests.
    pub(crate) fn scrolled_to(&self, column: &Column<'_>, top: ViewTop) -> Option<ViewTop> {
        column.is_above(top, self.rest(column)).then_some(top)
    }

    // As `frame`, of a view scrolled there, which says how far through.
    pub(crate) fn scrolled_frame(
        &self,
        column: &Column<'_>,
        top: ViewTop,
        taken: Option<&Range<Place>>,
    ) -> Shown {
        let Shown { frame, starts } = self.frame(column, top, taken);
        let through = column.through(top, self.room);
        Shown {
            frame: frame.with_through(Some(through)),
            starts,
        }
    }

    // What a pane shows with its top there. It is never fewer rows than
    // cover the pane, but with a blank in it: where the column ends sooner,
    // those under it are empty. The cursor is in the frame only where its row is in view,
    // on its row of the frame. `taken` is what is selected.
    pub(crate) fn frame(
        &self,
        column: &Column<'_>,
        top: ViewTop,
        taken: Option<&Range<Place>>,
    ) -> Shown {
        let least = self.room.covered_by();
        let view = column.in_view(top, self.room);
        let cursor = self.cursor.and_then(|cursor| {
            let under = self.waiting.saturating_add(usize::from(cursor.row()));
            let row = u16::try_from(view.row_of_under(under)?).ok()?;
            Some(cursor.on_row(row))
        });
        let (blank, typed) = (view.blank(), view.typed().to_vec());
        let starts = view.starts().to_vec();
        let selected = taken.map_or_default(|taken| view.taken(taken, self.size.columns));
        let stuck = view.stuck().cloned();
        let (mut rows, scrolled_off, strips) = view.into_parts();
        if rows.len() < least && blank.is_none() {
            rows.resize_with(least, Row::default);
        }
        let frame = PaneFrame::new(self.size, rows)
            .with_over(self.laid.heights.over)
            .with_scrolled_off(scrolled_off)
            .with_strips(strips, self.laid.heights.strip)
            .with_stuck(stuck)
            .with_blank(blank)
            .with_typed(typed)
            .with_selected(selected);
        let frame = match cursor {
            Some(cursor) => frame.with_cursor(cursor),
            None => frame,
        };
        let frame = match &self.laid.input_box {
            Some(room) => frame.with_input_box(room.clone()),
            None => frame,
        };
        Shown { frame, starts }
    }
}

// The rows of the alternate screen, and no more, as a column of their own.
pub(crate) fn alternate_frame(screen: &ScreenBuffer, taken: Option<&Range<Place>>) -> Shown {
    let (size, rows) = (screen.size(), screen.rows());
    let none_kept = Scrollback::new(0);
    let column = none_kept.column(&rows, size.columns);
    let room = RowsTall::of_rows(size.rows.into());
    let view = column.in_view(column.top_of_last(room), room);
    let selected = taken.map_or_default(|taken| view.taken(taken, size.columns));
    let starts = view.starts().to_vec();
    let frame = PaneFrame::new(size, rows)
        .with_selected(selected)
        .with_cursor(screen.cursor());
    Shown { frame, starts }
}

// How many of the screen's rows a program has come to: down to the
// lower of the cursor's and the last with anything on it.
pub(crate) fn live_rows(screen: &[Row], cursor: Cursor) -> usize {
    written_rows(screen).max(usize::from(cursor.row()) + 1)
}

pub(crate) fn written_rows(screen: &[Row]) -> usize {
    screen
        .iter()
        .rposition(|row| !row.cells().is_empty())
        .map_or(0, |last| last + 1)
}

#[cfg(test)]
mod tests {
    use flux_cells::{Cursor, Row};

    use super::live_rows;

    #[test]
    fn the_live_rows_end_at_the_lower_of_the_cursors_and_the_last_written() {
        for (texts, cursor, live) in [
            (["one", "", "", ""], 0, 1),
            (["one", "", "", ""], 2, 3),
            (["", "", "three", ""], 0, 3),
            (["", "", "", "four"], 0, 4),
            (["", "", "", ""], 0, 1),
        ] {
            let rows = texts.map(Row::from);
            assert_eq!(live_rows(&rows, Cursor::at(0, cursor)), live, "{texts:?}");
        }
    }
}

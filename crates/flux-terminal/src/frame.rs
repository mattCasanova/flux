use flux_blocks::{Column, Scrollback, ViewTop};
use flux_cells::{Cursor, Row};
use flux_math::{GridSize, RowsTall};
use flux_paneframe::PaneFrame;
use flux_screenbuffer::ScreenBuffer;

// What a pane shows of its main screen, at rest and scrolled.
//
// A pane draws one column: the lines kept, wrapped at the screen's
// width; then the rows that wait above the screen, the start of the
// line that goes on onto it; then the screen, down to the lower of the
// cursor's row and the last row with anything on it. The screen's
// empty rows under that are no part of it. Above each prompt a strip
// stands, where strips have a height.
//
// At rest a view has its foot at the column's foot, so what is newest
// is in view, but starts no further up than the floor: where all that
// is over the floor fits, that is at the pane's top. So a full screen
// is the frame. A screen made taller has blank rows at its foot, as the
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
    cursor: Cursor,
    strip: RowsTall,
}

impl Under {
    pub(crate) fn of(screen: &ScreenBuffer, strip: RowsTall) -> Self {
        Self::with_waiting(screen, strip, usize::MAX)
    }

    // A frame at rest, with no more of the rows that wait read than it
    // could show: a long line still being written may have hundreds.
    // Where some are left out those read are a pane's rows or more, and
    // the screen has one: so the view begins under the first of them,
    // and what is above that, which would be out of its place, is not in
    // it.
    pub(crate) fn frame_at_rest(
        screen: &ScreenBuffer,
        strip: RowsTall,
        kept: &Scrollback,
    ) -> PaneFrame {
        let most = usize::from(screen.size().rows);
        let under = Self::with_waiting(screen, strip, most);
        let column = under.column(kept);
        under.frame(&column, under.rest(&column))
    }

    fn with_waiting(screen: &ScreenBuffer, strip: RowsTall, most: usize) -> Self {
        let size = screen.size();
        let cursor = screen.cursor();
        let mut live = screen.rows();
        live.truncate(live_rows(&live, cursor));
        let mut rows = screen.above(most);
        let waiting = rows.len();
        rows.append(&mut live);
        Self {
            rows,
            waiting,
            size,
            cursor,
            strip,
        }
    }

    pub(crate) fn column<'a>(&'a self, kept: &'a Scrollback) -> Column<'a> {
        kept.column(&self.rows, self.size.columns)
            .with_strips(self.strip)
    }

    pub(crate) fn rest(&self, column: &Column<'_>) -> ViewTop {
        column.rest(usize::from(self.size.rows))
    }

    // The view's top where it is scrolled there, and none where
    // that is no longer above the rest: a view is scrolled only
    // while its top is above where it rests.
    pub(crate) fn scrolled_to(&self, column: &Column<'_>, top: ViewTop) -> Option<ViewTop> {
        column.is_above(top, self.rest(column)).then_some(top)
    }

    // What a pane shows with its top there. It is never fewer rows than
    // the screen has: where the column ends sooner, those under it are
    // empty. The cursor is in the frame only where its row is in view,
    // on its row of the frame.
    pub(crate) fn frame(&self, column: &Column<'_>, top: ViewTop) -> PaneFrame {
        let pane = usize::from(self.size.rows);
        let view = column.in_view(top, pane);
        let cursor_row = view
            .row_of_under(self.waiting.saturating_add(usize::from(self.cursor.row())))
            .and_then(|row| u16::try_from(row).ok());
        let (mut rows, scrolled_off, strips) = view.into_parts();
        if rows.len() < pane {
            rows.resize_with(pane, Row::default);
        }
        let frame = PaneFrame::new(self.size, rows)
            .with_scrolled_off(scrolled_off)
            .with_strips(strips, self.strip);
        match cursor_row {
            Some(row) => frame.with_cursor(self.cursor.on_row(row)),
            None => frame,
        }
    }
}

// How many of the screen's rows a program has come to: down to the
// lower of the cursor's and the last with anything on it.
fn live_rows(screen: &[Row], cursor: Cursor) -> usize {
    let written = screen
        .iter()
        .rposition(|row| !row.cells().is_empty())
        .map_or(0, |last| last + 1);
    written.max(usize::from(cursor.row()) + 1)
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

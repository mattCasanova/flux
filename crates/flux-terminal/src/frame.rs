use flux_cells::{Cursor, Row};
use flux_math::GridSize;
use flux_paneframe::PaneFrame;

// What a pane shows: as many rows as the screen has, top first.
//
// A pane draws a column: the lines kept since the floor, wrapped at
// the screen's width; then the rows that wait above the screen, the
// start of the line that goes on onto it; then the screen, down to
// the lower of the cursor's row and the last row with anything on
// it. The screen's empty rows under that are the room. Where the
// column is taller than the pane, the pane shows its last rows, and
// where it is shorter, the column starts at the pane's top.
//
// So a full screen is the frame, and nothing kept is read. A screen
// made taller has blank rows at its foot, as the terminal's library
// has no row above to take back: the frame then shows that many
// more kept rows above, and what was at the pane's foot stays
// there.
//
// It is a function of values, and whoever has a screen and its
// lines gathers them (`Output::frame`). `above` is what there is
// to draw above the screen, oldest first, its last row the one
// just above the screen's first. Whatever is handed, the frame is
// the column's foot: as many of those rows as there is room for,
// the newest of them, and the screen's rows under them, less as
// many of its empty ones at its foot. The cursor is that many rows
// further down.
pub(crate) fn frame(
    size: GridSize,
    mut screen: Vec<Row>,
    cursor: Cursor,
    above: Vec<Row>,
) -> PaneFrame {
    let drawn = least(above.len(), room(size, &screen, cursor));
    if drawn == 0 {
        return PaneFrame::new(size, screen).with_cursor(cursor);
    }
    let rows = usize::from(drawn);
    let mut shown = above;
    drop(shown.drain(..shown.len().saturating_sub(rows)));
    screen.truncate(usize::from(size.rows.saturating_sub(drawn)));
    shown.append(&mut screen);
    let lower = cursor.on_row(cursor.row().saturating_add(drawn));
    PaneFrame::new(size, shown).with_cursor(lower)
}

// How many of the screen's rows, at its foot, are empty and under
// its cursor: the rows the column may be drawn that much lower by.
// The screen's rows are counted off by the size's own, so the count
// is one of a screen's rows and needs no conversion.
pub(crate) fn room(size: GridSize, screen: &[Row], cursor: Cursor) -> u16 {
    let written = (1..=size.rows)
        .zip(screen)
        .filter(|(_, row)| !row.cells().is_empty())
        .map(|(count, _)| count)
        .max()
        .unwrap_or(0);
    let live = written.max(cursor.row().saturating_add(1));
    size.rows.saturating_sub(live)
}

// The lesser of a count and a number of a screen's rows, as one of
// a screen's rows. A count too large to be one is more than any
// such number, so the number is the lesser.
fn least(count: usize, most: u16) -> u16 {
    u16::try_from(count).map_or(most, |count| count.min(most))
}

#[cfg(test)]
mod tests {
    use flux_cells::{Cursor, Row};
    use flux_math::GridSize;
    use flux_paneframe::PaneFrame;

    use super::{frame, room};

    const SIZE: GridSize = GridSize {
        columns: 10,
        rows: 4,
    };

    fn rows<const N: usize>(texts: [&str; N]) -> Vec<Row> {
        texts.into_iter().map(Row::from).collect()
    }

    #[test]
    fn the_room_is_the_empty_rows_under_the_cursor_and_under_the_last_row_written() {
        let screen = rows(["one", "", "", ""]);
        assert_eq!(room(SIZE, &screen, Cursor::at(0, 0)), 3);
        assert_eq!(room(SIZE, &screen, Cursor::at(0, 2)), 1);
        assert_eq!(
            room(SIZE, &rows(["", "", "three", ""]), Cursor::at(0, 0)),
            1
        );
        assert_eq!(room(SIZE, &rows(["", "", "", "four"]), Cursor::at(0, 0)), 0);
        assert_eq!(room(SIZE, &screen, Cursor::at(0, 3)), 0);
    }

    #[test]
    fn a_full_screen_is_the_frame_whatever_is_above_it() {
        let screen = rows(["one", "two", "three", "four"]);
        let cursor = Cursor::at(4, 3);
        assert_eq!(
            frame(SIZE, screen.clone(), cursor, rows(["kept"])),
            PaneFrame::new(SIZE, screen).with_cursor(cursor)
        );
    }

    #[test]
    fn the_rows_above_are_drawn_over_the_screens_and_the_cursor_as_many_rows_down() {
        let screen = rows(["one", "two", "", ""]);
        let shown = frame(SIZE, screen, Cursor::at(3, 1), rows(["kept", "waits"]));
        assert_eq!(shown.rows(), rows(["kept", "waits", "one", "two"]));
        assert_eq!(shown.cursor(), Some(Cursor::at(3, 3)));
    }

    #[test]
    fn of_more_rows_above_than_there_is_room_for_the_newest_are_drawn() {
        let screen = rows(["one", "two", "", ""]);
        let above = rows(["oldest", "older", "newer", "newest"]);
        let shown = frame(SIZE, screen, Cursor::at(0, 1), above);
        assert_eq!(shown.rows(), rows(["newer", "newest", "one", "two"]));
        assert_eq!(shown.cursor(), Some(Cursor::at(0, 3)));
    }

    #[test]
    fn a_column_shorter_than_the_pane_starts_at_its_top_and_is_still_a_screen_of_rows() {
        let screen = rows(["one", "", "", ""]);
        let shown = frame(SIZE, screen, Cursor::at(3, 0), rows(["kept"]));
        assert_eq!(shown.rows(), rows(["kept", "one", "", ""]));
        assert_eq!(shown.cursor(), Some(Cursor::at(3, 1)));
        assert_eq!(shown.size(), SIZE);
    }
}

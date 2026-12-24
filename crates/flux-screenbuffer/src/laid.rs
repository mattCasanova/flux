use flux_cells::Cell;
use flux_math::GridSize;

use crate::screen_buffer::ScreenBuffer;

// The cells a screen puts a line of text in, as wide as the text and no
// more: for whoever draws a line that is on no screen yet as it will be
// once it is on one. A control character in it does what it would there.
#[must_use]
pub fn cells_of(text: &str) -> Vec<Cell> {
    // No character is wider than two, and the cursor stands after the last.
    let most = text.chars().count().saturating_mul(2).saturating_add(1);
    let mut screen = ScreenBuffer::new(GridSize {
        columns: u16::try_from(most).unwrap_or(u16::MAX),
        rows: 1,
    });
    {
        let mut feed = screen.feed(text.as_bytes());
        while feed.step().is_some() {}
    }
    let mut cells = screen
        .rows()
        .first()
        .map_or_default(|row| row.cells().to_vec());
    // A row is given with no blanks at its end.
    cells.resize(usize::from(screen.cursor().column()), Cell::BLANK);
    cells
}

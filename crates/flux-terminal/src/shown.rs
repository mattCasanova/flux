use flux_blocks::Place;
use flux_math::{RowsDown, RowsTall};
use flux_paneframe::{PaneFrame, RowRun, Spot};

// What a pane shows, with where in what was written each of its rows starts.
pub(crate) struct Shown {
    pub(crate) frame: PaneFrame,
    pub(crate) starts: Vec<Place>,
}

impl Shown {
    // The place a spot is at. Of what is no row, it is the start of the next
    // under it, and under the last the end of that. None where the pane shows
    // no row.
    pub(crate) fn place_at(&self, spot: Spot) -> Option<Place> {
        let mut last = None;
        for RowRun { top, rows } in self.frame.runs() {
            let into = spot.down.less(top);
            if into < RowsDown::NONE {
                return self.starts.get(rows.start).copied();
            }
            let row = rows.start + into.among(RowsTall::ROW).0;
            if row < rows.end.min(self.starts.len()) {
                return self.place_on(row, spot.column);
            }
            last = rows.end.min(self.starts.len()).checked_sub(1).or(last);
        }
        self.place_on(last?, u16::MAX)
    }

    fn place_on(&self, row: usize, column: u16) -> Option<Place> {
        let cells = self.frame.rows().get(row)?.cells().len();
        Some(self.starts.get(row)?.further(cells.min(column.into())))
    }
}

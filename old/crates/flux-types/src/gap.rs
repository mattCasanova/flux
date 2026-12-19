//! The empty band of a view: rows of nothing shown before one of the
//! grid's rows. Short output at the tail sits on the input box with
//! the band over it; scrolling up moves the band down a row a notch,
//! with everything under it, and what was before it comes in at the
//! top. So the view slides, and does not jump.

/// Blank rows shown before one of a grid's rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Gap {
    /// The grid row the band is shown before.
    pub at: usize,
    /// How many rows high the band is.
    pub rows: usize,
}

impl Gap {
    /// No band.
    pub const NONE: Self = Self { at: 0, rows: 0 };

    /// The row on screen grid row `row` is shown on.
    #[must_use]
    pub const fn shown_row(self, row: usize) -> usize {
        if row >= self.at { row + self.rows } else { row }
    }

    /// The grid row nearest screen row `shown`: in the band, the one
    /// after it.
    #[must_use]
    pub const fn nearest_row(self, shown: usize) -> usize {
        match self.grid_row(shown) {
            Some(row) => row,
            None => self.at,
        }
    }

    /// How many rows show over the band: `None` when there is no band
    /// or it is over all the rows (the tail).
    #[must_use]
    pub const fn rows_over(self) -> Option<usize> {
        if self.rows > 0 && self.at > 0 {
            Some(self.at)
        } else {
            None
        }
    }

    /// The grid row shown on screen row `shown`; `None` in the band.
    #[must_use]
    pub const fn grid_row(self, shown: usize) -> Option<usize> {
        if shown < self.at {
            Some(shown)
        } else if shown < self.at + self.rows {
            None
        } else {
            Some(shown - self.rows)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Gap;

    /// Rows before the band are where they are, the band's rows show
    /// none, and those after it are moved down by its height; each way
    /// undoes the other.
    #[test]
    fn rows_after_the_band_are_moved_down_by_it() {
        let gap = Gap { at: 2, rows: 3 };
        let shown: Vec<usize> = (0..4).map(|row| gap.shown_row(row)).collect();
        let back: Vec<Option<usize>> = (0..8).map(|row| gap.grid_row(row)).collect();
        assert_eq!(shown, [0, 1, 5, 6]);
        assert_eq!(
            back,
            [
                Some(0),
                Some(1),
                None,
                None,
                None,
                Some(2),
                Some(3),
                Some(4)
            ]
        );
        assert_eq!(gap.nearest_row(3), 2, "in the band, the row after it");
    }

    /// Rows show over a band that is after some of them; over one
    /// before them all, or none, nothing does.
    #[test]
    fn the_rows_over_a_band_are_those_before_it() {
        let over = |at, rows| Gap { at, rows }.rows_over();
        assert_eq!([over(0, 3), over(2, 3), over(2, 0)], [None, Some(2), None]);
    }
}

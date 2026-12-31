// A PTY's size as plain numbers, so this crate names none of Flux's:
// its columns and rows, and one cell's size in pixels, each 0 where
// it is not known.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PtySize {
    pub columns: u16,
    pub rows: u16,
    pub cell_width: u16,
    pub cell_height: u16,
}

impl PtySize {
    pub(crate) fn told(self) -> pty_process::Size {
        let (across, down) = self.pixels();
        pty_process::Size::new_with_pixel(self.rows, self.columns, across, down)
    }

    // Whether a program on a PTY of this size is told its screen's
    // pixels at all. Whoever fills in a cell's pixels asks, to say
    // once that they went untold: this crate says nothing at each
    // new size.
    #[must_use]
    pub fn tells_pixels(self) -> bool {
        self.pixels() != (0, 0)
    }

    // What the system keeps is the whole screen's size in pixels,
    // across and down, and 0 is what a program reads as "not known".
    // Both are told or neither: where one side is not known, or is
    // more than can be counted, a size with the other side filled in
    // is one a program would believe. Whoever answers a program that
    // asks the terminal the same thing answers with these, so the
    // two ways of asking never differ.
    #[must_use]
    pub fn pixels(self) -> (u16, u16) {
        match (
            side(self.columns, self.cell_width),
            side(self.rows, self.cell_height),
        ) {
            (Some(across), Some(down)) => (across, down),
            (None, _) | (_, None) => (0, 0),
        }
    }
}

// None where the side is not known or does not fit.
fn side(cells: u16, cell: u16) -> Option<u16> {
    u16::try_from(u32::from(cells) * u32::from(cell))
        .ok()
        .filter(|pixels| *pixels != 0)
}

#[cfg(test)]
mod tests {
    use super::PtySize;

    const fn size(columns: u16, rows: u16, cell_width: u16, cell_height: u16) -> PtySize {
        PtySize {
            columns,
            rows,
            cell_width,
            cell_height,
        }
    }

    #[test]
    fn a_screens_pixels_are_its_cells_times_one_cells_pixels() {
        assert_eq!(size(80, 24, 9, 18).pixels(), (720, 432));
        assert_eq!(size(65_535, 1, 1, 65_535).pixels(), (65_535, 65_535));
    }

    #[test]
    fn a_cell_of_no_known_size_gives_a_screen_of_no_known_size() {
        assert_eq!(size(80, 24, 0, 0).pixels(), (0, 0));
    }

    #[test]
    fn with_one_side_not_known_neither_is_told() {
        assert_eq!(size(80, 24, 9, 0).pixels(), (0, 0));
        assert_eq!(size(80, 24, 0, 18).pixels(), (0, 0));
    }

    #[test]
    fn with_one_side_more_than_can_be_told_neither_is_told() {
        assert_eq!(size(2_000, 24, 40, 18).pixels(), (0, 0));
        assert_eq!(size(80, 2_000, 9, 40).pixels(), (0, 0));
        assert_eq!(size(2_000, 2_000, 40, 40).pixels(), (0, 0));
    }
}

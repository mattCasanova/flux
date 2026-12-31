use flux_math::{GridSize, PixelSize};
use flux_pty::PtySize;

// What a shell's PTY is told of its size: the cells its screen
// really took, and one cell's pixels as they were handed in. This
// is the one place those pixels change type, from the renderer's
// whole pixels to the 16 bits a PTY keeps, and nothing here or on
// the way here changes the number.
#[derive(Debug, Default)]
pub(crate) struct Told {
    // The cell whose pixels were last said to go untold, so that it
    // is said once for a cell and not at every new size.
    untold: Option<PixelSize>,
}

impl Told {
    // A program believes whatever pixels it is told, so pixels a
    // PTY cannot keep are told as not known, both ways, and never
    // cut to fit: a cell more than 16 bits either way, or a screen
    // whose cells times that cell are (the PTY's own rule).
    pub(crate) fn size(&mut self, took: GridSize, cell: PixelSize) -> PtySize {
        let size = pty_size(took, cell);
        if !size.tells_pixels() && self.untold.replace(cell) != Some(cell) {
            log::warn!(
                "a PTY cannot be told a cell of {} by {} pixels in a screen of {} by {}: its \
                 program is told the size in pixels is not known",
                cell.width,
                cell.height,
                took.columns,
                took.rows
            );
        }
        size
    }
}

// The whole screen's pixels as a PTY of this size is told them, for
// the screen to answer a program that asks the terminal itself: the
// PTY's own numbers, worked out nowhere else.
pub(crate) fn screen_pixels(size: PtySize) -> PixelSize {
    let (across, down) = size.pixels();
    PixelSize {
        width: across.into(),
        height: down.into(),
    }
}

fn pty_size(took: GridSize, cell: PixelSize) -> PtySize {
    let (cell_width, cell_height) = match (u16::try_from(cell.width), u16::try_from(cell.height)) {
        (Ok(width), Ok(height)) => (width, height),
        (Err(_), _) | (_, Err(_)) => (0, 0),
    };
    PtySize {
        columns: took.columns,
        rows: took.rows,
        cell_width,
        cell_height,
    }
}

#[cfg(test)]
mod tests {
    use flux_math::{GridSize, PixelSize};
    use flux_pty::PtySize;
    use flux_testlog::logged;
    use log::Level;

    use super::{Told, pty_size, screen_pixels};

    const SCREEN: GridSize = GridSize {
        columns: 80,
        rows: 24,
    };

    const fn cell(width: u32, height: u32) -> PixelSize {
        PixelSize { width, height }
    }

    const fn told(columns: u16, rows: u16, cell_width: u16, cell_height: u16) -> PtySize {
        PtySize {
            columns,
            rows,
            cell_width,
            cell_height,
        }
    }

    fn untold(cell: PixelSize, screen: GridSize) -> (Level, String) {
        (
            Level::Warn,
            format!(
                "a PTY cannot be told a cell of {} by {} pixels in a screen of {} by {}: its \
                 program is told the size in pixels is not known",
                cell.width, cell.height, screen.columns, screen.rows
            ),
        )
    }

    // The width and the height are not the same number in any of
    // these, so a build that swapped them fails here.
    #[test]
    fn a_pty_is_told_the_cells_its_screen_took_and_the_cell_s_pixels_as_they_are() {
        assert_eq!(pty_size(SCREEN, cell(8, 17)), told(80, 24, 8, 17));
        assert_eq!(pty_size(SCREEN, cell(13, 25)), told(80, 24, 13, 25));
        assert_eq!(pty_size(SCREEN, cell(17, 34)), told(80, 24, 17, 34));
        let one_cell = GridSize {
            columns: 1,
            rows: 1,
        };
        assert_eq!(
            pty_size(one_cell, cell(65_535, 65_534)),
            told(1, 1, 65_535, 65_534),
            "the most a PTY keeps"
        );
    }

    // The screen is handed what the PTY works out, across first: the
    // sides are not the same number, so a build that swapped them
    // fails here, and so does one that cut a side to fit.
    #[test]
    fn the_screen_is_handed_the_whole_screens_pixels_as_its_pty_is_told_them() {
        assert_eq!(
            screen_pixels(pty_size(SCREEN, cell(8, 17))),
            PixelSize {
                width: 640,
                height: 408
            }
        );
        for not_known in [
            pty_size(SCREEN, cell(65_536, 17)),
            pty_size(SCREEN, cell(0, 17)),
            pty_size(SCREEN, cell(900, 17)),
        ] {
            assert_eq!(
                screen_pixels(not_known),
                PixelSize {
                    width: 0,
                    height: 0
                },
                "{not_known:?}"
            );
        }
    }

    #[test]
    fn a_cell_past_what_a_pty_keeps_either_way_is_told_as_not_known_both_ways() {
        for too_large in [
            cell(65_536, 17),
            cell(8, 65_536),
            cell(70_000, 4_000_000_000),
        ] {
            let size = pty_size(SCREEN, too_large);
            assert_eq!(size, told(80, 24, 0, 0), "{too_large:?}");
            assert!(!size.tells_pixels(), "{too_large:?}");
        }
    }

    #[test]
    fn pixels_a_pty_can_be_told_are_told_and_nothing_is_said() {
        let mut to = Told::default();
        let (sizes, lines) =
            logged(|| [to.size(SCREEN, cell(8, 17)), to.size(SCREEN, cell(17, 34))]);
        assert_eq!(sizes, [told(80, 24, 8, 17), told(80, 24, 17, 34)]);
        assert!(sizes.iter().all(|size| size.tells_pixels()));
        assert_eq!(lines, []);
    }

    // A window dragged to a new size tells its shells at every step:
    // the cell is the same at each, and is said once.
    #[test]
    fn a_cell_too_large_to_tell_is_said_once_and_again_only_for_another_cell() {
        let huge = cell(65_536, 17);
        let other = cell(70_000, 80_000);
        let taller = GridSize {
            columns: 80,
            rows: 30,
        };
        let mut to = Told::default();
        let (sizes, lines) = logged(|| {
            [
                to.size(SCREEN, huge),
                to.size(taller, huge),
                to.size(SCREEN, cell(8, 17)),
                to.size(SCREEN, huge),
                to.size(taller, other),
                to.size(taller, other),
            ]
        });
        assert_eq!(
            sizes,
            [
                told(80, 24, 0, 0),
                told(80, 30, 0, 0),
                told(80, 24, 8, 17),
                told(80, 24, 0, 0),
                told(80, 30, 0, 0),
                told(80, 30, 0, 0),
            ]
        );
        assert_eq!(lines, [untold(huge, SCREEN), untold(other, taller)]);
    }

    // The PTY's own rule: 3,000 columns of 40 pixels are more than
    // it keeps, though the cell itself fits. The cell is handed on
    // as it is, and what goes untold is said here.
    #[test]
    fn a_screen_whose_pixels_a_pty_cannot_keep_is_said_once_too() {
        let wide = GridSize {
            columns: 3_000,
            rows: 24,
        };
        let mut to = Told::default();
        let (sizes, lines) = logged(|| [to.size(wide, cell(40, 80)), to.size(wide, cell(40, 80))]);
        assert_eq!(sizes, [told(3_000, 24, 40, 80); 2]);
        assert!(!sizes[0].tells_pixels());
        assert_eq!(lines, [untold(cell(40, 80), wide)]);
    }

    // No renderer gives a cell of no pixels; one that did would be
    // told as not known, and it is said.
    #[test]
    fn a_cell_of_no_pixels_is_said_as_untold() {
        let mut to = Told::default();
        let (size, lines) = logged(|| to.size(SCREEN, cell(0, 17)));
        assert_eq!(size, told(80, 24, 0, 17));
        assert!(!size.tells_pixels());
        assert_eq!(lines, [untold(cell(0, 17), SCREEN)]);
    }
}

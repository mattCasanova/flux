use flux_color::Color;
use flux_drawlist::{Fill, FillKind};
use flux_font::CellSize;

use crate::constants::{TEXT_LINE_LEAST, TEXT_LINE_PER_CELL};
use crate::look::Look;

// How thick a line under a row's text or through it is, in points:
// a share of the cell's height, so it grows with the font, and a
// hairline at least.
pub(super) fn line_thick(cell: CellSize) -> f32 {
    (cell.height * TEXT_LINE_PER_CELL).max(TEXT_LINE_LEAST)
}

// A row's fills, from how its cells look, the first of them in
// column 0: one fill for each run of cells side by side with the
// same color behind them, and none where a cell stands on the
// pane's own. So a status line across the screen is one fill, and
// an empty row none. A cell joins the fill before it only where
// that fill ends at the cell and is its color.
//
// After those, the lines of its text, joined the same way, so a
// sentence underlined is one line and not one a letter: each `line`
// points thick and over the characters, where it shows on a block
// cursor as the text does.
pub(super) fn fills(row: u16, looks: &[Look], line: f32) -> Vec<Fill> {
    let mut fills = Vec::new();
    runs(&mut fills, row, looks, |look| look.background, |fill| fill);
    let under = FillKind::UnderText { thickness: line };
    runs(
        &mut fills,
        row,
        looks,
        |look| look.under,
        |fill| fill.of_kind(under).over_text(),
    );
    let through = FillKind::ThroughText { thickness: line };
    runs(
        &mut fills,
        row,
        looks,
        |look| look.through,
        |fill| fill.of_kind(through).over_text(),
    );
    fills
}

// One pass over the row for one thing its cells may have, added
// after what is there: a run joins only a run of its own pass.
fn runs(
    fills: &mut Vec<Fill>,
    row: u16,
    looks: &[Look],
    color: impl Fn(&Look) -> Option<Color>,
    made: impl Fn(Fill) -> Fill,
) {
    let before = fills.len();
    for (column, look) in (0..).zip(looks) {
        let Some(color) = color(look) else {
            continue;
        };
        match fills.get_mut(before..).and_then(<[Fill]>::last_mut) {
            Some(run) if run.columns.end == column && run.color == color => {
                run.columns.end = column + 1;
            }
            _ => fills.push(made(Fill::new(row, column..column + 1, color))),
        }
    }
}

#[cfg(test)]
mod tests {
    use flux_color::Color;
    use flux_drawlist::{Fill, FillKind};
    use flux_font::{CellSize, Slant, Weight};

    use super::{fills, line_thick};
    use crate::look::Look;

    const RED: Color = Color::from_rgb(200, 0, 0);
    const BLUE: Color = Color::from_rgb(0, 0, 200);
    const LINE: f32 = 1.5;
    const UNDER: FillKind = FillKind::UnderText { thickness: LINE };
    const THROUGH: FillKind = FillKind::ThroughText { thickness: LINE };

    fn on(background: Option<Color>) -> Look {
        Look {
            text: None,
            background,
            weight: Weight::Regular,
            slant: Slant::Upright,
            under: None,
            through: None,
        }
    }

    fn behind<const N: usize>(row: [Option<Color>; N]) -> [Look; N] {
        row.map(on)
    }

    fn lined(under: Option<Color>, through: Option<Color>) -> Look {
        Look {
            under,
            through,
            ..on(None)
        }
    }

    fn under(row: u16, columns: std::ops::Range<u16>, color: Color) -> Fill {
        Fill::new(row, columns, color).of_kind(UNDER).over_text()
    }

    fn through(row: u16, columns: std::ops::Range<u16>, color: Color) -> Fill {
        Fill::new(row, columns, color).of_kind(THROUGH).over_text()
    }

    #[test]
    fn a_row_with_nothing_behind_its_cells_has_no_fill() {
        assert_eq!(fills(3, &[], LINE), []);
        assert_eq!(fills(3, &behind([None; 5]), LINE), []);
    }

    #[test]
    fn cells_side_by_side_with_one_color_behind_them_are_one_fill_in_their_row() {
        let bar = behind([Some(RED); 80]);
        assert_eq!(fills(23, &bar, LINE), [Fill::new(23, 0..80, RED)]);
        let part = behind([None, None, Some(RED), Some(RED), Some(RED), None]);
        assert_eq!(fills(0, &part, LINE), [Fill::new(0, 2..5, RED)]);
        let last = behind([None, Some(BLUE)]);
        assert_eq!(fills(7, &last, LINE), [Fill::new(7, 1..2, BLUE)]);
    }

    #[test]
    fn a_fill_ends_at_a_gap_or_at_another_color_and_the_next_begins_at_its_own_cell() {
        let (red, blue) = (Some(RED), Some(BLUE));
        let row = behind([red, red, None, red, blue, blue, None, None, blue, red]);
        assert_eq!(
            fills(1, &row, LINE),
            [
                Fill::new(1, 0..2, RED),
                Fill::new(1, 3..4, RED),
                Fill::new(1, 4..6, BLUE),
                Fill::new(1, 8..9, BLUE),
                Fill::new(1, 9..10, RED),
            ]
        );
    }

    // Only what is behind a cell says where a fill ends.
    #[test]
    fn cells_that_differ_in_their_text_alone_share_a_fill() {
        let row = [
            Look {
                text: Some(BLUE),
                weight: Weight::Bold,
                ..on(Some(RED))
            },
            on(Some(RED)),
            Look {
                slant: Slant::Italic,
                ..on(Some(RED))
            },
        ];
        assert_eq!(fills(0, &row, LINE), [Fill::new(0, 0..3, RED)]);
    }

    // A sentence is one line under it, across its words and the
    // gaps between them, and it ends where the color of the text
    // does or where the line is no longer asked for.
    #[test]
    fn a_line_under_cells_side_by_side_is_one_fill_over_the_text_as_thick_as_asked() {
        let (red, blue) = (Some(RED), Some(BLUE));
        let row = [
            lined(red, None),
            lined(red, None),
            lined(red, None),
            lined(None, None),
            lined(blue, None),
            lined(red, None),
        ];
        assert_eq!(
            fills(4, &row, LINE),
            [
                under(4, 0..3, RED),
                under(4, 4..5, BLUE),
                under(4, 5..6, RED)
            ]
        );
    }

    #[test]
    fn a_line_through_the_text_is_joined_as_one_under_it_is_and_is_its_own_kind() {
        let red = Some(RED);
        let row = [lined(None, red), lined(None, red), lined(None, None)];
        assert_eq!(fills(2, &row, LINE), [through(2, 0..2, RED)]);
    }

    // What is behind the cells first, then the lines under, then
    // the lines through: none joins another's run, though all three
    // are one color on the same cells.
    #[test]
    fn a_cell_with_a_color_behind_it_and_both_lines_has_a_fill_for_each() {
        let both = Look {
            under: Some(RED),
            through: Some(RED),
            ..on(Some(RED))
        };
        assert_eq!(
            fills(0, &[both, both], LINE),
            [
                Fill::new(0, 0..2, RED),
                under(0, 0..2, RED),
                through(0, 0..2, RED),
            ]
        );
    }

    #[test]
    fn a_line_grows_with_the_cell_and_is_never_under_a_point() {
        let tall = |height| CellSize { width: 8.0, height };
        assert!((line_thick(tall(16.0)) - 1.0).abs() < f32::EPSILON);
        assert!((line_thick(tall(4.0)) - 1.0).abs() < f32::EPSILON);
        assert!((line_thick(tall(50.0)) - 3.0).abs() < 0.001);
    }
}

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
    runs(&mut fills, (row, looks), false, |look| {
        Some((look.background?, FillKind::Whole))
    });
    runs(&mut fills, (row, looks), true, |look| {
        let (style, color) = look.under?;
        let thickness = line;
        Some((color, FillKind::UnderText { thickness, style }))
    });
    runs(&mut fills, (row, looks), true, |look| {
        Some((look.through?, FillKind::ThroughText { thickness: line }))
    });
    fills
}

// One pass over the row for one thing its cells may have, added
// after what is there: a run joins only a run of its own pass, and
// ends where the color or the kind of fill changes, so a dotted
// line is not carried on under text that asked for a whole one.
fn runs(
    fills: &mut Vec<Fill>,
    (row, looks): (u16, &[Look]),
    over_text: bool,
    part: impl Fn(&Look) -> Option<(Color, FillKind)>,
) {
    let before = fills.len();
    for (column, look) in (0..).zip(looks) {
        let Some((color, kind)) = part(look) else {
            continue;
        };
        match fills.get_mut(before..).and_then(<[Fill]>::last_mut) {
            Some(run) if run.columns.end == column && run.color == color && run.kind == kind => {
                run.columns.end = column + 1;
            }
            _ => {
                let fill = Fill::new(row, column..column + 1, color).of_kind(kind);
                fills.push(if over_text { fill.over_text() } else { fill });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use flux_color::Color;
    use flux_drawlist::{Fill, FillKind, LineStyle};
    use flux_font::{CellSize, Slant, Weight};

    use super::{fills, line_thick};
    use crate::look::Look;

    const RED: Color = Color::from_rgb(200, 0, 0);
    const BLUE: Color = Color::from_rgb(0, 0, 200);
    const LINE: f32 = 1.5;
    const UNDER: FillKind = FillKind::UnderText {
        thickness: LINE,
        style: LineStyle::Solid,
    };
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
            under: under.map(|color| (LineStyle::Solid, color)),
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
            under: Some((LineStyle::Solid, RED)),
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

    // One color under all five cells: the line still ends where
    // its kind does.
    #[test]
    fn a_line_under_the_text_ends_where_its_kind_changes() {
        let of = |style| Look {
            under: Some((style, RED)),
            ..on(None)
        };
        let row = [
            of(LineStyle::Solid),
            of(LineStyle::Solid),
            of(LineStyle::Dotted),
            of(LineStyle::Dotted),
            of(LineStyle::Double),
        ];
        let over = |columns, style| {
            Fill::new(0, columns, RED)
                .of_kind(FillKind::UnderText {
                    thickness: LINE,
                    style,
                })
                .over_text()
        };
        assert_eq!(
            fills(0, &row, LINE),
            [
                over(0..2, LineStyle::Solid),
                over(2..4, LineStyle::Dotted),
                over(4..5, LineStyle::Double),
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

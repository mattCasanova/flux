use flux_color::Color;
use flux_math::PixelSize;
use flux_math::num::f32_from_u32;

use super::{Drawn, End, Part, Run, band};
use crate::quad::{PixelRect, Shape};

// The round corner a part is, where it is one: the edges of its cell
// it runs to (the left or the right, then the top or the foot), and,
// in pixels, how round it is and how thick its line. The part's rect
// is what it may show in: from the line's outer edges to those two.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Bend {
    to: [End; 2],
    radius: u32,
    thick: u32,
}

impl Bend {
    // The border of a clear round box larger than its cell, `seen`
    // only through the part's own rect: one quad, so no pixel of a
    // part-clear arc is drawn twice.
    pub(super) fn drawn(self, seen: PixelRect, color: Color) -> Drawn {
        Drawn {
            area: self.round_box(seen),
            color: color.with_alpha(0.0),
            shape: Shape {
                radius: f32_from_u32(self.radius),
                border: f32_from_u32(self.thick),
                border_color: color,
                blur: 0.0,
            },
            clip: seen,
        }
    }

    // The box whose border bends as the arc does: twice `seen`, the
    // more of it past the edges the arc runs to, so its other three
    // corners are out of sight.
    fn round_box(self, seen: PixelRect) -> PixelRect {
        let (width, height) = (seen.right - seen.left, seen.bottom - seen.top);
        let [across, down] = self.to;
        let (left, right) = match across {
            End::Low => (seen.left - width, seen.right),
            End::High => (seen.left, seen.right + width),
        };
        let (top, bottom) = match down {
            End::Low => (seen.top - height, seen.bottom),
            End::High => (seen.top, seen.bottom + height),
        };
        PixelRect {
            left,
            top,
            right,
            bottom,
        }
    }
}

// What an arc that runs to `end` covers of the span, its line lying
// on `line`: from the outer edge of that to there.
const fn leg(end: End, line: Run, span: u32) -> Run {
    let [first, last] = line;
    match end {
        End::Low => [0, last],
        End::High => [first, span],
    }
}

// An arc lies on the bands of the two lines it joins, and its radius
// is a pixel short of the nearer edge: at each edge of the cell it is
// a straight line by then, on exactly the pixels of the line it
// meets. In a tall cell the rest of the longer leg is straight. All
// four corners have the one radius.
pub(super) fn arc(to: [End; 2], cell: PixelSize, light: u32) -> Part {
    let [across, down] = to;
    let columns = band(cell.width, light);
    let rows = band(cell.height, light);
    let [_, right] = columns;
    let [_, bottom] = rows;
    Part {
        bend: Some(Bend {
            to,
            radius: right.min(bottom).saturating_sub(1),
            thick: light,
        }),
        ..Part::solid(
            leg(across, columns, cell.width),
            leg(down, rows, cell.height),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::Bend;
    use crate::quad::PixelRect;
    use crate::ruled::tests::{cell, cells, columns_at, drawn, rows_at};
    use crate::ruled::{End, Part};

    const ARCS: [(char, char, [End; 2]); 4] = [
        ('╭', '┌', [End::High, End::High]),
        ('╮', '┐', [End::Low, End::High]),
        ('╯', '┘', [End::Low, End::Low]),
        ('╰', '└', [End::High, End::Low]),
    ];

    fn bend(character: char, part: &Part) -> Bend {
        part.bend.unwrap_or_else(|| panic!("{character} is round"))
    }

    // A radius shorter than each leg leaves the leg's last pixel
    // straight. That it is then the square corner's own pixels is held
    // where pixels are drawn (`tests/capture/lines.rs`).
    #[test]
    fn an_arc_has_the_square_corner_s_bounds_and_thickness_and_bends_short_of_both_edges() {
        for cell in cells() {
            for (round, square, to) in ARCS {
                let what = format!("{round} in {cell:?}");
                let arc = drawn(round, cell);
                assert_eq!(arc.len(), 1, "{what}");
                let corner = drawn(square, cell);
                let bounds = [
                    corner.iter().map(|part| part.left).min(),
                    corner.iter().map(|part| part.top).min(),
                    corner.iter().map(|part| part.right).max(),
                    corner.iter().map(|part| part.bottom).max(),
                ];
                let part = arc[0];
                let seen = [part.left, part.top, part.right, part.bottom];
                assert_eq!(seen.map(Some), bounds, "{what}");
                let bend = bend(round, &part);
                assert_eq!(bend.to, to, "{what}");
                assert!(bend.radius < part.right - part.left, "{what}: {bend:?}");
                assert!(bend.radius < part.bottom - part.top, "{what}: {bend:?}");
                if bend.thick < cell.width.min(cell.height) {
                    let across = rows_at(&drawn('─', cell), 0);
                    let down = columns_at(&drawn('│', cell), 0);
                    let thick = |runs: &[[u32; 2]]| runs[0][1] - runs[0][0];
                    assert_eq!([thick(&across), thick(&down)], [bend.thick; 2], "{what}");
                }
            }
        }
    }

    #[test]
    fn the_four_arcs_are_as_round_as_each_other() {
        for cell in cells() {
            let radius = |character| bend(character, &drawn(character, cell)[0]).radius;
            let radii = ARCS.map(|(character, ..)| radius(character));
            assert_eq!(radii, [radii[0]; 4], "{cell:?}");
        }
        assert_eq!(bend('╭', &drawn('╭', cell(17, 50))[0]).radius, 8);
    }

    #[test]
    fn a_round_box_has_its_other_corners_past_the_edges_its_arc_runs_to() {
        let seen = PixelRect {
            left: 7.0,
            top: 16.0,
            right: 17.0,
            bottom: 34.0,
        };
        let edges = |to| {
            let bend = Bend {
                to,
                radius: 8,
                thick: 2,
            };
            let area = bend.round_box(seen);
            [area.left, area.top, area.right, area.bottom]
        };
        assert_eq!(edges([End::High, End::High]), [7.0, 16.0, 27.0, 52.0]);
        assert_eq!(edges([End::Low, End::Low]), [-3.0, -2.0, 17.0, 34.0]);
    }
}

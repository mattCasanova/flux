use flux_drawlist::FillKind;
use flux_math::Scale;

use crate::quad::PixelRect;

// A line's thickness in pixels: what its view asked for in points,
// to the nearest whole pixel and one at least, so no line is part
// of a pixel and none is gone at a small scale. How thick a line is
// meant to be is the view's to say; this only puts it on pixels.
const fn whole_pixels_thick(thickness: f32, scale: Scale) -> f32 {
    scale.pixels(thickness).round().max(1.0)
}

// The pixels a fill of `kind` colors, its cells being `span`: every
// one of them inside the span, however thick the line asked for,
// and none twice, so a color that is part clear is as clear at a
// border's corners as along its sides. A part with no pixel in it
// is left out.
pub(crate) fn areas(
    span: PixelRect,
    kind: FillKind,
    scale: Scale,
) -> impl Iterator<Item = PixelRect> {
    let parts = match kind {
        FillKind::Whole => [Some(span), None, None, None],
        FillKind::Foot { thickness } => [
            Some(PixelRect {
                top: (span.bottom - whole_pixels_thick(thickness, scale)).max(span.top),
                ..span
            }),
            None,
            None,
            None,
        ],
        FillKind::LeftEdge { thickness } => [
            Some(PixelRect {
                right: (span.left + whole_pixels_thick(thickness, scale)).min(span.right),
                ..span
            }),
            None,
            None,
            None,
        ],
        FillKind::Border { thickness } => {
            border(span, whole_pixels_thick(thickness, scale)).map(Some)
        }
    };
    parts.into_iter().flatten().filter(|part| has_pixels(*part))
}

// The top and the foot from side to side, and the left and the
// right between those two.
fn border(span: PixelRect, thick: f32) -> [PixelRect; 4] {
    let top = PixelRect {
        bottom: (span.top + thick).min(span.bottom),
        ..span
    };
    let foot = PixelRect {
        top: (span.bottom - thick).max(top.bottom),
        ..span
    };
    let between = PixelRect {
        top: top.bottom,
        bottom: foot.top,
        ..span
    };
    let left = PixelRect {
        right: (span.left + thick).min(span.right),
        ..between
    };
    let right = PixelRect {
        left: (span.right - thick).max(left.right),
        ..between
    };
    [top, foot, left, right]
}

fn has_pixels(area: PixelRect) -> bool {
    area.left < area.right && area.top < area.bottom
}

#[cfg(test)]
mod tests {
    use flux_drawlist::FillKind;
    use flux_math::Scale;

    use super::areas;
    use crate::quad::PixelRect;

    const fn rect(left: f32, top: f32, right: f32, bottom: f32) -> PixelRect {
        PixelRect {
            left,
            top,
            right,
            bottom,
        }
    }

    // One cell of 8 by 17 pixels, its corner at 100, 200.
    const CELL: PixelRect = rect(100.0, 200.0, 108.0, 217.0);

    fn parts(span: PixelRect, kind: FillKind, scale: f32) -> Vec<PixelRect> {
        areas(span, kind, Scale(scale)).collect()
    }

    #[test]
    fn a_whole_fill_is_its_cells_and_no_more() {
        assert_eq!(parts(CELL, FillKind::Whole, 1.0), [CELL]);
    }

    #[test]
    fn a_foot_is_the_last_rows_of_its_cells_from_side_to_side() {
        let foot = FillKind::Foot { thickness: 2.0 };
        assert_eq!(parts(CELL, foot, 1.0), [rect(100.0, 215.0, 108.0, 217.0)]);
        let ten_cells = rect(100.0, 200.0, 180.0, 217.0);
        assert_eq!(
            parts(ten_cells, foot, 1.0),
            [rect(100.0, 215.0, 180.0, 217.0)]
        );
    }

    #[test]
    fn a_left_edge_is_the_first_columns_of_pixels_from_top_to_foot() {
        let edge = FillKind::LeftEdge { thickness: 2.0 };
        assert_eq!(parts(CELL, edge, 1.0), [rect(100.0, 200.0, 102.0, 217.0)]);
    }

    // Points to the nearest pixel: 2.04 points are 2, 3 and 4
    // pixels at scales 1, 1.5 and 2, and a hairline that would be
    // under half a pixel is still one.
    #[test]
    fn a_line_s_points_are_whole_pixels_at_the_scale_and_one_at_least() {
        for (thickness, scale, pixels) in [
            (2.04, 1.0, 2.0),
            (2.04, 1.5, 3.0),
            (2.04, 2.0, 4.0),
            (1.0, 1.5, 2.0),
            (0.2, 1.0, 1.0),
            (0.0, 2.0, 1.0),
            (-3.0, 1.0, 1.0),
            (f32::NAN, 1.0, 1.0),
        ] {
            assert_eq!(
                parts(CELL, FillKind::Foot { thickness }, scale),
                [rect(100.0, 217.0 - pixels, 108.0, 217.0)],
                "{thickness} points at a scale of {scale}"
            );
            assert_eq!(
                parts(CELL, FillKind::LeftEdge { thickness }, scale),
                [rect(100.0, 200.0, 100.0 + pixels, 217.0)],
                "{thickness} points at a scale of {scale}"
            );
        }
    }

    #[test]
    fn a_border_is_four_sides_inside_its_cells_that_share_no_pixel() {
        assert_eq!(
            parts(CELL, FillKind::Border { thickness: 1.0 }, 2.0),
            [
                rect(100.0, 200.0, 108.0, 202.0),
                rect(100.0, 215.0, 108.0, 217.0),
                rect(100.0, 202.0, 102.0, 215.0),
                rect(106.0, 202.0, 108.0, 215.0),
            ]
        );
    }

    // A cell of one pixel, as a tiny font's is, and a line asked
    // for thicker than any cell: the line is cut to the cell, and a
    // border that leaves no middle is its top and its foot.
    #[test]
    fn a_line_thicker_than_its_cell_is_cut_to_the_cell() {
        let small = rect(10.0, 20.0, 11.0, 21.0);
        for (cell, thickness) in [(small, 2.0), (CELL, 500.0), (CELL, f32::INFINITY)] {
            for kind in [
                FillKind::Foot { thickness },
                FillKind::LeftEdge { thickness },
                FillKind::Border { thickness },
            ] {
                assert_eq!(parts(cell, kind, 1.0), [cell], "{kind:?}");
            }
        }
        let two = rect(10.0, 20.0, 12.0, 22.0);
        assert_eq!(
            parts(two, FillKind::Border { thickness: 1.0 }, 1.0),
            [rect(10.0, 20.0, 12.0, 21.0), rect(10.0, 21.0, 12.0, 22.0)]
        );
    }
}

use flux_drawlist::{FillKind, LineStyle};
use flux_math::Scale;

use crate::constants::{THROUGH_ABOVE_THE_BASELINE, WAVE_IN_LINES_TALL};
use crate::quad::{Paint, PixelRect};

// What of a grid places a line of its text, in pixels: how far below
// a cell's top its letters' feet are and how large its font is, and
// the grid's left edge and how wide a cell is, by which a line in
// pieces keeps its beat from one fill to the next. No baseline where
// no font shaped a letter, which the cell's measuring has said: a
// line of the text is then put by the cell alone, at its foot or
// across its middle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct TextIn {
    pub(crate) baseline: Option<f32>,
    pub(crate) size: f32,
    pub(crate) left: f32,
    pub(crate) cell_width: f32,
}

// A line's thickness in pixels: what its view asked for in points,
// to the nearest whole pixel and one at least, so no line is part
// of a pixel and none is gone at a small scale. How thick a line is
// meant to be is the view's to say; this only puts it on pixels.
const fn whole_pixels_thick(thickness: f32, scale: Scale) -> f32 {
    scale.pixels(thickness).round().max(1.0)
}

// The pixels a fill of `kind` colors, its cells being `span`, and
// how they take the color: every one of them inside the span,
// however thick the line asked for, and none twice, so a color that
// is part clear is as clear at a border's corners as along its
// sides. A part with no pixel in it is left out.
pub(crate) fn areas(
    span: PixelRect,
    kind: FillKind,
    text: TextIn,
    scale: Scale,
) -> (impl Iterator<Item = PixelRect>, Paint) {
    let one = |part: PixelRect| ([Some(part), None, None, None], Paint::Tinted);
    let (parts, paint) = match kind {
        FillKind::Whole => one(span),
        FillKind::Foot { thickness } => one(PixelRect {
            top: (span.bottom - whole_pixels_thick(thickness, scale)).max(span.top),
            ..span
        }),
        FillKind::LeftEdge { thickness } => one(PixelRect {
            right: (span.left + whole_pixels_thick(thickness, scale)).min(span.right),
            ..span
        }),
        FillKind::Border { thickness } => (
            border(span, whole_pixels_thick(thickness, scale)).map(Some),
            Paint::Tinted,
        ),
        FillKind::UnderText { thickness, style } => {
            let thick = whole_pixels_thick(thickness, scale);
            let ([first, second], paint) = under(span, thick, style, text);
            ([first, second, None, None], paint)
        }
        FillKind::ThroughText { thickness } => {
            let thick = whole_pixels_thick(thickness, scale);
            let middle = text.baseline.map_or_else(
                || span.top.midpoint(span.bottom),
                |baseline| {
                    text.size
                        .mul_add(-THROUGH_ABOVE_THE_BASELINE, span.top + baseline)
                },
            );
            one(line(span, (middle - thick / 2.0).round(), thick))
        }
    };
    let parts = parts.into_iter().flatten();
    (parts.filter(|part| part.has_pixels()), paint)
}

// A line under the text, `thick` pixels of it and its own thickness
// clear of the letters' feet, so a line and an `_` are two things.
// A line in pieces or in a wave is one area from side to side all
// the same, and its paint says what of the area is line.
fn under(
    span: PixelRect,
    thick: f32,
    style: LineStyle,
    text: TextIn,
) -> ([Option<PixelRect>; 2], Paint) {
    let top = text.baseline.map_or(span.bottom - thick, |baseline| {
        span.top + baseline.round() + thick
    });
    let band = line(span, top, thick);
    let cell = text.cell_width.max(1.0);
    // Counted from the grid's left edge and not from the fill's, so
    // two fills side by side on a row are one line.
    let pieces = |beat: f32| Paint::Pieces {
        beat,
        from: (span.left - text.left).rem_euclid(beat),
    };
    match style {
        LineStyle::Solid => ([Some(band), None], Paint::Tinted),
        // Moved up together where the second would leave the cell,
        // and one line where the cell has no room for two.
        LineStyle::Double => {
            let first = line(span, top.min(thick.mul_add(-3.0, span.bottom)), thick);
            let second = line(span, thick.mul_add(2.0, first.top), thick);
            let apart = span.bottom - span.top >= thick * 3.0;
            ([Some(first), apart.then_some(second)], Paint::Tinted)
        }
        // A dot as wide as the line is thick, and as much clear
        // after it.
        LineStyle::Dotted => ([Some(band), None], pieces(thick * 2.0)),
        // A piece over the first half of each cell.
        LineStyle::Dashed => ([Some(band), None], pieces(cell)),
        // A crest and a trough to a cell, so the wave under one cell
        // goes on into the next. Its top is where a whole line's
        // would be, and it is moved up as a whole where its foot
        // would leave the cell.
        LineStyle::Curly => (
            [Some(line(span, top, thick * WAVE_IN_LINES_TALL)), None],
            Paint::Wave {
                period: cell,
                thick,
            },
        ),
    }
}

// A line from side to side, its top `top` and `thick` pixels of it:
// moved up where it would leave its cells at the foot, and cut where
// it is thicker than they are tall.
fn line(span: PixelRect, top: f32, thick: f32) -> PixelRect {
    let top = top.min(span.bottom - thick).max(span.top);
    PixelRect {
        top,
        bottom: (top + thick).min(span.bottom),
        ..span
    }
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

#[cfg(test)]
mod tests {
    use flux_drawlist::{FillKind, LineStyle};
    use flux_math::Scale;

    use super::{TextIn, areas};
    use crate::quad::{Paint, PixelRect};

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

    // Letters 13 pixels tall that stand 13 pixels below the cell's
    // top, as Menlo's do in this cell.
    const TEXT: TextIn = TextIn {
        baseline: Some(13.0),
        size: 13.0,
        left: 60.0,
        cell_width: 8.0,
    };
    const NO_FONT: TextIn = TextIn {
        baseline: None,
        ..TEXT
    };

    const fn under_text(thickness: f32, style: LineStyle) -> FillKind {
        FillKind::UnderText { thickness, style }
    }

    fn parts(span: PixelRect, kind: FillKind, scale: f32) -> Vec<PixelRect> {
        areas(span, kind, TEXT, Scale(scale)).0.collect()
    }

    fn painted(span: PixelRect, kind: FillKind, scale: f32) -> (Vec<PixelRect>, Paint) {
        let (parts, paint) = areas(span, kind, TEXT, Scale(scale));
        (parts.collect(), paint)
    }

    // A pixel clear of the letters' feet, and across the middle of
    // the small letters, a little under a third of the font's size
    // above the feet.
    #[test]
    fn a_line_of_the_text_is_put_by_where_its_letters_stand() {
        let under = under_text(1.0, LineStyle::Solid);
        assert_eq!(parts(CELL, under, 1.0), [rect(100.0, 214.0, 108.0, 215.0)]);
        let through = FillKind::ThroughText { thickness: 1.0 };
        assert_eq!(
            parts(CELL, through, 1.0),
            [rect(100.0, 209.0, 108.0, 210.0)]
        );
        let ten_cells = rect(100.0, 200.0, 180.0, 217.0);
        assert_eq!(
            parts(ten_cells, under, 1.0),
            [rect(100.0, 214.0, 180.0, 215.0)]
        );
    }

    // With no font to say where a letter stands, the cell's foot
    // and its middle.
    #[test]
    fn with_no_baseline_a_line_of_the_text_is_put_by_its_cell() {
        let under = under_text(2.0, LineStyle::Solid);
        let through = FillKind::ThroughText { thickness: 1.0 };
        let by_cell = |kind| areas(CELL, kind, NO_FONT, Scale(1.0)).0.collect::<Vec<_>>();
        assert_eq!(by_cell(under), [rect(100.0, 215.0, 108.0, 217.0)]);
        assert_eq!(by_cell(through), [rect(100.0, 208.0, 108.0, 209.0)]);
    }

    // Letters that stand at the very foot of their cell leave no
    // room under them: the line is the cell's last pixels then, and
    // never under the cell. Nor is any line above it.
    #[test]
    fn a_line_of_the_text_stays_inside_its_cells() {
        let low = TextIn {
            baseline: Some(17.0),
            ..TEXT
        };
        for thickness in [1.0, 2.0, 500.0] {
            let under = under_text(thickness, LineStyle::Solid);
            let got: Vec<_> = areas(CELL, under, low, Scale(1.0)).0.collect();
            let thick = thickness.min(17.0);
            assert_eq!(
                got,
                [rect(100.0, 217.0 - thick, 108.0, 217.0)],
                "{thickness}"
            );
        }
        let high = TextIn {
            baseline: Some(-40.0),
            ..TEXT
        };
        for kind in [
            under_text(1.0, LineStyle::Solid),
            FillKind::ThroughText { thickness: 1.0 },
        ] {
            let got: Vec<_> = areas(CELL, kind, high, Scale(1.0)).0.collect();
            assert_eq!(got, [rect(100.0, 200.0, 108.0, 201.0)], "{kind:?}");
        }
    }

    // The first where the one line is, the second its thickness
    // under that.
    #[test]
    fn a_double_line_is_two_with_a_line_s_thickness_between_them() {
        let double = under_text(1.0, LineStyle::Double);
        assert_eq!(
            parts(CELL, double, 1.0),
            [
                rect(100.0, 214.0, 108.0, 215.0),
                rect(100.0, 216.0, 108.0, 217.0)
            ]
        );
    }

    // At two pixels a line the second would be under the cell: both
    // go up, and keep their thickness and what is between them. In a
    // cell with no room for two there is one.
    #[test]
    fn a_double_line_is_moved_up_to_stay_in_its_cells_and_is_one_line_where_two_do_not_fit() {
        let double = under_text(1.0, LineStyle::Double);
        assert_eq!(
            parts(CELL, double, 2.0),
            [
                rect(100.0, 211.0, 108.0, 213.0),
                rect(100.0, 215.0, 108.0, 217.0)
            ]
        );
        let short = rect(100.0, 200.0, 108.0, 202.0);
        assert_eq!(
            areas(short, double, NO_FONT, Scale(1.0))
                .0
                .collect::<Vec<_>>(),
            [rect(100.0, 200.0, 108.0, 201.0)]
        );
    }

    // One area from side to side, where a whole line would be, and
    // the shader leaves out every other pixel: a beat of two pixels
    // counted from the grid's left edge at 60 and not from the
    // fill's. A fill that begins on an odd pixel begins a pixel into
    // a beat, so two fills side by side are one dotted line.
    #[test]
    fn a_dotted_line_is_one_area_whose_dots_keep_the_grid_s_beat() {
        let dotted = under_text(1.0, LineStyle::Dotted);
        let from = |left: f32| {
            let (parts, paint) = painted(rect(left, 200.0, 108.0, 217.0), dotted, 1.0);
            assert_eq!(parts, [rect(left, 214.0, 108.0, 215.0)]);
            paint
        };
        let beat = 2.0;
        assert_eq!(from(100.0), Paint::Pieces { beat, from: 0.0 });
        assert_eq!(from(101.0), Paint::Pieces { beat, from: 1.0 });
        assert_eq!(from(104.0), Paint::Pieces { beat, from: 0.0 });
        // Left of the grid's edge the count goes on backwards.
        let before = TextIn {
            left: 103.0,
            ..TEXT
        };
        let (_, paint) = areas(CELL, dotted, before, Scale(1.0));
        assert_eq!(paint, Paint::Pieces { beat, from: 1.0 });
    }

    // At a scale of 2 a dot is two pixels and so is the gap.
    #[test]
    fn a_dot_is_as_wide_as_its_line_is_thick() {
        let dotted = under_text(1.0, LineStyle::Dotted);
        assert_eq!(
            painted(CELL, dotted, 2.0),
            (
                vec![rect(100.0, 215.0, 108.0, 217.0)],
                Paint::Pieces {
                    beat: 4.0,
                    from: 0.0
                }
            )
        );
    }

    // A beat of a cell, so a dash and its gap are a cell together
    // wherever the fill begins.
    #[test]
    fn a_dashed_line_is_one_area_with_a_beat_of_a_cell() {
        let dashed = under_text(1.0, LineStyle::Dashed);
        let three_cells = rect(100.0, 200.0, 124.0, 217.0);
        assert_eq!(
            painted(three_cells, dashed, 1.0),
            (
                vec![rect(100.0, 214.0, 124.0, 215.0)],
                Paint::Pieces {
                    beat: 8.0,
                    from: 0.0
                }
            )
        );
    }

    // Three thicknesses tall from where a whole line's top would
    // be, a wave to a cell. At two pixels a line its foot would be
    // under the cell: it goes up as a whole, and in a cell too
    // short for it, it is cut to the cell.
    #[test]
    fn a_wavy_line_is_one_area_three_lines_tall_with_a_wave_to_a_cell() {
        let curly = under_text(1.0, LineStyle::Curly);
        let wave = |thick| Paint::Wave { period: 8.0, thick };
        let three_cells = rect(100.0, 200.0, 124.0, 217.0);
        assert_eq!(
            painted(three_cells, curly, 1.0),
            (vec![rect(100.0, 214.0, 124.0, 217.0)], wave(1.0))
        );
        assert_eq!(
            painted(CELL, curly, 2.0),
            (vec![rect(100.0, 211.0, 108.0, 217.0)], wave(2.0))
        );
        let short = rect(100.0, 200.0, 108.0, 202.0);
        assert_eq!(painted(short, curly, 1.0), (vec![short], wave(1.0)));
    }

    // A grid whose cell's width is no number, none or without end
    // still has a beat of a pixel at least, and a wave as long.
    #[test]
    fn a_beat_and_a_wave_are_a_pixel_long_at_least_whatever_the_grid_says_of_its_cells() {
        for cell_width in [f32::NAN, 0.0, -8.0] {
            let odd = TextIn { cell_width, ..TEXT };
            let dashed = under_text(1.0, LineStyle::Dashed);
            let pieces = Paint::Pieces {
                beat: 1.0,
                from: 0.0,
            };
            assert_eq!(
                areas(CELL, dashed, odd, Scale(1.0)).1,
                pieces,
                "{cell_width}"
            );
            let curly = under_text(1.0, LineStyle::Curly);
            let wave = Paint::Wave {
                period: 1.0,
                thick: 1.0,
            };
            assert_eq!(areas(CELL, curly, odd, Scale(1.0)).1, wave, "{cell_width}");
        }
    }

    // Every fill that is no line of pieces or of a wave is its
    // color from edge to edge.
    #[test]
    fn every_other_fill_is_its_color_all_over() {
        for kind in [
            FillKind::Whole,
            FillKind::Foot { thickness: 1.0 },
            FillKind::LeftEdge { thickness: 1.0 },
            FillKind::Border { thickness: 1.0 },
            FillKind::ThroughText { thickness: 1.0 },
            under_text(1.0, LineStyle::Solid),
            under_text(1.0, LineStyle::Double),
        ] {
            assert_eq!(painted(CELL, kind, 1.0).1, Paint::Tinted, "{kind:?}");
        }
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

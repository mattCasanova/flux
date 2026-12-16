//! Cell dimension measurement — runs once at atlas construction to
//! figure out how wide an "average" glyph is in the user's monospace
//! font. We assume the font has identical advance widths across styles,
//! which is true for every sane monospace font.

use cosmic_text::{Attrs, Buffer, Family, FontSystem, Metrics};

/// Defensive fallback for cell width when font shaping fails — rough average
/// ratio of glyph advance to em-size for common monospace fonts.
const FALLBACK_CELL_WIDTH_RATIO: f32 = 0.6;

/// Defensive fallback for baseline position when font shaping fails — typical
/// baseline sits roughly 80% of the way down the line box for Latin fonts.
const FALLBACK_BASELINE_RATIO: f32 = 0.8;

/// Measure cell dimensions and baseline from the font's metrics, using
/// the Regular style. We assume the monospace font has identical advance
/// widths across styles — true for every sane monospace font.
/// Returns `(cell_width, cell_height, baseline_offset)` and where
/// the lines drawn on text go.
/// `baseline_offset` is the distance from the top of a cell to the glyph baseline,
/// adjusted so the glyph box is vertically centered within the line height.
pub(crate) fn measure_cell(
    font_system: &mut FontSystem,
    font_family: &str,
    metrics: Metrics,
) -> ((f32, f32, f32), TextLines) {
    let mut buffer = Buffer::new(font_system, metrics);
    let attrs = Attrs::new().family(Family::Name(font_family));
    buffer.set_text(
        font_system,
        "M",
        &attrs,
        cosmic_text::Shaping::Advanced,
        None,
    );
    buffer.shape_until_scroll(font_system, false);
    // The font the `M` was drawn in says where its lines go.
    let drawn_in = buffer
        .layout_runs()
        .next()
        .and_then(|run| run.glyphs.first())
        .map(|glyph| (glyph.font_id, glyph.font_weight));

    let fallback_width = metrics.font_size * FALLBACK_CELL_WIDTH_RATIO;
    let (cell_width, baseline_offset) = if let Some(run) = buffer.layout_runs().next() {
        (
            run.glyphs.first().map_or(fallback_width, |glyph| glyph.w),
            // run.line_y is the baseline from line_top (already centered within line_height
            // by cosmic-text's layout algorithm, which accounts for font ascent/descent)
            run.line_y - run.line_top,
        )
    } else {
        (
            fallback_width,
            metrics.line_height * FALLBACK_BASELINE_RATIO,
        )
    };

    let cell_height = metrics.line_height;

    log::info!(
        "Cell metrics: {:.1}x{:.1} baseline={:.1} (font: {}, size: {})",
        cell_width,
        cell_height,
        baseline_offset,
        font_family,
        metrics.font_size
    );

    let lines = lines_of(font_system, drawn_in, metrics.font_size);
    ((cell_width, cell_height, baseline_offset), lines)
}

/// Where the lines on text go at `size` pixels, as the font
/// `drawn_in` (a face and a weight) says. With no font to ask, by
/// the size alone, and the log says so.
fn lines_of(
    font_system: &mut FontSystem,
    drawn_in: Option<(cosmic_text::fontdb::ID, cosmic_text::fontdb::Weight)>,
    size: f32,
) -> TextLines {
    let font = drawn_in.and_then(|(id, weight)| font_system.get_font(id, weight));
    let Some(font) = font else {
        log::error!(
            "no font was found to measure: the lines under and through text are placed by \
             the text's size alone"
        );
        return TextLines::of_font(size, 0.0, 0.0, 0.0);
    };
    let of_font = font.as_swash().metrics(&[]).scale(size);
    TextLines::of_font(
        size,
        -of_font.underline_offset,
        of_font.stroke_size,
        of_font.x_height,
    )
}

/// Where the lines drawn on text go, from the text's baseline: the
/// line under underlined text and the line through struck text.
/// They go by the font and the text's size, not by the cell, so
/// they are in the same place on the letters at any line height.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct TextLines {
    /// From the baseline down to the top of the underline.
    under: f32,
    /// From the baseline up to the middle of the strike: half the
    /// height of the small letters.
    strike: f32,
    /// How thick both lines are, in whole pixels.
    pub(crate) thick: f32,
}

impl TextLines {
    /// The lines of a font at `size` pixels that puts its underline
    /// `under` pixels below the baseline, `stroke` thick, and whose
    /// small letters are `x_height` high. A font that gives none of
    /// one (zero or less) gets the usual share of the size instead:
    /// a tenth below, a sixteenth thick, letters half the size high.
    fn of_font(size: f32, under: f32, stroke: f32, x_height: f32) -> Self {
        let given = |value: f32, share: f32| {
            if value > 0.0 { value } else { size * share }
        };
        Self {
            under: given(under, 0.1),
            strike: given(x_height, 0.5) * 0.5,
            thick: given(stroke, 0.0625).round().max(1.0),
        }
    }

    /// The top of the underline in a cell whose top is `cell_top`
    /// and that is `cell_h` high, the baseline `baseline` below its
    /// top: a whole pixel, and inside the cell however tight it is.
    pub(crate) fn underline_top(&self, cell_top: f32, baseline: f32, cell_h: f32) -> f32 {
        self.inside(baseline + self.under, cell_top, cell_h)
    }

    /// The top of the strike in the same cell.
    pub(crate) fn strike_top(&self, cell_top: f32, baseline: f32, cell_h: f32) -> f32 {
        self.inside(baseline - self.strike - self.thick * 0.5, cell_top, cell_h)
    }

    /// A line whose top is `down` below the cell's top, moved to a
    /// whole pixel and kept inside the cell.
    fn inside(&self, down: f32, cell_top: f32, cell_h: f32) -> f32 {
        let lowest = (cell_h - self.thick).max(0.0);
        (cell_top + down.clamp(0.0, lowest)).round()
    }
}

#[cfg(test)]
mod tests {
    use super::TextLines;

    /// A font's own numbers are used; where it gives none, a share
    /// of the size. The thickness is whole pixels, at least one.
    #[test]
    fn the_lines_are_the_fonts_or_a_share_of_the_size() {
        let menlo = TextLines::of_font(20.0, 1.5, 1.3, 11.0);
        let want = TextLines {
            under: 1.5,
            strike: 5.5,
            thick: 1.0,
        };
        assert_eq!(menlo, want);
        let none = TextLines::of_font(40.0, 0.0, -1.0, 0.0);
        let want = TextLines {
            under: 4.0,
            strike: 10.0,
            thick: 3.0,
        };
        assert_eq!(none, want);
        let small = TextLines::of_font(6.0, 0.0, 0.0, 0.0);
        assert!(
            (small.thick - 1.0).abs() < 1e-6,
            "never thinner than a pixel"
        );
    }

    /// The lines go by the baseline, on whole pixels, and stay
    /// inside a cell too tight to hold them where the font wants.
    #[test]
    fn the_lines_go_by_the_baseline_and_stay_in_the_cell() {
        let lines = TextLines::of_font(20.0, 1.5, 2.0, 11.0);
        let close = |a: f32, b: f32| (a - b).abs() < 1e-6;
        // A roomy cell 80 high at 100, its baseline 50 down.
        assert!(close(lines.underline_top(100.0, 50.0, 80.0), 152.0));
        assert!(close(lines.strike_top(100.0, 50.0, 80.0), 144.0));
        // A cell 10 high whose baseline is below its foot: the
        // underline is its last two rows, the strike not above it.
        assert!(close(lines.underline_top(100.0, 14.0, 10.0), 108.0));
        assert!(close(lines.strike_top(100.0, 3.0, 10.0), 100.0));
        // A cell with no room at all: at its top.
        assert!(close(lines.underline_top(100.0, 5.0, 1.0), 100.0));
    }
}

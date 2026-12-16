//! Color sums the theme is worked out with: blending, contrast, and
//! the shifts that keep text readable and surfaces apart.

use crate::Color;

pub(super) const fn with_alpha(color: Color, alpha: f32) -> Color {
    Color::new(color.r, color.g, color.b, alpha)
}

/// How light a color looks, from 0 (black) to 1 (white). A quick
/// measure on the stored values, good for telling light from dark.
pub(super) fn luminance(color: Color) -> f32 {
    0.2126 * color.r + 0.7152 * color.g + 0.0722 * color.b
}

/// The contrast between two colors as WCAG measures it: 1 for the
/// same color, 21 for black on white. About 3 is the least for large
/// or dim text, 4.5 for body text.
#[must_use]
pub fn contrast(a: Color, b: Color) -> f32 {
    fn linear(channel: f32) -> f32 {
        if channel <= 0.04045 {
            channel / 12.92
        } else {
            ((channel + 0.055) / 1.055).powf(2.4)
        }
    }
    fn light(color: Color) -> f32 {
        0.2126 * linear(color.r) + 0.7152 * linear(color.g) + 0.0722 * linear(color.b)
    }
    let (a, b) = (light(a), light(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// `text`, moved toward black or white (whichever stands out more on
/// `surface`) by the least that gives it `least` contrast there.
/// Unchanged when it has that already.
pub(super) fn readable(text: Color, surface: Color, least: f32) -> Color {
    let black = Color::new(0.0, 0.0, 0.0, 1.0);
    let white = Color::new(1.0, 1.0, 1.0, 1.0);
    let surface = Color::new(surface.r, surface.g, surface.b, 1.0);
    let end = if contrast(black, surface) > contrast(white, surface) {
        black
    } else {
        white
    };
    let mut result = text;
    for step in 0..=20 {
        result = blend(text, end, crate::num::f32_from_i32(step) / 20.0);
        if contrast(result, surface) >= least {
            break;
        }
    }
    Color::new(result.r, result.g, result.b, text.a)
}

/// A recessed surface on `background`: darker than it, by more on
/// a dark theme, where a small step would not be seen. Where darker
/// cannot be told from the background (a black or near-black one),
/// lighter instead: a surface must always stand apart from the
/// window it sits in.
pub(super) fn recessed(background: Color, amount: f32) -> Color {
    let black = Color::new(0.0, 0.0, 0.0, 1.0);
    let white = Color::new(1.0, 1.0, 1.0, 1.0);
    let dark = luminance(background) < 0.5;
    let darker = blend(background, black, if dark { amount } else { amount * 0.3 });
    if contrast(darker, background) >= 1.06 {
        return darker;
    }
    let mut lighter = darker;
    for step in 1..=20 {
        lighter = blend(background, white, crate::num::f32_from_i32(step) * 0.01);
        if contrast(lighter, background) >= 1.06 {
            break;
        }
    }
    lighter
}

/// Opaque source-over blend: `base` with `amount` of `tint` on top.
pub(super) fn blend(base: Color, tint: Color, amount: f32) -> Color {
    Color::new(
        base.r + (tint.r - base.r) * amount,
        base.g + (tint.g - base.g) * amount,
        base.b + (tint.b - base.b) * amount,
        1.0,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[expect(
        clippy::float_cmp,
        reason = "contrast must be the very same number whichever color comes first"
    )]
    fn contrast_is_the_wcag_measure() {
        let black = Color::new(0.0, 0.0, 0.0, 1.0);
        let white = Color::new(1.0, 1.0, 1.0, 1.0);
        assert!((contrast(black, white) - 21.0).abs() < 0.01);
        assert!((contrast(white, white) - 1.0).abs() < 0.001);
        assert_eq!(contrast(black, white), contrast(white, black));
    }

    fn gray(v: f32) -> Color {
        Color::new(v, v, v, 1.0)
    }

    /// The same color, to within what an `f32` sum can be off by.
    fn close(a: Color, b: Color) -> bool {
        [a.r - b.r, a.g - b.g, a.b - b.b, a.a - b.a]
            .iter()
            .all(|off| off.abs() < 1e-6)
    }

    #[test]
    fn luminance_weighs_green_most_and_blue_least() {
        let cases = [
            (Color::new(1.0, 0.0, 0.0, 1.0), 0.2126),
            (Color::new(0.0, 1.0, 0.0, 1.0), 0.7152),
            (Color::new(0.0, 0.0, 1.0, 1.0), 0.0722),
            (gray(0.5), 0.5),
            (gray(1.0), 1.0),
        ];
        for (color, want) in cases {
            let got = luminance(color);
            assert!((got - want).abs() < 1e-6, "{color:?}: {got}, not {want}");
        }
    }

    /// Below 0.04045 a channel's light is the channel over 12.92:
    /// a gray of 0.04 on black is (0.04 / 12.92 + 0.05) / 0.05.
    #[test]
    fn contrast_of_a_near_black_is_on_the_straight_part_of_the_curve() {
        let got = contrast(gray(0.04), gray(0.0));
        assert!((got - 1.061_919_5).abs() < 1e-5, "{got}");
    }

    #[test]
    fn blend_moves_each_channel_its_share_of_the_way_and_is_opaque() {
        let base = Color::new(0.5, 0.25, 0.125, 0.3);
        let tint = Color::new(1.0, 0.75, 0.625, 0.9);
        let cases = [
            (0.0, Color::new(0.5, 0.25, 0.125, 1.0)),
            (0.5, Color::new(0.75, 0.5, 0.375, 1.0)),
            (1.0, Color::new(1.0, 0.75, 0.625, 1.0)),
        ];
        for (amount, want) in cases {
            assert_eq!(blend(base, tint, amount), want, "amount {amount}");
        }
    }

    /// Mid gray on mid gray stands out more toward black. A twentieth
    /// of the way at a time, the twelfth step (a gray of 0.2) is the
    /// first with a contrast of 3; the text keeps its own alpha.
    #[test]
    fn readable_text_moves_the_least_that_gives_the_contrast_asked() {
        let text = Color::new(0.5, 0.5, 0.5, 0.7);
        let moved = readable(text, gray(0.5), 3.0);
        assert!(close(moved, Color::new(0.2, 0.2, 0.2, 0.7)), "{moved:?}");
        assert!(contrast(moved, gray(0.5)) >= 3.0);
        assert!(
            contrast(gray(0.225), gray(0.5)) < 3.0,
            "a step less is short"
        );
        // Text that has the contrast already is left as it is.
        let white = Color::new(1.0, 1.0, 1.0, 0.7);
        assert_eq!(readable(white, gray(0.0), 4.5), white);
        // On a light surface it moves toward black, on a dark one
        // toward white, all the way if it must.
        let cases = [(gray(0.9), gray(0.0)), (gray(0.1), gray(1.0))];
        for (surface, want) in cases {
            assert_eq!(readable(surface, surface, 21.0), want, "{surface:?}");
        }
    }

    /// A dark background is darkened by the whole amount, a light one
    /// (half light or more) by three tenths of it; black, which cannot
    /// be darkened, is lightened a hundredth at a time until it can be
    /// told apart: four steps.
    #[test]
    fn a_recessed_surface_is_darker_or_on_black_a_little_lighter() {
        let cases = [
            (0.25, 0.5, 0.125),
            (0.75, 0.5, 0.6375),
            (0.5, 0.5, 0.425),
            (0.0, 0.28, 0.04),
        ];
        for (background, amount, want) in cases {
            let got = recessed(gray(background), amount);
            assert!(close(got, gray(want)), "{background}: {got:?}");
        }
    }
}

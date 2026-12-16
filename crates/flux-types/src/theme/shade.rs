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
}

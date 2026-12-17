//! Color sums the theme is worked out with: blending, contrast, and
//! the shifts that keep text readable and surfaces apart. And the two
//! the renderer draws with, a tint over a cell and dim text, here so
//! that a check of a theme can ask what is drawn.

use crate::Color;

pub(super) const fn with_alpha(color: Color, alpha: f32) -> Color {
    Color::new(color.r, color.g, color.b, alpha)
}

/// How light a color looks, from 0 (black) to 1 (white). A quick
/// measure on the stored values, good for telling light from dark.
pub(super) fn luminance(color: Color) -> f32 {
    0.2126 * color.r + 0.7152 * color.g + 0.0722 * color.b
}

/// Whether a theme on `background` is a light one.
///
/// Light is a background that looks at least half as light as white.
/// This is the one place light is told from dark, for the surfaces
/// worked out here and for whatever else a theme decides by it.
#[must_use]
pub fn is_light(background: Color) -> bool {
    luminance(background) >= 0.5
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
    let darker = blend(
        background,
        black,
        if is_light(background) {
            amount * 0.3
        } else {
            amount
        },
    );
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

/// How much of its own color dim text (SGR 2) keeps; the rest is the
/// background behind it. 0.66 is the strength Alacritty dims by. It
/// multiplies the color toward black; here the text goes toward its
/// background, as in iTerm2, so dim text is fainter on a light theme
/// too, and looks as it does in Alacritty on a dark one.
const DIM_STRENGTH: f32 = 0.66;

/// `tint` laid over `surface` at `alpha`, opaque: the sum the renderer
/// draws a cell's colors with. It is [`blend`]'s sum written the other
/// way round, and kept apart on purpose: the renderer's pictures are
/// held to this one, and the colors a theme is worked out to are held
/// to `blend`. Made one, two worked-out colors moved a step of 255
/// (a failed block header, failed sticky-header text).
fn over(surface: Color, tint: Color, alpha: f32) -> Color {
    Color::new(
        tint.r * alpha + surface.r * (1.0 - alpha),
        tint.g * alpha + surface.g * (1.0 - alpha),
        tint.b * alpha + surface.b * (1.0 - alpha),
        1.0,
    )
}

/// A see-through color (a selection, a search match) as it is drawn
/// over `surface`: laid on it at the tint's own alpha. Opaque.
#[must_use]
pub fn tinted(surface: Color, tint: Color) -> Color {
    over(surface, tint, tint.a)
}

/// Dim text as it is drawn over `behind`: its own color weakened
/// toward what is behind it. It keeps its own alpha.
#[must_use]
pub fn dimmed(text: Color, behind: Color) -> Color {
    let mixed = over(behind, text, DIM_STRENGTH);
    Color::new(mixed.r, mixed.g, mixed.b, text.a)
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
    /// Half as light as white is light: the cut the stock colors and
    /// the recessed surfaces share.
    #[test]
    fn a_background_half_as_light_as_white_or_more_is_light() {
        assert!(is_light(gray(0.5)));
        assert!(is_light(gray(1.0)));
        assert!(!is_light(gray(0.499)));
        assert!(!is_light(gray(0.0)));
        // Green weighs most: pure green is light, pure red and blue
        // are not.
        assert!(is_light(Color::new(0.0, 1.0, 0.0, 1.0)));
        assert!(!is_light(Color::new(1.0, 0.0, 1.0, 1.0)));
    }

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

    /// A tint is laid over its surface at its own alpha, and what is
    /// drawn is opaque: a quarter of the tint, three quarters of the
    /// surface. At alpha 0 the surface is drawn, at 1 the tint.
    #[test]
    fn a_tint_is_laid_over_its_surface_at_its_own_alpha() {
        let surface = Color::new(0.5, 0.25, 0.75, 1.0);
        let tint = |alpha| Color::new(1.0, 0.5, 0.25, alpha);
        let cases = [
            (0.25, Color::new(0.625, 0.3125, 0.625, 1.0)),
            (0.0, surface),
            (1.0, tint(1.0)),
        ];
        for (alpha, want) in cases {
            let got = tinted(surface, tint(alpha));
            assert!(close(got, want), "alpha {alpha}: {got:?}");
        }
        let see_through = Color::new(0.5, 0.25, 0.75, 0.5);
        assert!(close(tinted(see_through, tint(0.0)), surface), "opaque");
    }

    /// Dim text keeps 0.66 of its color and takes the rest from what
    /// is behind it: the two ends of a channel go 0.66 and 0.34 of the
    /// way. Its alpha is its own, not the background's.
    #[test]
    fn dim_text_keeps_two_thirds_of_its_color_and_its_own_alpha() {
        let text = Color::new(1.0, 0.0, 0.5, 0.8);
        let behind = Color::new(0.0, 1.0, 0.5, 1.0);
        let got = dimmed(text, behind);
        assert!(close(got, Color::new(0.66, 0.34, 0.5, 0.8)), "{got:?}");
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

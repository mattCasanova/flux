use flux_math::num::f32_from_i32;
use flux_types::Color;

use crate::constants::{
    FLARE, GAMMA, GAMMA_OFFSET, LIGHT_DEPTH, LIGHT_LUMA, LIGHTEN_STEP, LINEAR_BELOW, LINEAR_SLOPE,
    LUMA_BLUE, LUMA_GREEN, LUMA_RED, SEEN_APART, STEPS,
};

pub(crate) const fn with_alpha(color: Color, alpha: f32) -> Color {
    Color::new(color.r, color.g, color.b, alpha)
}

// `share` of `tint` mixed into `base`, opaque.
pub(crate) fn blend(base: Color, tint: Color, share: f32) -> Color {
    let mix = |from: f32, to: f32| (to - from).mul_add(share, from);
    Color::new(
        mix(base.r, tint.r),
        mix(base.g, tint.g),
        mix(base.b, tint.b),
        1.0,
    )
}

pub(crate) fn is_light(background: Color) -> bool {
    LUMA_BLUE.mul_add(
        background.b,
        LUMA_RED.mul_add(background.r, LUMA_GREEN * background.g),
    ) >= LIGHT_LUMA
}

// WCAG's contrast ratio: 1 for one color against itself, 21 for black
// against white.
pub(crate) fn contrast(first: Color, second: Color) -> f32 {
    let (first, second) = (light(first), light(second));
    (first.max(second) + FLARE) / (first.min(second) + FLARE)
}

fn light(color: Color) -> f32 {
    LUMA_BLUE.mul_add(
        linear(color.b),
        LUMA_RED.mul_add(linear(color.r), LUMA_GREEN * linear(color.g)),
    )
}

fn linear(channel: f32) -> f32 {
    if channel <= LINEAR_BELOW {
        channel / LINEAR_SLOPE
    } else {
        ((channel + GAMMA_OFFSET) / (1.0 + GAMMA_OFFSET)).powf(GAMMA)
    }
}

// `text`, moved toward black or white, whichever stands out more on
// `surface`, until it reaches `least` contrast there; its own alpha
// kept. As far as white or black when nothing less will do.
pub(crate) fn readable(text: Color, surface: Color, least: f32) -> Color {
    let surface = with_alpha(surface, 1.0);
    let end = if contrast(Color::BLACK, surface) > contrast(Color::WHITE, surface) {
        Color::BLACK
    } else {
        Color::WHITE
    };
    let read = (0_i32..=STEPS)
        .map(|step| blend(text, end, fraction(step)))
        .find(|moved| contrast(*moved, surface) >= least)
        .unwrap_or(end);
    with_alpha(read, text.a)
}

// A surface a shade off the background: darker, or on a background
// too dark to darken, lighter, by as little as can be seen.
pub(crate) fn recessed(background: Color, depth: f32) -> Color {
    let depth = if is_light(background) {
        depth * LIGHT_DEPTH
    } else {
        depth
    };
    let darker = blend(background, Color::BLACK, depth);
    if contrast(darker, background) >= SEEN_APART {
        return darker;
    }
    (1..=STEPS)
        .map(|step| blend(background, Color::WHITE, lightened(step)))
        .find(|lighter| contrast(*lighter, background) >= SEEN_APART)
        .unwrap_or_else(|| blend(background, Color::WHITE, lightened(STEPS)))
}

fn fraction(step: i32) -> f32 {
    f32_from_i32(step) / f32_from_i32(STEPS)
}

fn lightened(step: i32) -> f32 {
    f32_from_i32(step) * LIGHTEN_STEP
}

#[cfg(test)]
mod tests {
    use flux_types::Color;

    use super::{blend, contrast, is_light, readable, recessed};

    fn gray(value: f32) -> Color {
        Color::new(value, value, value, 1.0)
    }

    #[test]
    fn black_on_white_is_21_and_a_color_on_itself_is_1() {
        assert!((contrast(Color::BLACK, Color::WHITE) - 21.0).abs() < 0.01);
        assert!((contrast(gray(0.4), gray(0.4)) - 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn a_share_of_a_tint_moves_the_base_that_far_toward_it() {
        assert_eq!(blend(Color::BLACK, Color::WHITE, 0.25), gray(0.25));
        assert_eq!(blend(gray(0.5), Color::BLACK, 0.0), gray(0.5));
    }

    #[test]
    fn light_and_dark_are_split_at_half_luminance() {
        assert!(is_light(gray(0.9)));
        assert!(!is_light(gray(0.1)));
    }

    #[test]
    fn text_too_faint_is_moved_until_it_can_be_read() {
        let surface = gray(0.1);
        let faint = gray(0.15);
        let read = readable(faint, surface, 4.5);
        assert!(contrast(read, surface) >= 4.5, "{read:?}");
        assert_eq!(readable(Color::WHITE, surface, 4.5), Color::WHITE);
    }

    #[test]
    fn a_surface_on_black_is_lighter_since_nothing_is_darker() {
        let surface = recessed(Color::BLACK, 0.28);
        assert!(surface.r > 0.0);
        assert!(contrast(surface, Color::BLACK) >= 1.06);
    }
}

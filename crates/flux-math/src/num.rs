const _: () = assert!(usize::BITS >= u32::BITS);

#[expect(
    clippy::as_conversions,
    reason = "the assert above fails the build where a usize cannot hold every u32"
)]
#[must_use]
pub const fn usize_from_u32(value: u32) -> usize {
    value as usize
}

#[expect(
    clippy::as_conversions,
    clippy::cast_possible_truncation,
    reason = "Flux's math is f32; there is no named f64 to f32 conversion, and a window's values fit an f32 to well past a thousandth"
)]
#[must_use]
pub const fn f32_from_f64(value: f64) -> f32 {
    value as f32
}

#[expect(
    clippy::as_conversions,
    clippy::cast_precision_loss,
    reason = "Flux's sizes and places are far below 2^24, where an f32 stops counting whole numbers"
)]
#[must_use]
pub const fn f32_from_i32(value: i32) -> f32 {
    value as f32
}

#[expect(
    clippy::as_conversions,
    clippy::cast_precision_loss,
    reason = "Flux's sizes are far below 2^24, where an f32 stops counting whole numbers"
)]
#[must_use]
pub const fn f32_from_u32(value: u32) -> f32 {
    value as f32
}

#[expect(
    clippy::as_conversions,
    reason = "f32::from is not const; every u8 fits an f32 exactly"
)]
#[must_use]
pub const fn f32_from_u8(value: u8) -> f32 {
    value as f32
}

// Rounded to the nearest; held to 0 to 255, and not a number is 0.
#[expect(
    clippy::as_conversions,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "f32 to u8 has no named conversion; `as` saturates"
)]
#[must_use]
pub const fn nearest_u8(value: f32) -> u8 {
    value.round() as u8
}

// Rounded to the nearest whole pixel; below zero, or not a number, is
// none.
#[expect(
    clippy::as_conversions,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "f32 to u32 has no named conversion; `as` saturates, so a negative or NaN side is 0"
)]
#[must_use]
pub const fn whole_pixels(value: f32) -> u32 {
    value.round() as u32
}

// The whole number a value is, if it is one: with no fraction, and
// small enough that every whole number near it is an f32 too (2 to
// the 24th), so the one given back is the one meant.
#[expect(
    clippy::as_conversions,
    clippy::cast_possible_truncation,
    reason = "f32 to i64 has no named conversion; `as` saturates, and the value kept is whole and far inside an i64"
)]
#[must_use]
pub fn whole_i64(value: f32) -> Option<i64> {
    (value.fract() == 0.0 && value.abs() <= MOST_EXACT_WHOLE).then_some(value as i64)
}

const MOST_EXACT_WHOLE: f32 = 16_777_216.0;

#[cfg(test)]
mod tests {
    use super::{
        f32_from_f64, f32_from_i32, f32_from_u8, f32_from_u32, nearest_u8, usize_from_u32,
        whole_i64, whole_pixels,
    };

    #[test]
    fn a_value_with_no_fraction_is_its_whole_number() {
        assert_eq!(whole_i64(269.0), Some(269));
        assert_eq!(whole_i64(-3.0), Some(-3));
        assert_eq!(whole_i64(0.0), Some(0));
        assert_eq!(whole_i64(16_777_216.0), Some(16_777_216));
    }

    #[test]
    fn a_fraction_a_value_too_big_and_not_a_number_are_no_whole_number() {
        assert_eq!(whole_i64(269.5), None);
        assert_eq!(whole_i64(1.0e30), None);
        assert_eq!(whole_i64(f32::INFINITY), None);
        assert_eq!(whole_i64(f32::NAN), None);
    }

    #[test]
    fn every_u32_fits_a_usize() {
        assert_eq!(usize_from_u32(u32::MAX), 4_294_967_295);
    }

    #[test]
    fn an_f64_keeps_a_value_an_f32_holds_and_rounds_one_it_does_not() {
        assert_eq!(f32_from_f64(0.25), 0.25);
        assert_eq!(f32_from_f64(-1.5), -1.5);
        assert_eq!(f32_from_f64(0.1), 0.1_f32);
    }

    #[test]
    fn whole_numbers_up_to_2_to_the_24_stay_exact() {
        assert_eq!(f32_from_i32(-2048), -2048.0);
        assert_eq!(f32_from_u32(16_777_216), 16_777_216.0);
    }

    #[test]
    fn every_byte_is_an_exact_f32() {
        assert_eq!(f32_from_u8(0), 0.0);
        assert_eq!(f32_from_u8(255), 255.0);
    }

    #[test]
    fn a_byte_is_the_nearest_and_held_to_0_to_255() {
        assert_eq!(nearest_u8(127.5), 128);
        assert_eq!(nearest_u8(300.0), 255);
        assert_eq!(nearest_u8(-4.0), 0);
        assert_eq!(nearest_u8(f32::NAN), 0);
    }

    #[test]
    fn a_side_rounds_to_the_nearest_whole_pixel() {
        assert_eq!(whole_pixels(16.4), 16);
        assert_eq!(whole_pixels(16.5), 17);
        assert_eq!(whole_pixels(31.999), 32);
    }

    #[test]
    fn a_side_below_zero_or_not_a_number_is_no_pixels() {
        assert_eq!(whole_pixels(-3.0), 0);
        assert_eq!(whole_pixels(f32::NAN), 0);
    }

    #[test]
    fn a_side_too_big_for_a_u32_is_the_biggest_one() {
        assert_eq!(whole_pixels(f32::INFINITY), u32::MAX);
    }
}

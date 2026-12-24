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

// How many whole ones are in a value, rounded down: below zero, or not
// a number, is none, and past the most a u16 holds is that most.
#[expect(
    clippy::as_conversions,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "f32 to u16 has no named conversion; `as` saturates, so a negative or NaN count is 0"
)]
#[must_use]
pub const fn floor_u16(value: f32) -> u16 {
    value.floor() as u16
}

// Rounded down to a whole number: not a number is none, and past
// what an isize holds is the most it holds.
#[expect(
    clippy::as_conversions,
    clippy::cast_possible_truncation,
    reason = "f32 to isize has no named conversion; `as` saturates, so NaN is 0"
)]
#[must_use]
pub const fn floor_isize(value: f32) -> isize {
    value.floor() as isize
}

#[expect(
    clippy::as_conversions,
    reason = "f64::from is not const; every f32 is an f64"
)]
#[must_use]
pub const fn f64_from_f32(value: f32) -> f64 {
    value as f64
}

#[expect(
    clippy::as_conversions,
    clippy::cast_precision_loss,
    reason = "a count of rows is far below 2^53, where an f64 stops counting whole numbers"
)]
#[must_use]
pub const fn f64_from_usize(value: usize) -> f64 {
    value as f64
}

// Rounded down: below zero, or not a number, is none.
#[expect(
    clippy::as_conversions,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "f64 to usize has no named conversion; `as` saturates, so a negative or NaN count is 0"
)]
#[must_use]
pub const fn floor_usize(value: f64) -> usize {
    value.floor() as usize
}

// Rounded up: below zero, or not a number, is none.
#[expect(
    clippy::as_conversions,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "f64 to usize has no named conversion; `as` saturates, so a negative or NaN count is 0"
)]
#[must_use]
pub const fn ceil_usize(value: f64) -> usize {
    value.ceil() as usize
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

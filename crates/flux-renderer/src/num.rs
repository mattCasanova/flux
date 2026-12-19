const _: () = assert!(usize::BITS >= u32::BITS);

#[expect(
    clippy::as_conversions,
    reason = "the assert above fails the build where a usize cannot hold every u32"
)]
pub(crate) const fn usize_from_u32(value: u32) -> usize {
    value as usize
}

#[expect(
    clippy::as_conversions,
    clippy::cast_possible_truncation,
    reason = "the GPU takes f32; there is no named f64 to f32 conversion"
)]
pub(crate) const fn narrow(value: f64) -> f32 {
    value as f32
}

#[expect(
    clippy::as_conversions,
    clippy::cast_precision_loss,
    reason = "glyph sizes and places are far below 2^24, where an f32 stops counting whole pixels"
)]
pub(crate) const fn f32_from_i32(value: i32) -> f32 {
    value as f32
}

#[expect(
    clippy::as_conversions,
    clippy::cast_precision_loss,
    reason = "glyph sizes are far below 2^24, where an f32 stops counting whole pixels"
)]
pub(crate) const fn f32_from_u32(value: u32) -> f32 {
    value as f32
}

// Rounded to the nearest whole pixel; below zero, or not a number, is
// none.
#[expect(
    clippy::as_conversions,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "f32 to u32 has no named conversion; `as` saturates, so a negative or NaN side is 0"
)]
pub(crate) const fn whole_pixels(value: f32) -> u32 {
    value.round() as u32
}

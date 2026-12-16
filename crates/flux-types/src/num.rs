//! Conversions between number types, each by name.
//!
//! A bare `as` between number types can lose something without
//! saying so: a fraction, a sign, the top bits, or the last digits
//! of a large count. Clippy refuses every such `as` in Flux outside
//! this file. A conversion that can lose something is one of the
//! functions here, and its name and its doc say what happens when
//! the value does not fit. So is one that loses nothing on the
//! machines Flux builds for but has no `From` (a `u32` to a
//! `usize`): its doc says so.
//!
//! Two rules cover all of them:
//!
//! - **To a whole number, from a fraction:** the fraction is dropped
//!   (toward zero), a value below the type's least is its least, a
//!   value above its most is its most, and not-a-number is 0. Round
//!   first (`.round()`, `.floor()`, `.ceil()`) to say which way.
//! - **Between whole-number types:** a value that does not fit
//!   becomes the nearest the type holds (its least or its most). It
//!   never wraps round. That it did not fit is a bug somewhere, so
//!   it is also written to the log as an error: a wrong number is
//!   never passed on in silence.
//!
//! A conversion that loses nothing is `From` (`f64::from(x)`,
//! `usize::from(n)`) and needs none of these.

// The one place these casts are written. Each function's doc is the
// reason its cast is sound.
#![expect(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::as_conversions,
    reason = "this module is where lossy number casts are given names"
)]

/// `n` as a `T`, or `limit` (and an error in the log) if it does not
/// fit.
fn fit<S, T>(n: S, limit: T) -> T
where
    S: Copy + std::fmt::Display,
    T: TryFrom<S>,
{
    T::try_from(n).unwrap_or_else(|_| {
        log::error!(
            "the number {n} does not fit a {}; its limit is used instead",
            std::any::type_name::<T>()
        );
        limit
    })
}

/// A count as a length: `n` rows are `f32_from_usize(n) * row_height`
/// pixels. Exact up to 16,777,216; above that the nearest value an
/// `f32` holds (no window has that many cells or pixels).
#[must_use]
pub const fn f32_from_usize(n: usize) -> f32 {
    n as f32
}

/// A `u32` (a pixel size, a color byte widened) as an `f32`. Exact
/// up to 16,777,216; above that the nearest value an `f32` holds.
#[must_use]
pub const fn f32_from_u32(n: u32) -> f32 {
    n as f32
}

/// An `i32` (an offset in pixels or cells, either way from zero) as
/// an `f32`. Exact between -16,777,216 and 16,777,216.
#[must_use]
pub const fn f32_from_i32(n: i32) -> f32 {
    n as f32
}

/// An `f64` (a pointer position from the window system, a number
/// from a config file) as the `f32` Flux draws with: the nearest
/// value an `f32` holds, infinity if it is beyond them all.
#[must_use]
pub const fn f32_from_f64(x: f64) -> f32 {
    x as f32
}

/// A `u64` (a file's size in bytes) as an `f64`. Exact up to 2^53;
/// above that the nearest value an `f64` holds.
#[must_use]
pub const fn f64_from_u64(n: u64) -> f64 {
    n as f64
}

/// A `u128` (a time in nanoseconds) as an `f32`: the nearest value
/// an `f32` holds, exact only up to 16,777,216. For a ratio of two
/// such numbers, where the last digits do not matter.
#[must_use]
pub const fn f32_from_u128(n: u128) -> f32 {
    n as f32
}

/// A count as an `f64`. Exact up to 2^53.
#[must_use]
pub const fn f64_from_usize(n: usize) -> f64 {
    n as f64
}

/// The whole part of `x` as a count: the fraction is dropped, a
/// negative value or not-a-number is 0, a value too large is the
/// most a `usize` holds.
#[must_use]
pub const fn usize_from_f32(x: f32) -> usize {
    x as usize
}

/// [`usize_from_f32`] for an `f64`.
#[must_use]
pub const fn usize_from_f64(x: f64) -> usize {
    x as usize
}

/// The whole part of `x` as a `u32` (a pixel position or size): the
/// fraction is dropped, a negative value or not-a-number is 0, a
/// value too large is `u32::MAX`.
#[must_use]
pub const fn u32_from_f32(x: f32) -> u32 {
    x as u32
}

/// The whole part of `x` as an `i32`: the fraction is dropped
/// (toward zero), not-a-number is 0, a value beyond an `i32` either
/// way is its least or its most.
#[must_use]
pub const fn i32_from_f32(x: f32) -> i32 {
    x as i32
}

/// [`i32_from_f32`] for an `f64`.
#[must_use]
pub const fn i32_from_f64(x: f64) -> i32 {
    x as i32
}

/// The whole part of `x` as an `i64`: the fraction is dropped
/// (toward zero), not-a-number is 0, a value beyond an `i64` either
/// way is its least or its most.
#[must_use]
pub const fn i64_from_f64(x: f64) -> i64 {
    x as i64
}

/// The whole part of `x` as a byte (a color channel already scaled
/// to 0–255): the fraction is dropped, below 0 or not-a-number is
/// 0, above 255 is 255.
#[must_use]
pub const fn u8_from_f32(x: f32) -> u8 {
    x as u8
}

/// A count as an `i64` (a row counted from the first line ever
/// printed, which may be compared with rows before it): the most an
/// `i64` holds if it is larger.
#[must_use]
pub fn i64_from_usize(n: usize) -> i64 {
    fit(n, i64::MAX)
}

/// A count as an `i32` (alacritty's line numbers are `i32`): the
/// most an `i32` holds if it is larger.
#[must_use]
pub fn i32_from_usize(n: usize) -> i32 {
    fit(n, i32::MAX)
}

/// A count as a `u32`: `u32::MAX` if it is larger.
#[must_use]
pub fn u32_from_usize(n: usize) -> u32 {
    fit(n, u32::MAX)
}

/// A count as a `u16` (a terminal's size in cells, as the system
/// takes it): 65,535 if it is larger.
#[must_use]
pub fn u16_from_usize(n: usize) -> u16 {
    fit(n, u16::MAX)
}

/// A count as a byte: 255 if it is larger.
#[must_use]
pub fn u8_from_usize(n: usize) -> u8 {
    fit(n, u8::MAX)
}

/// A `u64` as a count: the most a `usize` holds if it is larger
/// (it never is where a `usize` is 64 bits).
#[must_use]
pub fn usize_from_u64(n: u64) -> usize {
    fit(n, usize::MAX)
}

/// A `u32` as a count. Nothing is lost on any target Flux builds
/// for (a `usize` there is 32 bits or more); were one smaller, the
/// most a `usize` holds.
#[must_use]
pub fn usize_from_u32(n: u32) -> usize {
    fit(n, usize::MAX)
}

/// A count as a `u64`. Nothing is lost on any target Flux builds
/// for (a `usize` there is 64 bits or fewer); were one larger,
/// `u64::MAX`.
#[must_use]
pub fn u64_from_usize(n: usize) -> u64 {
    fit(n, u64::MAX)
}

/// A `u64` as an `i64`: `i64::MAX` if it is larger.
#[must_use]
pub fn i64_from_u64(n: u64) -> i64 {
    fit(n, i64::MAX)
}

/// An `i64` as a `u64`: 0 if it is negative.
#[must_use]
pub fn u64_from_i64(n: i64) -> u64 {
    fit(n, 0)
}

/// A `u64` as a `u32`: `u32::MAX` if it is larger.
#[must_use]
pub fn u32_from_u64(n: u64) -> u32 {
    fit(n, u32::MAX)
}

/// An `i64` as a count: 0 if it is negative, the most a `usize`
/// holds if it is larger.
#[must_use]
pub fn usize_from_i64(n: i64) -> usize {
    if n < 0 { fit(n, 0) } else { fit(n, usize::MAX) }
}

/// An `i32` as a count: 0 if it is negative.
#[must_use]
pub fn usize_from_i32(n: i32) -> usize {
    if n < 0 { fit(n, 0) } else { fit(n, usize::MAX) }
}

/// An `i64` as an `i32`: the least or the most an `i32` holds if it
/// is beyond them.
#[must_use]
pub fn i32_from_i64(n: i64) -> i32 {
    if n < 0 {
        fit(n, i32::MIN)
    } else {
        fit(n, i32::MAX)
    }
}

/// A `u32` as an `i32`: `i32::MAX` if it is larger.
#[must_use]
pub fn i32_from_u32(n: u32) -> i32 {
    fit(n, i32::MAX)
}

/// An `i32` as a `u32`: 0 if it is negative.
#[must_use]
pub fn u32_from_i32(n: i32) -> u32 {
    fit(n, 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Check a table of conversions. Each case is what the call
    /// gave, what it should give, and the call as written.
    fn check<T: PartialEq + std::fmt::Debug, const N: usize>(cases: [(T, T, &str); N]) {
        for (got, want, call) in cases {
            assert_eq!(got, want, "{call}");
        }
    }

    #[test]
    fn a_fraction_is_dropped_and_what_does_not_fit_is_the_nearest() {
        check([
            (usize_from_f32(3.99), 3, "usize_from_f32(3.99)"),
            (usize_from_f32(-0.5), 0, "usize_from_f32(-0.5)"),
            (usize_from_f32(-7.0), 0, "usize_from_f32(-7.0)"),
            (usize_from_f32(f32::NAN), 0, "usize_from_f32(NAN)"),
            (
                usize_from_f32(f32::INFINITY),
                usize::MAX,
                "usize_from_f32(INFINITY)",
            ),
            (usize_from_f64(2.5), 2, "usize_from_f64(2.5)"),
            (usize_from_f64(-1.0), 0, "usize_from_f64(-1.0)"),
        ]);
        check([
            (u32_from_f32(1e12), u32::MAX, "u32_from_f32(1e12)"),
            (u32_from_f32(-3.0), 0, "u32_from_f32(-3.0)"),
            (u32_from_f32(f32::NAN), 0, "u32_from_f32(NAN)"),
        ]);
        check([
            (i32_from_f32(-3.9), -3, "i32_from_f32(-3.9)"),
            (i32_from_f32(1e12), i32::MAX, "i32_from_f32(1e12)"),
            (i32_from_f32(-1e12), i32::MIN, "i32_from_f32(-1e12)"),
            (i32_from_f64(-2.9), -2, "i32_from_f64(-2.9)"),
            (i32_from_f64(f64::NAN), 0, "i32_from_f64(NAN)"),
        ]);
        check([
            (u8_from_f32(255.9), 255, "u8_from_f32(255.9)"),
            (u8_from_f32(300.0), 255, "u8_from_f32(300.0)"),
            (u8_from_f32(-1.0), 0, "u8_from_f32(-1.0)"),
        ]);
        check([
            (i64_from_f64(1e300), i64::MAX, "i64_from_f64(1e300)"),
            (i64_from_f64(42.0), 42, "i64_from_f64(42.0)"),
        ]);
    }

    #[test]
    fn a_whole_number_that_does_not_fit_never_wraps() {
        check([
            (i64_from_usize(7), 7, "i64_from_usize(7)"),
            (i64_from_usize(usize::MAX), i64::MAX, "i64_from_usize(MAX)"),
            (i64_from_u64(u64::MAX), i64::MAX, "i64_from_u64(MAX)"),
        ]);
        check([
            (i32_from_usize(usize::MAX), i32::MAX, "i32_from_usize(MAX)"),
            (i32_from_i64(i64::MAX), i32::MAX, "i32_from_i64(MAX)"),
            (i32_from_i64(i64::MIN), i32::MIN, "i32_from_i64(MIN)"),
            (i32_from_i64(-9), -9, "i32_from_i64(-9)"),
            (i32_from_u32(u32::MAX), i32::MAX, "i32_from_u32(MAX)"),
        ]);
        check([
            (u32_from_usize(usize::MAX), u32::MAX, "u32_from_usize(MAX)"),
            (u32_from_i32(-1), 0, "u32_from_i32(-1)"),
            (u32_from_i32(9), 9, "u32_from_i32(9)"),
            (u32_from_u64(u64::MAX), u32::MAX, "u32_from_u64(MAX)"),
        ]);
        check([
            (u16_from_usize(70_000), u16::MAX, "u16_from_usize(70_000)"),
            (u16_from_usize(80), 80, "u16_from_usize(80)"),
        ]);
        check([(u8_from_usize(256), 255, "u8_from_usize(256)")]);
        check([
            (usize_from_i64(-1), 0, "usize_from_i64(-1)"),
            (usize_from_i64(42), 42, "usize_from_i64(42)"),
            (usize_from_i32(-5), 0, "usize_from_i32(-5)"),
            (usize_from_i32(5), 5, "usize_from_i32(5)"),
            (usize_from_u64(12), 12, "usize_from_u64(12)"),
            (
                usize_from_u32(u32::MAX),
                4_294_967_295,
                "usize_from_u32(MAX)",
            ),
            (usize_from_u32(7), 7, "usize_from_u32(7)"),
        ]);
        check([
            (
                u64_from_usize(usize::MAX),
                18_446_744_073_709_551_615,
                "u64_from_usize(MAX)",
            ),
            (u64_from_usize(7), 7, "u64_from_usize(7)"),
            (u64_from_i64(-4), 0, "u64_from_i64(-4)"),
            (u64_from_i64(4), 4, "u64_from_i64(4)"),
        ]);
    }

    #[test]
    #[expect(
        clippy::float_cmp,
        reason = "the test is that these conversions are exact, not close"
    )]
    fn a_count_as_a_length_is_exact_for_any_screen() {
        assert_eq!(f32_from_usize(0), 0.0);
        assert_eq!(f32_from_usize(16_777_216), 16_777_216.0);
        assert_eq!(f32_from_u32(4_096), 4_096.0);
        assert_eq!(f32_from_i32(-300), -300.0);
        assert_eq!(f32_from_f64(0.5), 0.5);
        assert_eq!(f32_from_f64(1e300), f32::INFINITY);
        assert_eq!(f64_from_usize(1 << 40), 1_099_511_627_776.0);
        assert_eq!(f64_from_u64(4_210), 4_210.0);
        assert_eq!(f32_from_u128(1_500_000) / f32_from_u128(3_000_000), 0.5);
    }
}

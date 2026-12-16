//! Tests of themes, with how two colors are compared.

use flux_types::UiColors;

use super::*;

mod built_in;
mod drawn;
mod parse;
mod user;

/// Two colors, a channel at a time, as the eye sees them: within
/// one step of 255.
fn same(a: Color, b: Color) -> bool {
    let near = |x: f32, y: f32| (x - y).abs() <= 1.0 / 255.0 + f32::EPSILON;
    near(a.r, b.r) && near(a.g, b.g) && near(a.b, b.b) && near(a.a, b.a)
}

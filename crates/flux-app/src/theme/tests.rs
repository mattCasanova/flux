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

/// One step of 255 in any channel, alpha too, is the same color; two
/// steps are not.
#[test]
fn colors_one_step_apart_are_the_same_and_two_are_not() {
    let base = Color::from_hex("#808080").unwrap();
    for (other, want) in [
        ("#818080", true),
        ("#7f8080", true),
        ("#808180", true),
        ("#808081", true),
        ("#808080fe", true),
        ("#828080", false),
        ("#7e8080", false),
        ("#808280", false),
        ("#80807e", false),
        ("#808080fd", false),
    ] {
        assert_eq!(same(base, Color::from_hex(other).unwrap()), want, "{other}");
    }
}

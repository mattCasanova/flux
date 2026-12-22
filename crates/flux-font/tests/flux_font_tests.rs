// Clippy counts only what is under `#[cfg(test)]` as test code:
// without it, it refuses these tests and the panics they use.
#![cfg(test)]

use flux_font::{Face, Font, Weight};

#[test]
fn a_line_is_three_tenths_taller_than_its_font() {
    let font = Font {
        face: Face::Ui,
        size: 13.0,
        weight: Weight::Regular,
    };
    assert!((font.line_height() - 16.9).abs() < 1e-4);
}

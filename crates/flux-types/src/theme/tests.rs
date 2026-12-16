//! Tests of the theme's own sums: the sixteen colors by number, the
//! block tints, and what is worked out again when a base color
//! changes.

use super::{ResolvedTheme, UiColors};
use crate::Color;

fn gray(v: f32) -> Color {
    Color::new(v, v, v, 1.0)
}

/// Sixteen colors, each its own: color `n` has a red of n/16.
fn palette() -> [Color; 16] {
    let mut ansi = [gray(0.0); 16];
    for (n, color) in (0_u8..).zip(ansi.iter_mut()) {
        color.r = f32::from(n) / 16.0;
    }
    ansi
}

#[test]
fn a_color_number_past_fifteen_wraps_round_the_sixteen() {
    let theme = ResolvedTheme::from_base(palette(), gray(1.0), gray(0.0), gray(1.0));
    for (idx, slot) in [
        (0, 0),
        (1, 1),
        (9, 9),
        (15, 15),
        (16, 0),
        (17, 1),
        (255, 15),
    ] {
        assert_eq!(theme.ansi(idx), palette()[slot], "color {idx}");
    }
}

#[test]
fn the_block_tints_are_a_set_share_of_the_text_color_and_of_red() {
    let header = ResolvedTheme::derive_block_header(gray(0.0), gray(1.0));
    assert_eq!(header, gray(0.08));
    let red = Color::new(1.0, 0.0, 0.0, 1.0);
    assert_eq!(
        ResolvedTheme::derive_block_failed(gray(0.0), red),
        Color::new(0.22, 0.0, 0.0, 1.0)
    );
}

#[test]
fn a_theme_from_base_colors_holds_them_and_all_that_follows_from_them() {
    let (foreground, background, cursor) = (gray(0.75), gray(0.25), gray(0.5));
    let theme = ResolvedTheme::from_base(palette(), foreground, background, cursor);
    let header = ResolvedTheme::derive_block_header(background, foreground);
    let want = ResolvedTheme {
        ansi: palette(),
        foreground,
        background,
        cursor,
        block_header: header,
        block_failed: ResolvedTheme::derive_block_failed(header, palette()[1]),
        ui: UiColors::from_palette(&palette(), foreground, background, cursor),
        bold_is_bright: true,
    };
    assert_eq!(theme, want);
    assert_ne!(theme, ResolvedTheme::default());
}

#[test]
fn changed_base_colors_reach_the_tints_and_chrome_only_when_worked_out_again() {
    let mut theme = ResolvedTheme::default();
    let before = theme.clone();
    theme.ansi = palette();
    theme.background = gray(0.0);
    theme.foreground = gray(1.0);
    assert_eq!(theme.block_header, before.block_header, "not yet");
    assert_eq!(theme.ui, before.ui, "not yet");

    theme.rederive_block_colors();
    assert_eq!(theme.block_header, gray(0.08));
    let red = palette()[1];
    assert_eq!(
        theme.block_failed,
        ResolvedTheme::derive_block_failed(gray(0.08), red)
    );
    assert_eq!(theme.ui, before.ui, "the chrome is its own step");

    theme.rederive_ui();
    let chrome = UiColors::derive(&palette(), gray(1.0), gray(0.0), theme.cursor);
    assert_eq!(theme.ui, chrome);
    assert_eq!(theme.ui.accent, palette()[4]);
}

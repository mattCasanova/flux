use flux_color::Color;
use flux_theme::{DEFAULT_THEME, Theme, Themes};

fn theme(name: &str) -> Theme {
    Themes::built_in()
        .load(name)
        .unwrap_or_else(|error| panic!("{name}: {error}"))
        .theme
}

// xterm's own levels (its `256colres.pl`): none, then 95 and up by
// 40.
const LEVELS: [u8; 6] = [0, 95, 135, 175, 215, 255];

#[test]
fn the_first_sixteen_of_the_256_are_the_themes_own() {
    for name in [DEFAULT_THEME, "catppuccin-latte"] {
        let theme = theme(name);
        for (number, own) in (0..).zip(theme.ansi) {
            assert_eq!(theme.indexed(number), own, "{name}, {number}");
        }
    }
}

// Its corners, a step along each side, and one from its middle,
// each as xterm draws it.
#[test]
fn a_color_of_the_cube_is_xterms() {
    let theme = theme(DEFAULT_THEME);
    for (number, [red, green, blue]) in [
        (16, [0, 0, 0]),
        (17, [0, 0, 95]),
        (18, [0, 0, 135]),
        (21, [0, 0, 255]),
        (22, [0, 95, 0]),
        (46, [0, 255, 0]),
        (52, [95, 0, 0]),
        (110, [135, 175, 215]),
        (196, [255, 0, 0]),
        (208, [255, 135, 0]),
        (226, [255, 255, 0]),
        (231, [255, 255, 255]),
    ] {
        let color = Color::from_rgb(red, green, blue);
        assert_eq!(theme.indexed(number), color, "{number}");
    }
}

#[test]
fn the_cube_is_every_level_of_red_green_and_blue_from_16_with_red_slowest() {
    let theme = theme(DEFAULT_THEME);
    let mut number = 16;
    for red in LEVELS {
        for green in LEVELS {
            for blue in LEVELS {
                let color = Color::from_rgb(red, green, blue);
                assert_eq!(theme.indexed(number), color, "{number}");
                number += 1;
            }
        }
    }
    assert_eq!(number, 232, "216 colors, and the grays come next");
}

#[test]
fn the_last_24_are_grays_from_8_up_by_10() {
    let theme = theme(DEFAULT_THEME);
    for (number, gray) in (232..=255).zip((8_u8..).step_by(10)) {
        let color = Color::from_rgb(gray, gray, gray);
        assert_eq!(theme.indexed(number), color, "{number}");
    }
    assert_eq!(theme.indexed(232), Color::from_rgb(8, 8, 8));
    assert_eq!(theme.indexed(255), Color::from_rgb(238, 238, 238));
}

#[test]
fn the_cube_and_the_grays_are_the_same_in_every_theme() {
    let (dark, light) = (theme(DEFAULT_THEME), theme("catppuccin-latte"));
    assert_ne!(dark.ansi, light.ansi);
    for number in 16..=255 {
        assert_eq!(dark.indexed(number), light.indexed(number), "{number}");
    }
}

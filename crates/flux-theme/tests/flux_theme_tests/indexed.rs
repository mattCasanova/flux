use flux_color::Color;
use flux_theme::{DEFAULT_THEME, Theme, Themes};

fn theme(name: &str) -> Theme {
    Themes::built_in()
        .load(name)
        .unwrap_or_else(|error| panic!("{name}: {error}"))
        .theme
}

#[test]
fn the_first_sixteen_of_the_256_are_the_themes_own() {
    for name in [DEFAULT_THEME, "catppuccin-latte"] {
        let theme = theme(name);
        for (number, own) in (0..).zip(theme.ansi) {
            assert_eq!(theme.indexed(number), own, "{name}, {number}");
        }
    }
}

// The table itself is the palette's, and its tests are `flux-palette`'s:
// one from the cube and the two ends of the grays say it is that
// table a theme reads.
#[test]
fn a_color_past_the_sixteen_is_xterms_cube_or_its_grays() {
    let theme = theme(DEFAULT_THEME);
    assert_eq!(theme.indexed(110), Color::from_rgb(135, 175, 215));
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

// What a shell's side is handed of a theme: the colors a program
// can ask for, and those alone.
#[test]
fn a_themes_palette_is_its_foreground_its_background_its_cursor_and_its_sixteen() {
    for name in [DEFAULT_THEME, "catppuccin-latte"] {
        let theme = theme(name);
        let palette = theme.palette();
        assert_eq!(palette.foreground(), theme.foreground, "{name}");
        assert_eq!(palette.background(), theme.background, "{name}");
        assert_eq!(palette.cursor(), theme.cursor, "{name}");
        assert_eq!(palette.sixteen(), &theme.ansi, "{name}");
    }
}

// A cell is drawn by the theme and a program answered by the
// palette: the two say one color for every number.
#[test]
fn a_themes_palette_says_each_of_the_256_as_the_theme_does() {
    for name in [DEFAULT_THEME, "catppuccin-latte"] {
        let theme = theme(name);
        let palette = theme.palette();
        for number in 0..=u8::MAX {
            assert_eq!(
                palette.indexed(number),
                theme.indexed(number),
                "{name}, {number}"
            );
        }
    }
}

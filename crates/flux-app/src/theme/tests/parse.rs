//! Theme files read from text: short ones, faulty ones, light ones.

use super::*;

#[test]
fn two_colors_make_a_theme() {
    let loaded = parse(
        "background = \"#ffffff\"\nforeground = \"#000000\"\n",
        "mine",
    )
    .unwrap();
    assert_eq!(loaded.title, "mine");
    assert!(loaded.problems.is_empty());
    let theme = loaded.theme;
    assert_eq!(theme.background, Color::from_hex("#ffffff").unwrap());
    assert_eq!(
        theme.cursor, theme.foreground,
        "the cursor follows the text"
    );
    // Chrome is worked out for a light background, not borrowed
    // from a dark theme.
    assert!(theme.ui.tab_bg.r > 0.8, "{:?}", theme.ui.tab_bg);
    assert!(theme.ui.popup_bg.r > 0.8);
}

/// A theme's own `scrolled_bg` is its tint while scrolled up; one
/// that leaves it out has the one worked out from its palette.
#[test]
fn a_theme_sets_its_own_scrolled_tint_or_has_one_worked_out() {
    let base = "background = \"#101010\"\nforeground = \"#f0f0f0\"\n";
    let own = parse(&format!("{base}[ui]\nscrolled_bg = \"#203040\"\n"), "own").unwrap();
    assert_eq!(own.problems, Vec::<String>::new());
    assert_eq!(
        own.theme.ui.scrolled_bg,
        Color::from_hex("#203040").unwrap()
    );

    let plain = parse(base, "plain").unwrap().theme;
    let worked_out = UiColors::from_palette(
        &plain.ansi,
        plain.foreground,
        plain.background,
        plain.cursor,
    );
    assert_eq!(plain.ui.scrolled_bg, worked_out.scrolled_bg);
}

/// What can be used is used; what cannot is named, line by line.
#[test]
fn a_theme_with_mistakes_still_loads_and_names_each_one() {
    let text = r##"
            name = "Half Right"
            background = "#101010"
            foreground = "#eeeeee"
            red = "tomato"
            blue = 7
            green = "#00ff00"
            colour = "#123456"
            [ui]
            accent = "#ff00ff"
            acent = "#ff00ff"
            divider = "#12"
        "##;
    let loaded = parse(text, "half").unwrap();
    assert_eq!(loaded.title, "Half Right");
    assert_eq!(loaded.theme.ansi(2), Color::from_hex("#00ff00").unwrap());
    assert_eq!(loaded.theme.ui.accent, Color::from_hex("#ff00ff").unwrap());
    let default = ResolvedTheme::default();
    assert_eq!(
        loaded.theme.ansi(1),
        default.ansi(1),
        "red: the dark stock's"
    );
    let mut problems = loaded.problems;
    problems.sort();
    assert_eq!(
        problems,
        [
            "[ui] `acent` is not a color Flux has",
            "[ui] `divider`: \"#12\" is not a color; write \"#rrggbb\" or \"#rrggbbaa\"",
            "`blue`: must be a color in quotes, like \"#1a2b3c\"",
            "`colour` is not a key a theme has",
            "`red`: \"tomato\" is not a color; write \"#rrggbb\" or \"#rrggbbaa\"",
        ]
    );
}

#[test]
fn a_theme_with_nothing_to_build_on_is_an_error() {
    for (text, why) in [
        ("foreground = \"#000000\"", "`background` is missing"),
        ("background = \"#000000\"", "`foreground` is missing"),
        (
            "background = \"black\"\nforeground = \"#000000\"",
            "`background`: \"black\" is not a color",
        ),
        ("background = [", "not valid TOML (line 1)"),
        (
            "background = \"#000000\"\nforeground = \"#ffffff\"\nred = \"#ff0000\"\nred = \"#00ff00\"",
            "not valid TOML (line 4): duplicate key",
        ),
    ] {
        let error = format!("{:#}", parse(text, "x").unwrap_err());
        assert!(error.contains(why), "wanted {why:?} in {error:?}");
    }
}
/// A light theme that sets two colors gets sixteen that can be
/// read on it, not a dark theme's.
#[test]
fn a_light_two_color_theme_gets_colors_that_show_on_it() {
    let light = "background = \"#ffffff\"\nforeground = \"#000000\"\n";
    let loaded = parse(light, "x").unwrap();
    assert!(loaded.problems.is_empty());
    let theme = loaded.theme;
    for index in [1, 2, 3, 4, 5, 6] {
        let contrast = flux_types::contrast(theme.ansi(index), theme.background);
        assert!(contrast >= 2.5, "color {index}: {contrast}");
    }
    let dark = "background = \"#000000\"\nforeground = \"#ffffff\"\n";
    assert_eq!(
        parse(dark, "x").unwrap().theme.ansi,
        ResolvedTheme::default().ansi
    );
}
#[test]
fn text_from_a_theme_file_is_made_fit_to_show() {
    assert_eq!(tidy("  Paper  ", 40), "Paper");
    assert_eq!(tidy("a\x1b[31m\nb\u{202e}c", 40), "a[31mbc");
    assert_eq!(tidy(&"x".repeat(100), 10), format!("{}…", "x".repeat(9)));
    let long = format!(
        "name = \"{}\"\nbackground = \"#000000\"\nforeground = \"#ffffff\"\n",
        "n".repeat(500)
    );
    assert_eq!(parse(&long, "x").unwrap().title.chars().count(), 40);
}

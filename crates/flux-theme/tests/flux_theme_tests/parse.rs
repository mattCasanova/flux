use std::error::Error;

use flux_color::Color;
use flux_testdir::Scratch;
use flux_theme::{Loaded, Themes};

// Where three of the sixteen colors are in a theme's `ansi`, by the
// numbers programs ask for them with.
const RED: usize = 1;
const GREEN: usize = 2;
const BLUE: usize = 4;

// What a person's theme file holding `text` loads as. The file is
// `mine.toml`, so a theme that gives no name is called "mine".
fn loaded(text: &str) -> Loaded {
    let scratch = Scratch::with_files(&folder_of_this_test(), &[("mine.toml", text)]);
    Themes::with_folder(scratch.path().to_path_buf())
        .load("mine")
        .unwrap_or_else(|error| panic!("{error}: {:?}", error.source().map(ToString::to_string)))
}

// The test runner names each test's thread for the test, so tests
// running at once each have a folder of their own.
fn folder_of_this_test() -> String {
    let thread = std::thread::current();
    let name = thread
        .name()
        .unwrap_or_else(|| panic!("a test's thread has no name"));
    format!("theme-loaded-{}", name.replace("::", "-"))
}

fn hex(text: &str) -> Color {
    Color::from_hex(text).unwrap_or_else(|| panic!("{text}"))
}

#[test]
fn two_colors_make_a_theme() {
    let loaded = loaded("background = \"#ffffff\"\nforeground = \"#000000\"\n");
    assert_eq!(loaded.title, "mine");
    assert_eq!(loaded.problems, []);
    let theme = loaded.theme;
    assert_eq!(theme.background, Color::WHITE);
    assert_eq!(
        theme.cursor, theme.foreground,
        "the cursor follows the text"
    );
    // Worked out for a light background, not borrowed from a dark
    // theme.
    assert!(theme.ui.tab_bg.r > 0.8, "{:?}", theme.ui.tab_bg);
    assert!(theme.ui.popup_bg.r > 0.8);
}

#[test]
fn a_theme_with_mistakes_still_loads_and_names_each_one() {
    let loaded = loaded(
        r##"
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
        "##,
    );
    assert_eq!(loaded.title, "Half Right");
    assert_eq!(loaded.theme.ansi[GREEN], hex("#00ff00"));
    assert_eq!(loaded.theme.ui.accent, hex("#ff00ff"));
    let stock = Themes::built_in()
        .load("tokyo-night-storm")
        .unwrap_or_else(|error| panic!("{error}"))
        .theme;
    assert_eq!(
        loaded.theme.ansi[RED], stock.ansi[RED],
        "red: the dark stock's"
    );
    assert_eq!(loaded.theme.ansi[BLUE], stock.ansi[BLUE]);
    let mut said: Vec<String> = loaded.problems.iter().map(ToString::to_string).collect();
    said.sort();
    assert_eq!(
        said,
        [
            "[ui] `acent` is not a color Flux has",
            "[ui] `divider`: \"#12\" is not a color; write \"#rrggbb\" or \"#rrggbbaa\"",
            "`blue`: must be a color in quotes, like \"#1a2b3c\"",
            "`colour` is not a key a theme has",
            "`red`: \"tomato\" is not a color; write \"#rrggbb\" or \"#rrggbbaa\"",
        ]
    );
}

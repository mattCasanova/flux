//! The built-in themes as Flux draws them, held on these pairs and no
//! others:
//! - the cursor on the background, and its character on the cursor;
//! - text in the foreground color on the selection;
//! - dim text in the foreground color on the background;
//! - each of the sixteen colors on the background, but for the
//!   ground; no two of them the same, and none see-through.
//!
//! Not held: text on a search match or on the focused one, any of the
//! sixteen colors on the selection, the cursor inside a selection,
//! dim text in the sixteen colors, the block header's own labels, and
//! the sidebar's dots. The checks ask the sums the renderer draws
//! with (`flux_types::tinted`, `dimmed`), so a change to how a color
//! is drawn changes what is checked.

use flux_types::{contrast, dimmed, is_light, tinted};

use super::*;

mod unheld;

/// The least contrast for a thing to be seen at all: the cursor on
/// the background, the character inside it, dim text. WCAG asks 3 of
/// the outline of a control; Catppuccin Latte's own cursor is 2.34
/// and plainly seen, so this floor is under it.
const VISIBLE: f32 = 2.0;

/// The least for text that is there to be read, here selected text:
/// WCAG's floor for large text, and what dim chrome text is held to.
const READABLE: f32 = 3.0;

/// The least for one of the sixteen colors to be told from the
/// background. Light themes set their whites near the background, and
/// dark ones their bright black, so it is low.
const APART: f32 = 1.5;

/// The colors that may sit on the background itself: the ground that
/// programs paint on. Black on a dark theme (Gruvbox sets it to its
/// background), white and bright white on a light one (Solarized
/// Light sets bright white to its). Light is as the loader decides.
fn ground(theme: &ResolvedTheme) -> &'static [usize] {
    if is_light(theme.background) {
        &[7, 15]
    } else {
        &[0]
    }
}

/// The sixteen but the `ground`, each with its index and key: those
/// that must be told from the background.
fn off_ground(theme: &ResolvedTheme) -> impl Iterator<Item = (usize, &'static str)> {
    let ground = ground(theme);
    ANSI_KEYS
        .iter()
        .copied()
        .enumerate()
        .filter(move |(index, _)| !ground.contains(index))
}

/// The cursor block as drawn: its color laid over the background, as
/// the cell under it is not painted.
fn drawn_cursor(theme: &ResolvedTheme) -> Color {
    tinted(theme.background, theme.ui.cursor)
}

/// The selection as drawn: its tint laid over the background.
fn drawn_selection(theme: &ResolvedTheme) -> Color {
    tinted(theme.background, theme.ui.selection)
}

/// Dim text in `text` as drawn on the background.
fn drawn_dim(theme: &ResolvedTheme, text: Color) -> Color {
    dimmed(text, theme.background)
}

/// A line naming `what` when `text` on `surface` is under `least`.
fn short(what: &str, text: Color, surface: Color, least: f32) -> Option<String> {
    let contrast = contrast(text, surface);
    (contrast < least).then(|| format!("{what} is {contrast:.2}, under {least:.2}"))
}

/// The cursor on the background, and its character on the cursor,
/// each as drawn: a see-through color laid over what is under it.
fn cursor_unseen(theme: &ResolvedTheme) -> Vec<String> {
    let block = drawn_cursor(theme);
    let character = tinted(block, theme.ui.cursor_text);
    let on_background = "the cursor on the background";
    [
        short(on_background, block, theme.background, VISIBLE),
        short("the character in the cursor", character, block, VISIBLE),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// Text in the foreground color on the selection laid over the
/// background, as drawn.
fn selection_unread(theme: &ResolvedTheme) -> Option<String> {
    let under = drawn_selection(theme);
    short("selected text", theme.foreground, under, READABLE)
}

/// Dim text in the foreground color on the background, as drawn.
fn dim_unseen(theme: &ResolvedTheme) -> Option<String> {
    let text = drawn_dim(theme, theme.foreground);
    short("dim text", text, theme.background, VISIBLE)
}

/// The sixteen colors: no two the same, and each but the `ground`
/// told from the background. Two of the ground may be the same: a
/// light theme's white and bright white may both be its paper. Bright
/// black is held like the rest: programs write hints in it (zsh's
/// suggestions), and those must not vanish.
fn colors_unseen(theme: &ResolvedTheme) -> Vec<String> {
    let ground = ground(theme);
    let mut faults = Vec::new();
    for (first, a) in ANSI_KEYS.iter().enumerate() {
        for (second, b) in ANSI_KEYS.iter().enumerate().skip(first + 1) {
            let both_ground = ground.contains(&first) && ground.contains(&second);
            if !both_ground && same(theme.ansi(first), theme.ansi(second)) {
                faults.push(format!("{a} and {b} are the same color"));
            }
        }
    }
    let on_background = off_ground(theme).filter_map(|(index, key)| {
        let what = format!("{key} on the background");
        short(&what, theme.ansi(index), theme.background, APART)
    });
    faults.extend(on_background);
    faults
}

/// The sixteen colors that are see-through. Contrast does not weigh
/// a color's alpha, so one of them could pass every other check and
/// be drawn as nothing.
fn colors_see_through(theme: &ResolvedTheme) -> Vec<String> {
    ANSI_KEYS
        .iter()
        .enumerate()
        .filter(|(index, _)| theme.ansi(*index).a < 1.0)
        .map(|(_, key)| format!("{key} is see-through"))
        .collect()
}

/// Every check, one line for each thing that cannot be seen.
fn unseen(theme: &ResolvedTheme) -> Vec<String> {
    let mut faults = cursor_unseen(theme);
    faults.extend(selection_unread(theme));
    faults.extend(dim_unseen(theme));
    faults.extend(colors_unseen(theme));
    faults.extend(colors_see_through(theme));
    faults
}

#[test]
fn every_built_in_theme_shows_its_cursor_selected_text_dim_text_and_sixteen_colors() {
    for (name, _) in BUILT_IN {
        let theme = Themes::built_in().load(name).unwrap().theme;
        assert_eq!(unseen(&theme), Vec::<String>::new(), "{name}");
    }
}

/// A dark theme that passes every check. Its black is its background.
const PLAIN: &str = r##"
background = "#1a1a1a"
foreground = "#d0d0d0"
black = "#1a1a1a"
red = "#e06060"
green = "#60c060"
yellow = "#d0b050"
blue = "#6090e0"
magenta = "#c070d0"
cyan = "#50c0c0"
white = "#c0c0c0"
bright_black = "#707070"
bright_red = "#ff8080"
bright_green = "#80e080"
bright_yellow = "#f0d070"
bright_blue = "#80b0ff"
bright_magenta = "#e090f0"
bright_cyan = "#70e0e0"
bright_white = "#f0f0f0"

[ui]
cursor = "#d0d0d0"
cursor_text = "#1a1a1a"
selection = "#6090e04d"
"##;

/// A light theme that passes every check. Its bright white is its
/// background, and its white is near it.
const LIGHT: &str = r##"
background = "#f4f1ea"
foreground = "#303438"
black = "#3a3f4b"
red = "#c03030"
green = "#3a8a3a"
yellow = "#9a7a10"
blue = "#3060c0"
magenta = "#9040a0"
cyan = "#20808a"
white = "#e4e0d8"
bright_black = "#808890"
bright_red = "#e04848"
bright_green = "#50a850"
bright_yellow = "#c09820"
bright_blue = "#5080e0"
bright_magenta = "#b060c0"
bright_cyan = "#30a0aa"
bright_white = "#f4f1ea"

[ui]
cursor = "#303438"
cursor_text = "#f4f1ea"
selection = "#3060c04d"
"##;

/// What every check finds in the theme `base` with `key` set to
/// `color`: a theme made wrong in one place.
fn unseen_with(base: &str, key: &str, color: &str) -> Vec<String> {
    let start = format!("{key} = ");
    let line = base.lines().find(|line| line.starts_with(&start)).unwrap();
    let text = base.replace(line, &format!("{key} = \"{color}\""));
    let loaded = parse(&text, "made").unwrap();
    assert_eq!(loaded.problems, Vec::<String>::new());
    unseen(&loaded.theme)
}

#[test]
fn the_plain_theme_passes_every_check_with_black_as_its_background() {
    let theme = parse(PLAIN, "plain").unwrap().theme;
    assert!(same(theme.ansi(0), theme.background));
    assert_eq!(unseen(&theme), Vec::<String>::new());
}

#[test]
fn a_cursor_or_its_character_that_cannot_be_seen_is_caught() {
    assert_eq!(
        unseen_with(PLAIN, "cursor", "#202020"),
        [
            "the cursor on the background is 1.07, under 2.00",
            "the character in the cursor is 1.07, under 2.00",
        ]
    );
    assert_eq!(
        unseen_with(PLAIN, "cursor_text", "#c0c0c0"),
        ["the character in the cursor is 1.18, under 2.00"]
    );
}

/// A see-through cursor is judged as drawn, laid over the background:
/// its own color would pass, and is not what is seen.
#[test]
fn a_see_through_cursor_is_judged_as_it_is_drawn() {
    let raw = contrast(
        Color::from_hex("#d0d0d0").unwrap(),
        Color::from_hex("#1a1a1a").unwrap(),
    );
    assert!(raw > VISIBLE, "{raw}");
    assert_eq!(
        unseen_with(PLAIN, "cursor", "#d0d0d010"),
        [
            "the cursor on the background is 1.14, under 2.00",
            "the character in the cursor is 1.14, under 2.00",
        ]
    );
}

/// A selection so strong that the text on it is lost.
#[test]
fn selected_text_that_cannot_be_read_is_caught() {
    assert_eq!(
        unseen_with(PLAIN, "selection", "#d0d0d0cc"),
        ["selected text is 1.48, under 3.00"]
    );
}

/// A foreground so near the background that, dimmed, it is lost (and
/// on the selection too).
#[test]
fn dim_text_that_cannot_be_seen_is_caught() {
    assert_eq!(
        unseen_with(PLAIN, "foreground", "#404040"),
        [
            "selected text is 1.05, under 3.00",
            "dim text is 1.38, under 2.00",
        ]
    );
}

/// Two colors alike, a color on the background, bright black near
/// it, and a color that is not drawn at all: each is caught, where
/// black on the background is not.
#[test]
fn colors_alike_or_lost_on_the_background_are_caught() {
    for (key, color, fault) in [
        (
            "bright_red",
            "#e06060",
            "red and bright_red are the same color",
        ),
        (
            "blue",
            "#1c1c1c",
            "blue on the background is 1.02, under 1.50",
        ),
        (
            "bright_black",
            "#262626",
            "bright_black on the background is 1.15, under 1.50",
        ),
        ("red", "#e0606000", "red is see-through"),
    ] {
        assert_eq!(unseen_with(PLAIN, key, color), [fault], "{key}");
    }
}

/// On a light theme white and bright white may sit on the background,
/// as black may on a dark one; the rest are still held apart.
#[test]
fn the_ground_a_color_may_sit_on_follows_the_background() {
    let light = parse(LIGHT, "light").unwrap().theme;
    assert!(is_light(light.background));
    assert!(same(light.ansi(15), light.background));
    assert_eq!(unseen(&light), Vec::<String>::new());
    // Both whites the paper: two of the ground alike is no fault.
    assert_eq!(unseen_with(LIGHT, "white", "#f4f1ea"), Vec::<String>::new());
    assert_eq!(
        unseen_with(LIGHT, "bright_black", "#f4f1ea"),
        [
            "bright_black and bright_white are the same color",
            "bright_black on the background is 1.00, under 1.50",
        ]
    );
    assert_eq!(
        unseen_with(LIGHT, "black", "#f0ede6"),
        ["black on the background is 1.04, under 1.50"]
    );
    assert_eq!(
        unseen_with(PLAIN, "white", "#1a1a1a"),
        [
            "black and white are the same color",
            "white on the background is 1.00, under 1.50",
        ]
    );
}

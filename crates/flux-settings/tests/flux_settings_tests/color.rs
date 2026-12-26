use std::collections::HashSet;

use flux_color::Color;
use flux_config::Config;
use flux_settings::{
    Change, Control, Outcome, Part, SECTIONS, Setting, is_number, is_typed_over, takes, typed,
};
use flux_theme::Slot;

use crate::{ALL, has, pressed, rows};

const TEAL: Color = Color::hex(0x00_80_80);
const NOT_A_COLOR: &str = "a color is # and six or eight hex digits, like #7aa2f7";

fn accent() -> Slot {
    Slot::ui("accent").unwrap_or_else(|| panic!("accent is a color of Flux's"))
}

fn row(slot: Slot) -> Setting {
    Setting::Color(slot)
}

#[test]
fn every_color_of_a_theme_is_a_row_under_the_themes_in_the_order_its_file_lists_them() {
    let section = SECTIONS.get(1).map_or(&[][..], |section| section.rows);
    assert_eq!(section.first(), Some(&Setting::Theme));
    let colors: Vec<Setting> = Slot::ALL.into_iter().map(Setting::Color).collect();
    assert_eq!(section.get(1..), Some(colors.as_slice()));

    // Each reads as no other row of the page does.
    let every = ALL.into_iter().chain(colors);
    let labels: Vec<String> = every.map(|setting| setting.label().into_owned()).collect();
    let apart: HashSet<&String> = labels.iter().collect();
    assert_eq!(apart.len(), labels.len(), "{labels:?}");
    assert_eq!(row(Slot::BACKGROUND).label(), "Background");
    assert_eq!(row(Slot::BACKGROUND).detail(), "Behind the terminal's text");
    assert_eq!(row(Slot::CURSOR).detail(), "The terminal's cursor");
    let input_cursor = Slot::ui("cursor").map(row);
    assert_eq!(
        input_cursor.map(|setting| (setting.label().into_owned(), setting.detail())),
        Some((
            "Input cursor".to_owned(),
            "The cursor in the input box and in fields"
        ))
    );
}

#[test]
fn a_colors_row_shows_the_code_of_the_color_the_window_has_and_a_press_types_over_it() {
    let config = Config::default();
    let window = has(&config);
    let section = rows(1, &config);
    let shown = |slot: Slot| {
        let found = section.iter().find(|one| one.setting == row(slot));
        found.map(|one| one.control.clone())
    };
    let background = window.theme.background.to_hex();
    assert_eq!(
        shown(Slot::BACKGROUND),
        Some(Control::Swatch(background.clone()))
    );
    assert_eq!(
        shown(accent()),
        Some(Control::Swatch(window.theme.ui.accent.to_hex()))
    );

    let on = |part| pressed(row(Slot::BACKGROUND), part, &config);
    assert_eq!(on(Part::Control), Outcome::Edit(background));
    for part in [Part::Body, Part::Less, Part::More] {
        assert_eq!(on(part), Outcome::Nothing, "{part:?}");
    }
    assert!(is_typed_over(row(Slot::BACKGROUND)));
    assert!(!is_number(row(Slot::BACKGROUND)));
}

#[test]
fn a_code_typed_is_a_color_with_or_without_its_mark_and_anything_else_is_refused() {
    let background = row(Slot::BACKGROUND);
    let teal = Ok(Change::Color(Slot::BACKGROUND, TEAL));
    assert_eq!(typed(background, "#008080"), teal);
    assert_eq!(typed(background, "008080"), teal);
    assert_eq!(typed(background, " #008080 "), teal);
    assert_eq!(
        typed(row(accent()), "#00808080"),
        Ok(Change::Color(
            accent(),
            Color::from_rgb(0, 128, 128).with_alpha(128.0 / 255.0)
        )),
        "two more digits say how much shows through"
    );
    for wrong in ["", "#", "#0080", "teal", "#0080800", "#gggggg"] {
        assert_eq!(
            typed(background, wrong),
            Err(NOT_A_COLOR.to_owned()),
            "{wrong:?}"
        );
    }
    for hex in "#0123456789abcdefABCDEF".chars() {
        assert!(takes(background, hex), "{hex:?}");
    }
    for other in ['g', ' ', '.', '-', '\u{7}'] {
        assert!(!takes(background, other), "{other:?}");
    }
}

#[test]
fn a_color_is_no_line_of_the_settings_file_and_is_had_where_its_code_is_the_windows() {
    let config = Config::default();
    let window = has(&config);
    let change = Change::Color(Slot::BACKGROUND, TEAL);
    assert_eq!(change.setting(), row(Slot::BACKGROUND));
    assert_eq!(change.line(), None);
    let mut after = config.clone();
    change.put_in(&mut after);
    assert_eq!(after, config, "its theme's file holds it");

    assert!(!change.is_had(&window));
    assert!(Change::Color(Slot::BACKGROUND, window.theme.background).is_had(&window));
    // The same color under another name is not the same row's.
    assert!(!Change::Color(Slot::FOREGROUND, window.theme.background).is_had(&window));
    // Any other change is had where the settings say it already.
    assert!(Change::TextSize(config.font.size).is_had(&window));
    assert!(!Change::TextSize(config.font.size + 1.0).is_had(&window));
}

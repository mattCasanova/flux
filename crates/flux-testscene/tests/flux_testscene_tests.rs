// Clippy counts only what is under `#[cfg(test)]` as test code:
// without it, it refuses these tests and the panics they use.
#![cfg(test)]

use std::path::Path;

use flux_font::{CellSize, Face, Font, Measure as _, Slant, Weight};
use flux_input::{Key, Modifiers, NamedKey, Press};
use flux_keys::{Action, KeyIs, Keymap};
use flux_testscene::{
    CELL, HOME, HalfItsSize, SIDEBAR_CHORD, WithCell, default_theme, given, given_tabs, named,
    typed,
};
use flux_theme::{DEFAULT_THEME, Themes};

const UI_12: Font = Font::ui(12.0, Weight::Regular);

#[test]
fn each_character_is_as_wide_as_half_the_fonts_size() {
    assert!(HalfItsSize.width("", UI_12).abs() < f32::EPSILON);
    assert!((HalfItsSize.width("flux", UI_12) - 24.0).abs() < f32::EPSILON);
    let larger = Font {
        size: 20.0,
        ..UI_12
    };
    assert!((HalfItsSize.width("é~", larger) - 20.0).abs() < f32::EPSILON);
}

#[test]
fn the_terminal_s_cell_is_8_by_16_points_at_any_size() {
    assert_eq!(HalfItsSize.cell(14.0), CELL);
    assert_eq!(HalfItsSize.cell(40.0), CELL);
    assert_eq!((CELL.width, CELL.height), (8.0, 16.0));
}

#[test]
fn a_stand_in_given_a_cell_says_that_cell_and_its_height_for_a_terminal_line() {
    let cell = CellSize {
        width: 8.5,
        height: 17.0,
    };
    let retina = WithCell(cell);
    assert_eq!(retina.cell(14.0), cell);
    let mono = Font {
        face: Face::Mono,
        size: 14.0,
        weight: Weight::Regular,
        slant: Slant::Upright,
    };
    assert!((retina.line_height(mono) - 17.0).abs() < f32::EPSILON);
    assert!((HalfItsSize.line_height(mono) - CELL.height).abs() < f32::EPSILON);
    assert!((retina.width("flux", UI_12) - 24.0).abs() < f32::EPSILON);
}

#[test]
fn the_default_theme_is_the_built_in_one_of_that_name() {
    let built_in = Themes::built_in()
        .load(DEFAULT_THEME)
        .map(|loaded| loaded.theme);
    assert_eq!(built_in.ok(), Some(default_theme()));
}

#[test]
fn what_is_given_is_one_tab_called_flux_under_home_and_the_default_theme() {
    let given = given();
    let home = given.home.as_deref();
    assert_eq!(home, Some(Path::new(HOME)));
    let titles: Vec<String> = given
        .tabs
        .tabs()
        .iter()
        .map(|tab| tab.title(home))
        .collect();
    assert_eq!(titles, ["flux"]);
    assert_eq!(given.theme, default_theme());
}

#[test]
fn the_tabs_given_are_as_many_as_asked_for_with_the_one_asked_for_in_front() {
    let given = given_tabs(3, 1);
    assert_eq!(given.tabs.tabs().len(), 3);
    assert_eq!(given.tabs.current(), 1);
}

#[test]
fn no_tabs_given_is_a_mux_with_none() {
    assert!(given_tabs(0, 0).tabs.is_empty());
}

#[test]
fn the_keymap_given_has_the_sidebar_chord_and_no_other() {
    let keymap = given().keymap;
    assert_eq!(
        keymap,
        Keymap::new(&[(Action::ToggleSidebar, SIDEBAR_CHORD)])
    );
    assert_eq!(keymap.chord_for(Action::ToggleSidebar), Some(SIDEBAR_CHORD));
    assert_eq!(
        keymap.key_is(&typed("b"), SIDEBAR_CHORD.modifiers),
        KeyIs::Action(Action::ToggleSidebar)
    );
    assert_eq!(
        keymap.key_is(&typed("b"), Modifiers::default()),
        KeyIs::Typing
    );
}

#[test]
fn a_typed_key_types_its_text_and_is_the_small_letter_with_no_modifier() {
    let key = typed("F");
    assert_eq!(key.logical, Key::Character("F".to_owned()));
    assert_eq!(key.unmodified, Key::Character("f".to_owned()));
    assert_eq!(key.text.as_deref(), Some("F"));
    assert_eq!(key.press, Press::Pressed);
    assert!(!key.repeat);
}

#[test]
fn a_named_key_types_nothing() {
    let key = named(NamedKey::Enter);
    assert_eq!(key.logical, Key::Named(NamedKey::Enter));
    assert_eq!(key.unmodified, Key::Named(NamedKey::Enter));
    assert_eq!(key.text, None);
    assert_eq!(key.press, Press::Pressed);
    assert!(!key.repeat);
}

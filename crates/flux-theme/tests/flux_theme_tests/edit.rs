use std::error::Error as _;
use std::fs;

use flux_color::Color;
use flux_testdir::Scratch;
use flux_theme::{DEFAULT_THEME, EditError, Edited, Slot, Themes, UiColors};

const MINE: &str = "\
# My own.
name = \"Mine\"
background = \"#fafafa\" # paper
foreground = \"#111111\"

[ui]
accent = \"#ff0000\"
";
const TEAL: Color = Color::hex(0x00_80_80);

fn slot(key: &str) -> Slot {
    Slot::ui(key).unwrap_or_else(|| panic!("{key} is no color of Flux's"))
}

fn themes(scratch: &Scratch) -> Themes {
    Themes::with_folder(scratch.path().to_path_buf())
}

fn text(scratch: &Scratch, file: &str) -> String {
    fs::read_to_string(scratch.path().join(file)).unwrap_or_else(|error| panic!("{file}: {error}"))
}

fn copy(name: &str) -> Edited {
    Edited {
        name: name.to_owned(),
        is_a_copy: true,
    }
}

fn why(error: &EditError) -> String {
    match error.source() {
        Some(cause) => format!("{error}: {cause}"),
        None => error.to_string(),
    }
}

#[test]
fn every_color_of_a_theme_has_a_slot_and_each_finds_its_own() {
    assert_eq!(Slot::ALL.len(), 19 + UiColors::NAMES.len());
    let keys: Vec<&str> = Slot::ALL.iter().map(|slot| slot.key()).collect();
    assert_eq!(keys[..4], ["background", "foreground", "cursor", "black"]);
    assert_eq!(keys.get(18), Some(&"bright_white"));
    assert_eq!(keys.get(19..), Some(UiColors::NAMES));

    let themes = Themes::built_in();
    let theme = themes.load(DEFAULT_THEME).map(|loaded| loaded.theme);
    let theme = theme.unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(Slot::BACKGROUND.color_in(&theme), theme.background);
    assert_eq!(Slot::FOREGROUND.color_in(&theme), theme.foreground);
    assert_eq!(Slot::CURSOR.color_in(&theme), theme.cursor);
    assert_eq!(
        Slot::ALL.get(4).map(|red| red.color_in(&theme)),
        theme.ansi.get(1).copied()
    );
    assert_eq!(slot("accent").color_in(&theme), theme.ui.accent);
    assert_eq!(slot("cursor").color_in(&theme), theme.ui.cursor);
    assert_eq!(Slot::ui("background"), None, "it is no color under [ui]");
}

#[test]
fn a_slot_reads_as_a_person_would_say_it() {
    assert_eq!(Slot::BACKGROUND.label(), "Background");
    assert_eq!(
        Slot::ALL.get(11).map(|slot| slot.label()),
        Some("Bright black".to_owned())
    );
    assert_eq!(slot("tab_focused_bg").label(), "Tab focused bg");
    // Two are called `cursor`.
    assert_eq!(Slot::CURSOR.label(), "Cursor");
    assert_eq!(slot("cursor").label(), "Input cursor");
}

#[test]
fn a_color_of_ones_own_theme_is_set_in_its_file_and_every_other_line_is_kept() {
    let scratch = Scratch::for_this_test(&[("mine.toml", MINE)]);
    let themes = themes(&scratch);
    let in_place = Edited {
        name: "mine".to_owned(),
        is_a_copy: false,
    };
    let edited = themes.set_color(Some("mine"), Slot::BACKGROUND, TEAL);
    assert_eq!(edited.map_err(|error| why(&error)), Ok(in_place.clone()));
    assert_eq!(
        text(&scratch, "mine.toml"),
        MINE.replace("\"#fafafa\" # paper", "\"#008080\" # paper")
    );

    // One under `[ui]`, and one the file did not set.
    let accent = themes.set_color(Some("mine"), slot("accent"), TEAL);
    assert_eq!(accent.map_err(|error| why(&error)), Ok(in_place.clone()));
    let divider = themes.set_color(Some("mine"), slot("divider"), Color::hex(0x12_34_56));
    assert_eq!(divider.map_err(|error| why(&error)), Ok(in_place));
    let after = text(&scratch, "mine.toml");
    assert!(
        after.ends_with("[ui]\naccent = \"#008080\"\ndivider = \"#123456\"\n"),
        "{after}"
    );
    let loaded = themes
        .load("mine")
        .unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(loaded.theme.background, TEAL);
    assert_eq!(loaded.theme.ui.accent, TEAL);
    assert_eq!(
        fs::read_dir(scratch.path()).map(Iterator::count).ok(),
        Some(1)
    );
}

#[test]
fn a_theme_that_ships_is_copied_and_the_color_is_set_in_the_copy() {
    let scratch = Scratch::for_this_test(&[]);
    let themes = themes(&scratch);
    let nord = themes
        .load("nord")
        .unwrap_or_else(|error| panic!("{error}"));
    let edited = themes.set_color(Some("Nord"), Slot::BACKGROUND, TEAL);
    assert_eq!(edited.map_err(|error| why(&error)), Ok(copy("nord-custom")));

    let made = themes
        .load("nord-custom")
        .unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(made.title, "Nord (custom)");
    assert_eq!(made.problems, []);
    assert_eq!(made.theme.background, TEAL);
    assert_eq!(made.theme.foreground, nord.theme.foreground);
    assert_eq!(made.theme.ansi, nord.theme.ansi);
    assert_eq!(made.theme.ui.accent, nord.theme.ui.accent);
    // The one that ships is as it was, and can be gone back to.
    let still = themes
        .load("nord")
        .unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(still.theme, nord.theme);
    assert!(themes.names().contains(&"nord-custom".to_owned()));

    // The copy is the person's own: the next color goes in it.
    let again = themes.set_color(Some("nord-custom"), slot("accent"), TEAL);
    assert_eq!(
        again
            .map(|in_the_copy| in_the_copy.is_a_copy)
            .map_err(|error| why(&error)),
        Ok(false)
    );
    assert_eq!(
        fs::read_dir(scratch.path()).map(Iterator::count).ok(),
        Some(1)
    );
}

#[test]
fn with_no_theme_named_the_copy_is_of_the_default_and_a_name_taken_is_passed_over() {
    let scratch = Scratch::for_this_test(&[("tokyo-night-storm-custom.toml", MINE)]);
    let themes = themes(&scratch);
    let edited = themes.set_color(None, Slot::CURSOR, TEAL);
    assert_eq!(
        edited.map_err(|error| why(&error)),
        Ok(copy("tokyo-night-storm-custom-2"))
    );
    assert_eq!(
        text(&scratch, "tokyo-night-storm-custom.toml"),
        MINE,
        "the person's"
    );
    let third = themes.set_color(None, Slot::CURSOR, TEAL);
    assert_eq!(
        third.map_err(|error| why(&error)),
        Ok(copy("tokyo-night-storm-custom-3"))
    );

    themes.discard("tokyo-night-storm-custom-3");
    assert!(
        !scratch
            .path()
            .join("tokyo-night-storm-custom-3.toml")
            .exists()
    );
    assert!(
        scratch
            .path()
            .join("tokyo-night-storm-custom-2.toml")
            .exists()
    );
}

#[test]
fn a_color_that_cannot_be_set_says_why_and_makes_no_file() {
    let scratch = Scratch::for_this_test(&[]);
    let no_folder = Themes::built_in().set_color(Some("nord"), Slot::BACKGROUND, TEAL);
    assert_eq!(
        no_folder.map_err(|error| why(&error)),
        Err("there is no themes folder to keep a theme in".to_owned())
    );
    let themes = themes(&scratch);
    let gone = themes.set_color(Some("mine"), Slot::BACKGROUND, TEAL);
    assert_eq!(
        gone.map_err(|error| why(&error)),
        Err("theme mine could not be changed: there is no file to change".to_owned())
    );
    let no_name = themes.set_color(Some("../mine"), Slot::BACKGROUND, TEAL);
    assert_eq!(
        no_name.map_err(|error| why(&error)),
        Err("\"../mine\" is not a theme name: use letters, digits, - and _".to_owned())
    );
    assert_eq!(
        fs::read_dir(scratch.path()).map(Iterator::count).ok(),
        Some(0)
    );
}

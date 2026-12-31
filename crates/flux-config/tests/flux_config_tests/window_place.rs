use flux_config::rows::{WINDOW_X, WINDOW_Y};
use flux_config::{Config, Loaded, read};
use flux_math::Point;
use flux_testdir::Scratch;

const DEFAULT_FILE: &str = include_str!("../../default-config.toml");

fn loaded(text: &str) -> Loaded {
    let scratch = Scratch::for_this_test(&[("config.toml", text)]);
    read(&scratch.path().join("config.toml"))
        .unwrap_or_else(|error| panic!("{error}"))
        .unwrap_or_else(|| panic!("no file was read"))
}

// Flux writes it at a quit. A file that has never been through one has
// none, and the system places the window.
#[test]
fn the_window_has_no_place_until_the_file_names_one() {
    for text in ["", "[window]\nwidth = 900\n", DEFAULT_FILE] {
        let loaded = loaded(text);
        assert_eq!(loaded.config.window.place, None);
        assert_eq!(loaded.problems, []);
    }
    assert_eq!(Config::default().window.place, None);
}

// Below zero is a screen to the left of the main one, or above it.
#[test]
fn a_place_is_read_whole_or_not_and_on_either_side_of_the_main_screen() {
    let loaded = loaded("[window]\nx = -1440\ny = 25.5\n");
    assert_eq!(loaded.config.window.place, Some(Point::new(-1440.0, 25.5)));
    assert_eq!(loaded.problems, []);
}

// The 0 a row gives when unset is no place: with one of the two the
// window would open at an edge nobody chose.
#[test]
fn half_a_place_is_none_and_no_problem() {
    for text in ["[window]\nx = 300\n", "[window]\ny = 300\n"] {
        let loaded = loaded(text);
        assert_eq!(loaded.config.window.place, None, "{text}");
        assert_eq!(loaded.problems, [], "{text}");
    }
}

#[test]
fn a_place_with_a_value_that_cannot_be_used_is_none_and_the_value_is_named() {
    for text in [
        "[window]\nx = \"left\"\ny = 40\n",
        "[window]\nx = 40\ny = 1000000\n",
        "[window]\ny = \"down\"\n",
    ] {
        let loaded = loaded(text);
        assert_eq!(loaded.config.window.place, None, "{text}");
        assert_eq!(loaded.problems.len(), 1, "{text}");
    }
}

#[test]
fn a_place_is_written_as_a_person_would_write_it() {
    assert_eq!(WINDOW_X.set_to(-1440.0).to_string(), "[window] x = -1440");
    assert_eq!(WINDOW_Y.set_to(25.0).to_string(), "[window] y = 25");
}

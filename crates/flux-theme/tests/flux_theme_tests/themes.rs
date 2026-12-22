use std::error::Error;

use flux_color::Color;
use flux_testdir::Scratch;
use flux_theme::{DEFAULT_THEME, Loaded, Themes};
use log::Level;

const PAPER: &str = "background = \"#fafafa\"\nforeground = \"#111111\"\n";

fn load(themes: &Themes, name: &str) -> Loaded {
    themes
        .load(name)
        .unwrap_or_else(|error| panic!("{name}: {error}"))
}

fn said(themes: &Themes, name: &str) -> String {
    let error = themes.load(name).map(|_| ()).unwrap_err();
    match error.source() {
        Some(cause) => format!("{error}: {cause}"),
        None => error.to_string(),
    }
}

#[test]
fn a_built_in_theme_is_found_whatever_its_letter_case() {
    let themes = Themes::built_in();
    assert_eq!(
        load(&themes, "Tokyo-Night").theme,
        load(&themes, "tokyo-night").theme
    );
    assert_eq!(load(&themes, DEFAULT_THEME).title, "Tokyo Night Storm");
}

#[test]
fn a_theme_may_say_its_version_and_one_from_a_newer_flux_is_not_used() {
    let scratch = Scratch::with_files(
        "themes-versions",
        &[
            ("versioned.toml", &format!("version = 1\n{PAPER}")),
            ("newer.toml", &format!("version = 2\n{PAPER}")),
        ],
    );
    let themes = Themes::with_folder(scratch.path().to_path_buf());
    let versioned = load(&themes, "versioned");
    assert!(is_paper(&versioned));
    assert_eq!(versioned.problems, [], "its version line is no mistake");
    let (refused, warned) = warnings(|| said(&themes, "newer"));
    assert_eq!(
        refused,
        "theme newer: version 2, from a newer Flux: this one reads up to version 1"
    );
    assert_eq!(
        warned,
        [format!(
            "{} was not used",
            scratch.path().join("newer.toml").display()
        )]
    );
}

fn warnings<T, W: FnOnce() -> T>(work: W) -> (T, Vec<String>) {
    let (out, lines) = flux_testlog::logged(work);
    let warned = flux_testlog::at(&lines, Level::Warn);
    (out, warned.into_iter().map(String::from).collect())
}

fn is_paper(loaded: &Loaded) -> bool {
    loaded.theme.background == Color::hex(0xfa_fa_fa)
}

// The message names the theme; the log names the file.
#[test]
fn a_persons_theme_that_cannot_be_used_is_named_by_its_file_in_the_log() {
    let scratch = Scratch::with_files(
        "themes-unused",
        &[(
            "broken.toml",
            "background = \"black\"\nforeground = \"#000000\"\n",
        )],
    );
    let folder = scratch.path();
    let themes = Themes::with_folder(folder.to_path_buf());
    let (loaded, warned) = warnings(|| themes.load("broken"));
    assert_eq!(loaded.map(|_| ()).unwrap_err().to_string(), "theme broken");
    assert_eq!(
        warned,
        [format!(
            "{} was not used",
            folder.join("broken.toml").display()
        )]
    );
}

#[test]
fn with_no_file_of_a_built_in_name_nothing_is_hidden() {
    let scratch = Scratch::with_files("themes-unhidden", &[("mine.toml", PAPER)]);
    let folder = scratch.path();
    for themes in [
        Themes::with_folder(folder.to_path_buf()),
        Themes::built_in(),
    ] {
        assert_eq!(themes.hidden_file("miami"), None, "no file is hidden");
    }
}

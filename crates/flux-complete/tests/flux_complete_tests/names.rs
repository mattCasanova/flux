// A command's own name, completed from the names its shell said.

use flux_complete::Found;

use crate::helpers::{after, at};

const SAID: [&str; 6] = ["zsh", "ls", "zshconfig", "zcat", "Zed", "a b"];

fn rows(line: &str) -> Vec<String> {
    let asked = at(line);
    let found = Found::of_names(SAID);
    let fits = asked.fits(&found).expect("it was found for this");
    let rows = fits.those.into_iter().map(|fits| asked.row(fits));
    rows.map(|row| format!("{} {}", row.name, row.says))
        .collect()
}

fn tabbed(line: &str) -> Option<String> {
    let asked = at(line);
    let found = Found::of_names(SAID);
    let fits = asked.fits(&found)?;
    asked.at_once(&fits).map(|edit| after(line, &edit))
}

#[test]
fn those_that_begin_as_typed_are_offered_by_their_letters_in_any_case() {
    assert_eq!(
        rows("z"),
        [
            "Zed Command",
            "zcat Command",
            "zsh Command",
            "zshconfig Command"
        ]
    );
    assert_eq!(rows("zs"), ["zsh Command", "zshconfig Command"]);
    assert_eq!(rows("q"), [""; 0]);
}

#[test]
fn the_only_one_is_filled_in_and_several_as_far_as_they_agree() {
    assert_eq!(tabbed("zshc").as_deref(), Some("zshconfig|"));
    assert_eq!(tabbed("zs").as_deref(), Some("zsh|"));
    assert_eq!(tabbed("zsh"), None, "it may be either");
    assert_eq!(tabbed("cd x; zc").as_deref(), Some("cd x; zcat|"));
    assert_eq!(tabbed("sudo l").as_deref(), Some("sudo ls|"));
    assert_eq!(tabbed("a").as_deref(), Some("a\\ b|"));
}

#[test]
fn what_was_found_for_a_path_is_none_of_a_names_and_the_other_way() {
    let names = Found::of_names(SAID);
    assert!(at("ls z").fits(&names).is_none());
    assert!(at("z").fits(&names).is_some());
}

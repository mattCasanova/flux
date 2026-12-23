use std::error::Error;
use std::io;

use flux_file::FileError;
use flux_theme::{ColorError, ThemeError};

fn chain(error: &ThemeError) -> Vec<String> {
    let mut links = vec![error.to_string()];
    let mut next = error.source();
    while let Some(link) = next {
        links.push(link.to_string());
        next = link.source();
    }
    links
}

fn unreadable() -> ThemeError {
    ThemeError::Read(FileError::Unreadable(io::Error::from(
        io::ErrorKind::PermissionDenied,
    )))
}

#[test]
fn a_file_that_gave_no_table_says_what_the_file_error_says_and_no_more() {
    assert_eq!(
        chain(&ThemeError::Read(FileError::NotAFile)),
        ["not a plain file"]
    );
    assert_eq!(
        chain(&unreadable()),
        ["could not be read", "permission denied"]
    );
}

#[test]
fn each_refusal_found_by_flux_says_what_is_wrong_and_has_no_cause() {
    for (error, said) in [
        (
            ThemeError::Missing("background"),
            "`background` is missing; a theme must set it",
        ),
        (
            ThemeError::BadColor {
                key: "background",
                why: ColorError::NotHex("black".to_owned()),
            },
            "`background`: \"black\" is not a color; write \"#rrggbb\" or \"#rrggbbaa\"",
        ),
        (
            ThemeError::Unknown {
                name: "tokio-night".to_owned(),
                known: vec!["nord".to_owned(), "tokyo-night".to_owned()],
            },
            "no theme called \"tokio-night\" (there are: nord, tokyo-night)",
        ),
        (
            ThemeError::Unknown {
                name: "nord".to_owned(),
                known: Vec::new(),
            },
            "no theme called \"nord\" (there are: )",
        ),
        (
            ThemeError::NotAName("a/b".to_owned()),
            "\"a/b\" is not a theme name: use letters, digits, - and _",
        ),
        (
            ThemeError::Stock {
                name: "nord",
                key: "red",
            },
            "the stock theme nord does not set `red`",
        ),
    ] {
        assert_eq!(chain(&error), [said]);
    }
}

#[test]
fn a_theme_file_that_is_not_used_is_named_and_keeps_why() {
    let missing = ThemeError::File {
        name: "mine".to_owned(),
        source: Box::new(ThemeError::Missing("foreground")),
    };
    assert_eq!(
        chain(&missing),
        ["theme mine", "`foreground` is missing; a theme must set it"]
    );
    let unread = ThemeError::File {
        name: "mine".to_owned(),
        source: Box::new(unreadable()),
    };
    assert_eq!(
        chain(&unread),
        ["theme mine", "could not be read", "permission denied"]
    );
}

#[test]
fn a_built_in_theme_that_is_not_used_is_named_and_keeps_why() {
    let error = ThemeError::BuiltIn {
        name: "nord",
        source: "no background".into(),
    };
    assert_eq!(chain(&error), ["built-in theme nord", "no background"]);
}

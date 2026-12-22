use std::error::Error as _;

use flux_file::{CreateError, FileError, Format, create, read};
use flux_testdir::Scratch;

const FORMAT: Format = Format {
    migrations: &[],
    max_bytes: 1024,
};
const TEXT: &str = "# yours to change\nversion = 1\n\n[sidebar]\nwidth = 230\n";

#[test]
fn a_file_is_made_with_the_text_as_given_and_read_as_read_would() {
    let scratch = Scratch::new("create-one");
    let file = scratch.path().join("config.toml");
    let table = create(&file, TEXT, &FORMAT).unwrap_or_else(|error| panic!("{error}"));
    let on_disk = std::fs::read_to_string(&file).unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(on_disk, TEXT);
    let read_back = read(&file, &FORMAT).unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(Some(table), read_back);
}

#[test]
fn folders_that_are_missing_are_made_too() {
    let scratch = Scratch::new("create-folders");
    let file = scratch
        .path()
        .join("config")
        .join("flux")
        .join("config.toml");
    let _table = create(&file, TEXT, &FORMAT).unwrap_or_else(|error| panic!("{error}"));
    assert!(file.is_file());
}

#[test]
fn a_file_that_is_there_is_never_written_over() {
    let scratch = Scratch::with_files("create-exists", &[("config.toml", "# mine\n")]);
    let file = scratch.path().join("config.toml");
    let refused = create(&file, TEXT, &FORMAT);
    assert!(matches!(refused, Err(CreateError::Exists)), "{refused:?}");
    let on_disk = std::fs::read_to_string(&file).unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(on_disk, "# mine\n");
}

#[test]
fn text_flux_could_not_read_back_makes_no_file() {
    let scratch = Scratch::new("create-unreadable");
    let file = scratch.path().join("config.toml");
    let refused = create(&file, "[sidebar\n", &FORMAT);
    assert!(
        matches!(
            refused,
            Err(CreateError::NotReadable(FileError::NotToml { .. }))
        ),
        "{refused:?}"
    );
    assert!(!file.exists());
}

#[test]
fn a_folder_that_cannot_be_made_is_the_cause_and_no_file_is_left() {
    let scratch = Scratch::with_files("create-blocked", &[("flux", "a file, not a folder")]);
    let file = scratch.path().join("flux").join("config.toml");
    let error = match create(&file, TEXT, &FORMAT) {
        Ok(table) => panic!("made {table:?}"),
        Err(error) => error,
    };
    assert_eq!(error.to_string(), "the file could not be written");
    assert!(error.source().is_some());
}

#[test]
fn a_message_leaves_its_cause_to_the_chain() {
    let unreadable = CreateError::NotReadable(FileError::NotAFile);
    assert_eq!(
        unreadable.to_string(),
        "what was to go in the file cannot be read back"
    );
    assert_eq!(
        unreadable.source().map(ToString::to_string).as_deref(),
        Some("not a plain file")
    );
    assert_eq!(CreateError::Exists.to_string(), "a file is there already");
    assert!(CreateError::Exists.source().is_none());
}

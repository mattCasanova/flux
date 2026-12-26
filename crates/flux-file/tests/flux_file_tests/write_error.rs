use std::error::Error as _;

use flux_file::{FileError, WriteError};

#[test]
fn a_message_leaves_its_cause_to_the_chain() {
    let unread = WriteError::Unread(FileError::NotAFile);
    assert_eq!(unread.to_string(), "the file as it stands cannot be used");
    assert_eq!(
        unread.source().map(ToString::to_string).as_deref(),
        Some("not a plain file")
    );
    let unwritten = WriteError::Unwritten(std::io::Error::other("disk full"));
    assert_eq!(unwritten.to_string(), "the file could not be written");
    assert_eq!(
        unwritten.source().map(ToString::to_string).as_deref(),
        Some("disk full")
    );
}

#[test]
fn a_message_names_the_table_and_the_key_it_could_not_set() {
    assert_eq!(
        WriteError::NotATable("sidebar".to_owned()).to_string(),
        "`sidebar` in the file is not a table"
    );
    let nested = WriteError::NotAValue {
        table: Some("sidebar".to_owned()),
        key: "width".to_owned(),
    };
    assert_eq!(
        nested.to_string(),
        "`width` under [sidebar] is a table, not a value"
    );
    assert!(nested.source().is_none());
}

#[test]
fn an_older_file_says_both_versions() {
    let older = WriteError::Older {
        version: 1,
        current: 2,
    };
    assert_eq!(
        older.to_string(),
        "the file is version 1, and only one at version 2 is changed"
    );
}

#[test]
fn each_refusal_found_by_flux_says_what_is_wrong_and_has_no_cause() {
    for (error, said) in [
        (WriteError::NoFile, "there is no file to change"),
        (WriteError::ReadOnly, "the file is read-only"),
        (
            WriteError::Older {
                version: 1,
                current: 2,
            },
            "the file is version 1, and only one at version 2 is changed",
        ),
        (
            WriteError::NotATable("sidebar".to_owned()),
            "`sidebar` in the file is not a table",
        ),
    ] {
        assert_eq!(error.to_string(), said);
        assert!(error.source().is_none(), "{said}");
    }
}

#[test]
fn a_file_that_could_not_be_taken_apart_keeps_the_reason() {
    let error = WriteError::NotEditable("a stray bracket".into());
    assert_eq!(
        error.to_string(),
        "the file could not be taken apart to change it"
    );
    assert_eq!(
        error.source().map(ToString::to_string).as_deref(),
        Some("a stray bracket")
    );
}

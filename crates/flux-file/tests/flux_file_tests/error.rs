use std::error::Error;
use std::io;

use flux_file::FileError;

#[test]
fn a_file_that_cannot_be_read_keeps_the_systems_reason() {
    let error = FileError::Unreadable(io::Error::from(io::ErrorKind::PermissionDenied));
    assert_eq!(error.to_string(), "could not be read");
    let cause = error.source().expect("the cause is kept");
    assert_eq!(cause.to_string(), "permission denied");
}

#[test]
fn each_refusal_says_what_is_wrong_and_has_no_cause() {
    for (error, said) in [
        (FileError::NotAFile, "not a plain file"),
        (
            FileError::TooBig {
                bytes: 2000,
                most: 1024,
            },
            "2000 bytes, far too big: the most is 1024",
        ),
        (
            FileError::NotAVersion("\"two\"".to_owned()),
            "`version` is \"two\": it must be a whole number from 1 up, or left out",
        ),
        (
            FileError::Newer {
                version: 3,
                current: 2,
            },
            "version 3, from a newer Flux: this one reads up to version 2",
        ),
    ] {
        assert_eq!(error.to_string(), said);
        assert!(error.source().is_none(), "{said}");
    }
}

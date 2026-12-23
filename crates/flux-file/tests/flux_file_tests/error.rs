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

fn not_toml(line: Option<usize>) -> FileError {
    let source = "a = ["
        .parse::<toml::Table>()
        .expect_err("half a line is not TOML");
    FileError::NotToml { line, source }
}

#[test]
fn toml_that_does_not_parse_names_its_line_only_when_one_is_known() {
    assert_eq!(not_toml(Some(7)).to_string(), "not valid TOML (line 7)");
    assert_eq!(not_toml(None).to_string(), "not valid TOML");
}

#[test]
fn toml_that_does_not_parse_keeps_the_parsers_reason() {
    for line in [Some(7), None] {
        let error = not_toml(line);
        let FileError::NotToml { source, .. } = &error else {
            panic!("made as NotToml: {error:?}");
        };
        assert_eq!(
            error.source().map(ToString::to_string),
            Some(source.to_string())
        );
    }
}

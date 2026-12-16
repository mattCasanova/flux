//! Tests of the largest layout file that is read.

use super::*;

/// The limit is a megabyte, and it is allowed: a file of exactly
/// that many bytes is read, and one byte more is refused by size.
#[test]
fn a_file_of_the_most_bytes_is_read_and_one_more_is_not() {
    let text = busy_layout().to_toml().unwrap();
    // The layout, then a comment that fills the file out to `len`.
    let padded = |len: usize| format!("{text}#{}", "x".repeat(len - text.len() - 1));
    let read = Layout::from_toml(&padded(MAX_FILE_BYTES)).unwrap();
    let error = Layout::from_toml(&padded(MAX_FILE_BYTES + 1)).unwrap_err();
    assert_eq!(read, busy_layout());
    // The error names both sizes; its wording is free to change.
    let said = error.to_string();
    assert!(
        said.contains("1048577") && said.contains("1048576"),
        "{said}"
    );
}

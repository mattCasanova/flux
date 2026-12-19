//! What is said of a record that cannot be read.

use crate::records::Unread;

#[test]
fn an_unread_record_says_what_where_and_why() {
    let unread = Unread::new("git status", 2, b"x y", "not a kind of record git writes");
    assert_eq!(
        unread.to_string(),
        "git status could not be read: not a kind of record git writes (record 2: \"x y\")"
    );
    let long = Unread::new("a diff", 1, &[b'a'; 200], "too long");
    assert_eq!(long.record, "a".repeat(120));
}

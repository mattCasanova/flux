//! A path as git gives it, shown to a person.

use crate::path::GitPath;

#[test]
fn a_path_is_shown_on_one_line_with_its_odd_bytes_said() {
    assert_eq!(
        GitPath::new(b"new\nline\t\x1b.txt").shown(),
        "new\\nline\\t\\u{1b}.txt"
    );
    assert_eq!(
        GitPath::new(b"caf\xe9 \xc3\xa9").shown(),
        "caf\u{fffd} \u{e9}"
    );
    assert_eq!(GitPath::new(b"-n\xff").as_bytes(), b"-n\xff");
}

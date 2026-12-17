//! A path as git gives it, shown to a person.

use crate::path::GitPath;

#[test]
fn a_path_is_shown_on_one_line_with_its_odd_bytes_said() {
    assert_eq!(
        GitPath::new(b"new\nline\t\x1b.txt").unwrap().shown(),
        "new\\nline\\t\\u{1b}.txt"
    );
    assert_eq!(
        GitPath::new(b"caf\xe9 \xc3\xa9").unwrap().shown(),
        "caf\u{fffd} \u{e9}"
    );
    assert_eq!(GitPath::new(b"-n\xff").unwrap().as_bytes(), b"-n\xff");
}

/// A path is one git prints for a file in the repository: never
/// empty, from `/`, or with a `..` part, so none handed back to git
/// names a file outside the root. Dots elsewhere are a name's own.
#[test]
fn a_path_that_could_leave_the_root_is_refused() {
    let refused = [
        (&b""[..], "an empty path"),
        (b"/etc/passwd", "a path from the root of the file system"),
        (b"/", "a path from the root of the file system"),
        (b"..", "a path with a `..` part"),
        (b"../out", "a path with a `..` part"),
        (b"a/../../out", "a path with a `..` part"),
        (b"a/..", "a path with a `..` part"),
    ];
    for (bytes, why) in refused {
        assert_eq!(
            GitPath::new(bytes),
            Err(why),
            "{}",
            String::from_utf8_lossy(bytes)
        );
    }
    for bytes in [
        &b"a..b"[..],
        b"..a",
        b"a/b..",
        b"...",
        b".x/.y",
        b"nested/",
        b"-",
    ] {
        assert_eq!(GitPath::new(bytes).unwrap().as_bytes(), bytes);
    }
}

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

/// A character that turns the direction text runs in is written as
/// its escape, so a name cannot read as another.
#[test]
fn a_character_that_turns_text_is_shown_as_its_escape() {
    let name = "invoice\u{202e}txt.exe";
    assert_eq!(
        GitPath::new(name.as_bytes()).unwrap().shown(),
        "invoice\\u{202e}txt.exe"
    );
    let turns = [
        0x061c, 0x200e, 0x200f, 0x202a, 0x202b, 0x202c, 0x202d, 0x202e, 0x2066, 0x2067, 0x2068,
        0x2069,
    ];
    for code in turns {
        let c = char::from_u32(code).unwrap();
        let shown = GitPath::new(format!("a{c}b").as_bytes()).unwrap().shown();
        assert_eq!(shown, format!("a\\u{{{code:x}}}b"));
    }
    // Text that only runs right to left is its own: shown as it is.
    assert_eq!(GitPath::new("שלום".as_bytes()).unwrap().shown(), "שלום");
}

//! Counts of lines as `git diff --numstat -z` prints them, written
//! by hand.

use crate::numstat::{self, Lines, Stat};
use crate::path::GitPath;
use crate::records::End;

#[test]
fn counts_of_lines_are_read_text_binary_and_renamed() {
    let stats = numstat::parse(
        b"3\t1\ta b.txt\0-\t-\timage.png\x000\t0\t\0old\0new\0",
        End::Whole,
    )
    .unwrap();
    assert_eq!(
        stats.stats,
        vec![
            Stat {
                path: GitPath::new(b"a b.txt").unwrap(),
                from: None,
                lines: Lines::Text {
                    added: 3,
                    removed: 1
                },
            },
            Stat {
                path: GitPath::new(b"image.png").unwrap(),
                from: None,
                lines: Lines::Binary,
            },
            Stat {
                path: GitPath::new(b"new").unwrap(),
                from: Some(GitPath::new(b"old").unwrap()),
                lines: Lines::Text {
                    added: 0,
                    removed: 0
                },
            },
        ]
    );
    let cut = numstat::parse(b"1\t1\tkept\0", End::Cut).unwrap();
    assert_eq!((cut.stats.len(), cut.cut), (1, true));
    let cut_rename = numstat::parse(b"1\t1\tkept\x001\t1\t\0old\0", End::Cut).unwrap();
    assert_eq!(cut_rename.stats.len(), 1);
}

#[test]
fn a_count_git_does_not_write_is_refused() {
    let cases: [(&[u8], usize, &str); 8] = [
        (b"3\t1\0", 1, "not two counts and a path"),
        (b"x\t1\tf\0", 1, "a number that is not decimal digits"),
        (
            b"99999999999999999999999\t1\tf\0",
            1,
            "a number too large to hold",
        ),
        (b"1\t1\t\0old\0", 1, "a rename without both its paths"),
        (b"1\t1\t\0\0new\0", 1, "a rename without both its paths"),
        (
            b"1\t1\t/etc/passwd\0",
            1,
            "a path from the root of the file system",
        ),
        (b"1\t1\t\0../out\0new\0", 1, "a path with a `..` part"),
        (b"1\t1\t\0old\0a/../../out\0", 1, "a path with a `..` part"),
    ];
    for (bytes, at, why) in cases {
        let unread = numstat::parse(bytes, End::Whole).unwrap_err();
        assert_eq!((unread.at, unread.why), (at, why), "{bytes:?}");
    }
}

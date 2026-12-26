use flux_changes::{End, Lines, Stat, What, Why, counts};

use crate::path;

#[test]
fn counts_of_lines_are_read_text_binary_and_renamed() {
    let stats = counts(
        b"3\t1\ta b.txt\0-\t-\timage.png\x000\t0\t\0old\0new\0",
        End::Whole,
    );
    let stats = stats.unwrap_or_else(|unread| panic!("{unread}"));
    let read = vec![
        Stat {
            path: path("a b.txt"),
            from: None,
            lines: Lines::Text {
                added: 3,
                removed: 1,
            },
        },
        Stat {
            path: path("image.png"),
            from: None,
            lines: Lines::Binary,
        },
        Stat {
            path: path("new"),
            from: Some(path("old")),
            lines: Lines::Text {
                added: 0,
                removed: 0,
            },
        },
    ];
    assert_eq!((stats.stats, stats.cut), (read, false));
}

#[test]
fn of_counts_that_were_cut_what_was_cut_in_two_is_left_out() {
    let cut = counts(b"1\t1\tkept\0", End::Cut).unwrap_or_else(|unread| panic!("{unread}"));
    assert_eq!((cut.stats.len(), cut.cut), (1, true));
    let rename = counts(b"1\t1\tkept\x001\t1\t\0old\0", End::Cut);
    let rename = rename.unwrap_or_else(|unread| panic!("{unread}"));
    assert_eq!(rename.stats.len(), 1);
}

#[test]
fn a_count_git_does_not_write_is_refused() {
    let cases: [(&[u8], Why); 8] = [
        (b"3\t1\0", Why::NotCounts),
        (b"x\t1\tf\0", Why::NotDigits),
        (b"99999999999999999999999\t1\tf\0", Why::TooLarge),
        (b"1\t1\t\0old\0", Why::RenameShortOfPaths),
        (b"1\t1\t\0\0new\0", Why::RenameShortOfPaths),
        (b"1\t1\t/etc/passwd\0", Why::PathFromTheRoot),
        (b"1\t1\t\0../out\0new\0", Why::PathLeadsOut),
        (b"1\t1\t\0old\0a/../../out\0", Why::PathLeadsOut),
    ];
    for (bytes, why) in cases {
        let unread = counts(bytes, End::Whole).expect_err("it is refused");
        assert_eq!(
            (unread.what, unread.at, unread.why),
            (What::Counts, 1, why),
            "{bytes:?}"
        );
    }
}

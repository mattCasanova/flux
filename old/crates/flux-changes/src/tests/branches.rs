//! `git for-each-ref`'s list of local branches, written by hand.

use crate::branches::{self, Branch};
use crate::records::End;

fn branch(name: &str, current: bool, committed: usize, subject: &str) -> Branch {
    Branch {
        name: name.to_owned(),
        current,
        committed,
        subject: subject.to_owned(),
    }
}

/// Each branch in git's order, the one checked out marked, its name
/// with no `refs/heads/`, slashes kept.
#[test]
fn each_branch_is_read_in_gits_order() {
    let listed = b"refs/heads/main\0*\x001798790400\0newer\0\n\
                   refs/heads/feat/x\0 \x001797567022\0first line second line\0\n";
    let read = branches::parse(listed, End::Whole).unwrap();
    assert_eq!(
        read,
        [
            branch("main", true, 1_798_790_400, "newer"),
            branch("feat/x", false, 1_797_567_022, "first line second line"),
        ]
    );
    assert_eq!(branches::parse(b"", End::Whole).unwrap(), []);
}

/// Output cut inside a line gives the lines before it; read whole,
/// the same output is an error.
#[test]
fn a_line_cut_short_is_left_out_only_when_git_was_cut() {
    let listed = b"refs/heads/main\0*\x001\0a\0\nrefs/heads/b\0 \x002";
    let read = branches::parse(listed, End::Cut).unwrap();
    assert_eq!(read, [branch("main", true, 1, "a")]);
    let whole = branches::parse(listed, End::Whole).unwrap_err();
    assert_eq!(whole.why, "the output ends inside a record");
}

/// A subject in another encoding is read; a name that is not UTF-8
/// could not be typed, and is an error.
#[test]
fn only_a_name_must_be_utf8() {
    let read = branches::parse(b"refs/heads/a\0 \x001\0caf\xe9\0\n", End::Whole).unwrap();
    assert_eq!(read, [branch("a", false, 1, "caf\u{fffd}")]);
    let odd = branches::parse(b"refs/heads/c\xffa\0 \x001\0s\0\n", End::Whole).unwrap_err();
    assert_eq!(odd.why, "a branch name that is not UTF-8");
    let cut = branches::parse(b"refs/heads/caf\xc3\0 \x001\0s\0\n", End::Whole).unwrap_err();
    assert_eq!(cut.why, "a branch name cut inside a character");
}

/// The error names the line it could not read, counted from 1.
#[test]
fn a_line_that_cannot_be_read_is_named_by_its_place() {
    let good = "refs/heads/a\0 \x001\0s\0\n";
    let cases: [(&str, &str); 6] = [
        (
            "refs/heads/b\0 \x001\0s\n",
            "not four fields, each ending with NUL",
        ),
        (
            "refs/heads/b\0 \x001\0s\0extra\0\n",
            "not four fields, each ending with NUL",
        ),
        (
            "refs/tags/b\0 \x001\0s\0\n",
            "a ref that is not a local branch",
        ),
        (
            "refs/heads/\0 \x001\0s\0\n",
            "a ref that is not a local branch",
        ),
        (
            "refs/heads/b\0+\x001\0s\0\n",
            "a mark that is neither `*` nor a space",
        ),
        (
            "refs/heads/b\0 \0soon\0s\0\n",
            "a number that is not decimal digits",
        ),
    ];
    for (bad, why) in cases {
        let listed = format!("{good}{bad}");
        let error = branches::parse(listed.as_bytes(), End::Whole).unwrap_err();
        assert_eq!((error.at, error.why), (2, why), "{bad:?}");
    }
}

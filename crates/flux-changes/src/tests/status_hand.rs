//! `git status` output written by hand: the records real repositories
//! seldom give, and the ones git never writes, which are errors.

use crate::path::GitPath;
use crate::records::End;
use crate::status::{self, Conflict, Entry, Head, Letter, Stands, Status, Submodule};

const HASH: &str = "0123456789abcdef0123456789abcdef01234567";

/// A `1` record for `path` with `xy` and `sub`.
fn ordinary(xy: &str, sub: &str, path: &str) -> String {
    format!("1 {xy} {sub} 100644 100644 100644 {HASH} {HASH} {path}\0")
}

fn read(text: &str) -> Status {
    status::parse(text.as_bytes(), End::Whole).unwrap()
}

fn refused(text: &str, end: End) -> (usize, &'static str) {
    let unread = status::parse(text.as_bytes(), end).unwrap_err();
    assert_eq!(unread.what, "git status");
    (unread.at, unread.why)
}

#[test]
fn nothing_printed_is_nothing_changed() {
    assert_eq!(
        read(""),
        Status {
            head: None,
            entries: Vec::new(),
            cut: false
        }
    );
}

#[test]
fn the_branch_headers_give_the_head_and_others_are_passed_over() {
    let head = |oid: &str, head: &str| {
        let text =
            format!("# branch.oid {oid}\0# branch.head {head}\0# branch.ab +1 -2\0# stash 3\0");
        read(&text).head.unwrap()
    };
    assert_eq!(head(HASH, "main"), Head::Branch("main".to_owned()));
    assert_eq!(head("(initial)", "trunk"), Head::Unborn("trunk".to_owned()));
    assert_eq!(
        head(HASH, "(detached)"),
        Head::Detached("0123456".to_owned())
    );
    let half = status::parse(b"# branch.head main\0", End::Whole).unwrap_err();
    assert_eq!(
        half.why,
        "the branch without its commit, or the commit without its branch"
    );
    let text = "# branch.oid (initial)\0# branch.head (detached)\0";
    let nothing = status::parse(text.as_bytes(), End::Whole).unwrap_err();
    assert_eq!(nothing.why, "a detached head with no commit");
}

/// Every letter git writes for a side of a change.
#[test]
fn every_change_letter_git_writes_is_read() {
    let text = ordinary("M.", "N...", "m")
        + &ordinary(".T", "N...", "t")
        + &ordinary("A.", "N...", "a")
        + &ordinary(".D", "N...", "d")
        + &format!("2 R. N... 100644 100644 100644 {HASH} {HASH} R90 r\0from-r\0")
        + &format!("2 C. N... 100644 100644 100644 {HASH} {HASH} C75 c\0from-c\0");
    let stands: Vec<Stands> = read(&text)
        .entries
        .iter()
        .map(|entry| entry.stands)
        .collect();
    assert_eq!(
        stands,
        [
            Stands::Staged(Letter::Modified),
            Stands::Changed(Letter::TypeChanged),
            Stands::Staged(Letter::Added),
            Stands::Changed(Letter::Deleted),
            Stands::Staged(Letter::Renamed),
            Stands::Staged(Letter::Copied),
        ]
    );
}

/// Every pair of letters git writes for a file a merge left in
/// conflict.
#[test]
fn every_kind_of_conflict_is_read() {
    let text = ["DD", "AU", "UD", "UA", "DU", "AA", "UU"]
        .map(|xy| format!("u {xy} N... 100644 100644 100644 100644 {HASH} {HASH} {HASH} {xy}\0"))
        .concat();
    let stands: Vec<Stands> = read(&text)
        .entries
        .iter()
        .map(|entry| entry.stands)
        .collect();
    assert_eq!(
        stands,
        [
            Conflict::BothDeleted,
            Conflict::AddedByUs,
            Conflict::DeletedByThem,
            Conflict::AddedByThem,
            Conflict::DeletedByUs,
            Conflict::BothAdded,
            Conflict::BothModified,
        ]
        .map(Stands::Conflicted)
    );
}

#[test]
fn a_path_runs_to_its_nul_spaces_and_all() {
    let text = ordinary("M.", "N...", "a b  c.txt") + &ordinary(".M", "S.MU", "sub");
    let entries = read(&text).entries;
    assert_eq!(entries[0].path, GitPath::new(b"a b  c.txt").unwrap());
    assert_eq!(entries[0].stands, Stands::Staged(Letter::Modified));
    assert_eq!(
        entries[1].submodule,
        Some(Submodule {
            commit_changed: false,
            tracked_changes: true,
            untracked_files: true,
        })
    );
}

#[test]
fn a_rename_takes_the_next_record_as_where_it_came_from() {
    let text = format!(
        "2 RM N... 100644 100644 100644 {HASH} {HASH} R87 to.txt\0from.txt\0? new\0! ignored\0"
    );
    assert_eq!(
        read(&text).entries,
        vec![
            Entry {
                path: GitPath::new(b"to.txt").unwrap(),
                from: Some(GitPath::new(b"from.txt").unwrap()),
                stands: Stands::Both {
                    staged: Letter::Renamed,
                    changed: Letter::Modified,
                },
                submodule: None,
            },
            Entry {
                path: GitPath::new(b"new").unwrap(),
                from: None,
                stands: Stands::Untracked,
                submodule: None,
            },
            Entry {
                path: GitPath::new(b"ignored").unwrap(),
                from: None,
                stands: Stands::Ignored,
                submodule: None,
            },
        ]
    );
}

#[test]
fn a_record_git_does_not_write_is_refused_and_named() {
    let cases: [(String, &str); 15] = [
        ("x what\0".to_owned(), "not a kind of record git writes"),
        ("\0".to_owned(), "not a kind of record git writes"),
        ("1 .M N... 100644\0".to_owned(), "too few fields"),
        ("1.M N...\0".to_owned(), "no space after the kind of record"),
        (
            ordinary("Z.", "N...", "a"),
            "a change letter git does not write",
        ),
        (ordinary("..", "N...", "a"), "a change on neither side"),
        (ordinary("M", "N...", "a"), "XY is not two letters"),
        (
            ordinary(".M", "SX..", "a"),
            "a submodule flag git does not write",
        ),
        (
            ordinary(".M", "N..", "a"),
            "a submodule field git does not write",
        ),
        (
            format!("1 .M N... 100648 100644 100644 {HASH} {HASH} a\0"),
            "a mode that is not octal digits",
        ),
        (
            format!("u ZZ N... 100644 100644 100644 100644 {HASH} {HASH} {HASH} a\0"),
            "a kind of conflict git does not write",
        ),
        ("? \0".to_owned(), "an empty path"),
        (
            "? /etc/passwd\0".to_owned(),
            "a path from the root of the file system",
        ),
        (ordinary(".M", "N...", "../out"), "a path with a `..` part"),
        (
            format!("2 R. N... 100644 100644 100644 {HASH} {HASH} R100 in\0a/../..\0"),
            "a path with a `..` part",
        ),
    ];
    for (text, why) in cases {
        assert_eq!(refused(&text, End::Whole), (1, why), "{text:?}");
    }
    let unread = status::parse(b"? fine\0? broken", End::Whole).unwrap_err();
    assert_eq!(
        (unread.at, unread.why, unread.record.as_str()),
        (2, "the output ends inside a record", "? broken")
    );
}

#[test]
fn a_rename_score_must_be_r_or_c_and_a_number() {
    for score in ["R", "X50", "Rten"] {
        let text = format!("2 R. N... 100644 100644 100644 {HASH} {HASH} {score} to\0from\0");
        assert_eq!(
            refused(&text, End::Whole).1,
            "a rename's score is not R or C and a number"
        );
    }
    let unended = format!("2 R. N... 100644 100644 100644 {HASH} {HASH} R100 to\0");
    assert_eq!(
        refused(&unended, End::Whole),
        (1, "a rename with no path it came from")
    );
}

#[test]
fn of_output_that_was_cut_the_record_cut_in_two_is_left_out() {
    let whole = ordinary(".M", "N...", "kept");
    let cut = status::parse(format!("{whole}? cut-off-na").as_bytes(), End::Cut).unwrap();
    assert_eq!(cut.entries.len(), 1);
    assert!(cut.cut);
    let rename = format!("{whole}2 R. N... 100644 100644 100644 {HASH} {HASH} R100 to\0");
    let cut = status::parse(rename.as_bytes(), End::Cut).unwrap();
    assert_eq!(cut.entries.len(), 1, "the rename lost its second path");
}

/// The headers come first: output cut before both were read has no
/// head, and says it was cut. Whole, a lone header is refused.
#[test]
fn of_output_cut_before_the_branch_was_whole_the_head_is_not_known() {
    let oid = format!("# branch.oid {HASH}\0");
    for text in [format!("{oid}# branch.he"), oid.clone(), "# bra".to_owned()] {
        let cut = status::parse(text.as_bytes(), End::Cut).unwrap();
        assert_eq!(
            cut,
            Status {
                head: None,
                entries: Vec::new(),
                cut: true
            },
            "{text:?}"
        );
    }
    assert_eq!(
        refused(&oid, End::Whole),
        (
            0,
            "the branch without its commit, or the commit without its branch"
        )
    );
}

#[test]
fn each_side_of_where_a_file_stands_is_told() {
    let both = Stands::Both {
        staged: Letter::Added,
        changed: Letter::Deleted,
    };
    assert_eq!(
        (both.staged(), both.changed()),
        (Some(Letter::Added), Some(Letter::Deleted))
    );
    assert_eq!(Stands::Untracked.staged(), None);
}

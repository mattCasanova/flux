use flux_changes::{Conflict, End, Entry, Letter, Stands, Status, Unread, What, Why, status};

use crate::{HASH, ordinary, path};

fn read(text: &str) -> Status {
    status(text.as_bytes(), End::Whole).unwrap_or_else(|unread| panic!("{unread}"))
}

fn stands(text: &str) -> Vec<Stands> {
    let entries = read(text).entries;
    entries.iter().map(|entry| entry.stands).collect()
}

fn refused(text: &str, end: End) -> (usize, Why) {
    let unread = status(text.as_bytes(), end).expect_err("it is refused");
    assert_eq!(unread.what, What::Status);
    (unread.at, unread.why)
}

#[test]
fn nothing_printed_is_nothing_changed() {
    let nothing = Status {
        entries: Vec::new(),
        cut: false,
    };
    assert_eq!(read(""), nothing);
}

#[test]
fn every_header_is_passed_over() {
    let text = format!(
        "# branch.oid {HASH}\0# branch.head main\0# branch.ab +1 -2\0# stash 3\0#\0? new\0"
    );
    assert_eq!(stands(&text), [Stands::Untracked]);
}

#[test]
fn every_change_letter_git_writes_is_read() {
    let text = [
        ordinary("M.", "N...", "m"),
        ordinary(".T", "N...", "t"),
        ordinary("A.", "N...", "a"),
        ordinary(".D", "N...", "d"),
        format!("2 R. N... 100644 100644 100644 {HASH} {HASH} R90 r\0from-r\0"),
        format!("2 C. N... 100644 100644 100644 {HASH} {HASH} C75 c\0from-c\0"),
    ]
    .concat();
    let read = [
        Stands::Staged(Letter::Modified),
        Stands::Changed(Letter::TypeChanged),
        Stands::Staged(Letter::Added),
        Stands::Changed(Letter::Deleted),
        Stands::Staged(Letter::Renamed),
        Stands::Staged(Letter::Copied),
    ];
    assert_eq!(stands(&text), read);
}

#[test]
fn every_kind_of_conflict_is_read() {
    let text = ["DD", "AU", "UD", "UA", "DU", "AA", "UU"]
        .map(|xy| format!("u {xy} N... 100644 100644 100644 100644 {HASH} {HASH} {HASH} {xy}\0"))
        .concat();
    let read = [
        Conflict::BothDeleted,
        Conflict::AddedByUs,
        Conflict::DeletedByThem,
        Conflict::AddedByThem,
        Conflict::DeletedByUs,
        Conflict::BothAdded,
        Conflict::BothModified,
    ];
    assert_eq!(stands(&text), read.map(Stands::Conflicted));
}

#[test]
fn a_path_runs_to_its_nul_spaces_and_all() {
    let text = [
        ordinary("M.", "N...", "a b  c.txt"),
        ordinary(".M", "S.MU", "sub"),
    ]
    .concat();
    let entries = read(&text).entries;
    let paths: Vec<_> = entries.iter().map(|entry| entry.path.clone()).collect();
    assert_eq!(paths, [path("a b  c.txt"), path("sub")]);
}

#[test]
fn a_rename_takes_the_next_record_as_where_it_came_from() {
    let text =
        format!("2 RM N... 100644 100644 100644 {HASH} {HASH} R87 to.txt\0from.txt\0? new\0");
    let entries = vec![
        Entry {
            path: path("to.txt"),
            from: Some(path("from.txt")),
            stands: Stands::Both {
                staged: Letter::Renamed,
                changed: Letter::Modified,
            },
        },
        Entry {
            path: path("new"),
            from: None,
            stands: Stands::Untracked,
        },
    ];
    assert_eq!(read(&text).entries, entries);
}

#[test]
fn a_record_git_does_not_write_is_refused_and_named() {
    let cases = [
        ("x what\0".to_owned(), Why::NoSuchRecord),
        ("\0".to_owned(), Why::NoSuchRecord),
        // Flux asks for no ignored files, so git writes none.
        ("! ignored\0".to_owned(), Why::NoSuchRecord),
        ("1 .M N... 100644\0".to_owned(), Why::TooFewFields),
        ("1.M N...\0".to_owned(), Why::NoSpace),
        (ordinary("Z.", "N...", "a"), Why::NoSuchLetter),
        (ordinary("..", "N...", "a"), Why::NoChange),
        (ordinary("M", "N...", "a"), Why::NotTwoLetters),
        (ordinary(".M", "SX..", "a"), Why::NoSuchSubmodule),
        (ordinary(".M", "N..", "a"), Why::NoSuchSubmodule),
        (ordinary(".M", "SCMUU", "a"), Why::NoSuchSubmodule),
        (
            format!("1 .M N... 100648 100644 100644 {HASH} {HASH} a\0"),
            Why::NotAMode,
        ),
        (
            format!("1 .M N... 100644 100644 100644 {HASH} xyz a\0"),
            Why::NotAHash,
        ),
        (
            format!("u ZZ N... 100644 100644 100644 100644 {HASH} {HASH} {HASH} a\0"),
            Why::NoSuchConflict,
        ),
        ("? \0".to_owned(), Why::EmptyPath),
        ("? /etc/passwd\0".to_owned(), Why::PathFromTheRoot),
        (ordinary(".M", "N...", "../out"), Why::PathLeadsOut),
        (
            format!("2 R. N... 100644 100644 100644 {HASH} {HASH} R100 in\0a/../..\0"),
            Why::PathLeadsOut,
        ),
    ];
    for (text, why) in cases {
        assert_eq!(refused(&text, End::Whole), (1, why), "{text:?}");
    }
    assert_eq!(
        refused("? fine\0? broken", End::Whole),
        (2, Why::EndsInARecord)
    );
}

#[test]
fn a_rename_score_must_be_r_or_c_and_a_number() {
    for score in ["R", "X50", "Rten"] {
        let text = format!("2 R. N... 100644 100644 100644 {HASH} {HASH} {score} to\0from\0");
        assert_eq!(refused(&text, End::Whole), (1, Why::NotAScore));
    }
    let unended = format!("2 R. N... 100644 100644 100644 {HASH} {HASH} R100 to\0");
    assert_eq!(refused(&unended, End::Whole), (1, Why::RenameFromNowhere));
}

#[test]
fn of_output_that_was_cut_the_record_cut_in_two_is_left_out() {
    let whole = ordinary(".M", "N...", "kept");
    let read = |text: String| {
        let cut = status(text.as_bytes(), End::Cut).unwrap_or_else(|unread| panic!("{unread}"));
        (cut.entries.len(), cut.cut)
    };
    assert_eq!(read(format!("{whole}? cut-off-na")), (1, true));
    // The rename lost its second path.
    let rename = format!("{whole}2 R. N... 100644 100644 100644 {HASH} {HASH} R100 to\0");
    assert_eq!(read(rename), (1, true));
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
    assert_eq!(Stands::Staged(Letter::Added).changed(), None);
}

// What git prints is the names of a person's files, and an error may be
// logged.
#[test]
fn an_error_holds_nothing_git_printed() {
    let unread = status(b"? a-secret-name\0x a-secret-name\0", End::Whole);
    let unread: Unread = unread.expect_err("it is refused");
    assert_eq!(
        unread.to_string(),
        "git status could not be read: not a kind of record git writes, at record 2"
    );
    assert!(!format!("{unread:?}").contains("secret"));
}

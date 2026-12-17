//! The summary of a repository's changes, from real repositories; the
//! config's filter drivers, written by hand.

use std::ffi::OsString;
use std::time::Duration;

use flux_changes::numstat::Lines;
use flux_changes::records::{End, Unread};
use flux_changes::status::Head;

use super::repo::Repo;
use crate::changes::AskError;
use crate::changes::calls::filters_of;
use crate::changes::summary::Totals;

const fn text(added: usize, removed: usize) -> Lines {
    Lines::Text { added, removed }
}

#[test]
fn each_file_is_counted_on_each_side_and_the_counts_summed() {
    let repo = Repo::new("summary");
    repo.write("both.txt", "1\n2\n3\n");
    repo.write("staged.bin", b"\0one");
    repo.commit_all("first");
    repo.write("both.txt", "1\n2\n3\n4\n5\n");
    repo.write("staged.bin", b"\0two");
    repo.git(&["add", "both.txt", "staged.bin"]);
    repo.write("both.txt", "2\n3\n4\n5\n");
    repo.write("new.txt", "new\n");

    let changes = repo.flux_git().changes(&repo.git_root()).unwrap();
    assert_eq!(changes.root.path(), repo.root());
    let counted: Vec<(String, Option<Lines>, Option<Lines>)> = changes
        .files
        .iter()
        .map(|file| (file.entry.path.shown(), file.staged, file.changed))
        .collect();
    assert_eq!(
        counted,
        vec![
            ("both.txt".to_owned(), Some(text(2, 0)), Some(text(0, 1))),
            ("staged.bin".to_owned(), Some(Lines::Binary), None),
            ("new.txt".to_owned(), None, None),
        ]
    );
    assert_eq!(
        changes.totals,
        Totals {
            files: 3,
            added: 2,
            removed: 1
        }
    );
    assert_eq!(changes.head, Head::Branch("main".to_owned()));
    assert!(changes.filters_off.is_empty() && !changes.cut);
}

#[test]
fn a_branch_with_no_commit_and_a_detached_head_are_named() {
    let repo = Repo::new("summary-heads");
    repo.write("a.txt", "a\n");
    repo.git(&["add", "a.txt"]);
    let unborn = repo.flux_git().changes(&repo.git_root()).unwrap();
    assert_eq!(unborn.head, Head::Unborn("main".to_owned()));
    assert_eq!(unborn.files[0].staged, Some(text(1, 0)));
    repo.git(&["commit", "-q", "-m", "first"]);
    repo.git(&["checkout", "-q", "--detach"]);
    let commit = String::from_utf8(repo.git(&["rev-parse", "HEAD"])).unwrap();
    let detached = repo.flux_git().changes(&repo.git_root()).unwrap();
    assert_eq!(
        detached.head,
        Head::Detached(commit.chars().take(7).collect())
    );
}

#[test]
fn only_the_repository_s_own_filter_drivers_are_named() {
    let listed = b"global\0filter.lfs.clean\0system\0filter.sys.process\0local\0filter.lfs.clean\0\
                   local\0filter.with.dots.smudge\0worktree\0filter.tree.process\0local\0filter.lfs.required\0";
    let names = filters_of(listed, End::Whole).unwrap();
    assert_eq!(names, ["lfs", "tree", "with.dots"].map(OsString::from));
    assert_eq!(filters_of(b"", End::Whole).unwrap(), Vec::<OsString>::new());
    let odd = filters_of(b"local\0", End::Whole).unwrap_err();
    assert_eq!(odd.why, "a scope with no key after it");
    let bad = filters_of(b"local\0filter.clean\0", End::Whole).unwrap_err();
    assert_eq!(bad.why, "a key that is not `filter.<name>.<key>`");
}

#[test]
fn each_error_says_what_failed() {
    let unread = Unread::new("git status", 2, b"x y", "not a kind of record git writes");
    let said: Vec<String> = [
        AskError::NoGit("/no/git".into()),
        AskError::Broken {
            what: "git status",
            error: "no sockets".to_owned(),
        },
        AskError::TimedOut {
            what: "git diff-files",
            limit: Duration::from_millis(2500),
        },
        AskError::Failed {
            what: "git status",
            code: Some(128),
            stderr: "fatal: detected dubious ownership".to_owned(),
        },
        AskError::Unread(unread),
        AskError::NoBranch,
        AskError::NoSuchChange("a.txt".to_owned()),
    ]
    .iter()
    .map(ToString::to_string)
    .collect();
    assert_eq!(
        said,
        [
            "git is not installed (no program /no/git)",
            "git status could not be run: no sockets",
            "git diff-files took longer than 2.5 seconds and was stopped",
            "git status failed (exit code 128): fatal: detected dubious ownership",
            "git status could not be read: not a kind of record git writes (record 2: \"x y\")",
            "git status gave no branch",
            "a.txt has no change on that side",
        ]
    );
}

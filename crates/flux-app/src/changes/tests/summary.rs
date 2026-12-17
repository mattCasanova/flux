//! The summary of a repository's changes, from real repositories.

use std::time::Duration;

use flux_changes::numstat::Lines;
use flux_changes::path::GitPath;
use flux_changes::records::Unread;
use flux_changes::status::Head;

use super::repo::Repo;
use crate::changes::AskError;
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

/// The lines 1 to 20, one to a line, and `more` after them.
fn twenty_lines(more: &str) -> String {
    let lines: Vec<String> = (1..=20).map(|n| n.to_string()).collect();
    lines.join("\n") + "\n" + more
}

/// A file moved in the tree, with a line added, and the move told to
/// git (`git add -N`): status lists a rename, and its count is of the
/// rename, not of a new file.
#[test]
fn a_rename_in_the_tree_is_counted_as_a_rename() {
    let repo = Repo::new("summary-tree-rename");
    repo.write("a.txt", twenty_lines(""));
    repo.commit_all("first");
    std::fs::remove_file(repo.root().join("a.txt")).unwrap();
    repo.write("b.txt", twenty_lines("21\n"));
    repo.git(&["add", "-N", "b.txt"]);
    let changes = repo.flux_git().changes(&repo.git_root()).unwrap();
    let [file] = &changes.files[..] else {
        panic!("{:?}", changes.files)
    };
    let from = file.entry.from.as_ref().map(GitPath::shown);
    assert_eq!(
        (file.entry.path.shown(), from, file.changed),
        (
            "b.txt".to_owned(),
            Some("a.txt".to_owned()),
            Some(text(1, 0))
        )
    );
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

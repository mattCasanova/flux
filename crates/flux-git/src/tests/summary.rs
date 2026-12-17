//! The summary of a repository's changes, from real repositories,
//! and from a fake git where real git does not give the case.

use std::time::Duration;

use flux_changes::numstat::Lines;
use flux_changes::path::GitPath;
use flux_changes::records::Unread;
use flux_changes::status::Head;
use log::Level;

use super::repo::{ROOM, Repo};
use crate::AskError;
use crate::summary::{Changes, Count, Totals};

const fn text(added: usize, removed: usize) -> Count {
    Count::Lines(Lines::Text { added, removed })
}

/// Each file's path, and its count staged and in the tree.
fn counts(changes: &Changes) -> Vec<(String, Count, Count)> {
    changes
        .files
        .iter()
        .map(|file| (file.entry.path.shown(), file.staged, file.changed))
        .collect()
}

/// The one file the repository lists: its path, the path it came
/// from, and its counts staged and in the tree.
fn one_file(repo: &Repo) -> (String, Option<String>, Count, Count) {
    let changes = repo.flux_git().changes(&repo.git_root()).unwrap();
    let [file] = &changes.files[..] else {
        panic!("{:?}", changes.files)
    };
    let from = file.entry.from.as_ref().map(GitPath::shown);
    (file.entry.path.shown(), from, file.staged, file.changed)
}

/// The lines logged at warn.
fn warned(logged: &[(Level, String)]) -> Vec<&str> {
    logged
        .iter()
        .filter(|(level, _)| *level == Level::Warn)
        .map(|(_, line)| line.as_str())
        .collect()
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
    assert_eq!(
        counts(&changes),
        vec![
            ("both.txt".to_owned(), text(2, 0), text(0, 1)),
            (
                "staged.bin".to_owned(),
                Count::Lines(Lines::Binary),
                Count::Uncounted
            ),
            ("new.txt".to_owned(), Count::Uncounted, Count::Uncounted),
        ]
    );
    assert_eq!(
        changes.totals,
        Totals {
            files: 3,
            added: 2,
            removed: 1,
            // The binary file and the untracked one.
            left_out: 2,
        }
    );
    assert_eq!(changes.head, Some(Head::Branch("main".to_owned())));
    assert!(changes.filters_off.is_empty() && !changes.cut);
}

#[test]
fn a_branch_with_no_commit_and_a_detached_head_are_named() {
    let repo = Repo::new("summary-heads");
    repo.write("a.txt", "a\n");
    repo.git(&["add", "a.txt"]);
    let unborn = repo.flux_git().changes(&repo.git_root()).unwrap();
    assert_eq!(unborn.head, Some(Head::Unborn("main".to_owned())));
    assert_eq!(unborn.files[0].staged, text(1, 0));
    repo.git(&["commit", "-q", "-m", "first"]);
    repo.git(&["checkout", "-q", "--detach"]);
    let commit = String::from_utf8(repo.git(&["rev-parse", "HEAD"])).unwrap();
    let detached = repo.flux_git().changes(&repo.git_root()).unwrap();
    assert_eq!(
        detached.head,
        Some(Head::Detached(commit.chars().take(7).collect()))
    );
}

/// git prints the branch first. Output cut before it is said to be
/// cut, with no branch, and is not a status with no branch.
#[test]
fn a_status_cut_before_the_branch_is_said_to_be_cut() {
    let repo = Repo::new("summary-cut-branch");
    let hash = "0".repeat(40);
    let script = format!(
        r#"case " $* " in
  *" status "*) printf '# branch.oid {hash}\000# branch.head main\000' ;;
  *) ;;
esac"#
    );
    let root = repo.git_root();
    for cap in [5, 60] {
        let git = repo.fake_git(&script, ROOM).most_output(cap);
        let changes = git.changes(&root).unwrap();
        assert_eq!(
            (changes.head, changes.files.len(), changes.cut),
            (None, 0, true),
            "cut at {cap} bytes"
        );
    }
    // Whole, and with no branch: that is what is said.
    let silent = repo.fake_git("true", ROOM);
    assert_eq!(silent.changes(&root).unwrap_err(), AskError::NoBranch);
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
    let (path, from, _, changed) = one_file(&repo);
    assert_eq!(
        (path, from, changed),
        ("b.txt".to_owned(), Some("a.txt".to_owned()), text(1, 0))
    );
}

/// A file whose lines are counted on one side and not on the other
/// (binary there) is in the sums in part: left out.
#[test]
fn the_sums_say_how_many_files_they_leave_out() {
    let repo = Repo::new("summary-left-out");
    repo.write("half.txt", "1\n");
    repo.write("whole.txt", "1\n");
    repo.commit_all("first");
    repo.write("half.txt", "1\n2\n");
    repo.git(&["add", "half.txt"]);
    repo.write("half.txt", b"\0binary now");
    repo.write("whole.txt", "1\n2\n");
    let changes = repo.flux_git().changes(&repo.git_root()).unwrap();
    assert_eq!(
        changes.totals,
        Totals {
            files: 2,
            added: 2,
            removed: 0,
            left_out: 1,
        }
    );
}

/// A rename is staged, and the file changed again in the tree: the
/// rename is the staged side's alone, and the tree's count is of a
/// change to `b.txt`, which git pairs with nothing.
#[test]
fn a_staged_rename_changed_again_in_the_tree_is_counted_on_each_side() {
    let repo = Repo::new("summary-rename-both");
    repo.write("a.txt", twenty_lines(""));
    repo.commit_all("first");
    repo.git(&["mv", "a.txt", "b.txt"]);
    repo.write("b.txt", twenty_lines("21\n"));
    repo.git(&["add", "b.txt"]);
    repo.write("b.txt", twenty_lines("21\n22\n23\n"));
    let (_, from, staged, changed) = one_file(&repo);
    assert_eq!(
        (from, staged, changed),
        (Some("a.txt".to_owned()), text(1, 0), text(2, 0))
    );
}

/// Two files moved in the tree (`a.txt` to `b.txt`, `c.txt` to
/// `d.txt`), with a line added to each and the moves told to git, an
/// untracked file beside them, and the two rename limits set: past a
/// limit of one, git pairs neither move.
/// Each file's count in the tree, and how many files the sums leave
/// out.
fn two_moves(name: &str, status_limit: &str, diff_limit: &str) -> (Vec<(String, Count)>, usize) {
    let repo = Repo::new(name);
    let moves = [("a.txt", "b.txt", ""), ("c.txt", "d.txt", "x\n")];
    for (from, _, start) in moves {
        repo.write(from, format!("{start}{}", twenty_lines("")));
    }
    repo.commit_all("first");
    for (from, to, start) in moves {
        std::fs::remove_file(repo.root().join(from)).unwrap();
        repo.write(to, format!("{start}{}", twenty_lines("21\n")));
        repo.git(&["add", "-N", to]);
    }
    repo.write("untracked.txt", "new\n");
    repo.git(&["config", "status.renameLimit", status_limit]);
    repo.git(&["config", "diff.renameLimit", diff_limit]);
    let changes = repo.flux_git().changes(&repo.git_root()).unwrap();
    let counts = changes
        .files
        .iter()
        .map(|file| (file.entry.path.shown(), file.changed))
        .collect();
    (counts, changes.totals.left_out)
}

/// Where the repository's config has status pass over renames that
/// the count finds, status lists each file moved away, and the count
/// has no row for it; and it lists each new path as new, where the
/// count is of a rename (`+1 -0`), not of a new file. Neither number
/// is of what is shown: each is missing, not "nothing to count".
#[test]
fn a_change_git_listed_and_did_not_count_is_said_to_be_missing() {
    assert_eq!(
        two_moves("summary-missing", "1", "1000"),
        (
            vec![
                ("a.txt".to_owned(), Count::Missing),
                ("b.txt".to_owned(), Count::Missing),
                ("c.txt".to_owned(), Count::Missing),
                ("d.txt".to_owned(), Count::Missing),
                ("untracked.txt".to_owned(), Count::Uncounted),
            ],
            5
        )
    );
}

/// The other way round, status lists each move as a rename, and the
/// count has the new path as a new file of 21 or 22 lines: missing.
#[test]
fn a_rename_git_listed_and_counted_as_a_new_file_is_said_to_be_missing() {
    assert_eq!(
        two_moves("summary-missing-other-way", "1000", "1"),
        (
            vec![
                ("b.txt".to_owned(), Count::Missing),
                ("d.txt".to_owned(), Count::Missing),
                ("untracked.txt".to_owned(), Count::Uncounted),
            ],
            3
        )
    );
}

/// Mid-merge, git counts a file in conflict twice in the tree (the
/// unmerged pair as `0 0`, then the tree against its side): it has
/// no count, and nothing is logged. A file the merge staged cleanly
/// is counted.
#[test]
fn a_file_in_conflict_has_no_count_and_its_two_rows_are_not_a_fault() {
    let repo = Repo::new("summary-conflict");
    repo.write("f.txt", "1\n2\n3\n");
    repo.write("h.txt", "1\n");
    repo.commit_all("base");
    repo.git(&["checkout", "-q", "-b", "other"]);
    repo.write("f.txt", "1\nother\n3\n");
    repo.write("h.txt", "1\n2\n");
    repo.commit_all("other");
    repo.git(&["checkout", "-q", "main"]);
    repo.write("f.txt", "1\nmain\n3\n");
    repo.commit_all("main");
    let merged = repo.plain_git_in(repo.root(), &["merge", "-q", "other"]);
    assert!(!merged.status.success(), "the merge stops in conflict");
    let (changes, logged) =
        flux_testlog::logged(|| repo.flux_git().changes(&repo.git_root()).unwrap());
    assert_eq!(
        counts(&changes),
        [
            ("h.txt".to_owned(), text(1, 0), Count::Uncounted),
            ("f.txt".to_owned(), Count::Uncounted, Count::Uncounted),
        ]
    );
    assert_eq!(changes.totals.left_out, 1);
    assert_eq!(warned(&logged), Vec::<&str>::new());
}

/// Counts cut at the cap make the whole cut, though the list is not:
/// a file whose count was cut off has none.
#[test]
fn counts_cut_at_the_cap_are_said_to_be_cut() {
    let repo = Repo::new("summary-cut-counts");
    let hash = "0".repeat(40);
    let long = "x".repeat(400);
    let script = format!(
        r#"case " $* " in
  *" status "*) printf '# branch.oid {hash}\000# branch.head main\0001 .M N... 100644 100644 100644 {hash} {hash} f.txt\000' ;;
  *" diff-files "*) printf '1\t0\tf.txt\0001\t1\t{long}\000' ;;
  *) ;;
esac"#
    );
    let git = repo.fake_git(&script, ROOM).most_output(300);
    let changes = git.changes(&repo.git_root()).unwrap();
    assert_eq!((changes.files[0].changed, changes.cut), (text(1, 0), true));
}

/// git counts each path once. A second row for one is logged, and
/// the first count is kept.
#[test]
fn a_path_counted_twice_keeps_its_first_count_and_is_logged() {
    let repo = Repo::new("summary-twice");
    let hash = "0".repeat(40);
    let script = format!(
        r#"case " $* " in
  *" status "*) printf '# branch.oid {hash}\000# branch.head main\0001 .M N... 100644 100644 100644 {hash} {hash} f.txt\000' ;;
  *" diff-files "*) printf '1\t0\tf.txt\0005\t5\tf.txt\000' ;;
  *) ;;
esac"#
    );
    let git = repo.fake_git(&script, ROOM);
    let root = repo.git_root();
    let (changes, logged) = flux_testlog::logged(|| git.changes(&root).unwrap());
    assert_eq!(changes.files[0].changed, text(1, 0));
    assert_eq!(
        warned(&logged),
        ["changes: git counted f.txt twice; the first count is kept"]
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
        AskError::OwnRepository("nested/".to_owned()),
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
            "nested/ is a repository of its own: its changes are not this one's",
        ]
    );
}

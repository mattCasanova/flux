//! Diffs asked of real repositories, made in each test, and read.

use flux_changes::diff::{Body, FileChange, FileDiff, Kind, MOST_LINES, Mode};
use flux_changes::status::Entry;

use super::repo::Repo;
use crate::AskError;
use crate::calls::Side;

/// The entry `git status` gave for `path`.
fn listed(repo: &Repo, path: &str) -> Entry {
    let status = repo.flux_git().status(&repo.git_root()).unwrap();
    status
        .entries
        .into_iter()
        .find(|entry| entry.path.as_bytes() == path.as_bytes())
        .unwrap_or_else(|| panic!("{path} is not listed"))
}

fn diff_of(repo: &Repo, path: &str, side: Side) -> FileDiff {
    repo.flux_git()
        .diff(&repo.git_root(), &listed(repo, path), side)
        .unwrap()
}

/// Each line of every hunk as its mark, its two numbers and its text.
fn lines(diff: &FileDiff) -> Vec<(char, Option<usize>, Option<usize>, String)> {
    let mut all = Vec::new();
    for part in &diff.parts {
        let Body::Hunks(hunks) = &part.body else {
            continue;
        };
        for line in hunks.iter().flat_map(|hunk| &hunk.lines) {
            let mark = match line.kind {
                Kind::Context => ' ',
                Kind::Added => '+',
                Kind::Removed => '-',
            };
            all.push((mark, line.old, line.new, line.text.clone()));
        }
    }
    all
}

/// The lines, each ended with a newline.
fn numbered<T: std::fmt::Display>(lines: impl IntoIterator<Item = T>) -> String {
    let lines: Vec<String> = lines.into_iter().map(|line| line.to_string()).collect();
    lines.join("\n") + "\n"
}

#[test]
fn a_changed_line_is_shown_with_three_lines_around_it_on_each_side() {
    let repo = Repo::new("diff-sides");
    let ten: Vec<String> = (1..=10).map(|n| format!("line {n}")).collect();
    let ten: Vec<&str> = ten.iter().map(String::as_str).collect();
    repo.write("f.txt", numbered(&ten));
    repo.commit_all("ten lines");
    let mut staged = ten.clone();
    staged[4] = "line five, staged";
    repo.write("f.txt", numbered(&staged));
    repo.git(&["add", "f.txt"]);
    let mut changed = staged.clone();
    changed[5] = "line six, changed";
    repo.write("f.txt", numbered(&changed));

    let staged_diff = diff_of(&repo, "f.txt", Side::Staged);
    let around = |n: usize| (' ', Some(n), Some(n), format!("line {n}"));
    assert_eq!(
        lines(&staged_diff),
        vec![
            around(2),
            around(3),
            around(4),
            ('-', Some(5), None, "line 5".to_owned()),
            ('+', None, Some(5), "line five, staged".to_owned()),
            around(6),
            around(7),
            around(8),
        ]
    );
    let tree_diff = diff_of(&repo, "f.txt", Side::Tree);
    assert_eq!(
        lines(&tree_diff)[2],
        (' ', Some(5), Some(5), "line five, staged".to_owned())
    );
    assert_eq!(
        lines(&tree_diff)[3],
        ('-', Some(6), None, "line 6".to_owned())
    );
    assert_eq!((tree_diff.added, tree_diff.removed), (1, 1));
    assert_eq!(tree_diff.parts[0].file, FileChange::Changed);
}

#[test]
fn a_new_file_a_deleted_one_and_one_with_no_last_newline_are_read() {
    let repo = Repo::new("diff-new-gone");
    repo.write("gone.txt", "a\nb\n");
    repo.commit_all("first");
    std::fs::remove_file(repo.root().join("gone.txt")).unwrap();
    repo.write("new.txt", "one\ntwo");

    let new = diff_of(&repo, "new.txt", Side::Tree);
    assert_eq!(new.parts[0].file, FileChange::Added(Mode(0o100_644)));
    assert_eq!(
        lines(&new),
        vec![
            ('+', None, Some(1), "one".to_owned()),
            ('+', None, Some(2), "two".to_owned()),
        ]
    );
    let Body::Hunks(hunks) = &new.parts[0].body else {
        panic!()
    };
    assert!(hunks[0].lines[1].no_newline);

    let gone = diff_of(&repo, "gone.txt", Side::Tree);
    assert_eq!(gone.parts[0].file, FileChange::Deleted(Mode(0o100_644)));
    assert_eq!((gone.added, gone.removed), (0, 2));
}

/// An untracked file named `-`, or starting with one, is read as a
/// file: `--no-index` would read `-` as its input. A repository inside
/// this one, which git lists as an untracked folder, has no diff here,
/// and says so.
#[test]
fn an_untracked_file_named_dash_and_a_repository_inside_are_told_right() {
    let repo = Repo::new("diff-dash");
    repo.write("-", "dash\n");
    repo.write("-x", "dash x\n");
    let nested = repo.root().join("nested");
    std::fs::create_dir(&nested).unwrap();
    assert!(repo.plain_git_in(&nested, &["init", "-q"]).status.success());
    std::fs::write(nested.join("in.txt"), "in\n").unwrap();
    for (path, text) in [("-", "dash"), ("-x", "dash x")] {
        let diff = diff_of(&repo, path, Side::Tree);
        assert_eq!(
            (lines(&diff), diff.whole()),
            (vec![('+', None, Some(1), text.to_owned())], true),
            "{path}"
        );
    }
    let entry = listed(&repo, "nested/");
    let refused = repo
        .flux_git()
        .diff(&repo.git_root(), &entry, Side::Tree)
        .unwrap_err();
    assert_eq!(refused, AskError::OwnRepository("nested/".to_owned()));
}

#[test]
fn a_binary_file_a_mode_and_a_link_that_was_a_file_are_read() {
    let repo = Repo::new("diff-kinds");
    repo.write("blob.bin", b"\0\x01\x02");
    repo.write("run.sh", "echo\n");
    repo.write("link", "a file\n");
    repo.commit_all("first");
    repo.write("blob.bin", b"\0\x01\x03");
    let mut permissions = std::fs::metadata(repo.root().join("run.sh"))
        .unwrap()
        .permissions();
    std::os::unix::fs::PermissionsExt::set_mode(&mut permissions, 0o755);
    std::fs::set_permissions(repo.root().join("run.sh"), permissions).unwrap();
    std::fs::remove_file(repo.root().join("link")).unwrap();
    std::os::unix::fs::symlink("run.sh", repo.root().join("link")).unwrap();

    assert_eq!(
        diff_of(&repo, "blob.bin", Side::Tree).parts[0].body,
        Body::Binary
    );
    let mode = diff_of(&repo, "run.sh", Side::Tree);
    assert_eq!(mode.parts[0].mode, Some((Mode(0o100_644), Mode(0o100_755))));
    assert_eq!(mode.parts[0].body, Body::Nothing);
    let link = diff_of(&repo, "link", Side::Tree);
    let files: Vec<FileChange> = link.parts.iter().map(|part| part.file).collect();
    assert_eq!(
        files,
        [
            FileChange::Deleted(Mode(0o100_644)),
            FileChange::Added(Mode(0o120_000))
        ]
    );
    assert_eq!(lines(&link)[1], ('+', None, Some(1), "run.sh".to_owned()));
}

#[test]
fn a_staged_rename_is_shown_once_from_its_old_path() {
    let repo = Repo::new("diff-rename");
    let body = numbered((1..=20).map(|n| format!("line {n}")));
    repo.write("old.txt", &body);
    repo.commit_all("first");
    repo.git(&["mv", "old.txt", "new.txt"]);
    repo.write("new.txt", body.replace("line 20", "line twenty"));
    repo.git(&["add", "new.txt"]);
    let diff = diff_of(&repo, "new.txt", Side::Staged);
    assert_eq!(diff.parts.len(), 1);
    assert_eq!(diff.parts[0].file, FileChange::Renamed);
    assert!(
        matches!(diff.parts[0].similarity, Some(50..=99)),
        "{diff:?}"
    );
    assert_eq!((diff.added, diff.removed), (1, 1));
}

/// A staged copy, which status lists when the config asks git to find
/// copies, is shown as a copy of its source, not as a new file.
#[test]
fn a_staged_copy_is_shown_as_a_copy() {
    let repo = Repo::new("diff-copy");
    let body = numbered((1..=20).map(|n| format!("line {n}")));
    repo.write("old.txt", &body);
    repo.commit_all("first");
    repo.git(&["config", "status.renames", "copies"]);
    repo.write("old.txt", body.replace("line 1\n", "line one\n"));
    repo.write("new.txt", &body);
    repo.git(&["add", "-A"]);
    let diff = diff_of(&repo, "new.txt", Side::Staged);
    assert_eq!(diff.parts[0].file, FileChange::Copied, "{diff:?}");
}

#[test]
fn a_conflict_shows_the_file_against_head_markers_and_all() {
    let repo = Repo::new("diff-conflict");
    repo.write("f.txt", "a\nb\nc\n");
    repo.commit_all("base");
    repo.git(&["checkout", "-q", "-b", "side"]);
    repo.write("f.txt", "a\nSIDE\nc\n");
    repo.commit_all("side");
    repo.git(&["checkout", "-q", "main"]);
    repo.write("f.txt", "a\nMAIN\nc\n");
    repo.commit_all("main");
    assert!(
        !repo
            .plain_git_in(repo.root(), &["merge", "side"])
            .status
            .success()
    );
    let added: Vec<String> = lines(&diff_of(&repo, "f.txt", Side::Tree))
        .into_iter()
        .filter(|line| line.0 == '+')
        .map(|line| line.3)
        .collect();
    assert_eq!(added, ["<<<<<<< HEAD", "=======", "SIDE", ">>>>>>> side"]);
    let staged = repo
        .flux_git()
        .diff(&repo.git_root(), &listed(&repo, "f.txt"), Side::Staged);
    assert_eq!(
        staged.unwrap_err(),
        AskError::NoSuchChange("f.txt".to_owned())
    );
}

#[test]
fn a_file_with_no_commit_yet_and_a_long_one_are_read() {
    let repo = Repo::new("diff-long");
    let long = numbered(1..=MOST_LINES + 500);
    repo.write("long.txt", &long);
    repo.git(&["add", "long.txt"]);
    let diff = diff_of(&repo, "long.txt", Side::Staged);
    assert_eq!(diff.parts[0].file, FileChange::Added(Mode(0o100_644)));
    assert_eq!((diff.added, diff.left_out), (MOST_LINES + 500, 500));
    assert_eq!(lines(&diff).len(), MOST_LINES);
    let tree = repo
        .flux_git()
        .diff(&repo.git_root(), &listed(&repo, "long.txt"), Side::Tree);
    assert_eq!(
        tree.unwrap_err(),
        AskError::NoSuchChange("long.txt".to_owned())
    );
}

#[test]
fn a_file_listed_and_then_put_back_has_an_empty_diff() {
    let repo = Repo::new("diff-empty");
    repo.write("f.txt", "same\n");
    repo.commit_all("first");
    repo.write("f.txt", "other\n");
    let entry = listed(&repo, "f.txt");
    repo.write("f.txt", "same\n");
    let diff = repo
        .flux_git()
        .diff(&repo.git_root(), &entry, Side::Tree)
        .unwrap();
    assert_eq!(diff, FileDiff::default());
}

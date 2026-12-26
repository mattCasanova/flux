use std::fs;
use std::os::unix::fs::symlink;
use std::path::PathBuf;

use flux_git::{Asked, Totals, Unasked};
use flux_testlog::logged;
use log::Level;

use crate::repo::Repo;

fn sums(files: usize, added: usize, removed: usize) -> Totals {
    Totals {
        files,
        added,
        removed,
        is_short: false,
    }
}

fn changed(repo: &Repo) -> Option<Totals> {
    let changes = repo.flux_git().changes(repo.root());
    changes.unwrap_or_else(|unasked| panic!("{unasked}"))
}

#[test]
fn a_repository_as_it_was_committed_has_nothing_changed() {
    let repo = Repo::new();
    repo.write("f.txt", "1\n");
    repo.commit_all("first");
    assert_eq!(changed(&repo), Some(sums(0, 0, 0)));
}

#[test]
fn each_file_counts_once_and_its_lines_on_each_side() {
    let repo = Repo::new();
    repo.write("both.txt", "1\n2\n3\n");
    repo.write("staged.bin", b"\0one");
    repo.commit_all("first");
    repo.write("both.txt", "1\n2\n3\n4\n5\n");
    repo.write("staged.bin", b"\0two");
    repo.git(&["add", "both.txt", "staged.bin"]);
    repo.write("both.txt", "2\n3\n4\n5\n");
    repo.write("new.txt", "new\n");
    // Two lines staged and one taken off in the tree, of `both.txt`. The
    // binary file and the one not tracked are files with no lines.
    assert_eq!(changed(&repo), Some(sums(3, 2, 1)));
}

#[test]
fn a_repository_with_no_commit_yet_counts_what_is_staged() {
    let repo = Repo::new();
    repo.write("f.txt", "1\n2\n3\n");
    repo.git(&["add", "f.txt"]);
    repo.write("loose.txt", "1\n");
    assert_eq!(changed(&repo), Some(sums(2, 3, 0)));
}

// A file moved in the tree, with a line added, and the move told to git
// (`git add -N`): status lists a rename, and its count is of the rename,
// not of a new file of twenty-one lines.
#[test]
fn a_rename_in_the_tree_is_counted_as_a_rename() {
    let repo = Repo::new();
    let twenty = "a line\n".repeat(20);
    repo.write("a.txt", &twenty);
    repo.commit_all("first");
    fs::remove_file(repo.root().join("a.txt")).expect("the file goes");
    repo.write("b.txt", format!("{twenty}one more\n"));
    repo.git(&["add", "-N", "b.txt"]);
    assert_eq!(changed(&repo), Some(sums(1, 1, 0)));
}

// In a merge git counts a file in conflict twice in the tree: it has no
// count, and that is no fault. A file the merge staged cleanly is counted.
#[test]
fn a_file_in_conflict_has_no_lines_and_nothing_is_logged_of_it() {
    let repo = Repo::new();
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
    let merged = repo.try_git_in(repo.root(), &["merge", "-q", "other"]);
    assert!(!merged.status.success(), "the merge stops in conflict");
    let (changes, lines) = logged(|| changed(&repo));
    assert_eq!(changes, Some(sums(2, 1, 0)));
    let warned = lines.iter().filter(|(level, _)| *level <= Level::Warn);
    assert_eq!(warned.count(), 0, "{lines:?}");
}

#[test]
fn any_folder_in_a_repository_is_asked_of_the_whole_of_it() {
    let repo = Repo::new();
    repo.write("src/deep/down/f.txt", "1\n");
    repo.commit_all("first");
    repo.write("at-the-top.txt", "1\n");
    let deep = repo.root().join("src/deep/down");
    assert_eq!(repo.flux_git().changes(&deep), Ok(Some(sums(1, 0, 0))));
    // And one reached through a link, which git names as where it leads.
    let link = repo.dir().join("link");
    symlink(&deep, &link).expect("a link");
    assert_eq!(repo.flux_git().changes(&link), Ok(Some(sums(1, 0, 0))));
}

// No program is started for a folder in no repository: a git that is not
// there is never missed.
#[test]
fn a_folder_in_no_repository_has_no_changes_and_starts_no_git() {
    let repo = Repo::new();
    let outside = repo.dir().join("outside");
    fs::create_dir_all(&outside).expect("a folder");
    let no_git = repo.flux_git().run_as(PathBuf::from("/no/such/git"));
    assert_eq!(no_git.changes(&outside), Ok(None));
    assert_eq!(no_git.changes(&repo.dir().join("gone")), Ok(None));
    assert_eq!(no_git.changes(repo.root()), Err(Unasked::NoGit));
}

#[test]
fn a_folder_git_has_no_work_tree_for_has_no_changes() {
    let repo = Repo::new();
    repo.write("f.txt", "1\n");
    repo.commit_all("first");
    // Inside the repository's own folder.
    let inside = repo.root().join(".git/refs");
    assert_eq!(repo.flux_git().changes(&inside), Ok(None));
    // A `.git` that git does not take for a repository, as files say it is.
    let husk = repo.dir().join("husk");
    fs::create_dir_all(husk.join(".git")).expect("a folder");
    fs::write(husk.join(".git/HEAD"), "ref: refs/heads/main\n").expect("a file");
    assert_eq!(repo.flux_git().changes(&husk), Ok(None));
}

// The repository's `core.worktree` names another folder: git would list
// that folder's files as this one's.
#[test]
fn a_work_tree_that_does_not_hold_the_folder_is_refused() {
    let repo = Repo::new();
    repo.write("f.txt", "1\n");
    repo.commit_all("first");
    let elsewhere = repo.dir().join("elsewhere");
    fs::create_dir_all(&elsewhere).expect("a folder");
    let there = elsewhere.to_str().expect("text");
    repo.git(&["config", "core.worktree", there]);
    assert_eq!(
        repo.flux_git().changes(repo.root()),
        Err(Unasked::RootElsewhere)
    );
}

#[test]
fn a_git_that_fails_is_said_by_its_call_and_its_exit_code() {
    let repo = Repo::new();
    let failing = repo.fake_git("echo 'fatal: a-secret-name is broken' >&2; exit 3");
    let failed = failing.changes(repo.root()).expect_err("it fails");
    let code = Unasked::Failed {
        what: Asked::Root,
        code: 3_i32,
    };
    assert_eq!(failed, code);
    assert_eq!(failed.to_string(), "git rev-parse failed, with exit code 3");
    let killed = repo.fake_git("kill -9 $$");
    assert_eq!(
        killed.changes(repo.root()),
        Err(Unasked::Killed { what: Asked::Root })
    );
    let silent = repo.fake_git("exit 0");
    assert_eq!(silent.changes(repo.root()), Err(Unasked::NoRoot));
}

#[test]
fn what_git_prints_that_flux_does_not_read_is_said_with_none_of_it() {
    let repo = Repo::new();
    let script = format!(
        r#"case " $* " in
  *" rev-parse "*) echo '{}' ;;
  *" config "*) exit 1 ;;
  *" status "*) printf 'x a-secret-name\000' ;;
  *) ;;
esac"#,
        repo.root().display()
    );
    let unread = repo.fake_git(&script).changes(repo.root());
    let unread = unread.expect_err("it is not read");
    assert!(matches!(unread, Unasked::Unread(_)), "{unread:?}");
    assert!(!format!("{unread:?}").contains("secret"));
}

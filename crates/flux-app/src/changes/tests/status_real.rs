//! `git status` read from real repositories, made in each test.

use std::os::unix::ffi::OsStrExt;

use super::repo::Repo;
use crate::changes::path::GitPath;
use crate::changes::status::{Conflict, Entry, Head, Letter, Stands, Submodule};

fn entry(path: &[u8], stands: Stands) -> Entry {
    Entry {
        path: GitPath::new(path),
        from: None,
        stands,
        submodule: None,
    }
}

/// The entries git listed, by path.
fn listed(repo: &Repo) -> Vec<Entry> {
    let status = repo.flux_git().status(repo.root()).unwrap();
    let mut entries = status.entries;
    entries.sort_by(|a, b| a.path.cmp(&b.path));
    entries
}

/// Change a committed file each way git tells apart, and say what
/// git should list.
fn change_tracked_files(repo: &Repo) -> Vec<Entry> {
    let long = "a line long enough that git takes the file for the same\n".repeat(4);
    for name in [
        "modified",
        "deleted",
        "staged-deleted",
        "both",
        "typechange",
    ] {
        repo.write(format!("{name}.txt"), format!("{name}\n"));
    }
    repo.write("old-name.txt", &long);
    repo.commit_all("first");
    repo.write("modified.txt", "modified, again\n");
    std::fs::remove_file(repo.root().join("deleted.txt")).unwrap();
    repo.git(&["rm", "-q", "staged-deleted.txt"]);
    repo.git(&["mv", "old-name.txt", "new-name.txt"]);
    repo.write("both.txt", "staged\n");
    repo.git(&["add", "both.txt"]);
    repo.write("both.txt", "staged, then changed\n");
    std::fs::remove_file(repo.root().join("typechange.txt")).unwrap();
    std::os::unix::fs::symlink("modified.txt", repo.root().join("typechange.txt")).unwrap();
    repo.write("added.txt", "added\n");
    repo.git(&["add", "added.txt"]);
    let both = Stands::Both {
        staged: Letter::Modified,
        changed: Letter::Modified,
    };
    vec![
        entry(b"added.txt", Stands::Staged(Letter::Added)),
        entry(b"both.txt", both),
        entry(b"deleted.txt", Stands::Changed(Letter::Deleted)),
        entry(b"modified.txt", Stands::Changed(Letter::Modified)),
        Entry {
            from: Some(GitPath::new(b"old-name.txt")),
            ..entry(b"new-name.txt", Stands::Staged(Letter::Renamed))
        },
        entry(b"staged-deleted.txt", Stands::Staged(Letter::Deleted)),
        entry(b"typechange.txt", Stands::Changed(Letter::TypeChanged)),
    ]
}

/// Add files with odd names that git does not track, and say what
/// git should list.
fn add_odd_names(repo: &Repo) -> Vec<Entry> {
    let names: [&[u8]; 5] = [
        b"untracked.txt",
        b"with space.txt",
        b"q\"uote.txt",
        b"new\nline.txt",
        b"dir/nested.txt",
    ];
    for name in names {
        repo.write(name, "new\n");
    }
    let mut expected: Vec<Entry> = names
        .iter()
        .map(|name| entry(name, Stands::Untracked))
        .collect();
    // A name that is not UTF-8: APFS (macOS) refuses one, Linux takes it.
    let not_utf8: &[u8] = b"not-utf8-\xff\xfe.txt";
    let made = std::fs::write(
        repo.root().join(std::ffi::OsStr::from_bytes(not_utf8)),
        "new\n",
    );
    match made {
        Ok(()) => expected.push(entry(not_utf8, Stands::Untracked)),
        Err(error) => assert_eq!(
            std::env::consts::OS,
            "macos",
            "only APFS refuses it: {error}"
        ),
    }
    expected
}

#[test]
fn each_way_a_file_can_stand_is_read_from_real_output() {
    let repo = Repo::new("status-kinds");
    let mut expected = change_tracked_files(&repo);
    expected.extend(add_odd_names(&repo));
    expected.sort_by(|a, b| a.path.cmp(&b.path));
    assert_eq!(listed(&repo), expected);
    let status = repo.flux_git().status(repo.root()).unwrap();
    assert_eq!(status.head, Some(Head::Branch("main".to_owned())));
    assert!(!status.cut);
}

#[test]
fn each_kind_of_conflict_a_merge_leaves_is_read() {
    let repo = Repo::new("status-conflict");
    for name in ["both", "theirs-deleted", "ours-deleted"] {
        repo.write(format!("{name}.txt"), "base\n");
    }
    repo.commit_all("base");
    repo.git(&["checkout", "-q", "-b", "side"]);
    repo.write("both.txt", "side\n");
    repo.write("ours-deleted.txt", "side\n");
    repo.git(&["rm", "-q", "theirs-deleted.txt"]);
    repo.write("added.txt", "side\n");
    repo.commit_all("side");
    repo.git(&["checkout", "-q", "main"]);
    repo.write("both.txt", "main\n");
    repo.write("theirs-deleted.txt", "main\n");
    repo.git(&["rm", "-q", "ours-deleted.txt"]);
    repo.write("added.txt", "main\n");
    repo.commit_all("main");
    let merge = repo.plain_git_in(repo.root(), &["merge", "side"]);
    assert!(!merge.status.success(), "the merge is left in conflict");
    assert_eq!(
        listed(&repo),
        vec![
            entry(b"added.txt", Stands::Conflicted(Conflict::BothAdded)),
            entry(b"both.txt", Stands::Conflicted(Conflict::BothModified)),
            entry(
                b"ours-deleted.txt",
                Stands::Conflicted(Conflict::DeletedByUs)
            ),
            entry(
                b"theirs-deleted.txt",
                Stands::Conflicted(Conflict::DeletedByThem)
            ),
        ]
    );
}

#[test]
fn a_submodule_with_another_commit_is_read_and_its_inside_is_not_looked_at() {
    let repo = Repo::new("status-submodule");
    let inner = repo.dir().join("inner");
    std::fs::create_dir_all(&inner).unwrap();
    for args in [
        &["init", "-q", "-b", "main"][..],
        &["commit", "-q", "--allow-empty", "-m", "one"],
    ] {
        assert!(repo.plain_git_in(&inner, args).status.success());
    }
    repo.write("file.txt", "file\n");
    repo.git(&["submodule", "add", "-q", inner.to_str().unwrap(), "sub"]);
    repo.commit_all("with a submodule");
    let sub = repo.root().join("sub");
    assert!(
        repo.plain_git_in(&sub, &["commit", "-q", "--allow-empty", "-m", "two"])
            .status
            .success()
    );
    // Changed inside too: git is not asked to look in there.
    std::fs::write(sub.join("inside.txt"), "new\n").unwrap();
    let submodule = Submodule {
        commit_changed: true,
        tracked_changes: false,
        untracked_files: false,
    };
    assert_eq!(
        listed(&repo),
        vec![Entry {
            submodule: Some(submodule),
            ..entry(b"sub", Stands::Changed(Letter::Modified))
        }]
    );
}

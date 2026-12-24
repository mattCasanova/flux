use std::fs;
use std::io::ErrorKind;
use std::os::unix::fs::{PermissionsExt as _, symlink};
use std::path::Path;
use std::process::Command;

use flux_git::{Branches, What, Why, branches};
use flux_testdir::Scratch;

use crate::{COMMIT, folder, on, unread, write};

fn repository(on_branch: &str, loose: &[&str]) -> Scratch {
    let test = Scratch::for_this_test(&[]);
    write(test.path(), ".git/HEAD", &on(on_branch));
    for name in loose {
        let file = format!(".git/refs/heads/{name}");
        write(test.path(), &file, COMMIT.as_bytes());
    }
    test
}

fn read(folder: &Path) -> Branches {
    let read = branches(folder).unwrap_or_else(|unread| panic!("{unread}"));
    read.expect("a repository")
}

// By name, with a star after the current one.
fn said(folder: &Path) -> Vec<String> {
    let all = read(folder);
    assert!(!all.is_cut, "all of them");
    let said = all.branches.into_iter().map(|branch| {
        let name = String::from_utf8(branch.name).expect("text");
        let star = if branch.is_current { "*" } else { "" };
        format!("{name}{star}")
    });
    said.collect()
}

#[test]
fn each_is_a_file_or_a_line_of_the_packed_ones_or_both_and_is_there_once() {
    let test = repository("main", &["main", "feat/x", "feat/deep/y", "both"]);
    let packed = format!(
        "# pack-refs with: peeled fully-peeled sorted \n\
         {COMMIT} refs/heads/both\n\
         {COMMIT} refs/heads/fix/z\n\
         {COMMIT} refs/remotes/origin/far\n\
         {COMMIT} refs/tags/v1\n\
         ^{COMMIT}\n"
    );
    write(test.path(), ".git/packed-refs", packed.as_bytes());
    let deep = folder(test.path(), "src/deep");
    let all = ["both", "feat/deep/y", "feat/x", "fix/z", "main*"];
    assert_eq!(said(&deep), all);
}

#[test]
fn a_new_repository_has_none_and_no_repository_is_none() {
    let test = repository("main", &[]);
    assert_eq!(said(test.path()), [""; 0]);
    let none = Scratch::with_files("in-no-repository", &[]);
    assert_eq!(branches(none.path()), Ok(None));
    assert_eq!(branches(&none.path().join("gone")), Ok(None));
}

#[test]
fn on_a_commit_none_is_current_though_one_is_named_as_it_is() {
    let test = repository("main", &["main", "4f0c2d1"]);
    write(test.path(), ".git/HEAD", COMMIT.as_bytes());
    assert_eq!(said(test.path()), ["4f0c2d1", "main"]);
}

#[test]
fn a_worktree_has_the_repositorys_and_its_own_is_the_current_one() {
    let test = repository("main", &["main", "side"]);
    let its_git = ".git/worktrees/side";
    write(test.path(), &format!("{its_git}/HEAD"), &on("side"));
    write(test.path(), &format!("{its_git}/commondir"), b"../..\n");
    let led = format!("gitdir: {}\n", test.path().join(its_git).display());
    write(test.path(), "side/.git", led.as_bytes());
    assert_eq!(said(&test.path().join("side")), ["main", "side*"]);
    assert_eq!(said(test.path()), ["main*", "side"]);
    write(test.path(), &format!("{its_git}/commondir"), b"\n");
    let not_gits = Err(unread(What::Common, Why::NotGits));
    assert_eq!(branches(&test.path().join("side")), not_gits);
}

#[test]
fn a_repository_that_keeps_them_elsewhere_has_none() {
    let test = repository(".invalid", &[]);
    write(
        test.path(),
        ".git/refs/heads",
        b"this repository uses reftable",
    );
    assert_eq!(said(test.path()), [""; 0]);
}

// Typed after `git checkout`, the first would be an option.
#[test]
fn what_git_would_call_no_branch_is_none() {
    let bad = [
        "-f",
        ".DS_Store",
        "a/.hidden",
        "main.lock",
        "a..b",
        "a b",
        "a\u{1b}[31m",
        "a~1",
        "a@{1}",
        "a.",
    ];
    let test = repository("main", &["main"]);
    for name in bad {
        write(test.path(), &format!(".git/refs/heads/{name}"), b"");
    }
    let long = "n".repeat(1025);
    let packed = bad.into_iter().chain(["", &long]);
    let packed = packed.map(|name| format!("{COMMIT} refs/heads/{name}\n"));
    let odd = "not-a-commit refs/heads/a\nrefs/heads/b\n".to_owned();
    let packed: String = packed.chain([odd]).collect();
    write(test.path(), ".git/packed-refs", packed.as_bytes());
    assert_eq!(said(test.path()), ["main*"]);
}

#[test]
fn a_name_that_is_no_text_is_said_as_it_is() {
    let test = repository("main", &[]);
    let mut packed = format!("{COMMIT} refs/heads/").into_bytes();
    packed.extend([0xff, b'\n']);
    write(test.path(), ".git/packed-refs", &packed);
    assert_eq!(read(test.path()).branches[0].name, [0xff]);
}

#[test]
fn a_link_among_them_is_not_followed() {
    let test = repository("main", &["main"]);
    let heads = test.path().join(".git/refs/heads");
    symlink(&heads, heads.join("round")).expect("a link");
    symlink("/", heads.join("out")).expect("a link");
    assert_eq!(said(test.path()), ["main*"]);
}

// Its names would be a person's files.
#[test]
fn a_folder_of_them_that_leads_out_of_the_repository_is_not_read() {
    let out = Scratch::with_files("out-of-the-repository", &[("private", "")]);
    let test = repository("main", &[]);
    let refs = folder(test.path(), ".git/refs");
    symlink(out.path(), refs.join("heads")).expect("a link");
    let refused = Err(unread(What::Branches, Why::LeadsOut));
    assert_eq!(branches(test.path()), refused);
    // One that leads elsewhere in it is.
    fs::remove_file(refs.join("heads")).expect("it is there");
    write(test.path(), ".git/kept/main", b"");
    symlink("../kept", refs.join("heads")).expect("a link");
    assert_eq!(said(test.path()), ["main*"]);
}

#[test]
fn no_more_are_read_than_a_bound_and_that_is_said() {
    let line = |number: usize| format!("{COMMIT} refs/heads/b{number:05}\n");
    let test = repository("b00000", &[]);
    let all: String = (0..10_001).map(line).collect();
    write(test.path(), ".git/packed-refs", all.as_bytes());
    let cut = read(test.path());
    assert_eq!((cut.branches.len(), cut.is_cut), (10_000, true));
    assert!(cut.branches[0].is_current);
    // Of a huge file the start is read, and of half a line there none.
    let long = "l".repeat(1000);
    let lines = (0..5_000_u32).map(|number| format!("{COMMIT} refs/heads/{long}{number:05}\n"));
    write(
        test.path(),
        ".git/packed-refs",
        lines.collect::<String>().as_bytes(),
    );
    let of_long_names = read(test.path());
    assert!(of_long_names.is_cut);
    assert!(of_long_names.branches.len() > 3_000);
    assert!(
        of_long_names
            .branches
            .iter()
            .all(|branch| branch.name.len() == 1005)
    );
}

// Opening a pipe waits until something writes into it, so a build that
// did would hang this test, not fail it.
#[test]
fn a_pipe_in_the_place_of_any_of_them_is_not_waited_for() {
    let test = repository("main", &["main"]);
    let pipe = |at: &str| {
        let made = Command::new("mkfifo").arg(test.path().join(at)).status();
        assert!(made.expect("mkfifo runs").success());
    };
    pipe(".git/packed-refs");
    let refused = Err(unread(What::Packed, Why::NotAFile));
    assert_eq!(branches(test.path()), refused);
    fs::remove_file(test.path().join(".git/packed-refs")).expect("it is there");
    let other = folder(test.path(), "other");
    write(&other, ".git/HEAD", &on("main"));
    let _refs = folder(&other, ".git/refs");
    pipe("other/.git/refs/heads");
    assert_eq!(said(&other), [""; 0]);
}

#[test]
fn a_folder_of_them_that_may_not_be_read_is_an_error_that_names_none() {
    let test = repository("main", &["main"]);
    let heads = test.path().join(".git/refs/heads");
    let allow = |mode| fs::set_permissions(&heads, fs::Permissions::from_mode(mode));
    allow(0o000).expect("its owner's to say");
    let is_read_all_the_same = fs::read_dir(&heads).is_ok();
    let read = branches(test.path());
    allow(0o755).expect("its owner's to say");
    if is_read_all_the_same {
        // This user reads every folder.
        return;
    }
    let refused = unread(What::Branches, Why::System(ErrorKind::PermissionDenied));
    assert_eq!(read, Err(refused));
    assert_eq!(
        refused.to_string(),
        "a repository's folder of branches is there and cannot be read: permission denied"
    );
}

#[test]
fn no_name_is_printed() {
    let test = repository("secret", &["secret"]);
    let printed = format!("{:?}", read(test.path()));
    assert!(
        !printed.contains("secret") && !printed.contains("115"),
        "{printed}"
    );
}

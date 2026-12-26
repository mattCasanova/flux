// Clippy counts only what is under `#[cfg(test)]` as test code:
// without it, it refuses these tests and the panics they use.
#![cfg(test)]

mod branches;
mod changes;
mod guards;
mod limits;
mod repo;

// Every repository in this file and in `branches` is made by hand, of the
// files Flux reads and no other: no git is run. The others ask git, in
// repositories git made.

use std::fs;
use std::io::ErrorKind;
use std::os::unix::fs::{PermissionsExt as _, symlink};
use std::path::{Path, PathBuf};
use std::process::Command;

use flux_git::{Unread, What, Why, branch};
use flux_testdir::Scratch;

const COMMIT: &str = "4f0c2d19ab37e01d5528c4f0c2d19ab37e01d552";

fn write(folder: &Path, file: &str, text: &[u8]) {
    let file = folder.join(file);
    let its_folder = file.parent().expect("a file is in a folder");
    fs::create_dir_all(its_folder).expect("a folder");
    fs::write(file, text).expect("a file");
}

fn folder(under: &Path, name: &str) -> PathBuf {
    let folder = under.join(name);
    fs::create_dir_all(&folder).expect("a folder");
    folder
}

fn on(branch: &str) -> Vec<u8> {
    format!("ref: refs/heads/{branch}\n").into_bytes()
}

fn said(folder: &Path) -> Option<String> {
    let branch = branch(folder).unwrap_or_else(|unread| panic!("{unread}"));
    branch.map(|name| String::from_utf8(name).expect("text"))
}

// Of a repository whose `HEAD` holds this.
fn of_head(holding: &[u8]) -> Result<Option<Vec<u8>>, Unread> {
    let test = Scratch::for_this_test(&[]);
    write(test.path(), ".git/HEAD", holding);
    branch(test.path())
}

const fn unread(what: What, why: Why) -> Unread {
    Unread { what, why }
}

#[test]
fn a_repository_and_any_folder_in_it_say_the_branch_it_is_on() {
    let test = Scratch::for_this_test(&[]);
    write(test.path(), "repo/.git/HEAD", &on("main"));
    let deep = folder(test.path(), "repo/src/deep/down");
    assert_eq!(said(&test.path().join("repo")).as_deref(), Some("main"));
    assert_eq!(said(&deep).as_deref(), Some("main"));
    write(test.path(), "repo/.git/HEAD", &on("fix/a-quote"));
    assert_eq!(said(&deep).as_deref(), Some("fix/a-quote"), "asked anew");
    write(test.path(), "repo/src/.git/HEAD", &on("inner"));
    assert_eq!(said(&deep).as_deref(), Some("inner"), "the nearest");
}

#[test]
fn a_folder_in_no_repository_and_one_that_has_gone_say_none() {
    let test = Scratch::for_this_test(&[]);
    assert_eq!(said(test.path()), None);
    assert_eq!(said(&test.path().join("gone")), None);
    // As git has it, a `.git` with no `HEAD` is none, and what is above
    // it may be one.
    write(test.path(), "repo/.git/HEAD", &on("main"));
    let hollow = folder(test.path(), "repo/hollow/.git");
    assert_eq!(said(&hollow).as_deref(), Some("main"));
}

#[test]
fn a_worktree_says_its_own_branch_and_not_the_repositorys() {
    let test = Scratch::for_this_test(&[]);
    write(test.path(), "repo/.git/HEAD", &on("main"));
    let its_git = "repo/.git/worktrees/side";
    write(test.path(), &format!("{its_git}/HEAD"), &on("side"));
    let whole = format!("gitdir: {}\n", test.path().join(its_git).display());
    write(test.path(), "side/.git", whole.as_bytes());
    let deep = folder(test.path(), "side/src");
    assert_eq!(said(&deep).as_deref(), Some("side"));
    assert_eq!(said(&test.path().join("repo")).as_deref(), Some("main"));
}

#[test]
fn a_submodule_is_led_to_its_git_from_its_own_folder() {
    let test = Scratch::for_this_test(&[]);
    write(test.path(), ".git/HEAD", &on("main"));
    write(test.path(), ".git/modules/lib/HEAD", COMMIT.as_bytes());
    write(
        test.path(),
        "vendor/lib/.git",
        b"gitdir: ../../.git/modules/lib\n",
    );
    let lib = test.path().join("vendor/lib");
    assert_eq!(said(&lib).as_deref(), Some("4f0c2d1"));
}

// What is above the link is another repository.
#[test]
fn a_folder_come_to_by_a_link_is_in_the_repository_it_leads_into() {
    let test = Scratch::for_this_test(&[]);
    write(test.path(), "here/.git/HEAD", &on("here"));
    write(test.path(), "there/.git/HEAD", &on("there"));
    let led_to = folder(test.path(), "there/src");
    let link = test.path().join("here/link");
    symlink(led_to, &link).expect("a link");
    assert_eq!(said(&link).as_deref(), Some("there"));
}

#[test]
fn head_says_a_branch_or_the_start_of_a_commit_or_what_else_it_is_on() {
    let long = "a".repeat(64);
    for (head, name) in [
        (&b"ref: refs/heads/main"[..], "main"),
        (b"ref:refs/heads/a/b/c \r\n", "a/b/c"),
        (b"ref: refs/heads/\xe6\x97\xa5", "\u{65e5}"),
        (b"ref: refs/tags/v1\n", "refs/tags/v1"),
        (COMMIT.as_bytes(), "4f0c2d1"),
        (long.as_bytes(), "aaaaaaa"),
    ] {
        assert_eq!(of_head(head), Ok(Some(name.as_bytes().to_vec())));
    }
    let not_text = of_head(b"ref: refs/heads/\xff");
    assert_eq!(not_text, Ok(Some(vec![0xff])), "as it is");
    let elsewhere = of_head(b"ref: refs/heads/.invalid\n");
    assert_eq!(elsewhere, Ok(None), "a reftable's");
}

#[test]
fn a_head_git_would_not_write_is_an_error_and_no_part_of_it_is_a_branch() {
    for head in [
        &b""[..],
        b"\n",
        b"ref: ",
        b"ref: refs/heads/\n",
        b"4f0c2d1",
        b"<html>",
        b"ref: refs/heads/a\x1b[31mb",
        b"ref: refs/heads/a\nb",
        b"ref: refs/heads/a\0b",
        &[b'x'; 40],
    ] {
        let why = unread(What::Head, Why::NotGits);
        assert_eq!(of_head(head), Err(why), "{head:?}");
    }
}

#[test]
fn a_huge_file_is_not_read_to_its_end() {
    let too_big = |file| Err(unread(file, Why::TooBig));
    assert_eq!(of_head(&vec![b'a'; 9_000]), too_big(What::Head));
    let test = Scratch::for_this_test(&[]);
    write(test.path(), "led/.git", b"gitdir: ");
    let file = fs::File::options()
        .append(true)
        .open(test.path().join("led/.git"))
        .expect("the file just written");
    // A hole, of no room on the disk.
    file.set_len(1 << 40).expect("a file of a tebibyte");
    assert_eq!(branch(&test.path().join("led")), too_big(What::DotGit));
}

#[test]
fn a_git_file_that_leads_to_itself_or_nowhere_ends_the_search() {
    let test = Scratch::for_this_test(&[]);
    write(test.path(), ".git/HEAD", &on("above"));
    let led = |to: &str| {
        write(test.path(), "led/.git", to.as_bytes());
        branch(&test.path().join("led"))
    };
    let to_a_file = unread(What::Head, Why::System(ErrorKind::NotADirectory));
    assert_eq!(led("gitdir: .git"), Err(to_a_file));
    assert_eq!(led("gitdir: ."), Ok(None));
    assert_eq!(led("gitdir: /no/such/folder"), Ok(None));
    let not_gits = unread(What::DotGit, Why::NotGits);
    assert_eq!(led("gitdir: \n"), Err(not_gits));
    assert_eq!(led("elsewhere"), Err(not_gits));
    let no_path = unread(What::Head, Why::System(ErrorKind::InvalidInput));
    assert_eq!(led("gitdir: a\0b"), Err(no_path));
}

// Opening a pipe waits until something writes into it, so a build that
// did would hang this test, not fail it.
#[test]
fn a_head_that_is_a_pipe_or_a_folder_is_refused_without_waiting() {
    let test = Scratch::for_this_test(&[]);
    let refused = Err(unread(What::Head, Why::NotAFile));
    let piped = folder(test.path(), "piped");
    let made = Command::new("mkfifo")
        .arg(folder(&piped, ".git").join("HEAD"))
        .status()
        .expect("mkfifo runs");
    assert!(made.success(), "mkfifo: {made}");
    assert_eq!(branch(&piped), refused);
    let _head = folder(test.path(), "nested/.git/HEAD");
    assert_eq!(branch(&test.path().join("nested")), refused);
}

#[test]
fn a_name_as_long_as_any_is_said_and_a_longer_one_is_an_error() {
    let of_length = |length| of_head(&on(&"a".repeat(length)));
    assert_eq!(of_length(1024), Ok(Some(vec![b'a'; 1024])));
    assert_eq!(of_length(1025), Err(unread(What::Head, Why::NameTooLong)));
}

#[test]
fn a_folder_that_cannot_be_come_to_is_an_error_and_not_one_in_no_repository() {
    let test = Scratch::for_this_test(&[("file", "")]);
    let under_a_file = branch(&test.path().join("file/under"));
    let not_a_folder = Why::System(ErrorKind::NotADirectory);
    assert_eq!(under_a_file, Err(unread(What::Folder, not_a_folder)));
}

#[test]
fn a_file_that_may_not_be_read_is_an_error_that_names_no_folder() {
    let test = Scratch::for_this_test(&[]);
    write(test.path(), ".git/HEAD", &on("main"));
    let head = test.path().join(".git/HEAD");
    fs::set_permissions(&head, fs::Permissions::from_mode(0o000)).expect("its owner's to say");
    if fs::read(&head).is_ok() {
        // This user reads every file.
        return;
    }
    let error = branch(test.path()).expect_err("nobody may read it");
    assert_eq!(
        error.to_string(),
        "a repository's `HEAD` is there and cannot be read: permission denied"
    );
}

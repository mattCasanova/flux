// Clippy counts only what is under `#[cfg(test)]` as test code:
// without it, it refuses these tests and the panics they use.
#![cfg(test)]

use std::mem::ManuallyDrop;

use flux_testdir::Scratch;

#[test]
fn a_new_folder_is_there_and_empty() {
    let scratch = Scratch::new("testdir-new");
    assert!(scratch.path().is_dir());
    let entries = std::fs::read_dir(scratch.path()).expect("a folder to list");
    assert_eq!(entries.count(), 0);
}

#[test]
fn the_files_asked_for_are_written_in_it() {
    let scratch = Scratch::with_files("testdir-files", &[("a.toml", "one"), ("b.toml", "two")]);
    let read = |file: &str| std::fs::read_to_string(scratch.path().join(file)).ok();
    assert_eq!(read("a.toml").as_deref(), Some("one"));
    assert_eq!(read("b.toml").as_deref(), Some("two"));
}

#[test]
fn dropping_it_removes_the_folder_and_all_in_it() {
    let scratch = Scratch::with_files("testdir-dropped", &[("a.toml", "one")]);
    let folder = scratch.path().to_path_buf();
    drop(scratch);
    assert!(!folder.exists());
}

// As when a run was killed before its drop: the next one starts clean.
#[test]
fn what_an_earlier_run_left_is_cleared() {
    let left = ManuallyDrop::new(Scratch::with_files("testdir-left", &[("old.toml", "old")]));
    let folder = left.path().to_path_buf();
    let scratch = Scratch::new("testdir-left");
    assert_eq!(scratch.path(), folder);
    assert!(!folder.join("old.toml").exists());
}

#[test]
fn a_folder_for_this_test_is_named_for_it_and_holds_the_files_asked_for() {
    let scratch = Scratch::for_this_test(&[("a.toml", "one")]);
    let name = scratch.path().file_name().and_then(|name| name.to_str());
    assert!(
        name.is_some_and(|name| name
            .contains("of-a_folder_for_this_test_is_named_for_it_and_holds_the_files_asked_for")),
        "{name:?}"
    );
    let text = std::fs::read_to_string(scratch.path().join("a.toml")).ok();
    assert_eq!(text.as_deref(), Some("one"));
}

// As a helper that many tests call does: each call has the folder
// to itself once the last has let go of it.
#[test]
fn a_test_that_asks_again_is_given_the_same_folder_made_empty() {
    let first = Scratch::for_this_test(&[("old.toml", "old")]);
    let folder = first.path().to_path_buf();
    drop(first);
    let again = Scratch::for_this_test(&[]);
    assert_eq!(again.path(), folder);
    assert!(!folder.join("old.toml").exists());
}

#[test]
fn a_thread_with_no_name_is_refused_a_folder_for_its_test() {
    let refused = std::thread::spawn(|| Scratch::for_this_test(&[])).join();
    let why = refused
        .err()
        .and_then(|panic| panic.downcast_ref::<&str>().copied());
    assert_eq!(
        why,
        Some("a thread with no name cannot have a folder named for its test")
    );
}

#[test]
fn two_names_are_two_folders() {
    let one = Scratch::new("testdir-one");
    let other = Scratch::new("testdir-other");
    assert_ne!(one.path(), other.path());
}

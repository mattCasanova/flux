use std::fs::{self, Permissions};
use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;

use flux_file::{AppendError, append_private};
use flux_testdir::Scratch;

const CUT: &str = "<cut>\n";

fn places(scratch: &Scratch) -> (PathBuf, PathBuf) {
    let under = scratch.path().join("data").join("flux");
    let file = under.join("lines");
    (under, file)
}

fn append(scratch: &Scratch, line: &str) -> Result<(), AppendError> {
    let (under, file) = places(scratch);
    append_private(&under, &file, line, CUT)
}

fn mode(path: &Path) -> u32 {
    fs::metadata(path).expect("it is there").mode() & 0o777
}

fn text(scratch: &Scratch) -> String {
    fs::read_to_string(places(scratch).1).expect("it is there")
}

#[test]
fn a_file_that_is_not_there_is_made_for_the_person_alone_and_then_grows() {
    let scratch = Scratch::for_this_test(&[]);
    for line in ["one\n", "two\n"] {
        append(&scratch, line).expect("it is written");
    }
    assert_eq!(text(&scratch), "one\ntwo\n");
    let (under, file) = places(&scratch);
    assert_eq!((mode(&under), mode(&file)), (0o700, 0o600));
}

#[test]
fn one_that_others_could_read_is_kept_from_them_and_what_is_in_it_stays() {
    let scratch = Scratch::for_this_test(&[]);
    let (under, file) = places(&scratch);
    fs::create_dir_all(&under).expect("a folder");
    fs::write(&file, "one\n").expect("a file");
    fs::set_permissions(&file, Permissions::from_mode(0o644)).expect("its mode is changed");
    fs::set_permissions(&under, Permissions::from_mode(0o755)).expect("its mode is changed");
    append(&scratch, "two\n").expect("it is written");
    assert_eq!(text(&scratch), "one\ntwo\n");
    assert_eq!((mode(&under), mode(&file)), (0o700, 0o600));
}

#[test]
fn a_last_line_that_was_cut_short_is_ended_first() {
    let scratch = Scratch::for_this_test(&[]);
    append(&scratch, "one\ntw").expect("it is written");
    append(&scratch, "three\n").expect("it is written");
    append(&scratch, "four\n").expect("it is written");
    assert_eq!(text(&scratch), "one\ntw<cut>\nthree\nfour\n");
}

// Opened, a pipe would hold this up for ever.
#[test]
fn what_is_no_plain_file_is_not_opened() {
    let scratch = Scratch::for_this_test(&[]);
    let (under, file) = places(&scratch);
    fs::create_dir_all(&under).expect("a folder");
    let made = Command::new("mkfifo").arg(&file).status();
    assert!(made.expect("it runs").success());
    let refused = append(&scratch, "one\n").expect_err("a pipe");
    assert!(matches!(refused, AppendError::NotAFile), "{refused:?}");
    fs::remove_file(&file).expect("the pipe is removed");
    fs::create_dir_all(&file).expect("a folder in its place");
    let so_is_a_folder = append(&scratch, "one\n").expect_err("a folder");
    assert!(matches!(so_is_a_folder, AppendError::NotAFile));
}

#[test]
fn an_error_names_no_file_and_says_its_cause_apart() {
    let scratch = Scratch::for_this_test(&[("data", "a file where the folder would be")]);
    let refused = append(&scratch, "one\n").expect_err("no folder can be made");
    assert_eq!(
        refused.to_string(),
        "its folder could not be made a private one"
    );
    let cause = std::error::Error::source(&refused).expect("the system's");
    let name = scratch.path().to_str().expect("text");
    assert!(!cause.to_string().contains(name), "{cause}");
}

#[test]
fn of_many_who_add_at_once_no_line_is_lost_or_run_into_another() {
    let scratch = Scratch::for_this_test(&[]);
    let (under, file) = places(&scratch);
    thread::scope(|threads| {
        for who in ["a", "b", "c"] {
            let (under, file) = (&under, &file);
            threads.spawn(move || {
                let line = format!("{}\n", who.repeat(300));
                for _ in 0..100_u8 {
                    append_private(under, file, &line, CUT).expect("it is written");
                }
            });
        }
    });
    let text = text(&scratch);
    assert_eq!(text.lines().count(), 300);
    for who in ["a", "b", "c"] {
        let whole = who.repeat(300);
        assert_eq!(text.lines().filter(|line| *line == whole).count(), 100);
    }
}

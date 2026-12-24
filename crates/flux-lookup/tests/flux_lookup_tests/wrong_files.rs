use std::fs::{self, Permissions};
use std::os::unix::fs::PermissionsExt as _;
use std::process::Command;

use flux_testlog::logged;
use log::Level;

use crate::helpers::{Home, entry, ran, text};

fn make_a_pipe(at: &std::path::Path) {
    let made = Command::new("mkfifo").arg(at).status();
    assert!(made.expect("it runs").success());
}

// What the thread logged until it told of the other file, each a warning.
fn warned(home: &Home) -> Vec<String> {
    let (lines, _) = logged(|| home.worker().finds().1);
    let of_flux = lines
        .into_iter()
        .filter(|line| line.target.starts_with("flux"));
    of_flux
        .map(|line| {
            assert_eq!(line.level, Level::Warn, "{line:?}");
            line.text
        })
        .collect()
}

// Opened, either would hold the thread up for ever.
#[test]
fn a_file_that_is_a_pipe_is_not_read_and_the_other_is() {
    let home = Home::new().with_own(": 1:0;ls\n");
    make_a_pipe(&home.shells());
    assert_eq!(
        warned(&home),
        ["the shell's history file is no plain file, and is not read (said once)"]
    );
}

#[test]
fn fluxs_own_that_is_a_pipe_is_neither_read_nor_written() {
    let home = Home::new().with_shells(": 1:0;ls\n");
    fs::create_dir_all(home.folder()).expect("a folder");
    make_a_pipe(&home.own());
    assert_eq!(
        warned(&home),
        ["Flux's own history file is no plain file, and is not read (said once)"]
    );
    let worker = home.worker();
    worker.asked.keep(entry("pwd", 2));
    worker.ends();
}

#[test]
fn a_file_that_may_not_be_read_is_said_without_its_name() {
    let home = Home::new().with_own(": 1:0;ls\n").with_shells("pwd\n");
    fs::set_permissions(home.shells(), Permissions::from_mode(0o000)).expect("its owner's to say");
    if fs::read(home.shells()).is_ok() {
        // This user reads every file.
        return;
    }
    assert_eq!(
        warned(&home),
        ["the shell's history file cannot be read: permission denied (said once)"]
    );
}

#[test]
fn a_damaged_file_is_read_as_far_as_it_can_be_and_that_is_said() {
    let home = Home::new().with_shells(b": 1:0;ls\x83\n: 2:0;pwd\n");
    assert_eq!(
        warned(&home),
        [
            "the shell's history file is damaged in places, and is read as far as it can be (said once)"
        ]
    );
    let (before, _) = logged(|| home.worker().finds_before());
    assert_eq!(before, [ran("ls", 1), ran("pwd", 2)]);
}

#[test]
fn a_line_a_write_cut_short_is_no_command_and_the_next_is_whole() {
    let home = Home::new().with_own(": 1:0;ls\n: 2:0;rm -rf bui");
    let (before, _) = logged(|| {
        let worker = home.worker();
        assert_eq!(worker.finds_before(), [ran("ls", 1)]);
        worker.asked.keep(entry("pwd", 3));
        worker.ends();
        home.worker().finds_before()
    });
    assert_eq!(before, [ran("ls", 1), ran("pwd", 3)]);
    assert_eq!(text(&home.own()).lines().count(), 3);
}

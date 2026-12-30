// Clippy counts only what is under `#[cfg(test)]` as test code:
// without it, it refuses these tests and the panics they use.
#![cfg(test)]

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use flux_account::{Account, Asked, Kept, Unasked};
use flux_testdir::Scratch;
use flux_testlog::logged;

// Set for a stand-in's first run, which then ends at once.
const WARM: &str = "FLUX_FAKE_ACCOUNT_WARM";
// More than a machine running many tests at once takes to start a script.
const ROOM: Duration = Duration::from_secs(30);
const OF_A_MAC: &str = "someone:*:501:20::0:0:Some One:/Users/someone:/bin/dash";
const OF_GETENT: &str = "someone:x:1000:1000:Some One:/home/someone:/bin/dash";

// Written by a child, a `sh` that writes the file, sets its mode and
// ends. The tests run on many threads, and a child another test starts
// while this process has the file open for writing keeps it open until
// that child starts its own program: run the file in that moment and
// Linux refuses it ("Text file busy").
fn write_program(path: &Path, script: &str) {
    let text = format!("#!/bin/sh\n[ -n \"${WARM}\" ] && exit 0\n{script}\n");
    let mut writer = Command::new("/bin/sh")
        .args(["-c", "cat > \"$1\" && chmod 755 \"$1\"", "sh"])
        .arg(path)
        .stdin(Stdio::piped())
        .spawn()
        .expect("a shell");
    let mut to_it = writer.stdin.take().expect("its input");
    let sent = to_it.write_all(text.as_bytes());
    drop(to_it);
    assert!(writer.wait().expect("the shell ends").success());
    sent.expect("the program is written");
    // A Mac looks a program over at its first run, which with many
    // tests at once takes seconds: a test that times a call must not
    // time that.
    let warmed = Command::new(path).env(WARM, "1").status();
    assert!(warmed.expect("the stand-in runs").success());
}

fn stand_in(scratch: &Scratch, name: &str, script: &str) -> PathBuf {
    let program = scratch.path().join(name);
    write_program(&program, script);
    program
}

// An account whose record a Mac's `id -P` is asked for, with a script in
// place of `id`.
fn of_a_mac(scratch: &Scratch, script: &str) -> Account {
    let id = stand_in(scratch, "id", script);
    Account::kept(Kept::Whole { id }).within(ROOM)
}

fn failed(what: Asked, code: i32) -> Result<PathBuf, Unasked> {
    Err(Unasked::Failed { what, code })
}

#[test]
fn a_macs_id_is_asked_for_the_whole_record_and_the_shell_is_its_last_field() {
    let scratch = Scratch::for_this_test(&[]);
    let script = format!("[ \"$*\" = -P ] || exit 9\necho '{OF_A_MAC}'");
    let account = of_a_mac(&scratch, &script);
    assert_eq!(account.shell(), Ok(PathBuf::from("/bin/dash")));
}

#[test]
fn elsewhere_getent_is_asked_for_the_record_of_the_number_id_prints() {
    let scratch = Scratch::for_this_test(&[]);
    let id = stand_in(&scratch, "id", "[ \"$*\" = -u ] || exit 9\necho 1000");
    let script = format!("[ \"$*\" = 'passwd 1000' ] || exit 9\necho '{OF_GETENT}'");
    let getent = stand_in(&scratch, "getent", &script);
    let account = Account::kept(Kept::ByNumber { id, getent }).within(ROOM);
    assert_eq!(account.shell(), Ok(PathBuf::from("/bin/dash")));
}

#[test]
fn getent_is_not_asked_where_id_fails_or_prints_no_number() {
    let scratch = Scratch::for_this_test(&[]);
    let getent = stand_in(&scratch, "getent", &format!("echo '{OF_GETENT}'"));
    let asked_with = |name: &str, script: &str| {
        let id = stand_in(&scratch, name, script);
        let kept = Kept::ByNumber {
            id,
            getent: getent.clone(),
        };
        Account::kept(kept).within(ROOM).shell()
    };
    assert_eq!(asked_with("id-failing", "exit 3"), failed(Asked::Number, 3));
    let unread = Err(Unasked::Unread {
        what: Asked::Number,
    });
    assert_eq!(asked_with("id-named", "echo someone"), unread);
}

// A record getent does not have: it prints nothing and ends with 2.
#[test]
fn a_program_that_fails_is_said_with_its_exit_code() {
    let scratch = Scratch::for_this_test(&[]);
    let id = stand_in(&scratch, "id", "echo 1000");
    let getent = stand_in(&scratch, "getent", "exit 2");
    let account = Account::kept(Kept::ByNumber { id, getent }).within(ROOM);
    assert_eq!(account.shell(), failed(Asked::Entry, 2));
    let printing = of_a_mac(&scratch, &format!("echo '{OF_A_MAC}'\nexit 1")).shell();
    assert_eq!(
        printing,
        failed(Asked::Record, 1),
        "what it printed is not read"
    );
}

#[test]
fn a_program_that_is_not_there_is_said() {
    let scratch = Scratch::for_this_test(&[]);
    let id = scratch.path().join("no-such-id");
    let account = Account::kept(Kept::Whole { id });
    let what = Asked::Record;
    assert_eq!(account.shell(), Err(Unasked::NotThere { what }));
}

// The record holds the person's secrets no more than the environment
// does, but the program is one Flux did not write.
#[test]
fn the_program_is_handed_nothing_of_the_environment_flux_was_started_in() {
    let scratch = Scratch::for_this_test(&[]);
    // A `sh` started with no search path sets one of its own.
    assert!(std::env::var_os("HOME").is_some(), "the test has a home");
    let script = format!("[ -z \"$HOME\" ] || exit 9\necho '{OF_A_MAC}'");
    let account = of_a_mac(&scratch, &script);
    assert_eq!(account.shell(), Ok(PathBuf::from("/bin/dash")));
}

#[test]
fn a_program_that_takes_too_long_is_stopped_and_said_to_have() {
    let scratch = Scratch::for_this_test(&[]);
    let pid_file = scratch.path().join("pid");
    let script = format!("echo $$ > '{}'\nexec /bin/sleep 600", pid_file.display());
    let limit = Duration::from_millis(300);
    let account = of_a_mac(&scratch, &script).within(limit);
    let what = Asked::Record;
    assert_eq!(account.shell(), Err(Unasked::TimedOut { what, limit }));
    let pid = std::fs::read_to_string(&pid_file).expect("it had started");
    let asked = Command::new("/bin/kill").args(["-0", pid.trim()]).output();
    assert!(!asked.expect("kill runs").status.success(), "it is gone");
}

#[test]
fn a_program_that_prints_far_more_than_a_record_is_stopped() {
    let scratch = Scratch::for_this_test(&[]);
    let script = "while :; do echo someone:x:1:1:::/bin/dash; done";
    let what = Asked::Record;
    let stopped = of_a_mac(&scratch, script).shell();
    assert_eq!(stopped, Err(Unasked::TooMuch { what }));
}

#[test]
fn a_record_that_names_no_shell_from_the_root_gives_none() {
    let scratch = Scratch::for_this_test(&[]);
    let what = Asked::Record;
    for (name, printed, why) in [
        ("empty", "", Unasked::Unread { what }),
        ("words", "no such user", Unasked::Unread { what }),
        (
            "none",
            "someone:*:501:20::0:0:Some One:/Users/someone:",
            Unasked::NoShell,
        ),
        (
            "name",
            "someone:*:501:20::0:0::/Users/someone:zsh",
            Unasked::NotFromTheRoot,
        ),
    ] {
        let id = stand_in(&scratch, name, &format!("echo '{printed}'"));
        let account = Account::kept(Kept::Whole { id }).within(ROOM);
        assert_eq!(account.shell(), Err(why), "{name}");
    }
}

// The record names a person. Only its shell leaves the crate, and no
// line of the log and no error holds the rest.
#[test]
fn nothing_of_the_record_but_its_shell_is_logged_or_in_an_error() {
    let scratch = Scratch::for_this_test(&[]);
    let whole = of_a_mac(&scratch, &format!("echo '{OF_A_MAC}'"));
    let id = stand_in(&scratch, "failing", &format!("echo '{OF_A_MAC}'\nexit 4"));
    let failing = Account::kept(Kept::Whole { id }).within(ROOM);
    let (said, lines) = logged(|| (whole.shell(), failing.shell()));
    let said = format!(
        "{said:?} {:?}",
        said.1.as_ref().map_err(ToString::to_string)
    );
    assert!(said.contains("/bin/dash"), "{said}");
    let logged: Vec<&str> = lines.iter().map(|(_, text)| text.as_str()).collect();
    for part in ["someone", "Some One", "501"] {
        assert!(!said.contains(part), "{part} in {said}");
        assert!(!logged.iter().any(|line| line.contains(part)), "{logged:?}");
    }
}

// The real programs of the machine the tests run on: whoever runs them
// has a record, and its shell is a program that is there.
#[test]
fn this_systems_own_programs_name_the_shell_of_whoever_runs_the_tests() {
    let shell = Account::on_this_system().within(ROOM).shell();
    let shell = shell.expect("this account has a record with a shell");
    assert!(shell.is_absolute(), "{}", shell.display());
    assert!(shell.is_file(), "{}", shell.display());
}

use std::ffi::OsStr;
use std::fs::{self, Permissions};
use std::io::ErrorKind;
use std::os::unix::ffi::OsStrExt as _;
use std::os::unix::fs::{PermissionsExt as _, symlink};
use std::os::unix::net::UnixListener;
use std::path::Path;
use std::path::PathBuf;
use std::process::Command;
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

use flux_complete::{Candidate, Kind, Look};
use flux_lookup::{FolderWorker, Listed, Listing, Unlisted};
use flux_testdir::Scratch;
use flux_testlog::logged;
use log::Level;

use crate::helpers::DEADLINE;

fn worker() -> (FolderWorker, Receiver<Listed>) {
    let (tell, told) = channel();
    let worker = FolderWorker::start(move |listed| {
        // A test that has ended hears no more.
        let _gone = tell.send(listed);
    });
    (worker, told)
}

fn told_of(folder: PathBuf) -> Listed {
    let (mut worker, told) = worker();
    let number = worker.ask(folder, Instant::now());
    let listed = told.recv_timeout(DEADLINE).expect("it is told");
    assert_eq!(listed.number, number);
    listed
}

fn listed(at: &Path) -> Result<Listing, Unlisted> {
    told_of(at.to_path_buf()).listing
}

fn names(listing: &Listing) -> Vec<(&str, Kind)> {
    let mut names: Vec<_> = listing
        .found
        .candidates
        .iter()
        .map(|entry| (entry.name(), entry.kind()))
        .collect();
    names.sort_unstable_by_key(|(name, _)| *name);
    names
}

#[test]
fn each_entry_is_there_with_its_kind_and_a_link_says_whether_it_leads_to_a_folder() {
    let test = Scratch::for_this_test(&[("a file", ""), (".hidden", "")]);
    let at = |name: &str| test.path().join(name);
    fs::create_dir_all(at("folder")).expect("a folder");
    symlink(at("folder"), at("to a folder")).expect("a link");
    symlink(at("a file"), at("to a file")).expect("a link");
    symlink(at("gone"), at("to nothing")).expect("a link");
    symlink(at("round"), at("round")).expect("a link");
    let socket = UnixListener::bind(at("s"));
    let link = |is_to_a_folder| Kind::Link { is_to_a_folder };
    let listing = listed(test.path()).expect("a folder");
    let mut wanted = vec![
        (".hidden", Kind::File),
        ("a file", Kind::File),
        ("folder", Kind::Folder),
        ("round", link(false)),
        ("s", Kind::Other),
        ("to a file", link(false)),
        ("to a folder", link(true)),
        ("to nothing", link(false)),
    ];
    if socket.is_err() {
        // Where no socket can be made, or not by so long a name.
        wanted.retain(|(name, _)| *name != "s");
    }
    assert_eq!(names(&listing), wanted);
    assert_eq!((listing.left_out, listing.found.is_cut), (0, false));
    let asked = Look::Folder(test.path().to_path_buf());
    assert_eq!(listing.found.look, asked, "it serves no other");
}

// Opened, the pipe might hold the thread up for ever.
#[test]
fn what_is_no_folder_or_has_gone_or_may_not_be_read_is_said_to_be_so() {
    let test = Scratch::for_this_test(&[("file", "")]);
    let at = |name: &str| test.path().join(name);
    let made = Command::new("mkfifo").arg(at("pipe")).status();
    assert!(made.expect("mkfifo runs").success());
    symlink(at("pipe"), at("to the pipe")).expect("a link");
    for name in ["pipe", "to the pipe", "file", "file/under", "pipe/under"] {
        assert_eq!(listed(&at(name)), Err(Unlisted::NotAFolder), "{name}");
    }
    assert_eq!(listed(&at("gone")), Err(Unlisted::Gone));
    let with_a_nul = listed(&at("a\0b"));
    let no_path = Unlisted::System(ErrorKind::InvalidInput);
    assert_eq!(with_a_nul, Err(no_path));

    fs::create_dir_all(at("closed")).expect("a folder");
    let allow = |mode| fs::set_permissions(at("closed"), Permissions::from_mode(mode));
    allow(0o000).expect("its owner's to say");
    let is_read_all_the_same = fs::read_dir(at("closed")).is_ok();
    let closed = listed(&at("closed"));
    allow(0o755).expect("its owner's to say");
    if !is_read_all_the_same {
        let refused = Unlisted::System(ErrorKind::PermissionDenied);
        assert_eq!(closed, Err(refused));
        assert_eq!(
            refused.to_string(),
            "the folder cannot be read: permission denied"
        );
    }
}

#[test]
fn a_name_no_line_can_hold_is_left_out_and_counted() {
    let test = Scratch::for_this_test(&[
        ("plain", ""),
        ("two words", ""),
        ("line\nbreak", ""),
        ("tab\there", ""),
        ("-rf", ""),
        ("~", ""),
        ("$x", ""),
        ("it's", ""),
    ]);
    // A disk that takes only text as a name, as a Mac's does, refuses it.
    let no_text = test.path().join(OsStr::from_bytes(b"bad\xff"));
    let left_out = 2 + usize::from(fs::write(no_text, "").is_ok());
    let listing = listed(test.path()).expect("a folder");
    let kept: Vec<&str> = names(&listing).into_iter().map(|(name, _)| name).collect();
    assert_eq!(kept, ["$x", "-rf", "it's", "plain", "two words", "~"]);
    assert_eq!(listing.left_out, left_out);
}

#[test]
fn of_a_folder_of_very_many_ten_thousand_are_listed_and_that_is_said() {
    let test = Scratch::for_this_test(&[]);
    let make = |number: u32| fs::write(test.path().join(format!("f{number}")), "");
    for number in 0..10_000 {
        make(number).expect("a file");
    }
    let count = |listing: Listing| (listing.found.candidates.len(), listing.found.is_cut);
    assert_eq!(listed(test.path()).map(count), Ok((10_000, false)));
    make(10_000).expect("a file");
    assert_eq!(listed(test.path()).map(count), Ok((10_000, true)));
}

// Each answer holds its thread up, as a dead disk would, until the test lets
// it go.
fn held_up() -> (FolderWorker, Receiver<u64>, Sender<()>) {
    let (tell, told) = channel();
    let (let_go, waits) = channel();
    let waits = Mutex::new(waits);
    let worker = FolderWorker::start(move |listed: Listed| {
        // Once the test has ended nobody hears, or lets it go.
        let _heard = tell.send(listed.number);
        let _let_go = waits.lock().expect("no test panics with it").recv();
    });
    (worker, told, let_go)
}

#[test]
fn of_the_questions_that_wait_only_the_newest_is_answered() {
    let test = Scratch::for_this_test(&[]);
    let (mut worker, told, let_go) = held_up();
    let now = Instant::now();
    let mut ask = || worker.ask(test.path().to_path_buf(), now);
    let first = ask();
    assert_eq!(told.recv_timeout(DEADLINE), Ok(first));
    let _dropped = [ask(), ask()];
    let newest = ask();
    assert!(newest > first);
    let_go.send(()).expect("the thread waits");
    assert_eq!(told.recv_timeout(DEADLINE), Ok(newest));
    // It ends with nobody left to ask, and that waits for no answer.
    drop(worker);
    let_go.send(()).expect("the thread waits");
    assert_eq!(
        told.recv_timeout(DEADLINE),
        Err(RecvTimeoutError::Disconnected)
    );
}

#[test]
fn a_question_that_finds_every_thread_held_up_is_given_another_up_to_four() {
    let test = Scratch::for_this_test(&[]);
    let (mut worker, told, let_go) = held_up();
    let start = Instant::now();
    let mut ask = |after| {
        let now = start + Duration::from_millis(after);
        worker.ask(test.path().to_path_buf(), now)
    };
    let ((), lines) = logged(|| {
        // Each long enough after the last, but for the second.
        let first = ask(0);
        assert_eq!(told.recv_timeout(DEADLINE), Ok(first));
        let _waits_for_the_first = ask(299);
        for after in [300, 600, 900] {
            let late = ask(after);
            assert_eq!(told.recv_timeout(DEADLINE), Ok(late), "at {after}");
        }
        let _past_the_bound = [ask(1200), ask(1500)];
        let newest = ask(1800);
        assert_eq!(told.try_recv().ok(), None, "none is left to list it");
        let_go.send(()).expect("they wait");
        assert_eq!(told.recv_timeout(DEADLINE), Ok(newest));
    });
    let warnings = [
        "a folder does not answer, and others are listed on another thread (said once)",
        "too many folders do not answer: none is listed until one does (said once)",
    ];
    assert_eq!(
        lines,
        warnings.map(|line| (Level::Warn, line.to_owned())).to_vec()
    );
}

#[test]
fn nothing_of_a_folder_or_its_names_is_printed() {
    let test = Scratch::for_this_test(&[("secret", "")]);
    let listing = listed(test.path());
    let printed = format!("{listing:?} {:?}", worker().0);
    assert!(!printed.contains("secret") && !printed.contains("flux-test"));
    assert_eq!(
        listing.map(|listing| listing.found.candidates),
        Ok(Vec::from_iter(Candidate::of(b"secret", Kind::File)))
    );
}

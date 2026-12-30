use std::fs;
use std::os::unix::fs::MetadataExt as _;
use std::time::{Duration, Instant};

use flux_history::Wrote;
use flux_lookup::{Found, HistoryFiles, HistoryWorker};
use flux_testlog::logged;

use crate::helpers::{DEADLINE, Home, Worker, adds, entry, ran, said, text};

fn logging<T>(work: impl FnOnce() -> T) -> T {
    logged(work).0
}

#[test]
fn both_files_are_one_list_as_it_starts() {
    let home = Home::new()
        .with_own(": 150:0;in flux\n: 301:0;both\n")
        .with_shells(": 100:0;before\n: 300:4;both\n");
    let before = logging(|| home.worker().finds_before());
    assert_eq!(
        before,
        [ran("before", 100), ran("in flux", 150), ran("both", 300)]
    );
}

#[test]
fn with_neither_file_nothing_is_told_and_nothing_is_made_until_a_command_is_kept() {
    let home = Home::new();
    assert_eq!(logging(|| home.worker().ends()), 0);
    assert!(!home.folder().exists());
    let worker = home.worker();
    worker.asked.keep(entry("ls", 7));
    worker.asked.keep(entry("two\nlines", 8));
    worker.ends();
    assert_eq!(text(&home.own()), ": 7:0;ls\n: 8:0;two\\nlines\n");
    let mode = |path| fs::metadata(path).expect("it is there").mode() & 0o777;
    assert_eq!((mode(home.folder()), mode(home.own())), (0o700, 0o600));
    assert_eq!(
        logging(|| home.worker().finds_before()),
        [ran("ls", 7), ran("two\nlines", 8)]
    );
}

#[test]
fn what_the_shells_file_gains_is_told_when_asked_less_what_flux_ran() {
    let home = Home::new().with_shells(": 100:0;ls\n");
    logging(|| {
        let worker = home.worker();
        assert_eq!(worker.finds_before(), [ran("ls", 100)]);
        // Asked with nothing new nothing is told.
        worker.asked.read_again();
        worker.asked.keep(entry("cargo test", 200));
        adds(&home.shells(), ": 201:0;cargo test\n: 210:0;elsewhere\n");
        worker.asked.read_again();
        assert_eq!(worker.finds_new(), [ran("elsewhere", 210)]);
        // One still being written is told once it is whole.
        adds(&home.shells(), ": 220:0;whole\n: 230:0;rm -rf bui");
        worker.asked.read_again();
        assert_eq!(worker.finds_new(), [ran("whole", 220)]);
        adds(&home.shells(), "ld/tmp\n");
        worker.asked.read_again();
        assert_eq!(worker.finds_new(), [ran("rm -rf build/tmp", 230)]);
        assert_eq!(worker.ends(), 0);
    });
}

#[test]
fn a_shells_file_that_comes_only_later_is_read_then() {
    let home = Home::new().with_own(": 1:0;ls\n");
    logging(|| {
        let worker = home.worker();
        assert_eq!(worker.finds_before(), [ran("ls", 1)]);
        fs::write(home.shells(), ": 5:0;first\n").expect("a file");
        worker.asked.read_again();
        assert_eq!(worker.finds_new(), [ran("first", 5)]);
    });
}

// Of a file past the bound the end is read, and the command the bound fell
// in is left out.
#[test]
fn of_a_huge_file_the_end_alone_is_read() {
    let line = |nth: u32| format!(": 5:0;{nth} {}\n", "x".repeat(1_000));
    let huge: String = (0..9_000).map(line).collect();
    assert!(huge.len() > 9_000_000);
    let home = Home::new().with_shells(&huge);
    let before = logging(|| home.worker().finds_before());
    let first = 9_000 - u32::try_from(before.len()).expect("thousands");
    assert!((8_000..8_400).contains(&before.len()), "{}", before.len());
    let whole = format!(": 5:0;{}\n", before[0].0);
    assert_eq!(whole, line(first));
    assert!(before[before.len() - 1].0.starts_with("8999 "));
}

// Each has its own worker, as two windows of two programs would.
#[test]
fn two_fluxes_that_keep_commands_at_once_lose_none_and_run_none_together() {
    let home = Home::new();
    let workers = [home.worker(), home.worker()];
    let whose = ["one", "other"];
    for nth in 0..200 {
        for (worker, who) in workers.iter().zip(whose) {
            worker.asked.keep(entry(&format!("{who} {nth}"), nth));
        }
    }
    for worker in workers {
        worker.ends();
    }
    let text = text(&home.own());
    assert_eq!(text.lines().count(), 400);
    for who in whose {
        let of_one = text.lines().filter(|line| line.contains(who));
        let expected = (0..200_u8).map(|nth| format!(": {nth}:0;{who} {nth}"));
        assert!(of_one.eq(expected), "{who}'s are whole and in order");
    }
}

#[test]
fn nothing_printed_says_a_path_or_a_command_or_how_many_there_are() {
    let home = Home::new().with_own(": 1:0;secret\n");
    let files = HistoryFiles {
        folder: Some(home.folder()),
        shells: Some(home.of_zsh()),
    };
    assert_eq!(format!("{files:?}"), "hidden");
    logging(|| {
        let worker = home.worker();
        let (found, _) = worker.finds();
        assert_eq!(format!("{found:?}"), "hidden");
        worker.asked.keep(entry("secret", 2));
        assert_eq!(format!("{:?}", worker.asked), "hidden");
    });
}

// Asked to read again before it was told of the command: the file has it by
// the time it is read.
#[test]
fn a_command_kept_only_after_the_file_was_asked_for_is_not_told_of_as_new() {
    let home = Home::new().with_shells(": 1:0;ls\n");
    let (let_go, waits) = std::sync::mpsc::channel::<()>();
    let (tell, told) = std::sync::mpsc::channel();
    let files = HistoryFiles {
        folder: Some(home.folder()),
        shells: Some(home.of_zsh()),
    };
    let worker = HistoryWorker::start(files, move |found| {
        tell.send(found).expect("the test listens");
        let _let_go = waits.recv();
    });
    let hears = || told.recv_timeout(DEADLINE).expect("it is told");
    assert!(matches!(hears(), Found::Before(_)));
    adds(&home.shells(), ": 5:0;make\n: 6:0;elsewhere\n");
    worker.read_again();
    worker.keep(entry("make", 5));
    drop(let_go);
    match hears() {
        Found::New(entries) => assert_eq!(said(&entries), [ran("elsewhere", 6)]),
        Found::Before(_) => panic!("that was told"),
    }
    drop(worker);
    assert_eq!(text(&home.own()), ": 5:0;make\n");
}

// Held up where it tells, as a disk that has gone would hold it up.
#[test]
fn a_thread_that_is_held_up_holds_nobody_up_but_for_a_moment() {
    let home = Home::new().with_own(": 1:0;ls\n");
    let (let_go, waits) = std::sync::mpsc::channel::<()>();
    let (at, is_at) = std::sync::mpsc::channel();
    let files = HistoryFiles {
        folder: Some(home.folder()),
        shells: None,
    };
    let worker = HistoryWorker::start(files, move |_: Found| {
        at.send(()).expect("the test listens");
        let _let_go = waits.recv();
    });
    is_at.recv_timeout(DEADLINE).expect("it is there");
    let began = Instant::now();
    worker.read_again();
    worker.keep(entry("pwd", 2));
    assert!(began.elapsed() < Duration::from_millis(500), "it waits not");
    let ((), lines) = logged(|| drop(worker));
    assert!(began.elapsed() < Duration::from_secs(5));
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].1.starts_with("a disk does not answer"));
    drop(let_go);
}

#[test]
fn with_no_folder_and_no_shells_file_there_is_nothing_to_read_or_keep() {
    let files = HistoryFiles {
        folder: None,
        shells: None,
    };
    let worker = Worker::of(files);
    worker.asked.keep(entry("ls", 1));
    worker.asked.read_again();
    assert_eq!(worker.ends(), 0);
}

// Each shell writes its own way, and the worker reads a file the way
// its shell wrote it: what zsh would take for three commands is one of
// fish's, and bash's line of a time is no command.
#[test]
fn the_shells_file_is_read_the_way_the_shell_it_is_of_wrote_it() {
    for (wrote, file, new) in [
        (
            Wrote::Fish,
            "- cmd: echo a\\nb\n  when: 7\n  paths:\n    - b\n",
            "- cmd: make\n  when: 9\n",
        ),
        (Wrote::Bash, "#7\necho a\n", "#9\nmake\n"),
    ] {
        let home = Home::new().with_shells(file);
        let files = HistoryFiles {
            folder: Some(home.folder()),
            shells: Some(home.written_by(wrote)),
        };
        let first = if wrote == Wrote::Fish {
            "echo a\nb"
        } else {
            "echo a"
        };
        // The worker's thread hands on what it logged, which is caught
        // only once a `logged` has begun.
        logging(|| {
            let worker = Worker::of(files);
            assert_eq!(worker.finds_before(), [ran(first, 7)], "{wrote:?}");
            adds(&home.shells(), new);
            worker.asked.read_again();
            assert_eq!(worker.finds_new(), [ran("make", 9)], "{wrote:?}");
        });
    }
}

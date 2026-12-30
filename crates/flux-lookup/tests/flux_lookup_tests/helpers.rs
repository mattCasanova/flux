use std::fs::{self, OpenOptions};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use flux_history::{Entry, Wrote};
use flux_lookup::{Found, HistoryFiles, HistoryWorker, ShellsHistory};
use flux_testdir::Scratch;
use flux_testlog::{Line, logged_here};

// Only a thread that never comes waits this long.
pub(crate) const DEADLINE: Duration = Duration::from_secs(20);

// A home made up for one test, and the two files in it.
pub(crate) struct Home {
    test: Scratch,
}

impl Home {
    pub(crate) fn new() -> Self {
        Self {
            test: Scratch::for_this_test(&[]),
        }
    }

    pub(crate) fn folder(&self) -> PathBuf {
        self.test.path().join(".local/share/flux")
    }

    pub(crate) fn own(&self) -> PathBuf {
        self.folder().join("history")
    }

    pub(crate) fn shells(&self) -> PathBuf {
        self.test.path().join(".zsh_history")
    }

    // The shell's file, as one zsh wrote.
    pub(crate) fn of_zsh(&self) -> ShellsHistory {
        self.written_by(Wrote::Zsh)
    }

    pub(crate) fn written_by(&self, wrote: Wrote) -> ShellsHistory {
        ShellsHistory {
            file: self.shells(),
            wrote,
        }
    }

    pub(crate) fn with_own(self, text: &str) -> Self {
        fs::create_dir_all(self.folder()).expect("a folder");
        fs::write(self.own(), text).expect("a file");
        self
    }

    pub(crate) fn with_shells(self, text: impl AsRef<[u8]>) -> Self {
        fs::write(self.shells(), text).expect("a file");
        self
    }

    pub(crate) fn worker(&self) -> Worker {
        let files = HistoryFiles {
            folder: Some(self.folder()),
            shells: Some(self.of_zsh()),
        };
        Worker::of(files)
    }
}

pub(crate) fn adds(file: &Path, text: &str) {
    let opened = OpenOptions::new().append(true).open(file);
    opened
        .and_then(|mut end| end.write_all(text.as_bytes()))
        .expect("a file that is there");
}

pub(crate) fn text(file: &Path) -> String {
    fs::read_to_string(file).expect("a file that is there")
}

// The real worker, and what it told of on its own thread, with what was
// logged there until then.
pub(crate) struct Worker {
    pub(crate) asked: HistoryWorker,
    told: Receiver<(Found, Vec<Line>)>,
}

impl Worker {
    pub(crate) fn of(files: HistoryFiles) -> Self {
        let (tell, told) = channel();
        let asked = HistoryWorker::start(files, move |found| {
            // A test that has ended hears no more.
            let _gone = tell.send((found, logged_here()));
        });
        Self { asked, told }
    }

    pub(crate) fn finds(&self) -> (Found, Vec<Line>) {
        self.told.recv_timeout(DEADLINE).expect("it is told")
    }

    pub(crate) fn finds_before(&self) -> Vec<(String, Option<u64>)> {
        match self.finds().0 {
            Found::Before(entries) => said(&entries),
            Found::New(entries) => panic!("not from before: {:?}", said(&entries)),
        }
    }

    pub(crate) fn finds_new(&self) -> Vec<(String, Option<u64>)> {
        match self.finds().0 {
            Found::New(entries) => said(&entries),
            Found::Before(entries) => panic!("from before: {:?}", said(&entries)),
        }
    }

    // It waits for what it was asked to keep. What it told of since.
    pub(crate) fn ends(self) -> usize {
        drop(self.asked);
        self.told.iter().count()
    }
}

pub(crate) fn said(entries: &[Entry]) -> Vec<(String, Option<u64>)> {
    entries
        .iter()
        .map(|entry| (entry.command().to_owned(), entry.at()))
        .collect()
}

pub(crate) fn ran(command: &str, at: u64) -> (String, Option<u64>) {
    (command.to_owned(), Some(at))
}

pub(crate) fn entry(command: &str, at: u64) -> Entry {
    Entry::of(command.as_bytes().to_vec(), Some(at)).expect("one that is kept")
}

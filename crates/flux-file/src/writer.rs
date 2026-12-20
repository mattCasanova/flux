use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender};
use std::thread::JoinHandle;

use crate::constants::WRITER_THREAD;
use crate::format::Format;
use crate::write::{Change, set};
use crate::write_error::WriteError;

// One of Flux's files, as something to send changes to. Each is
// written by a thread of its own, so whoever asks (the thread that
// draws) never waits on the disk: a write waits until the bytes are
// on it, which a slow or networked disk can make long. Changes that
// pile up while one is being written go in together, and of several
// for one key only the last is written.
#[derive(Debug)]
pub struct Writer {
    // Before `worker`, so it is dropped first: the closed channel is
    // what tells the worker to finish, and `worker` then waits for it.
    // What was asked for is on disk before a dropped Writer is gone,
    // so nothing is lost when Flux closes.
    jobs: Sender<Vec<Change>>,
    #[expect(dead_code, reason = "held for its drop, which waits for the thread")]
    worker: Worker,
}

// What became of the changes that went into one write.
#[derive(Debug)]
pub struct Written {
    pub file: PathBuf,
    pub changes: Vec<Change>,
    pub result: Result<(), WriteError>,
}

impl Writer {
    // `report` is told of each write, on the writing thread: it is
    // where a caller logs, or sends word back to its own thread.
    pub fn start<R>(file: PathBuf, format: Format, report: R) -> std::io::Result<Self>
    where
        R: Fn(Written) + Send + 'static,
    {
        let (jobs, waiting) = std::sync::mpsc::channel();
        let worker = std::thread::Builder::new()
            .name(WRITER_THREAD.to_owned())
            .spawn(move || work(&file, &format, &waiting, &report))?;
        Ok(Self {
            jobs,
            worker: Worker(Some(worker)),
        })
    }

    pub fn set(&self, changes: Vec<Change>) {
        if let Err(unsent) = self.jobs.send(changes) {
            log::error!(
                "not written, the thread that writes the file has ended: {}",
                listed(&unsent.0)
            );
        }
    }
}

#[derive(Debug)]
struct Worker(Option<JoinHandle<()>>);

impl Drop for Worker {
    fn drop(&mut self) {
        if let Some(worker) = self.0.take()
            && worker.join().is_err()
        {
            log::error!("the thread that writes a file ended badly: a change may not be saved");
        }
    }
}

fn work<R: Fn(Written)>(file: &Path, format: &Format, waiting: &Receiver<Vec<Change>>, report: &R) {
    while let Ok(first) = waiting.recv() {
        let mut asked = first;
        asked.extend(waiting.try_iter().flatten());
        let changes = latest(asked);
        let result = set(file, format, &changes);
        report(Written {
            file: file.to_path_buf(),
            changes,
            result,
        });
    }
}

// The last value asked for each key, in the order the keys were first
// asked for.
fn latest(asked: Vec<Change>) -> Vec<Change> {
    let mut kept: Vec<Change> = Vec::new();
    for change in asked {
        match kept
            .iter_mut()
            .find(|earlier| earlier.table == change.table && earlier.key == change.key)
        {
            Some(earlier) => *earlier = change,
            None => kept.push(change),
        }
    }
    kept
}

pub(crate) fn listed(changes: &[Change]) -> String {
    changes
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(", ")
}

impl Written {
    // Its changes as one line: `[sidebar] width = 300, [theme] name = "nord"`.
    #[must_use]
    pub fn changes_listed(&self) -> String {
        listed(&self.changes)
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::sync::mpsc::{Receiver, channel};

    use flux_testdir::Scratch;
    use flux_testlog::{at, logged};
    use log::Level;

    use super::{Worker, Writer, Written, latest, work};
    use crate::format::Format;
    use crate::write::{Change, NewValue};
    use crate::write_error::WriteError;

    const FORMAT: Format = Format {
        migrations: &[],
        max_bytes: 1024,
    };
    const FILE: &str = "config.toml";

    const fn width(to: i64) -> Change {
        Change {
            table: "sidebar",
            key: "width",
            to: NewValue::Whole(to),
        }
    }

    const fn shown(to: bool) -> Change {
        Change {
            table: "sidebar",
            key: "visible",
            to: NewValue::Flag(to),
        }
    }

    fn text(scratch: &Scratch) -> String {
        std::fs::read_to_string(scratch.path().join(FILE)).unwrap_or_else(|error| panic!("{error}"))
    }

    // A writer on `folder`'s file, and where its reports arrive.
    fn writer(folder: &Path) -> (Writer, Receiver<Written>) {
        let (reports, arriving) = channel();
        // A test that has stopped listening has read all it asked for.
        let report = move |written| {
            let _unheard = reports.send(written);
        };
        let writer = Writer::start(folder.join(FILE), FORMAT, report)
            .unwrap_or_else(|error| panic!("{error}"));
        (writer, arriving)
    }

    #[test]
    fn of_several_changes_to_one_key_only_the_last_is_kept_in_the_order_first_asked() {
        let asked = vec![width(301), shown(false), width(302), width(303)];
        assert_eq!(latest(asked), [width(303), shown(false)]);
        assert_eq!(latest(Vec::new()), []);
    }

    #[test]
    fn a_change_sent_is_written_and_reported() {
        let scratch =
            Scratch::with_files("writer-one", &[(FILE, "[sidebar]\nwidth = 200 # mine\n")]);
        let (writer, arriving) = writer(scratch.path());
        writer.set(vec![width(300)]);
        let written = arriving.recv().unwrap_or_else(|error| panic!("{error}"));
        assert!(written.result.is_ok(), "{:?}", written.result);
        assert_eq!(written.changes, [width(300)]);
        assert_eq!(written.changes_listed(), "[sidebar] width = 300");
        assert_eq!(written.file, scratch.path().join(FILE));
        assert_eq!(text(&scratch), "[sidebar]\nwidth = 300 # mine\n");
    }

    // Flux closing right after a drag must not lose the width.
    #[test]
    fn a_writer_dropped_has_written_all_it_was_sent() {
        let scratch = Scratch::with_files("writer-drop", &[(FILE, "[sidebar]\nwidth = 200\n")]);
        let (writer, arriving) = writer(scratch.path());
        for to in 201..=260 {
            writer.set(vec![width(to)]);
        }
        writer.set(vec![shown(false)]);
        drop(writer);
        assert_eq!(text(&scratch), "[sidebar]\nwidth = 260\nvisible = false\n");
        let reported = arriving.iter().count();
        assert!((1..=61).contains(&reported), "{reported} reports");
    }

    // Driven by hand, with every change already waiting: one write.
    #[test]
    fn changes_that_piled_up_go_in_together_as_one_write() {
        let scratch = Scratch::with_files("writer-pile", &[(FILE, "[sidebar]\nwidth = 200\n")]);
        let (jobs, waiting) = channel();
        for to in [301, 302, 303] {
            jobs.send(vec![width(to)])
                .unwrap_or_else(|error| panic!("{error}"));
        }
        drop(jobs);
        let (reports, arriving) = channel();
        // A test that has stopped listening has read all it asked for.
        let report = move |written| {
            let _unheard = reports.send(written);
        };
        work(&scratch.path().join(FILE), &FORMAT, &waiting, &report);
        drop(report);
        let written: Vec<Written> = arriving.iter().collect();
        assert_eq!(written.len(), 1);
        assert_eq!(written[0].changes, [width(303)]);
        assert_eq!(text(&scratch), "[sidebar]\nwidth = 303\n");
    }

    #[test]
    fn a_write_that_fails_is_reported_and_the_writer_goes_on() {
        let scratch = Scratch::new("writer-none");
        let (writer, arriving) = writer(scratch.path());
        writer.set(vec![width(300)]);
        let first = arriving.recv().unwrap_or_else(|error| panic!("{error}"));
        assert!(
            matches!(first.result, Err(WriteError::NoFile)),
            "{:?}",
            first.result
        );
        std::fs::write(scratch.path().join(FILE), "").unwrap_or_else(|error| panic!("{error}"));
        writer.set(vec![width(301)]);
        let second = arriving.recv().unwrap_or_else(|error| panic!("{error}"));
        assert!(second.result.is_ok(), "{:?}", second.result);
        assert_eq!(text(&scratch), "[sidebar]\nwidth = 301\n");
    }

    #[test]
    fn a_change_sent_after_the_writing_thread_has_ended_is_an_error_in_the_log() {
        let (jobs, waiting) = channel();
        drop(waiting);
        let writer = Writer {
            jobs,
            worker: Worker(None),
        };
        let ((), said) = logged(|| writer.set(vec![width(300), shown(true)]));
        assert_eq!(
            at(&said, Level::Error),
            [
                "not written, the thread that writes the file has ended: [sidebar] width = 300, [sidebar] visible = true"
            ]
        );
    }
}

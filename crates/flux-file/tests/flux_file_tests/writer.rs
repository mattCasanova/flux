use std::path::Path;
use std::sync::mpsc::{Receiver, channel};

use flux_file::{Change, Format, NewValue, WriteError, Writer, Written};
use flux_testdir::Scratch;

const FORMAT: Format = Format {
    migrations: &[],
    max_bytes: 1024,
};
const FILE: &str = "config.toml";

const fn width(to: i64) -> Change {
    Change {
        table: Some("sidebar"),
        key: "width",
        to: NewValue::Whole(to),
    }
}

const fn shown(to: bool) -> Change {
    Change {
        table: Some("sidebar"),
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
    let writer =
        Writer::start(folder.join(FILE), FORMAT, report).unwrap_or_else(|error| panic!("{error}"));
    (writer, arriving)
}

#[test]
fn a_change_sent_is_written_and_reported() {
    let scratch = Scratch::with_files("writer-one", &[(FILE, "[sidebar]\nwidth = 200 # mine\n")]);
    let (writer, arriving) = writer(scratch.path());
    assert!(writer.set(vec![width(300)]), "handed to the thread");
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
        assert!(writer.set(vec![width(to)]));
    }
    assert!(writer.set(vec![shown(false)]));
    drop(writer);
    assert_eq!(text(&scratch), "[sidebar]\nwidth = 260\nvisible = false\n");
    let reported = arriving.iter().count();
    assert!((1..=61).contains(&reported), "{reported} reports");
}

#[test]
fn a_write_that_fails_is_reported_and_the_writer_goes_on() {
    let scratch = Scratch::new("writer-none");
    let (writer, arriving) = writer(scratch.path());
    assert!(writer.set(vec![width(300)]));
    let first = arriving.recv().unwrap_or_else(|error| panic!("{error}"));
    assert!(
        matches!(first.result, Err(WriteError::NoFile)),
        "{:?}",
        first.result
    );
    std::fs::write(scratch.path().join(FILE), "").unwrap_or_else(|error| panic!("{error}"));
    assert!(writer.set(vec![width(301)]));
    let second = arriving.recv().unwrap_or_else(|error| panic!("{error}"));
    assert!(second.result.is_ok(), "{:?}", second.result);
    assert_eq!(text(&scratch), "[sidebar]\nwidth = 301\n");
}

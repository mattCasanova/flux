//! A program that writes the clipboard (OSC 52) over and over, each
//! write in a read of its own: a pane's writes are held to one in a
//! window of time, and the last is never lost. The clock here is
//! stopped, and moves when a test moves it.

use std::time::Duration;

use flux_mux::CLIPBOARD_WINDOW;
use flux_testlog::logged;
use log::Level;

use super::clipboard::{osc52, said};
use super::test_app::{PROMPT, TestApp};
use crate::keys::Action;
use crate::settings::{Change, Setting, Value};

const MS: Duration = Duration::from_millis(1);

/// `one`, `two`, `three`, `four`, in base64.
const ONE: &str = "b25l";
const TWO: &str = "dHdv";
const THREE: &str = "dGhyZWU=";
const FOUR: &str = "Zm91cg==";

impl TestApp {
    /// An app with one tab at a prompt and its clock stopped.
    fn with_the_clock_stopped() -> Option<Self> {
        let mut t = Self::new()?;
        t.stop_clock();
        Some(t)
    }

    /// Move the clock on by `time` and let the timers have their
    /// look. When they ask to be woken next.
    fn after(&mut self, time: Duration) -> Option<std::time::Instant> {
        self.app.clock_ahead += time;
        self.app.run_timers(self.app.now())
    }
}

fn put(id: u64, bytes: usize) -> (Level, String) {
    let line = format!("pane {id}: a program put {bytes} bytes on the clipboard (OSC 52)");
    (Level::Info, line)
}

fn put_last_of(id: u64, bytes: usize, writes: usize) -> (Level, String) {
    let line = format!(
        "pane {id}: a program put {bytes} bytes on the clipboard (OSC 52): the last of {writes} writes, in place of the {} before it",
        writes - 1
    );
    (Level::Info, line)
}

/// A thousand writes, each in a read of its own and all in one
/// moment, cost two writes to the clipboard and two lines of log:
/// the first as it comes, and the last when the window ends, with
/// the count of those it replaced. The timers ask to be woken for
/// it, and not again after.
#[test]
fn a_flood_of_writes_over_many_reads_costs_two_writes_and_the_last_is_kept() {
    let Some(mut t) = TestApp::with_the_clock_stopped() else {
        return;
    };
    let id = t.focused_pane_id();
    let start = t.app.now();
    let ((), log) = logged(|| {
        t.feed(0, &osc52(ONE));
        for _ in 0..998 {
            t.feed(0, &osc52(TWO));
        }
        t.feed(0, &osc52(THREE));
    });
    assert_eq!(t.copied(), ["one"]);
    assert_eq!(said(&log), [put(id, 3)]);

    let end = start + CLIPBOARD_WINDOW;
    let (wake, log) = logged(|| t.after(MS * 99));
    assert_eq!(wake, Some(end), "woken at the window's end");
    assert_eq!(t.copied(), ["one"], "a moment early");
    assert_eq!(said(&log), []);

    let (wake, log) = logged(|| t.after(MS));
    assert_eq!(t.copied(), ["one", "three"]);
    assert_eq!(said(&log), [put_last_of(id, 5, 999)]);
    assert_eq!(wake, None, "nothing waits");
    assert_eq!(t.after(CLIPBOARD_WINDOW * 3), None);
    assert_eq!(t.copied(), ["one", "three"], "carried out once");
}

/// A program that never stops is still held to a write a window:
/// the write carried out at a window's end opens the next. Once a
/// window passes with nothing waiting, a write is carried out as it
/// comes.
#[test]
fn a_program_that_never_stops_writes_once_a_window() {
    let Some(mut t) = TestApp::with_the_clock_stopped() else {
        return;
    };
    t.feed(0, &osc52(ONE));
    for _ in 0..10 {
        for _ in 0..4 {
            t.feed(0, &osc52(TWO));
            t.after(CLIPBOARD_WINDOW / 4);
        }
    }
    // A second of writing: the first, and one for each window.
    let copied = t.copied();
    assert_eq!(copied.len(), 11, "{copied:?}");

    t.after(CLIPBOARD_WINDOW);
    let quiet = t.copied().len();
    t.after(CLIPBOARD_WINDOW);
    t.feed(0, &osc52(FOUR));
    let copied = t.copied();
    assert_eq!(copied.len(), quiet + 1, "carried out as it came");
    assert_eq!(copied.last().map(String::as_str), Some("four"));
}

/// The window is a pane's own: two panes that write in the same
/// moment are both carried out, and each holds its own next write.
#[test]
fn each_pane_has_a_window_of_its_own() {
    let Some(mut t) = TestApp::with_the_clock_stopped() else {
        return;
    };
    t.act(Action::NewTab);
    t.feed(1, PROMPT);
    t.feed(0, &osc52(ONE));
    t.feed(1, &osc52(TWO));
    assert_eq!(t.copied(), ["one", "two"]);
    t.feed(0, &osc52(THREE));
    t.after(CLIPBOARD_WINDOW / 2);
    t.feed(1, &osc52(FOUR));
    assert_eq!(t.copied(), ["one", "two"], "both wait");
    t.after(CLIPBOARD_WINDOW / 2);
    assert_eq!(t.copied(), ["one", "two", "three", "four"]);
}

/// A shell that ends with a write still waiting has it carried out
/// then: there is no later moment for it.
#[test]
fn a_write_that_waits_is_carried_out_when_its_shell_ends() {
    let Some(mut t) = TestApp::with_the_clock_stopped() else {
        return;
    };
    t.act(Action::NewTab);
    t.feed(1, PROMPT);
    let id = t.focused_pane_id();
    t.feed(1, &osc52(ONE));
    t.feed(1, &osc52(TWO));
    assert_eq!(t.copied(), ["one"]);
    let ((), log) = logged(|| t.exit(1));
    assert_eq!(t.tabs(), 1);
    assert_eq!(t.copied(), ["one", "two"]);
    assert_eq!(said(&log), [put(id, 3)]);
    assert_eq!(t.after(CLIPBOARD_WINDOW), None);
    assert_eq!(t.copied(), ["one", "two"]);
}

/// Writes switched off while one waits: it is not carried out, and
/// the log says so.
#[test]
fn a_write_that_waits_is_dropped_when_writes_are_switched_off() {
    let Some(mut t) = TestApp::with_the_clock_stopped() else {
        return;
    };
    let id = t.focused_pane_id();
    t.feed(0, &osc52(ONE));
    t.feed(0, &osc52(TWO));
    t.app.apply_setting(&Change {
        setting: Setting::ClipboardWrite,
        value: Value::Bool(false),
    });
    let (wake, log) = logged(|| t.after(CLIPBOARD_WINDOW));
    assert_eq!(t.copied(), ["one"]);
    assert_eq!(wake, None);
    assert_eq!(
        said(&log),
        [(
            Level::Info,
            format!(
                "pane {id}: a program asked to write the clipboard (OSC 52) and was refused: `[terminal] osc52_write` is off. Refusal 1 of this kind in the pane; the first and every 1000th are logged"
            )
        )]
    );
}

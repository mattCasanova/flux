//! For tests: what the code under test wrote to the log.
//!
//! The rule that a should-not-happen state is logged, not passed over
//! in silence, can only be held by a test that reads the log. Each
//! thread has its own lines, so tests running side by side do not see
//! each other's.
//!
//! No crate ships this one: it is a `[dev-dependencies]` entry and
//! nothing else, and the table of allowed edges in `flux-rules`
//! holds that.

use std::cell::RefCell;
use std::sync::Once;

use log::{Level, LevelFilter, Log, Metadata, Record};

thread_local! {
    static LINES: RefCell<Vec<(Level, String)>> = const { RefCell::new(Vec::new()) };
}

struct Capture;

impl Log for Capture {
    fn enabled(&self, _: &Metadata<'_>) -> bool {
        true
    }

    fn log(&self, record: &Record<'_>) {
        LINES.with_borrow_mut(|lines| lines.push((record.level(), record.args().to_string())));
    }

    fn flush(&self) {}
}

/// Run `work`; return what it returned and what it logged on this
/// thread, oldest first.
///
/// # Panics
///
/// If the test binary has set a logger of its own: the lines would
/// go there, and a test that reads none would pass blind.
#[expect(
    clippy::expect_used,
    reason = "a test helper: with another logger set no line is read, and the test must fail, not pass blind"
)]
pub fn logged<T>(work: impl FnOnce() -> T) -> (T, Vec<(Level, String)>) {
    static INSTALL: Once = Once::new();
    INSTALL.call_once(|| {
        log::set_logger(&Capture).expect("no other logger is set in this crate's tests");
        log::set_max_level(LevelFilter::Trace);
    });
    LINES.with_borrow_mut(Vec::clear);
    let out = work();
    (out, LINES.with_borrow_mut(std::mem::take))
}

/// The lines of `log` at `level`.
#[must_use]
pub fn at(log: &[(Level, String)], level: Level) -> Vec<&str> {
    log.iter()
        .filter(|(at, _)| *at == level)
        .map(|(_, line)| line.as_str())
        .collect()
}

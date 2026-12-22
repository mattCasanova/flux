use std::cell::RefCell;
use std::sync::Once;

use log::{Level, LevelFilter, Log, Metadata, Record};

// The one exception to "no globals" (Matt, 2026-12-19): the `log`
// crate sends every line to one logger per process, set once, so the
// logger that catches lines is a static, and each test's lines are its
// thread's own, so tests running side by side never see each other's.
// Only tests depend on this crate.
thread_local! {
    static LINES: RefCell<Vec<(Level, String)>> = const { RefCell::new(Vec::new()) };
}

struct Catch;

impl Log for Catch {
    fn enabled(&self, _: &Metadata<'_>) -> bool {
        true
    }

    fn log(&self, record: &Record<'_>) {
        LINES.with_borrow_mut(|lines| lines.push((record.level(), record.args().to_string())));
    }

    fn flush(&self) {}
}

// What `work` returned, and what it logged on this thread, oldest
// first. A line logged on another thread is not caught.
#[expect(
    clippy::expect_used,
    reason = "with another logger set no line is caught, and a test that reads none must fail, not pass blind"
)]
pub fn logged<T, W: FnOnce() -> T>(work: W) -> (T, Vec<(Level, String)>) {
    static INSTALL: Once = Once::new();
    INSTALL.call_once(|| {
        log::set_logger(&Catch).expect("no other logger is set in these tests");
        log::set_max_level(LevelFilter::Trace);
    });
    LINES.with_borrow_mut(Vec::clear);
    let out = work();
    (out, LINES.with_borrow_mut(std::mem::take))
}

#[must_use]
pub fn at(lines: &[(Level, String)], level: Level) -> Vec<&str> {
    lines
        .iter()
        .filter(|(at, _)| *at == level)
        .map(|(_, line)| line.as_str())
        .collect()
}

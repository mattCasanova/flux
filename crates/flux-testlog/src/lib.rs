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

#[cfg(test)]
mod tests {
    use log::Level;

    use super::{at, logged};

    #[test]
    fn the_work_gives_back_its_answer_and_every_line_it_logged_in_order() {
        let (answer, lines) = logged(|| {
            log::warn!("first");
            log::info!("second {}", 2_u8);
            log::trace!("third");
            42_u8
        });
        assert_eq!(answer, 42);
        assert_eq!(
            lines,
            [
                (Level::Warn, "first".to_owned()),
                (Level::Info, "second 2".to_owned()),
                (Level::Trace, "third".to_owned()),
            ]
        );
    }

    #[test]
    fn lines_logged_before_the_work_are_not_its_own() {
        let ((), before) = logged(|| log::error!("earlier"));
        assert_eq!(at(&before, Level::Error), ["earlier"]);
        log::error!("between");
        let ((), lines) = logged(|| ());
        assert_eq!(lines, []);
    }

    #[test]
    fn another_thread_s_lines_are_not_caught() {
        let ((), lines) = logged(|| {
            std::thread::spawn(|| log::warn!("elsewhere"))
                .join()
                .unwrap_or_else(|_| panic!("the other thread panicked"));
        });
        assert_eq!(lines, []);
    }

    #[test]
    fn at_keeps_the_lines_of_one_level() {
        let lines = [
            (Level::Warn, "a".to_owned()),
            (Level::Info, "b".to_owned()),
            (Level::Warn, "c".to_owned()),
        ];
        assert_eq!(at(&lines, Level::Warn), ["a", "c"]);
        assert_eq!(at(&lines, Level::Error), Vec::<&str>::new());
    }
}

// Clippy counts only what is under `#[cfg(test)]` as test code:
// without it, it refuses these tests and the panics they use.
#![cfg(test)]

use flux_testlog::{Line, at, logged, logged_by};
use log::Level;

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

#[test]
fn a_line_is_caught_with_who_logged_it_its_module_unless_it_names_another() {
    let ((), lines) = logged_by(|| {
        log::warn!("from here");
        log::debug!(target: "another_crate::its_module", "from there");
    });
    assert_eq!(
        lines,
        [
            Line {
                target: "flux_testlog_tests".to_owned(),
                level: Level::Warn,
                text: "from here".to_owned(),
            },
            Line {
                target: "another_crate::its_module".to_owned(),
                level: Level::Debug,
                text: "from there".to_owned(),
            },
        ]
    );
}

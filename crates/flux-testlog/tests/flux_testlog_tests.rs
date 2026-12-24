// Clippy counts only what is under `#[cfg(test)]` as test code:
// without it, it refuses these tests and the panics they use.
#![cfg(test)]

use flux_testlog::{Line, at, logged, logged_by, logged_here};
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

fn texts(lines: &[Line]) -> Vec<&str> {
    lines.iter().map(|line| line.text.as_str()).collect()
}

#[test]
fn a_thread_that_asks_is_given_its_own_lines_since_it_last_asked() {
    let (given, mine) = logged(|| {
        log::info!("the test's");
        std::thread::spawn(|| {
            log::warn!("first");
            log::warn!("second");
            let before = logged_here();
            log::warn!("third");
            [before, logged_here(), logged_here()]
        })
        .join()
        .unwrap_or_else(|_| panic!("the other thread panicked"))
    });
    assert_eq!(
        given.each_ref().map(|lines| texts(lines)),
        [vec!["first", "second"], vec!["third"], vec![]]
    );
    assert_eq!(at(&mine, Level::Info), ["the test's"]);
}

#[test]
fn asked_inside_a_logged_on_its_own_thread_it_takes_that_ones_lines() {
    let (taken, left) = logged(|| {
        log::info!("before");
        let taken = logged_here();
        log::info!("after");
        taken
    });
    assert_eq!(texts(&taken), ["before"]);
    assert_eq!(at(&left, Level::Info), ["after"]);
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

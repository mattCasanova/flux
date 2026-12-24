use flux_blocks::{Line, Scrollback};
use flux_cells::Row;
use flux_math::RowsTall;
use flux_testlog::{at, logged};
use log::Level;

use crate::helpers::wrapping;

const FULL: &str = "the scrollback holds its 3 lines: from here on the oldest go as new ones come";

fn texts(kept: &Scrollback) -> Vec<&str> {
    kept.lines().map(Line::text).collect()
}

// What a view at rest shows of the lines kept.
fn foot(kept: &Scrollback, width: u16, rows: usize) -> Vec<Row> {
    let column = kept.column(&[], width);
    column
        .in_view(
            column.rest(RowsTall::of_rows(rows)),
            RowsTall::of_rows(rows),
        )
        .into_parts()
        .0
}

fn numbered(from: usize, to: usize) -> Vec<Row> {
    (from..to)
        .map(|number| Row::from(number.to_string().as_str()))
        .collect()
}

#[test]
fn rows_lifted_are_kept_as_lines_oldest_first() {
    let mut kept = Scrollback::new(100);
    kept.keep(&[Row::from("one"), wrapping("tw"), Row::from("o")]);
    kept.keep(&[]);
    kept.keep(&[Row::from("three")]);
    assert_eq!(texts(&kept), ["one", "two", "three"]);
}

#[test]
fn a_line_left_open_by_one_lift_goes_on_with_the_next() {
    let mut kept = Scrollback::new(100);
    kept.keep(&[Row::from("one"), wrapping("abc")]);
    assert_eq!(texts(&kept), ["one", "abc"]);
    assert!(kept.lines().last().is_some_and(Line::is_open));
    kept.keep(&[wrapping("de"), Row::from("f"), Row::from("two")]);
    assert_eq!(texts(&kept), ["one", "abcdef", "two"]);
    assert!(kept.lines().all(|line| !line.is_open()));
}

#[test]
fn past_the_budget_the_oldest_lines_go() {
    let mut kept = Scrollback::new(3);
    kept.keep(&numbered(0, 3));
    assert_eq!(texts(&kept), ["0", "1", "2"]);
    kept.keep(&numbered(3, 5));
    assert_eq!(texts(&kept), ["2", "3", "4"]);
    kept.keep(&numbered(5, 100));
    assert_eq!(texts(&kept), ["97", "98", "99"]);
}

// Under a flood the oldest go at every lift.
#[test]
fn that_the_oldest_go_is_said_once_and_not_once_a_line() {
    let mut kept = Scrollback::new(3);
    let ((), lines) = logged(|| {
        kept.keep(&numbered(0, 3));
        kept.keep(&numbered(3, 50));
        for number in 50..60 {
            kept.keep(&numbered(number, number + 1));
        }
    });
    assert_eq!(at(&lines, Level::Debug), [FULL]);
    assert_eq!(lines.len(), 1, "and at no other level: {lines:?}");
    let ((), again) = logged(|| {
        kept.wipe();
        kept.keep(&numbered(0, 3));
        kept.keep(&numbered(3, 9));
        kept.keep(&numbered(9, 12));
    });
    assert_eq!(
        at(&again, Level::Debug),
        [FULL],
        "said again once there was room and it ran out again"
    );
}

#[test]
fn a_budget_of_no_lines_keeps_nothing() {
    let mut kept = Scrollback::new(0);
    kept.keep(&numbered(0, 10));
    assert_eq!(kept.lines().len(), 0);
    assert_eq!(foot(&kept, 80, 24), []);
}

#[test]
fn the_foot_is_the_newest_rows_wrapped_at_a_width_and_all_there_are_where_there_are_fewer() {
    let mut kept = Scrollback::new(100);
    kept.keep(&[Row::from("one"), Row::from("abcdefgh"), Row::from("two")]);
    assert_eq!(
        foot(&kept, 80, 2),
        [Row::from("abcdefgh"), Row::from("two")]
    );
    assert_eq!(
        foot(&kept, 80, 24),
        [Row::from("one"), Row::from("abcdefgh"), Row::from("two")]
    );
    assert_eq!(
        foot(&kept, 3, 3),
        [wrapping("def"), Row::from("gh"), Row::from("two")],
        "the foot may start part way down a line"
    );
    assert_eq!(foot(&kept, 3, 0), []);
}

// A program that erased its screen is shown nothing from before the
// erase, and what it erased is kept all the same.
#[test]
fn lines_under_the_floor_are_kept_and_are_not_in_the_foot() {
    let mut kept = Scrollback::new(100);
    kept.keep(&numbered(0, 5));
    kept.floor_here();
    assert_eq!(kept.lines().len(), 5);
    assert_eq!(foot(&kept, 80, 24), []);
    kept.keep(&numbered(5, 7));
    assert_eq!(kept.lines().len(), 7);
    assert_eq!(foot(&kept, 80, 24), [Row::from("5"), Row::from("6")]);
}

#[test]
fn the_floor_stays_under_the_same_line_as_the_oldest_go() {
    let mut kept = Scrollback::new(4);
    kept.keep(&numbered(0, 3));
    kept.floor_here();
    kept.keep(&numbered(3, 5));
    assert_eq!(texts(&kept), ["1", "2", "3", "4"]);
    assert_eq!(foot(&kept, 80, 24), [Row::from("3"), Row::from("4")]);
    kept.keep(&numbered(5, 9));
    assert_eq!(
        foot(&kept, 80, 24),
        numbered(5, 9),
        "with every line from before the floor gone, all are in view"
    );
}

#[test]
fn a_wipe_empties_it_and_takes_the_floor_with_the_lines() {
    let mut kept = Scrollback::new(100);
    kept.keep(&numbered(0, 5));
    kept.floor_here();
    kept.keep(&[wrapping("open")]);
    kept.wipe();
    assert_eq!(kept.lines().len(), 0);
    assert_eq!(foot(&kept, 80, 24), []);
    kept.keep(&[Row::from("after")]);
    assert_eq!(
        texts(&kept),
        ["after"],
        "and nothing goes on with what went"
    );
    assert_eq!(foot(&kept, 80, 24), [Row::from("after")]);
}

// A terminal is printed whole in the log, and what a program
// printed is not to be there.
#[test]
fn its_debug_text_says_how_many_lines_and_none_of_them() {
    let mut kept = Scrollback::new(100);
    kept.keep(&[Row::from("PRINTEDSECRET")]);
    let text = format!("{kept:?}");
    assert!(!text.contains("PRINTEDSECRET"), "{text}");
    assert!(text.contains("lines: 1"), "{text}");
}

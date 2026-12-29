use flux_cells::Row;
use flux_screenbuffer::Happened;

use crate::helpers::{as_rows, happened, rows_go, screen, text};
use crate::lifting::{
    Cut, Lines, MARK, all_said, column, cut_at_mark, feed, one_more_wait, resize,
};

// The rows of two columns that one line fills, no two of them alike.
fn a_line_of(rows: usize) -> Vec<String> {
    let one = |number| char::from(b'0' + u8::try_from(number).expect("under 64"));
    (0..rows)
        .map(|row| [one(row / 64), one(row % 64)].iter().collect())
        .collect()
}

// Those rows, in their order: each goes on in the next, and the last
// ends the line.
fn is_that_line(given: &[Row], line: &[String], said: &str) {
    assert_eq!(given.len(), line.len(), "{said}");
    let last = line.len() - 1;
    let differ = all_said(given)
        .into_iter()
        .zip(line)
        .enumerate()
        .position(|(at, ((text, wraps), row))| text != *row || wraps != (at < last));
    assert_eq!(differ, None, "{said}");
}

// More rows of one line than are held: an earlier lift gave the
// line open, and the mark's gives its end, or no row where none is
// left, the line ending there all the same.
#[test]
fn a_line_given_open_ends_at_the_mark() {
    let mut long = screen(2, 1);
    let line = a_line_of(1_201);
    feed(&mut long, &line.concat());
    let mut given = as_rows(long.lift());
    assert_eq!(given.len(), 1_000);
    given.extend(cut_at_mark(&mut long, "", Cut::All, "").unwrap());
    is_that_line(&given, &line, "its end");

    let mut none_left = screen(2, 1);
    let short = a_line_of(1_001);
    feed(&mut none_left, &short.concat());
    assert_eq!(as_rows(none_left.lift()).len(), 1_000);
    let taken = cut_at_mark(&mut none_left, "", Cut::AboveCursor, "");
    assert_eq!(taken, Some(Vec::new()));
    assert_eq!(text(&none_left), short[1_000..]);
}

// More rows than the bound on those that wait, a mark in the middle
// of them and one at the end: every line is given once, in order,
// and none is lost. The first cut comes with rows waiting that an
// ordinary lift would leave.
#[test]
fn no_row_is_lost_or_given_twice_with_thousands_waiting() {
    let line = |number: usize| format!("{number}{}", "x".repeat(number % 30));
    let bytes: Vec<u8> = (0..9_000)
        .flat_map(|number| {
            let mark = if number % 2_500 == 2_499 { MARK } else { "" };
            format!("{}{mark}\r\n", line(number)).into_bytes()
        })
        .collect();
    let mut screen = screen(10, 4);
    let mut lines = Lines::default();
    let (mut waits, mut marks) = (0, 0_usize);
    let mut feed = screen.feed(&bytes);
    while let Some(one) = feed.step() {
        if rows_go(&one) {
            one_more_wait(&mut waits, &bytes);
            lines.add(&as_rows(feed.lift()));
        } else {
            marks += 1;
            lines.add(&feed.lift_all().unwrap());
        }
    }
    lines.add(&feed.lift_all().unwrap());
    drop(feed);
    assert!(waits > 3, "{waits}");
    assert_eq!(marks, 3);
    assert_eq!(lines.whole(), (0..9_000).map(line).collect::<Vec<_>>());
    assert_eq!(screen.lost(), 0);
}

// Rows said to wait and taken by a cut are lifted as by any lift:
// the same feed says so again when more do, and none is lost.
#[test]
fn a_cut_in_answer_to_rows_that_wait_is_told_of_the_next_that_do() {
    for cut in Cut::BOTH {
        let written: Vec<String> = (0_u16..9_000)
            .map(|number| format!("{number:04}"))
            .collect();
        let bytes = written.join("\r\n");
        let mut screen = screen(10, 4);
        let mut given = Vec::new();
        let mut waits = 0;
        let mut feed = screen.feed(bytes.as_bytes());
        while let Some(one) = feed.step() {
            assert_eq!(one, Happened::RowsWait);
            one_more_wait(&mut waits, bytes.as_bytes());
            given.extend(cut.lift(&mut feed).unwrap());
        }
        drop(feed);
        assert!(waits > 3, "{cut:?}: {waits}");
        assert_eq!(screen.lost(), 0, "{cut:?}");
        given.extend(column(&screen));
        let there: String = all_said(&given).into_iter().map(|(text, _)| text).collect();
        assert!(
            there == written.concat(),
            "{cut:?}: each line once, in order"
        );
    }
}

// Rows a new size left past the bound behind the alternate screen
// are said to wait once the main one is back. Lifted then or taken
// at once by a cut in answer to that, all are given, and the bound
// stands again.
#[test]
fn rows_past_the_bound_are_all_given_and_the_bound_is_back() {
    for cut_at_once in [false, true] {
        let mut screen = screen(80, 60);
        let line = a_line_of(2_400);
        feed(&mut screen, &line.concat());
        feed(&mut screen, "\x1b[?1049h");
        resize(&mut screen, 2, 60);
        let mut taken = Vec::new();
        let mut waits = 0;
        let mut feed = screen.feed(b"\x1b[?1049l\x1b]133;D\x07");
        while let Some(one) = feed.step() {
            match one {
                Happened::RowsWait if cut_at_once => taken.extend(feed.lift_all().unwrap()),
                Happened::RowsWait => taken.extend(as_rows(feed.lift())),
                Happened::Osc { .. } => taken.extend(feed.lift_all().unwrap()),
                _ => continue,
            }
            waits += usize::from(one == Happened::RowsWait);
        }
        drop(feed);
        assert_eq!(waits, 1);
        is_that_line(&taken, &line, &format!("at once: {cut_at_once}"));
        assert_eq!(screen.lost(), 0);
        let again = happened(&mut screen, "y\r\n".repeat(2_100).as_bytes());
        assert_eq!(again, [Happened::RowsWait], "the bound stands again");
        assert!(screen.lost() > 0, "and nobody lifted");
    }
}

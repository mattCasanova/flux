use flux_blocks::{Line, Scrollback};
use flux_cells::{Cell, Lifted, Row, RowText};

use crate::helpers::{WIDE, cells, on_blue, red_bold, wide};

// A row whose line goes on, as a lift gives one that has a character
// to each cell: its text, and a run for each stretch of one look.
fn as_text(row: &[Cell]) -> Lifted {
    let mut text = RowText::with_room(row.len());
    for alike in row.chunk_by(|one, next| one.style() == next.style()) {
        text.push(alike.iter().map(|cell| cell.character()), alike[0].style());
    }
    Lifted::Text(text)
}

fn kept_as_rows(rows: &[Row]) -> Vec<Line> {
    let mut kept = Scrollback::new(100);
    kept.keep(rows);
    kept.lines().cloned().collect()
}

fn kept_as_lifted(rows: &[Lifted]) -> Vec<Line> {
    let mut kept = Scrollback::new(100);
    kept.keep_lifted(rows);
    kept.lines().cloned().collect()
}

fn in_three_looks() -> Vec<Cell> {
    let mut row = cells("ab ");
    row.extend("cd".chars().map(red_bold));
    row.extend("  e".chars().map(on_blue));
    row
}

// Text, spans, cells and whether it is open: all a line is.
#[test]
fn a_row_given_as_text_makes_the_line_its_cells_would() {
    let first = in_three_looks();
    let last = Row::new("fg".chars().map(on_blue).collect());
    let lines = kept_as_lifted(&[as_text(&first), Lifted::Row(last.clone())]);
    assert_eq!(lines, kept_as_rows(&[Row::new(first).wrapping(), last]));
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].text(), "ab cd  efg");
    assert_eq!(lines[0].cells(), 10);
    assert!(!lines[0].is_open());
    assert_eq!(
        lines[0].spans().len(),
        3,
        "the last row goes on in the look the text ended in"
    );
}

#[test]
fn a_line_whose_last_row_came_as_text_is_open_and_goes_on_with_what_comes_next() {
    let mut kept = Scrollback::new(100);
    kept.keep_lifted(&[Lifted::Row(Row::from("one")), as_text(&cells("abcde"))]);
    let open: Vec<&Line> = kept.lines().collect();
    assert_eq!(open.len(), 2);
    assert_eq!(open[1].text(), "abcde");
    assert!(
        open[1].is_open(),
        "a row given as text says its line goes on"
    );

    kept.keep_lifted(&[as_text(&cells("fghij"))]);
    kept.keep(&[Row::from("kl")]);
    let lines: Vec<&Line> = kept.lines().collect();
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[1], &Line::from("abcdefghijkl"));
    assert_eq!(lines[1].spans().len(), 1, "one look, so one span");
}

// A wide character takes its cells otherwise than the text's
// characters do, so the two are never one span, alike as they look.
#[test]
fn text_after_a_wide_character_of_its_look_is_a_span_of_its_own() {
    let mut with_wide = cells("a");
    with_wide.extend(wide(WIDE));
    let rows = [
        Row::new(with_wide).wrapping(),
        Row::new(cells("bcd")).wrapping(),
        Row::from("e"),
    ];
    let lifted = [
        Lifted::Row(rows[0].clone()),
        as_text(&cells("bcd")),
        Lifted::Row(rows[2].clone()),
    ];
    let lines = kept_as_lifted(&lifted);
    assert_eq!(lines, kept_as_rows(&rows));
    assert_eq!(lines[0].cells(), 7);
    assert_eq!(lines[0].spans().len(), 3);
}

#[test]
fn no_rows_lifted_keep_no_line() {
    assert_eq!(kept_as_lifted(&[]), []);
}

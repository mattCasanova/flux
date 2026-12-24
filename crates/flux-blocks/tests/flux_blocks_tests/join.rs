use flux_blocks::{Line, join};
use flux_cells::{Cell, CellKind, Row, Style};

use crate::helpers::{EDGE, WIDE, cells, on_blue, red_bold, wide, wrapping};

fn texts(lines: &[Line]) -> Vec<&str> {
    lines.iter().map(Line::text).collect()
}

#[test]
fn a_row_that_ends_its_line_is_a_line() {
    let lines = join(None, &[Row::from("one"), Row::from("two")]);
    assert_eq!(texts(&lines), ["one", "two"]);
    for line in &lines {
        assert_eq!(line.cells(), 3);
        assert!(!line.is_open());
        assert_eq!(line.spans().len(), 1, "plain text is one span");
    }
    assert_eq!(lines[0], Line::from("one"));
}

#[test]
fn rows_that_wrap_are_joined_with_the_row_after_them() {
    let lines = join(
        None,
        &[
            wrapping("abcde"),
            wrapping("fghij"),
            Row::from("kl"),
            Row::from("next"),
        ],
    );
    assert_eq!(texts(&lines), ["abcdefghijkl", "next"]);
    assert_eq!(lines[0].cells(), 12);
    assert!(!lines[0].is_open());
}

// A blank at the end of a row that wraps is a space in the middle
// of its line.
#[test]
fn the_blanks_at_the_end_of_a_row_that_wraps_are_spaces_of_the_line() {
    let lines = join(None, &[wrapping("ab   "), Row::from("cd")]);
    assert_eq!(texts(&lines), ["ab   cd"]);
}

#[test]
fn a_row_of_no_cells_is_an_empty_line_that_has_ended() {
    let lines = join(None, &[Row::from("a"), Row::default(), Row::from("b")]);
    assert_eq!(texts(&lines), ["a", "", "b"]);
    assert_eq!(lines[1].cells(), 0);
    assert!(!lines[1].is_open());
    assert_eq!(lines[1].spans(), []);
}

#[test]
fn a_wide_character_is_one_character_of_two_cells_and_its_spacer_is_none() {
    let mut row = cells("a");
    row.extend(wide(WIDE));
    row.extend(cells("b"));
    let lines = join(None, &[Row::new(row)]);
    assert_eq!(texts(&lines), ["a\u{6f22}b"]);
    assert_eq!(lines[0].cells(), 4);
    let spans: Vec<(usize, bool)> = lines[0]
        .spans()
        .iter()
        .map(|span| (span.characters(), span.is_wide()))
        .collect();
    assert_eq!(spans, [(1, false), (1, true), (1, false)]);
}

// Its second cell was erased, or pushed past the row's edge.
#[test]
fn a_cut_wide_character_is_one_character_of_one_cell() {
    let cut = Cell::new(WIDE).of_kind(CellKind::Wide);
    let mut row = vec![Cell::new('a'), cut, Cell::BLANK, Cell::new('b')];
    row.extend(wide(WIDE));
    row.push(cut);
    let lines = join(None, &[Row::new(row)]);
    assert_eq!(texts(&lines), ["a\u{6f22} b\u{6f22}\u{6f22}"]);
    assert_eq!(lines[0].cells(), 7);
    let spans: Vec<(usize, bool, bool)> = lines[0]
        .spans()
        .iter()
        .map(|span| (span.characters(), span.is_wide(), span.is_cut()))
        .collect();
    assert_eq!(
        spans,
        [
            (1, false, false),
            (1, false, true),
            (2, false, false),
            (1, true, false),
            (1, false, true)
        ]
    );
}

// The blank a screen left in a row's last column, where a wide
// character did not fit, belongs to that width's wrap and to no
// line.
#[test]
fn the_spacer_at_a_rows_edge_is_dropped() {
    let mut first = cells("abcd");
    first.push(EDGE);
    let mut second = wide(WIDE).to_vec();
    second.extend(cells("e"));
    let lines = join(None, &[Row::new(first).wrapping(), Row::new(second)]);
    assert_eq!(texts(&lines), ["abcd\u{6f22}e"]);
    assert_eq!(lines[0].cells(), 7);
}

// What an overwritten half of a wide character leaves: kept as the
// blank it is, so the cells after it stay in their columns.
#[test]
fn a_spacer_with_no_wide_character_before_it_is_a_blank_of_the_line() {
    let orphan = Cell::BLANK.of_kind(CellKind::WideSpacer);
    let row = Row::new(vec![Cell::new('a'), orphan, Cell::new('b')]);
    let lines = join(None, &[row]);
    assert_eq!(texts(&lines), ["a b"]);
    assert_eq!(lines[0].cells(), 3);
}

#[test]
fn a_last_row_that_wraps_leaves_its_line_open() {
    let lines = join(None, &[Row::from("whole"), wrapping("abc")]);
    assert_eq!(texts(&lines), ["whole", "abc"]);
    assert!(!lines[0].is_open());
    assert!(lines[1].is_open());
}

// A screen that changed width between two lifts gives the pieces of
// one line at two widths.
#[test]
fn an_open_line_is_finished_by_a_later_lift_at_another_width() {
    let mut first = join(None, &[Row::from("whole"), wrapping("abcdef")]);
    let open = first.pop();
    assert!(open.as_ref().is_some_and(Line::is_open));
    let later = join(open, &[wrapping("ghi"), Row::from("jk"), Row::from("next")]);
    assert_eq!(texts(&later), ["abcdefghijk", "next"]);
    assert_eq!(later[0].cells(), 11);
    assert!(!later[0].is_open());
    assert_eq!(later[0], Line::from("abcdefghijk"));
}

#[test]
fn no_rows_join_to_nothing_and_leave_an_open_line_open() {
    assert_eq!(join(None, &[]), []);
    let mut open = join(None, &[wrapping("abc")]);
    let still = join(open.pop(), &[]);
    assert_eq!(texts(&still), ["abc"]);
    assert!(still[0].is_open());
}

#[test]
fn a_lines_looks_are_kept_as_spans_each_as_long_as_its_characters_look_alike() {
    let row = Row::new(vec![
        red_bold('a'),
        red_bold('b'),
        Cell::new('c'),
        on_blue(' '),
        on_blue(' '),
        on_blue('d'),
    ]);
    let lines = join(None, &[row]);
    assert_eq!(texts(&lines), ["abc  d"]);
    let spans: Vec<(usize, Style)> = lines[0]
        .spans()
        .iter()
        .map(|span| (span.characters(), span.style()))
        .collect();
    assert_eq!(
        spans,
        [
            (2, red_bold('x').style()),
            (1, Style::default()),
            (3, on_blue('x').style())
        ]
    );
}

// A span goes on across the place a screen wrapped the line at.
#[test]
fn a_span_goes_on_from_one_row_to_the_next() {
    let first = Row::new(vec![red_bold('a'), red_bold('b')]).wrapping();
    let second = Row::new(vec![red_bold('c')]);
    let lines = join(None, &[first, second]);
    assert_eq!(lines[0].spans().len(), 1);
    assert_eq!(lines[0].spans()[0].characters(), 3);
}

// A line is printed in a failed comparison and may come to be in a
// log line, and what a program printed is not to be in either.
#[test]
fn a_lines_debug_text_says_how_long_it_is_and_none_of_its_text() {
    let lines = join(None, &[wrapping("PRINTED"), Row::from("SECRET")]);
    let text = format!("{:?}", lines[0]);
    assert!(
        !text.contains("PRINTED") && !text.contains("SECRET"),
        "{text}"
    );
    assert_eq!(
        text,
        "Line { characters: 13, cells: 13, spans: 1, open: false }"
    );
}

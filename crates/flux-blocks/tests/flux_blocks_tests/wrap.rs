use flux_blocks::{Line, join, rows_at, wrap};
use flux_cells::{Cell, CellKind, Row};

use crate::helpers::{Dice, EDGE, WIDE, cells, on_blue, red_bold, wide, wrapping};

fn one(rows: &[Row]) -> Line {
    let mut lines = join(None, rows);
    assert_eq!(lines.len(), 1, "one line was meant");
    lines.remove(0)
}

#[test]
fn a_line_that_fits_is_one_row_that_ends_it() {
    let line = Line::from("abc");
    assert_eq!(wrap(&line, 80), [Row::from("abc")]);
    assert_eq!(
        wrap(&line, 3),
        [Row::from("abc")],
        "a full row wraps nothing"
    );
    assert_eq!(rows_at(&line, 80), 1);
    assert_eq!(rows_at(&line, 3), 1);
}

#[test]
fn a_longer_line_is_full_rows_that_wrap_and_a_last_row_of_what_is_left() {
    let line = Line::from("abcdefghijkl");
    assert_eq!(
        wrap(&line, 5),
        [wrapping("abcde"), wrapping("fghij"), Row::from("kl")]
    );
    assert_eq!(rows_at(&line, 5), 3);
    assert_eq!(
        wrap(&line, 6),
        [wrapping("abcdef"), Row::from("ghijkl")],
        "no empty row follows a last row that is full"
    );
    assert_eq!(rows_at(&line, 6), 2);
}

#[test]
fn an_empty_line_is_one_row_of_no_cells() {
    let line = one(&[Row::default()]);
    assert_eq!(wrap(&line, 10), [Row::default()]);
    assert_eq!(rows_at(&line, 10), 1);
}

// The library's rule: the wide character goes to the next row, and
// the cell it did not fit in is a spacer of the wrap's own.
#[test]
fn a_wide_character_that_does_not_fit_leaves_a_spacer_at_the_edge() {
    let mut row = cells("abcd");
    row.extend(wide(WIDE));
    row.extend(cells("e"));
    let line = one(&[Row::new(row)]);
    let mut first = cells("abcd");
    first.push(EDGE);
    let mut second = wide(WIDE).to_vec();
    second.extend(cells("e"));
    assert_eq!(
        wrap(&line, 5),
        [Row::new(first).wrapping(), Row::new(second)]
    );
    assert_eq!(rows_at(&line, 5), 2);
    let mut fits = cells("abcd");
    fits.extend(wide(WIDE));
    assert_eq!(
        wrap(&line, 6),
        [Row::new(fits).wrapping(), Row::from("e")],
        "one that fits exactly leaves none"
    );
}

// At its own width, five, one cut character has a blank after it
// and the other is the first row's last cell: `CSI @` pushed its
// second past the edge.
#[test]
fn a_line_with_cut_characters_wrapped_at_its_own_width_has_every_cell_where_it_was() {
    let cut = Cell::new(WIDE).of_kind(CellKind::Wide);
    let first = vec![cut, Cell::BLANK, Cell::new('a'), Cell::new('b'), cut];
    let mut second = cells("cd");
    second.push(cut);
    let rows = [Row::new(first).wrapping(), Row::new(second)];
    let line = one(&rows);
    assert_eq!(wrap(&line, 5), rows);
    assert_eq!(rows_at(&line, 5), 2);
    assert_eq!(
        wrap(&line, 4),
        [
            Row::new(vec![cut, Cell::BLANK, Cell::new('a'), Cell::new('b')]).wrapping(),
            Row::new(vec![cut, Cell::new('c'), Cell::new('d'), cut]),
        ],
        "and at another it takes one cell still"
    );
}

// It did not fit the row before, and its second cell was erased
// after: one cell would fit there, and it does not go back.
#[test]
fn a_cut_character_that_started_a_row_after_a_spacer_starts_it_still() {
    let cut = Cell::new(WIDE).of_kind(CellKind::Wide);
    let mut first = cells("abcd");
    first.push(EDGE);
    for second in [vec![cut], vec![cut, Cell::BLANK, Cell::new('e')]] {
        let rows = [Row::new(first.clone()).wrapping(), Row::new(second)];
        let line = one(&rows);
        assert_eq!(wrap(&line, 5), rows);
        assert_eq!(rows_at(&line, 5), 2);
    }
}

// Rows as a screen of a width may hold them, one line in all: each
// but the last full, a wide character that met the edge at the next
// row's start, and any of them cut, at the edge too.
fn any_rows(dice: &mut Dice, width: usize) -> Vec<Row> {
    let cut = Cell::new(WIDE).of_kind(CellKind::Wide);
    let mut rows = Vec::new();
    let mut row: Vec<Cell> = Vec::new();
    for _ in 0..dice.roll(60) {
        let left = width - row.len();
        let next = match dice.roll(5) {
            0 => wide(WIDE).to_vec(),
            1 if left > 1 => vec![cut, Cell::BLANK],
            1 | 2 if left == 1 => vec![cut],
            _ => vec![Cell::new('x')],
        };
        if left < next.len() {
            row.extend((left == 1).then_some(EDGE));
            rows.push(Row::new(std::mem::take(&mut row)).wrapping());
        }
        let met_the_edge = left == 1 && next.len() == 2;
        row.extend(next);
        if met_the_edge && dice.roll(2) == 0 {
            row[1] = Cell::BLANK;
        }
    }
    if row.len() == width {
        rows.push(Row::new(std::mem::take(&mut row)).wrapping());
    }
    row.push(Cell::new('.'));
    rows.push(Row::new(row));
    rows
}

#[test]
fn any_rows_of_a_screen_joined_and_wrapped_at_its_own_width_are_those_rows() {
    let mut dice = Dice::new(23);
    for _ in 0_u16..1000 {
        let width = 2 + dice.roll(20);
        let rows = any_rows(&mut dice, width);
        let line = one(&rows);
        let width = u16::try_from(width).expect("a small width");
        assert_eq!(wrap(&line, width), rows, "at {width}");
        assert_eq!(rows_at(&line, width), rows.len(), "at {width}");
    }
}

#[test]
fn at_two_cells_a_wide_character_is_a_row() {
    let mut row = cells("a");
    row.extend(wide(WIDE));
    row.extend(wide(WIDE));
    row.extend(cells("b"));
    let line = one(&[Row::new(row)]);
    assert_eq!(
        wrap(&line, 2),
        [
            Row::new(vec![Cell::new('a'), EDGE]).wrapping(),
            Row::new(wide(WIDE).to_vec()).wrapping(),
            Row::new(wide(WIDE).to_vec()).wrapping(),
            Row::from("b"),
        ]
    );
    assert_eq!(rows_at(&line, 2), 4);
}

// No screen is under two cells wide, and a wide character needs two.
#[test]
fn a_width_under_two_cells_is_taken_as_two() {
    let line = Line::from("abc");
    for width in [0, 1] {
        assert_eq!(wrap(&line, width), wrap(&line, 2), "{width}");
        assert_eq!(rows_at(&line, width), 2, "{width}");
    }
}

#[test]
fn each_cell_has_its_spans_look_and_a_wide_characters_spacer_has_its_characters() {
    let wide_on_blue = [
        on_blue(WIDE).of_kind(CellKind::Wide),
        on_blue(' ').of_kind(CellKind::WideSpacer),
    ];
    let mut row = vec![red_bold('a'), Cell::new('b'), Cell::new('c')];
    row.extend(wide_on_blue);
    let line = one(&[Row::new(row)]);
    assert_eq!(
        wrap(&line, 4),
        [
            Row::new(vec![red_bold('a'), Cell::new('b'), Cell::new('c'), EDGE]).wrapping(),
            Row::new(wide_on_blue.to_vec()),
        ],
        "and the spacer at the edge is in no color"
    );
}

#[test]
fn an_open_lines_last_row_says_that_it_goes_on() {
    let open = one(&[wrapping("abcdef")]);
    assert!(open.is_open());
    assert_eq!(wrap(&open, 4), [wrapping("abcd"), wrapping("ef")]);
    assert_eq!(rows_at(&open, 4), 2);
    assert_eq!(one(&wrap(&open, 4)), open, "joined again it is still open");
}

// A line of anything: plain and wide characters, cut ones, blanks
// in its middle, in a few looks, ended by something that is no blank, as
// a screen trims the blanks a line ends in.
fn any_line(dice: &mut Dice) -> Line {
    let mut row = Vec::new();
    for _ in 0..dice.roll(60) {
        let look = [Cell::new, red_bold, on_blue][dice.roll(3)];
        match dice.roll(7) {
            0 => row.extend(wide(WIDE).map(|cell| cell.styled(look('x').style()))),
            6 => row.push(look(WIDE).of_kind(CellKind::Wide)),
            1 => row.push(look(' ')),
            _ => row.push(look('x')),
        }
    }
    row.push(Cell::new('.'));
    one(&[Row::new(row)])
}

#[test]
fn a_line_wrapped_at_any_width_and_joined_again_is_the_line() {
    let mut dice = Dice::new(7);
    for _ in 0_u16..500 {
        let line = any_line(&mut dice);
        let width = u16::try_from(2 + dice.roll(40)).expect("a small width");
        let rows = wrap(&line, width);
        assert_eq!(one(&rows), line, "at {width}");
        assert_eq!(rows_at(&line, width), rows.len(), "at {width}: {line:?}");
        let (last, full) = rows.split_last().expect("a line is a row at least");
        assert!(!last.wraps());
        for row in full {
            assert!(row.wraps());
            assert_eq!(row.cells().len(), usize::from(width), "at {width}");
        }
    }
}

// Wrapped at one width and then at another is wrapped at the other:
// what the first width's wrap put in is gone.
#[test]
fn a_line_wrapped_at_one_width_and_joined_wraps_at_another_as_it_always_would() {
    let mut dice = Dice::new(11);
    for _ in 0_u16..200 {
        let line = any_line(&mut dice);
        let narrow = u16::try_from(2 + dice.roll(10)).expect("a small width");
        let wide = u16::try_from(2 + dice.roll(40)).expect("a small width");
        let again = one(&wrap(&line, narrow));
        assert_eq!(
            wrap(&again, wide),
            wrap(&line, wide),
            "{narrow} then {wide}"
        );
    }
}

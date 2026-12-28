use flux_blocks::{Column, CommandLine, End, Scrollback, Through, ViewTop, wrap};
use flux_cells::Row;
use flux_math::{RowPart, RowsTall, RowsUp};

use crate::helpers::{Dice, EDGE, WIDE, cells, wide, wrapping};

fn rows<const N: usize>(texts: [&str; N]) -> Vec<Row> {
    texts.into_iter().map(Row::from).collect()
}

fn numbered(from: usize, to: usize) -> Vec<Row> {
    (from..to)
        .map(|number| Row::from(number.to_string().as_str()))
        .collect()
}

fn kept<const N: usize>(texts: [&str; N]) -> Scrollback {
    let mut kept = Scrollback::new(100);
    kept.keep(&rows(texts));
    kept
}

fn from(column: &Column<'_>, top: ViewTop, rows: usize) -> Vec<Row> {
    column.in_view(top, RowsTall::of_rows(rows)).into_parts().0
}

// How much of its first row is off a view's top.
fn off(column: &Column<'_>, top: ViewTop) -> RowPart {
    column.in_view(top, RowsTall::of_rows(1)).into_parts().1
}

fn first(column: &Column<'_>, top: ViewTop) -> Row {
    from(column, top, 1).swap_remove(0)
}

// Moved by whole rows, from a row with none of it off.
fn up(column: &Column<'_>, top: ViewTop, rows: f32) -> ViewTop {
    let moved = by(column, top, rows);
    assert_eq!(off(column, moved), RowPart::NONE, "whole rows");
    moved
}

fn by(column: &Column<'_>, top: ViewTop, rows: f32) -> ViewTop {
    column
        .moved(top, RowsUp::new(rows))
        .expect("the view moves")
}

// At three cells: one, abc, def, gh, two, and under them x and y.
fn seven_rows() -> (Scrollback, Vec<Row>) {
    (kept(["one", "abcdefgh", "two"]), rows(["x", "y"]))
}

#[test]
fn a_column_is_every_line_kept_wrapped_at_its_width_and_then_the_rows_under_them() {
    let (kept, under) = seven_rows();
    let column = kept.column(&under, 3);
    assert_eq!(
        from(&column, column.top_of_last(RowsTall::of_rows(100)), 100),
        [
            Row::from("one"),
            wrapping("abc"),
            wrapping("def"),
            Row::from("gh"),
            Row::from("two"),
            Row::from("x"),
            Row::from("y"),
        ]
    );
}

#[test]
fn the_rows_from_a_place_are_as_many_as_asked_for_and_fewer_at_the_columns_end() {
    let (kept, under) = seven_rows();
    let column = kept.column(&under, 3);
    let place = column.top_of_last(RowsTall::of_rows(4));
    assert_eq!(from(&column, place, 2), [Row::from("gh"), Row::from("two")]);
    assert_eq!(
        from(&column, place, 9),
        rows(["gh", "two", "x", "y"]),
        "all there are"
    );
    assert_eq!(from(&column, place, 0), []);
    assert_eq!(
        from(&column, column.top_of_last(RowsTall::of_rows(1)), 5),
        rows(["y"])
    );
}

#[test]
fn a_view_says_which_of_its_rows_each_row_under_the_lines_is() {
    let (kept, under) = seven_rows();
    let column = kept.column(&under, 3);
    let from_the_lines = column.in_view(
        column.top_of_last(RowsTall::of_rows(4)),
        RowsTall::of_rows(3),
    );
    assert_eq!(from_the_lines.row_of_under(0), Some(2));
    assert_eq!(from_the_lines.row_of_under(1), None, "past the view's foot");
    assert_eq!(from_the_lines.into_parts().0, rows(["gh", "two", "x"]));
    let from_under = column.in_view(
        column.top_of_last(RowsTall::of_rows(1)),
        RowsTall::of_rows(3),
    );
    assert_eq!(from_under.row_of_under(0), None, "above the view's top");
    assert_eq!(from_under.row_of_under(1), Some(0));
    assert_eq!(from_under.row_of_under(2), None, "no such row");
}

#[test]
fn a_place_moves_up_and_down_by_rows_across_wrapped_lines() {
    let (kept, under) = seven_rows();
    let column = kept.column(&under, 3);
    let last = column.top_of_last(RowsTall::of_rows(1));
    let two = up(&column, last, 2.0);
    assert_eq!(from(&column, two, 1), rows(["two"]));
    let def = up(&column, two, 2.0);
    assert_eq!(from(&column, def, 1), [wrapping("def")]);
    let one = up(&column, def, 2.0);
    assert_eq!(from(&column, one, 1), rows(["one"]));
    let gh = up(&column, one, -3.0);
    assert_eq!(from(&column, gh, 1), rows(["gh"]));
    let x = up(&column, gh, -2.0);
    assert_eq!(from(&column, x, 1), rows(["x"]));
    assert_eq!(
        x,
        column.top_of_last(RowsTall::of_rows(2)),
        "a place is the same however come to"
    );
}

#[test]
fn a_part_of_a_row_is_carried_from_one_move_to_the_next() {
    let (kept, under) = seven_rows();
    let column = kept.column(&under, 3);
    let last = column.top_of_last(RowsTall::of_rows(1));
    assert_eq!(off(&column, last), RowPart::NONE);
    let between = by(&column, last, 2.5);
    assert_eq!(
        first(&column, between),
        Row::from("gh"),
        "the row partly off"
    );
    assert_eq!(off(&column, between), RowPart::new(0.5));
    let more = by(&column, between, 0.25);
    assert_eq!(more.place(), between.place());
    assert_eq!(off(&column, more), RowPart::new(0.25));
    let whole = by(&column, more, 0.25);
    assert_eq!(whole.place(), between.place());
    assert_eq!(off(&column, whole), RowPart::NONE);
    let down = by(&column, whole, -0.75);
    assert_eq!(down.place(), between.place());
    assert_eq!(off(&column, down), RowPart::new(0.75));
    let next = by(&column, down, -0.25);
    assert_eq!(first(&column, next), Row::from("two"));
    assert_eq!(off(&column, next), RowPart::NONE);
}

// Tenths and thirds of a row are no f32s, and a trackpad sends such
// parts: up by them and down again is the row left, with none of
// it off the top, and not a hair of the row above.
#[test]
fn parts_that_do_not_add_up_come_back_to_the_row_they_left() {
    let (kept, under) = seven_rows();
    let column = kept.column(&under, 3);
    let two = column.top_of_last(RowsTall::of_rows(3));
    let tenths = [0.1, 0.1, 0.1]
        .into_iter()
        .fold(two, |top, part| by(&column, top, part));
    assert_eq!(
        tenths.place(),
        column.top_of_last(RowsTall::of_rows(4)).place(),
        "in the row above"
    );
    assert_eq!(by(&column, tenths, -0.3), two);
    let third = 1.0 / 3.0;
    let a_row_up = [third; 3]
        .into_iter()
        .fold(two, |top, part| by(&column, top, part));
    assert_eq!(a_row_up, column.top_of_last(RowsTall::of_rows(4)));
    let back = [-third; 3]
        .into_iter()
        .fold(a_row_up, |top, part| by(&column, top, part));
    assert_eq!(back, two);
}

#[test]
fn a_view_stops_at_the_columns_first_row_and_at_its_last() {
    let (kept, under) = seven_rows();
    let column = kept.column(&under, 3);
    let between = by(&column, column.top_of_last(RowsTall::of_rows(1)), 2.5);
    let top = by(&column, between, 500.0);
    assert_eq!(first(&column, top), Row::from("one"));
    assert_eq!(
        off(&column, top),
        RowPart::NONE,
        "none of the first row is off"
    );
    assert_eq!(top, column.top_of_last(RowsTall::of_rows(500)));
    assert_eq!(column.moved(top, RowsUp::new(1.0)), None, "it stays");
    assert_eq!(column.moved(top, RowsUp::new(0.5)), None);
    let foot = by(&column, top, -500.0);
    assert_eq!(first(&column, foot), Row::from("y"));
    assert_eq!(column.moved(foot, RowsUp::new(-3.0)), None);
    assert_eq!(column.moved(foot, RowsUp::new(0.0)), None, "no way at all");
}

#[test]
fn a_place_is_above_another_by_its_row() {
    let (kept, under) = seven_rows();
    let column = kept.column(&under, 3);
    let two = column.top_of_last(RowsTall::of_rows(3));
    let gh = column.top_of_last(RowsTall::of_rows(4));
    let x = column.top_of_last(RowsTall::of_rows(2));
    assert!(column.is_above(gh, two));
    assert!(column.is_above(two, x));
    assert!(!column.is_above(two, gh));
    assert!(!column.is_above(two, two));
    assert!(
        gh.place() < two.place() && two.place() < x.place(),
        "and places are in the order of their text"
    );
    let part_way = by(&column, x, 0.5);
    assert_eq!(
        part_way.place(),
        two.place(),
        "a view half way up from x starts in two's row"
    );
}

// A line's number is its own for as long as it is kept, so a place
// in it is still in it when lines before it have gone.
#[test]
fn a_place_is_in_its_line_still_once_older_lines_have_gone_past_the_budget() {
    let mut kept = Scrollback::new(4);
    kept.keep(&numbered(0, 4));
    let two = kept.column(&[], 80).top_of_last(RowsTall::of_rows(2));
    kept.keep(&numbered(4, 6));
    let column = kept.column(&[], 80);
    assert_eq!(
        from(&column, column.top_of_last(RowsTall::of_rows(100)), 1),
        rows(["2"])
    );
    assert_eq!(from(&column, two, 2), rows(["2", "3"]));
    assert_eq!(
        up(&column, two, -1.0),
        column.top_of_last(RowsTall::of_rows(3))
    );
}

#[test]
fn a_place_whose_line_has_gone_is_the_oldest_line_kept() {
    let mut kept = Scrollback::new(4);
    kept.keep(&numbered(0, 4));
    let two = kept.column(&[], 80).top_of_last(RowsTall::of_rows(2));
    kept.keep(&numbered(4, 9));
    let column = kept.column(&[], 80);
    assert_eq!(from(&column, two, 2), rows(["5", "6"]));
    assert!(!column.is_above(two, column.top_of_last(RowsTall::of_rows(4))));
    assert_eq!(
        from(&column, up(&column, two, -1.0), 1),
        rows(["6"]),
        "and moves from there"
    );
}

#[test]
fn a_place_in_a_wiped_line_is_the_first_line_kept_after() {
    let mut kept = Scrollback::new(100);
    kept.keep(&numbered(0, 4));
    let two = kept.column(&[], 80).top_of_last(RowsTall::of_rows(2));
    kept.wipe();
    kept.keep(&numbered(10, 13));
    let column = kept.column(&[], 80);
    assert_eq!(from(&column, two, 1), rows(["10"]));
}

// Cells into its line, and not rows: so it is in the same text at
// any width.
#[test]
fn a_place_is_in_the_same_text_at_another_width() {
    let kept = kept(["abcdefghij", "end"]);
    let narrow = kept.column(&[], 3);
    let ghi = narrow.top_of_last(RowsTall::of_rows(3));
    assert_eq!(from(&narrow, ghi, 1), [wrapping("ghi")]);
    let wider = kept.column(&[], 4);
    assert_eq!(
        from(&wider, ghi, 2),
        [wrapping("efgh"), Row::from("ij")],
        "the row that holds where the place's row started"
    );
    assert_eq!(from(&kept.column(&[], 5), ghi, 1), [Row::from("fghij")]);
    assert_eq!(from(&kept.column(&[], 80), ghi, 1), rows(["abcdefghij"]));
    assert_eq!(from(&kept.column(&[], 3), ghi, 1), [wrapping("ghi")]);
}

// A wide character that does not fit at a row's edge leaves a
// spacer there, which is no cell of the line.
#[test]
fn a_place_counts_its_cells_as_its_line_does_past_a_spacer_at_a_rows_edge() {
    let mut line = cells("ab");
    line.extend(wide(WIDE));
    line.extend(cells("c"));
    let mut kept = Scrollback::new(100);
    kept.keep(&[Row::new(line.clone())]);
    let narrow = kept.column(&[], 3);
    let second = narrow.top_of_last(RowsTall::of_rows(1));
    let mut first_row = cells("ab");
    first_row.push(EDGE);
    assert_eq!(
        from(&narrow, narrow.top_of_last(RowsTall::of_rows(2)), 1),
        [Row::new(first_row).wrapping()]
    );
    let mut second_row = wide(WIDE).to_vec();
    second_row.extend(cells("c"));
    assert_eq!(from(&narrow, second, 1), [Row::new(second_row)]);
    let wider = kept.column(&[], 4);
    let mut whole = cells("ab");
    whole.extend(wide(WIDE));
    assert_eq!(
        from(&wider, second, 1),
        [Row::new(whole).wrapping()],
        "the row with the wide character in it"
    );
}

// The rows under the lines kept are rows of lines too, so a place
// in them is the same place once they are kept.
#[test]
fn a_place_in_the_rows_under_the_lines_is_the_same_place_once_they_are_kept() {
    let mut kept = kept(["one"]);
    let under = [wrapping("abc"), Row::from("d"), Row::from("two")];
    let column = kept.column(&under, 3);
    let d = column.top_of_last(RowsTall::of_rows(2));
    assert_eq!(from(&column, d, 1), rows(["d"]));
    kept.keep(&under);
    let once_kept = kept.column(&[], 3);
    assert_eq!(from(&once_kept, d, 2), rows(["d", "two"]));
}

#[test]
fn a_row_under_an_open_line_is_a_row_of_that_line() {
    let mut kept = Scrollback::new(100);
    kept.keep(&[wrapping("ab")]);
    let under = [wrapping("cd"), Row::from("e"), Row::from("f")];
    let column = kept.column(&under, 2);
    let e = column.top_of_last(RowsTall::of_rows(2));
    assert_eq!(from(&column, e, 1), rows(["e"]));
    assert_eq!(
        from(&column, up(&column, e, 2.0), 1),
        [wrapping("ab")],
        "up into the part of it that is kept"
    );
    kept.keep(&under);
    let once_kept = kept.column(&[], 2);
    assert_eq!(from(&once_kept, e, 2), rows(["e", "f"]));
    let wider = kept.column(&[], 4);
    assert_eq!(from(&wider, e, 1), rows(["e"]));
    assert_eq!(
        from(&wider, wider.top_of_last(RowsTall::of_rows(100)), 1),
        [wrapping("abcd")]
    );
}

// The floor is where a view rests, and not the top of what can be
// reached.
#[test]
fn the_floor_is_a_place_and_the_lines_under_it_are_in_the_column() {
    let mut kept = Scrollback::new(100);
    kept.keep(&numbered(0, 5));
    kept.floor_here();
    let live = rows(["live"]);
    let nothing_over = kept.column(&live, 80);
    assert_eq!(
        from(&nothing_over, nothing_over.rest(RowsTall::of_rows(5)), 5),
        rows(["live"])
    );
    kept.keep(&numbered(5, 7));
    let column = kept.column(&live, 80);
    assert_eq!(
        from(&column, column.rest(RowsTall::of_rows(5)), 5),
        rows(["5", "6", "live"])
    );
    let under_it = up(&column, column.rest(RowsTall::of_rows(5)), 2.0);
    assert!(column.is_above(under_it, column.rest(RowsTall::of_rows(5))));
    assert_eq!(from(&column, under_it, 3), rows(["3", "4", "5"]));
}

#[test]
fn the_floor_stays_under_its_line_as_the_oldest_go_and_is_the_oldest_once_that_has() {
    let mut kept = Scrollback::new(4);
    kept.keep(&numbered(0, 3));
    kept.floor_here();
    kept.keep(&numbered(3, 5));
    let column = kept.column(&[], 80);
    assert_eq!(
        from(&column, column.rest(RowsTall::of_rows(5)), 5),
        rows(["3", "4"])
    );
    assert_eq!(
        from(&column, column.top_of_last(RowsTall::of_rows(100)), 1),
        rows(["1"])
    );
    kept.keep(&numbered(5, 9));
    let later = kept.column(&[], 80);
    assert_eq!(
        from(&later, later.rest(RowsTall::of_rows(5)), 5),
        rows(["5", "6", "7", "8"])
    );
}

// The rest of a line that is under the floor is over it: the rows
// under the lines kept are never under the floor.
#[test]
fn the_floor_after_an_open_line_is_where_that_line_goes_on() {
    let mut kept = Scrollback::new(100);
    kept.keep(&[Row::from("one"), wrapping("ab")]);
    kept.floor_here();
    let under = [Row::from("cd"), Row::from("next")];
    let column = kept.column(&under, 2);
    assert_eq!(
        from(&column, column.rest(RowsTall::of_rows(5)), 5),
        rows(["cd", "next"])
    );
}

// As rows, and with how far down the blank ends and above which of them.
fn seen(column: &Column<'_>, top: ViewTop, rows: usize) -> (Vec<Row>, Option<(usize, f32)>) {
    let view = column.in_view(top, RowsTall::of_rows(rows));
    let blank = view
        .blank()
        .map(|blank| (blank.above_row, blank.foot.get()));
    (view.into_parts().0, blank)
}

#[test]
fn on_the_foot_of_a_view_it_does_not_fill_what_is_over_the_floor_has_a_blank_above_it() {
    let mut kept = Scrollback::new(100);
    kept.keep(&numbered(0, 5));
    kept.floor_here();
    kept.keep(&numbered(5, 7));
    let (live, five) = (rows(["live"]), RowsTall::of_rows(5));
    let column = kept.column(&live, 80).on_the_foot(five);
    let rest = column.rest(five);
    let over = rows(["5", "6", "live"]);
    assert_eq!(seen(&column, rest, 5), (over, Some((0, 2.0))));
    assert_eq!(column.moved(rest, RowsUp::NONE), None);
    // All of it goes down together, and what was cleared comes in above.
    let two_up = up(&column, rest, 2.0);
    let both = rows(["3", "4", "5"]);
    assert_eq!(seen(&column, two_up, 5), (both, Some((2, 4.0))));
    let four_up = up(&column, two_up, 2.0);
    let four = rows(["1", "2", "3", "4"]);
    assert_eq!(seen(&column, four_up, 5), (four, Some((4, 6.0))));
    let back = by(&column, four_up, -4.0);
    assert_eq!(back, rest);
    assert!(column.is_above(rest, by(&column, back, -1.0)));
    // It is none where there is more than the view holds.
    let three = kept.column(&live, 80).on_the_foot(RowsTall::of_rows(3));
    let filled = seen(&three, three.rest(RowsTall::of_rows(3)), 3);
    assert_eq!(filled, (rows(["5", "6", "live"]), None));
}

#[test]
fn over_a_floor_with_nothing_on_it_all_the_view_is_blank_and_down_from_above_it_is_reached() {
    let mut kept = Scrollback::new(100);
    kept.keep(&numbered(0, 5));
    kept.floor_here();
    let three = RowsTall::of_rows(3);
    let column = kept.column(&[], 80).on_the_foot(three);
    let rest = column.rest(three);
    assert_eq!(seen(&column, rest, 3), (vec![], Some((0, 3.0))));
    let one_up = up(&column, rest, 1.0);
    assert_eq!(seen(&column, one_up, 3), (rows(["4"]), Some((1, 4.0))));
    assert_eq!(by(&column, one_up, -1.0), rest);
}

// A prompt's lines are told from its command's and from what is neither's.
#[test]
fn the_rows_typed_at_a_prompt_are_told_kept_or_not_and_wrapped() {
    let mut kept = Scrollback::new(100);
    kept.keep(&rows(["hi"]));
    kept.start_prompt(0, None);
    kept.start(&rows(["abcd"]), CommandLine::NotKnown, None);
    kept.end(&rows(["1", "2"]), End::NotKnown);
    kept.start_prompt(1, None);
    let under = rows(["job", "$", "x"]);
    let column = kept.column(&under, 2);
    let ten = RowsTall::of_rows(10);
    let view = column.in_view(column.rest(ten), ten);
    assert_eq!(view.typed(), [1..3, 6..8]);
}

#[test]
fn a_column_of_no_rows_has_a_place_and_nothing_at_it() {
    let kept = Scrollback::new(100);
    let column = kept.column(&[], 80);
    let nowhere = column.top_of_last(RowsTall::of_rows(3));
    assert_eq!(from(&column, nowhere, 5), []);
    assert_eq!(column.moved(nowhere, RowsUp::new(2.0)), None);
    assert!(!column.is_above(nowhere, nowhere));
    let live = rows(["live"]);
    assert_eq!(from(&kept.column(&live, 80), nowhere, 5), rows(["live"]));
}

fn text(dice: &mut Dice) -> Vec<flux_cells::Cell> {
    let mut line = Vec::new();
    for _ in 0..dice.roll(30) {
        if dice.roll(5) == 0 {
            line.extend(wide(WIDE));
        } else {
            line.extend(cells("x"));
        }
    }
    line
}

// Any column, at any width: the rows from the place a move comes to
// are the rows that many up or down in all its rows laid out, with
// none counted wrongly across a wrapped line or a wide character.
#[test]
fn moving_through_any_lines_at_any_width_lands_on_the_row_that_many_away() {
    let mut dice = Dice::new(20_261_223);
    for _ in 0_u8..200 {
        let mut kept = Scrollback::new(100);
        let lines: Vec<Row> = (0..dice.roll(8))
            .map(|_| Row::new(text(&mut dice)))
            .collect();
        kept.keep(&lines);
        let under: Vec<Row> = (0..dice.roll(4)).map(|_| Row::from("u")).collect();
        let width = u16::try_from(2 + dice.roll(9)).expect("a small width");
        let mut all: Vec<Row> = kept.lines().flat_map(|line| wrap(line, width)).collect();
        all.extend(under.iter().cloned());
        if all.is_empty() {
            continue;
        }
        let column = kept.column(&under, width);
        let mut at = all.len() - 1;
        let mut top = column.top_of_last(RowsTall::of_rows(1));
        for _ in 0_u8..20 {
            let to = dice.roll(all.len());
            let rows = i16::try_from(at).expect("few rows") - i16::try_from(to).expect("few rows");
            let moved = column.moved(top, RowsUp::new(f32::from(rows)));
            assert_eq!(moved.is_none(), to == at, "width {width}");
            top = moved.unwrap_or(top);
            at = to;
            let most = 1 + dice.roll(4);
            let expected: Vec<Row> = all.iter().skip(at).take(most).cloned().collect();
            assert_eq!(from(&column, top, most), expected, "width {width}");
            assert_eq!(
                top,
                column.top_of_last(RowsTall::of_rows(all.len() - at)),
                "width {width}"
            );
        }
    }
}

// Ten lines kept and two rows under them, in a view of three rows: at rest
// its top is in the tenth line.
#[test]
fn a_view_says_how_far_through_the_lines_it_is() {
    let mut kept = Scrollback::new(100);
    kept.keep(&numbered(0, 10));
    let under = numbered(10, 12);
    let column = kept.column(&under, 20);
    let room = RowsTall::of_rows(3);
    let rest = column.rest(room);
    let through = |above| Through {
        above,
        at_rest: 9,
        lines: 12,
    };
    assert_eq!(column.through(rest, room), through(9));
    assert_eq!(column.through(up(&column, rest, 4.0), room), through(5));
    assert_eq!(column.through(by(&column, rest, 100.0), room), through(0));
}

// A line is one however many rows it wraps to, and whether or not it has
// left the screen: so two terminals that show the same say the same.
#[test]
fn how_far_through_is_counted_in_lines_whichever_of_them_are_kept() {
    let room = RowsTall::of_rows(2);
    let (kept, under) = seven_rows();
    let column = kept.column(&under, 3);
    let in_the_long_line = up(&column, column.rest(room), 3.0);
    assert_eq!(first(&column, in_the_long_line), wrapping("def"));
    let said = column.through(in_the_long_line, room);
    assert_eq!(
        said,
        Through {
            above: 1,
            at_rest: 3,
            lines: 5
        }
    );
    let none_kept = Scrollback::new(100);
    let mut all = vec![Row::from("one")];
    all.extend([wrapping("abc"), wrapping("def"), Row::from("gh")]);
    all.extend(rows(["two", "x", "y"]));
    let on_screen = none_kept.column(&all, 3);
    let in_it_too = up(&on_screen, on_screen.rest(room), 3.0);
    assert_eq!(on_screen.through(in_it_too, room), said);
}

// With nothing above where it rests a view has nowhere to be scrolled to.
#[test]
fn a_column_that_fits_its_view_has_nothing_above_its_rest() {
    let (kept, under) = seven_rows();
    let column = kept.column(&under, 3);
    let room = RowsTall::of_rows(10);
    let said = column.through(column.rest(room), room);
    assert_eq!((said.above, said.at_rest, said.lines), (0, 0, 5));
}

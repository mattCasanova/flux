use flux_cells::{Ansi, Cell, CellKind, Lifted, Mark, Row};
use flux_math::GridSize;
use flux_screenbuffer::{Happened, Screen, ScreenBuffer};

use crate::helpers::{as_rows, happened, osc, screen, text};
use crate::lifting::{Lines, all_said, fed_and_not_lifted, lifted_when_told};

const WIDE: char = '\u{6f22}';

fn fed(columns: u16, rows: u16, bytes: &[u8]) -> ScreenBuffer {
    let mut screen = screen(columns, rows);
    feed(&mut screen, bytes);
    screen
}

fn feed(screen: &mut ScreenBuffer, bytes: &[u8]) {
    drop(happened(screen, bytes));
}

fn on_blue_bold(character: char) -> Cell {
    Cell::new(character)
        .with_background(Ansi::Blue.color())
        .with(Mark::Bold)
}

fn row(text: &str, wraps: bool) -> (String, bool) {
    (text.to_owned(), wraps)
}

// What a lift gives of a screen ten wide and three tall, fed these
// bytes: the rows as text. A second lift straight after gives none.
fn lifted_after(bytes: &[u8]) -> Vec<String> {
    let mut screen = fed(10, 3, bytes);
    let rows = as_rows(screen.lift());
    assert_eq!(as_rows(screen.lift()), [], "a row is lifted once");
    all_said(&rows).into_iter().map(|(text, _)| text).collect()
}

// A long line whose first row is in five looks, each unlike the one
// before it in one thing alone (its color, its background, a mark),
// and whose second has a tab in it. Then a line with a wide character
// in its first row, then a short one, and enough after them that all
// three have left a screen ten wide and three tall.
const IN_EVERY_FORM: &str = "\x1b[31mab\x1b[39mcd\x1b[44mef\x1b[1mgh\x1b[0mijk\tlmnop\r\n\
                             \u{6f22}abcdefghijklmnopqrstuv\r\nshort\r\n1\r\n2\r\n3";

// The rows of a line that goes on are wanted as nothing but the line,
// so they are given as text, with no cell made. One with a wide
// character is not all said by its text, and one that ends its line
// is trimmed, which is said of its cells.
#[test]
fn a_row_whose_line_goes_on_is_lifted_as_its_text_unless_a_wide_character_is_in_it() {
    let mut screen = fed(10, 3, IN_EVERY_FORM.as_bytes());
    let as_text: Vec<Option<String>> = screen
        .lift()
        .iter()
        .map(|row| match row {
            Lifted::Text(row) => Some(row.text().to_owned()),
            Lifted::Row(_) => None,
        })
        .collect();
    let text = |row: &str| Some(row.to_owned());
    assert_eq!(
        as_text,
        [
            text("abcdefghij"),
            text("k       lm"),
            None,
            None,
            text("ijklmnopqr"),
            None,
            None,
        ],
        "a tab is the blanks it draws as, and each such row is whole"
    );
}

// Read where they wait and then lifted: the same cells, in the same
// looks, whichever form the lift gave them in.
#[test]
fn what_is_lifted_is_cell_for_cell_what_waited_above_the_screen() {
    let mut screen = fed(10, 3, IN_EVERY_FORM.as_bytes());
    let waited = screen.above(usize::MAX);
    assert_eq!(waited.len(), 7);
    let looks = [
        Cell::new('a').with_foreground(Ansi::Red.color()),
        Cell::new('c'),
        Cell::new('e').with_background(Ansi::Blue.color()),
        on_blue_bold('g'),
        Cell::new('i'),
    ];
    for (cell, look) in waited[0].cells().iter().step_by(2).zip(looks) {
        assert_eq!(*cell, look);
    }
    assert_eq!(as_rows(screen.lift()), waited);
}

// And a row is lifted from that same screen once one has left.
#[test]
fn nothing_is_lifted_from_a_screen_until_a_row_has_left_it() {
    assert_eq!(lifted_after(b""), Vec::<String>::new());
    let mut screen = fed(10, 3, b"1\r\n2\r\n3");
    assert_eq!(as_rows(screen.lift()), []);
    feed(&mut screen, b"\r\n4");
    assert_eq!(all_said(&as_rows(screen.lift())), [row("1", false)]);
}

#[test]
fn rows_that_output_pushed_off_the_top_are_lifted_oldest_first() {
    assert_eq!(lifted_after(b"1\r\n2\r\n3\r\n4\r\n5\r\n6"), ["1", "2", "3"]);
}

// The room after a row's text is passed over many cells at a time, so
// what ends a row is tried in every column.
#[test]
fn a_lifted_row_ends_at_its_last_cell_that_shows_whatever_column_that_is_in() {
    for column in 1..=40 {
        let ends_in = |written: &str| {
            let bytes = format!("\x1b[{column}G{written}\x1b[m\r\n2");
            as_rows(fed(40, 1, bytes.as_bytes()).lift())[0]
                .cells()
                .len()
        };
        assert_eq!(ends_in("a"), column, "a letter");
        assert_eq!(ends_in("\x1b[41m "), column, "a colored space");
        assert_eq!(ends_in("\x1b[7m "), column, "an inverse space");
        assert_eq!(ends_in("\x1b[31m "), 0, "a space only its text colored");
        assert_eq!(ends_in(" "), 0, "a space");
    }
}

// Only a region that starts at the screen's first row gives its
// rows up: a row that leaves the top of one that starts lower is
// gone, and no lift gives it.
#[test]
fn rows_scrolled_out_of_a_region_are_lifted_only_where_the_region_starts_at_the_top() {
    assert_eq!(lifted_after(b"\x1b[1;2r1\r\n2\r\n3\r\n4"), ["1", "2"]);
    assert_eq!(
        lifted_after(b"\x1b[2;3r\x1b[2;1H1\r\n2\r\n3\r\n4"),
        Vec::<String>::new()
    );
}

#[test]
fn a_row_scrolled_up_or_deleted_at_the_first_row_is_lifted() {
    assert_eq!(lifted_after(b"1\r\n2\r\n3\x1b[2S"), ["1", "2"]);
    assert_eq!(lifted_after(b"1\r\n2\r\n3\x1b[H\x1b[M"), ["1"]);
    assert_eq!(
        lifted_after(b"1\r\n2\r\n3\x1b[2;1H\x1b[M"),
        Vec::<String>::new(),
        "a line deleted lower down is gone"
    );
}

#[test]
fn the_rows_of_an_erased_screen_are_lifted() {
    assert_eq!(lifted_after(b"1\r\n2\x1b[2J"), ["1", "2"]);
    assert_eq!(
        lifted_after(b"1\r\n2\x1b[?3h"),
        Vec::<String>::new(),
        "the column mode blanks the rows where they are"
    );
}

// The library's own, and no rule of Flux's: its erase moves rows
// off the top down to the last with anything on it, looking no
// higher than the screen's first row while nothing is above it. So
// an erase of a screen with nothing on it, and nothing above it,
// moves one blank row, and with a row above it none.
#[test]
fn an_erase_of_an_empty_screen_with_nothing_above_it_gives_one_blank_row() {
    assert_eq!(lifted_after(b"\x1b[2J"), [""]);
    assert_eq!(lifted_after(b"\x1b[2J\x1b[2J\x1b[2J"), [""]);
    assert_eq!(lifted_after(b"1\r\n2\x1b[2J\x1b[2J"), ["1", "2"]);
}

#[test]
fn the_rows_a_shorter_screen_lets_go_are_lifted() {
    let mut screen = fed(10, 6, b"$ ls\r\na\r\nb\r\nc\r\nd\r\n$ ");
    drop(screen.resize(GridSize {
        columns: 10,
        rows: 3,
    }));
    assert_eq!(
        all_said(&as_rows(screen.lift())),
        [row("$ ls", false), row("a", false), row("b", false)]
    );
    assert_eq!(text(&screen), ["c", "d", "$"]);
}

#[test]
fn the_rows_a_narrower_screen_wraps_off_its_top_are_lifted() {
    let mut screen = fed(10, 3, b"abcdefghij\r\nklmnopqrst\r\n$ ");
    drop(screen.resize(GridSize {
        columns: 5,
        rows: 3,
    }));
    assert_eq!(
        all_said(&as_rows(screen.lift())),
        [row("abcde", true), row("fghij", false)]
    );
    assert_eq!(text(&screen), ["klmno", "pqrst", "$"]);
}

// A lift leaves the screen's own rows as they were, and of the rows
// above it the ones it did not take: here the first row of the line
// that goes on onto the screen, which a taller screen shows again
// with nothing above it of what was lifted.
#[test]
fn a_lift_changes_no_row_of_the_screen_and_takes_the_oldest_rows_above_it() {
    let mut screen = fed(5, 2, b"1\r\n2\r\n3\r\nabcdefghijklm");
    let (rows, cursor) = (screen.rows(), screen.cursor());
    assert_eq!(
        all_said(&as_rows(screen.lift())),
        [row("1", false), row("2", false), row("3", false)]
    );
    assert_eq!(screen.rows(), rows);
    assert_eq!(screen.cursor(), cursor);
    drop(screen.resize(GridSize {
        columns: 5,
        rows: 8,
    }));
    assert_eq!(text(&screen), ["abcde", "fghij", "klm", "", "", "", "", ""]);
}

#[test]
fn a_lifted_row_has_its_cells_colors_and_marks_as_they_were_written() {
    let mut screen = fed(10, 2, b"a\x1b[1;31mb\x1b[m\x1b[44m \x1b[m\r\n2\r\n3");
    assert_eq!(
        as_rows(screen.lift()),
        [Row::new(vec![
            Cell::new('a'),
            Cell::new('b')
                .with(Mark::Bold)
                .with_foreground(Ansi::Red.color()),
            Cell::BLANK.with_background(Ansi::Blue.color()),
        ])]
    );
}

fn kinds(row: &Row) -> Vec<CellKind> {
    row.cells().iter().copied().map(Cell::kind).collect()
}

// A wide character that did not fit at the edge, and one in the
// middle of the row after: each row lifted says what each of its
// cells is, and whether its line goes on.
#[test]
fn a_lifted_row_says_what_each_cell_is_of_a_wide_character_and_whether_it_wraps() {
    let written = format!("abc{WIDE}d\r\ne{WIDE}\r\n2\r\n3");
    let mut screen = fed(4, 2, written.as_bytes());
    let rows = as_rows(screen.lift());
    assert_eq!(
        rows.iter().map(kinds).collect::<Vec<_>>(),
        [
            vec![
                CellKind::Ordinary,
                CellKind::Ordinary,
                CellKind::Ordinary,
                CellKind::EdgeSpacer
            ],
            vec![CellKind::Wide, CellKind::WideSpacer, CellKind::Ordinary],
            vec![CellKind::Ordinary, CellKind::Wide, CellKind::WideSpacer],
        ]
    );
    assert_eq!(
        rows.iter().map(Row::wraps).collect::<Vec<_>>(),
        [true, false, false]
    );
    assert_eq!(
        Lines::of(&rows),
        [format!("abc{WIDE}d"), format!("e{WIDE}")]
    );
}

// A blank at the end of a row that wraps is a space of the line.
#[test]
fn a_lifted_row_that_wraps_keeps_the_blanks_at_its_end_and_one_that_does_not_is_trimmed() {
    let mut screen = fed(5, 2, b"abc   d   \r\n2\r\n3");
    assert_eq!(
        all_said(&as_rows(screen.lift())),
        [row("abc  ", true), row(" d", false)]
    );
}

// A line is lifted whole. While its last row is on the screen its
// rows above the screen stay in the library, which wraps the line
// again, with the screen, at a new width.
#[test]
fn no_row_of_a_wrapped_line_is_lifted_while_its_last_row_is_on_the_screen() {
    let mut screen = fed(5, 2, b"one\r\nabcdefghijklm");
    assert_eq!(text(&screen), ["fghij", "klm"]);
    assert_eq!(
        all_said(&as_rows(screen.lift())),
        [row("one", false)],
        "the line before it is whole"
    );
    feed(&mut screen, b"\r\n");
    assert_eq!(text(&screen), ["klm", ""]);
    assert_eq!(as_rows(screen.lift()), []);
    feed(&mut screen, b"\r\n");
    assert_eq!(
        all_said(&as_rows(screen.lift())),
        [row("abcde", true), row("fghij", true), row("klm", false)],
        "all of it once its last row has left, each row but the last wrapping"
    );
}

#[test]
fn a_line_left_waiting_is_wrapped_again_with_the_screen_and_lifted_as_it_then_is() {
    let mut screen = fed(6, 2, b"abcdefghijklmnop");
    assert_eq!(as_rows(screen.lift()), []);
    drop(screen.resize(GridSize {
        columns: 4,
        rows: 2,
    }));
    assert_eq!(as_rows(screen.lift()), []);
    assert_eq!(text(&screen), ["ijkl", "mnop"]);
    drop(screen.resize(GridSize {
        columns: 8,
        rows: 2,
    }));
    assert_eq!(text(&screen), ["abcdefgh", "ijklmnop"]);
    feed(&mut screen, b"\r\n\r\n");
    assert_eq!(
        all_said(&as_rows(screen.lift())),
        [row("abcdefgh", true), row("ijklmnop", false)]
    );
}

#[test]
fn rows_that_were_wrapped_narrower_and_wider_before_they_left_say_truly_which_wrap() {
    let mut screen = fed(10, 4, b"abcdefghijklm\r\nno\r\n$ ");
    for columns in [4, 20, 6] {
        drop(screen.resize(GridSize { columns, rows: 4 }));
    }
    feed(&mut screen, b"\x1b[2J");
    assert_eq!(
        all_said(&as_rows(screen.lift())),
        [
            row("abcdef", true),
            row("ghijkl", true),
            row("m", false),
            row("no", false),
            row("$", false)
        ]
    );
}

// To lift is to move: the library holds none of what was lifted.
#[test]
fn a_taller_or_a_wider_screen_shows_nothing_of_what_was_lifted() {
    let mut taller = fed(10, 3, b"1\r\n2\r\n3\r\n4\r\n5\r\n6");
    assert_eq!(as_rows(taller.lift()).len(), 3);
    drop(taller.resize(GridSize {
        columns: 10,
        rows: 8,
    }));
    assert_eq!(text(&taller), ["4", "5", "6", "", "", "", "", ""]);

    let mut wider = fed(5, 2, b"abcdefghij\r\nk\r\nl");
    assert_eq!(as_rows(wider.lift()).len(), 2);
    drop(wider.resize(GridSize {
        columns: 20,
        rows: 4,
    }));
    assert_eq!(text(&wider), ["k", "l", "", ""]);
}

// What a lift leaves, a line that goes on onto the screen, is still
// the library's to give back.
#[test]
fn a_taller_screen_takes_back_the_rows_a_lift_left() {
    let mut screen = fed(5, 2, b"one\r\nabcdefghijklm");
    assert_eq!(as_rows(screen.lift()).len(), 1);
    drop(screen.resize(GridSize {
        columns: 5,
        rows: 5,
    }));
    assert_eq!(text(&screen), ["abcde", "fghij", "klm", "", ""]);
    assert_eq!(as_rows(screen.lift()), []);
}

// Rows the library made again after a lift are new ones, and hold
// nothing of what was lifted from the rows they are made of.
#[test]
fn rows_that_leave_after_a_lift_are_lifted_and_none_before_them_comes_again() {
    let mut screen = fed(10, 2, b"");
    let mut all = Vec::new();
    for round in 0..40_u8 {
        for line in 0..7_u8 {
            feed(&mut screen, format!("{round}.{line}\r\n").as_bytes());
        }
        all.extend(Lines::of(&as_rows(screen.lift())));
    }
    let written: Vec<String> = (0..40_u8)
        .flat_map(|round| (0..7_u8).map(move |line| format!("{round}.{line}")))
        .collect();
    assert_eq!(all, written[..written.len() - 1]);
}

#[test]
fn nothing_is_lifted_while_the_alternate_screen_is_in_front_and_it_keeps_no_row() {
    let mut screen = fed(10, 2, b"1\r\n2\r\n3\r\n4\x1b[?1049h");
    assert_eq!(
        as_rows(screen.lift()),
        [],
        "the main screen's rows wait behind it"
    );
    feed(&mut screen, b"\x1b[Ha\r\nb\r\nc\r\nd\x1b[5S");
    assert_eq!(as_rows(screen.lift()), [], "and its own are gone");
    drop(screen.resize(GridSize {
        columns: 10,
        rows: 6,
    }));
    assert_eq!(text(&screen), ["", "", "", "", "", ""]);
    feed(&mut screen, b"e\r\nf\r\ng\r\nh\r\ni\r\nj\r\nk\r\nl");
    assert_eq!(as_rows(screen.lift()), []);
}

#[test]
fn rows_that_left_before_the_alternate_screen_came_are_lifted_once_the_main_one_is_back() {
    let mut screen = fed(10, 2, b"1\r\n2\r\n3\r\n4\x1b[?1049h");
    feed(&mut screen, b"\x1b[Hvim\r\n~\r\n~\r\n~");
    assert_eq!(as_rows(screen.lift()), []);
    feed(&mut screen, b"\x1b[?1049l");
    assert_eq!(
        all_said(&as_rows(screen.lift())),
        [row("1", false), row("2", false)]
    );
    assert_eq!(text(&screen), ["3", "4"]);
}

// The program asked for what waits to go, and it has gone: a lift
// gives none of it.
#[test]
fn an_erase_of_the_scrollback_or_a_reset_leaves_nothing_to_lift() {
    assert_eq!(
        lifted_after(b"1\r\n2\r\n3\r\n4\r\n5\x1b[3J"),
        Vec::<String>::new()
    );
    assert_eq!(
        lifted_after(b"1\r\n2\r\n3\r\n4\r\n5\x1bc"),
        Vec::<String>::new()
    );
}

// One line of twelve thousand characters on a screen two wide: six
// thousand rows, more than the library keeps. Its rows are lifted
// before it is whole, the last of them saying it wraps, and the rest
// follows: every character comes out once, in order.
#[test]
fn a_line_of_more_rows_than_are_held_is_lifted_before_it_is_whole_and_the_rest_follows() {
    let line: String = (0..12_000_u32)
        .map(|at| char::from_digit(at % 10, 10).unwrap())
        .collect();
    let mut screen = screen(2, 3);
    let mut lifts = Vec::new();
    let mut feed = screen.feed(line.as_bytes());
    while let Some(happened) = feed.step() {
        assert_eq!(happened, Happened::RowsWait);
        let lift = as_rows(feed.lift());
        assert!(!lift.is_empty(), "rows waited, and a lift took some");
        assert!(lift.iter().all(Row::wraps), "none of them ends the line");
        lifts.push(lift);
    }
    drop(feed);
    assert!(lifts.len() > 2, "{}", lifts.len());
    assert_eq!(
        as_rows(screen.lift()),
        [],
        "what is left waits for the line's end"
    );
    feed_all(&mut screen, b"\r\n\r\n\r\n");
    lifts.push(as_rows(screen.lift()));
    let rows: Vec<Row> = lifts.concat();
    assert_eq!(rows.len(), 6_000);
    assert_eq!(Lines::of(&rows), [line]);
}

fn feed_all(screen: &mut ScreenBuffer, bytes: &[u8]) {
    let mut feed = screen.feed(bytes);
    while feed.step().is_some() {}
}

fn sixty_full_rows() -> Vec<String> {
    (0..60_u8).map(|line| format!("{line:0>80}")).collect()
}

// What a screen shows once it is made as tall as two hundred rows:
// every row it has and every row the library still holds above it.
fn shown_once_taller(screen: &mut ScreenBuffer) -> Vec<String> {
    let columns = screen.size().columns;
    drop(screen.resize(GridSize { columns, rows: 200 }));
    Lines::of(&screen.rows())
}

// Sixty full rows of eighty columns made two columns wide are 2,400
// rows, more than the library keeps. The new size gives the rows it
// moved past the bound, the lift straight after the rest that left,
// and the library holds none of either after: a taller screen shows
// only what was not given.
#[test]
fn a_new_size_gives_the_rows_it_moved_past_the_bound_and_the_library_holds_none_of_them() {
    let written = sixty_full_rows();
    let mut screen = fed(80, 60, written.join("\r\n").as_bytes());
    let mut given = screen.resize(GridSize {
        columns: 2,
        rows: 60,
    });
    assert!(given.len() > 300, "{}", given.len());
    given.extend(as_rows(screen.lift()));
    let mut lines = Lines::of(&given);
    assert!(lines.len() >= 58, "{}", lines.len());
    assert_eq!(lines, written[..lines.len()]);
    drop(screen.resize(GridSize {
        columns: 80,
        rows: 60,
    }));
    let left = shown_once_taller(&mut screen);
    assert_eq!(left, written[lines.len()..]);
    lines.extend(left);
    assert_eq!(lines, written);
}

// The library keeps as many rows as it does and no more, and they
// are all there, nobody having lifted. A shorter and narrower screen
// then lets forty more go off its top, which the new size gives.
#[test]
fn a_shorter_and_narrower_screen_gives_the_rows_it_moved_past_the_bound() {
    let written: Vec<String> = (1..=5_000_u16).map(|line| line.to_string()).collect();
    let mut screen = screen(10, 50);
    let (before, _) = lifted_when_told(&mut screen, &[written[..3_000].join("\r\n").as_bytes()]);
    let rest = format!("\r\n{}", written[3_000..].join("\r\n"));
    assert!(fed_and_not_lifted(&mut screen, rest.as_bytes()) <= 1);
    let past = screen.resize(GridSize {
        columns: 5,
        rows: 10,
    });
    assert_eq!(Lines::of(&past), written[2_950..2_990]);
    let mut lines = Lines::of(&before);
    lines.extend(Lines::of(&past));
    lines.extend(Lines::of(&as_rows(screen.lift())));
    assert_eq!(lines.len(), 4_990);
    let left = shown_once_taller(&mut screen);
    assert_eq!(left, written[4_990..]);
    lines.extend(left);
    assert_eq!(lines, written);
}

// Whoever drops what a new size gives has the rows the library
// would have kept, and no more. Each line here is two rows, and the
// library keeps all it can of them. A shorter and wider screen
// moves forty rows more off the top, which go past the bound before
// the lines are joined again: so twenty lines are gone, as they
// always were, though once joined there would have been room.
#[test]
fn whoever_drops_what_a_new_size_gives_has_the_rows_it_always_had() {
    let written: Vec<String> = (0..1_300_u16).map(|line| format!("{line:0>15}")).collect();
    let bytes = written.join("\r\n").into_bytes();
    let taller = GridSize {
        columns: 20,
        rows: 2_400,
    };
    let mut made_smaller = screen(10, 50);
    assert!(fed_and_not_lifted(&mut made_smaller, &bytes) <= 1);
    drop(made_smaller.resize(GridSize {
        columns: 20,
        rows: 10,
    }));
    drop(made_smaller.resize(taller));
    let mut never_smaller = screen(10, 50);
    assert!(fed_and_not_lifted(&mut never_smaller, &bytes) <= 1);
    drop(never_smaller.resize(taller));
    let kept = Lines::of(&made_smaller.rows());
    assert_eq!(kept.len() + 20, Lines::of(&never_smaller.rows()).len());
    assert_eq!(kept, written[written.len() - kept.len()..]);
}

// One line of 2,050 rows, with its last fifty on the screen and as
// many above it as the library keeps. A shorter and narrower screen
// moves rows of it past the bound twice, at two widths, and gives
// them. The line is then ended and pushed off the screen. What the
// new size gave and then every lift, joined by what each row says
// of wrapping, is the line as written, every character once.
#[test]
fn a_line_cut_by_a_new_size_is_whole_in_what_the_new_size_and_the_lifts_after_it_give() {
    let line: String = (0..20_500_u32)
        .map(|at| char::from_digit(at % 10, 10).unwrap())
        .collect();
    let mut screen = screen(10, 50);
    assert!(fed_and_not_lifted(&mut screen, line.as_bytes()) <= 1);
    let mut rows = screen.resize(GridSize {
        columns: 5,
        rows: 20,
    });
    assert!(rows.iter().all(Row::wraps), "the line goes on after each");
    let of_width = |width| rows.iter().filter(|row| row.cells().len() == width).count();
    assert_eq!(
        (of_width(10), of_width(5), rows.len()),
        (30, 2_020, 2_050),
        "thirty rows as they were, and the rest wrapped again"
    );
    let open = as_rows(screen.lift());
    assert_eq!(open.len(), 2_000, "the open line, by the thousand");
    rows.extend(open);
    let more = format!("yz{}", "\r\n".repeat(25));
    let (lifted, _) = lifted_when_told(&mut screen, &[more.as_bytes()]);
    rows.extend(lifted);
    assert_eq!(Lines::of(&rows), [format!("{line}yz")]);
}

// Behind the alternate screen the main one is wrapped again at each
// new size, and nothing can be lifted from it there, nor given by
// the new size. What a new size moves off its top waits, however
// many rows, until it is back in front: rows are said to wait
// straight after the switch.
#[test]
fn the_rows_a_new_size_moves_off_the_main_screen_behind_the_alternate_one_wait_until_it_is_back() {
    let written = sixty_full_rows();
    for rows in [60, 30] {
        let mut screen = fed(80, 60, written.join("\r\n").as_bytes());
        feed(&mut screen, b"\x1b[?1049h\x1b[Hvim");
        assert_eq!(screen.resize(GridSize { columns: 2, rows }), []);
        assert_eq!(as_rows(screen.lift()), []);
        feed(&mut screen, b"\x1b[2;1H~");
        assert_eq!(screen.resize(GridSize { columns: 3, rows }), []);
        assert_eq!(screen.resize(GridSize { columns: 2, rows }), []);
        let mut back = screen.feed(b"\x1b[?1049l");
        assert_eq!(back.step(), Some(Happened::Switched(Screen::Main)));
        assert_eq!(back.step(), Some(Happened::RowsWait));
        let mut lines = Lines::of(&as_rows(back.lift()));
        assert_eq!(back.step(), None);
        drop(back);
        assert!(lines.len() >= 58, "{}", lines.len());
        drop(screen.resize(GridSize {
            columns: 80,
            rows: 60,
        }));
        lines.extend(shown_once_taller(&mut screen));
        assert_eq!(lines, written, "{rows} rows");
    }
}

fn narrower_behind_the_alternate_screen_and_back(written: &[String]) -> ScreenBuffer {
    let mut screen = fed(80, 60, written.join("\r\n").as_bytes());
    feed(&mut screen, b"\x1b[?1049h");
    assert_eq!(
        screen.resize(GridSize {
            columns: 2,
            rows: 60
        }),
        []
    );
    assert_eq!(
        happened(&mut screen, b"\x1b[?1049l"),
        [Happened::Switched(Screen::Main), Happened::RowsWait]
    );
    screen
}

// Whoever did not lift when the main screen came back is told again
// by the next feed, before anything else, and has every row if it
// lifts then. If it does not they go, as they always did.
#[test]
fn rows_left_past_the_bound_are_said_to_wait_by_the_next_feed_first() {
    let written = sixty_full_rows();

    let mut lifts_when_told = narrower_behind_the_alternate_screen_and_back(&written);
    let mut feed = lifts_when_told.feed(b"\x1b]0\x07");
    assert_eq!(feed.step(), Some(Happened::RowsWait));
    let lines = Lines::of(&as_rows(feed.lift()));
    assert_eq!(lines, written[..lines.len()]);
    assert!(lines.len() >= 58, "{}", lines.len());
    assert_eq!(feed.step(), Some(osc(b"0")));
    assert_eq!(feed.step(), None);

    let mut never_lifts = narrower_behind_the_alternate_screen_and_back(&written);
    assert_eq!(
        happened(&mut never_lifts, b"\x1b]0\x07"),
        [Happened::RowsWait, osc(b"0")]
    );
    let left = Lines::of(&as_rows(never_lifts.lift()));
    assert!(left.len() < 58, "{}", left.len());
}

// And a new size in place of the feed gives them.
#[test]
fn rows_left_past_the_bound_are_given_by_the_next_new_size() {
    let written = sixty_full_rows();
    let mut screen = narrower_behind_the_alternate_screen_and_back(&written);
    let mut given = screen.resize(GridSize {
        columns: 2,
        rows: 61,
    });
    assert!(given.len() > 300, "{}", given.len());
    given.extend(as_rows(screen.lift()));
    let lines = Lines::of(&given);
    assert_eq!(lines, written[..lines.len()]);
    assert!(lines.len() >= 58, "{}", lines.len());
}

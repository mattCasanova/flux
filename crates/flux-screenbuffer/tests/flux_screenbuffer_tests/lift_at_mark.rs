use flux_cells::{Ansi, Cell, CellKind, CursorShape, Mark, Row};
use flux_screenbuffer::{Batch, Happened, Screen, ScreenBuffer};

use crate::helpers::{as_rows, replied, screen, text};
use crate::lifting::{
    Cut, Lines, all_said, at, cut_at_mark, cuts_at_mark, ended, feed, given, resize,
};

const WIDE: char = '\u{6f22}';

// On a screen ten wide: what a cut at the end of these bytes gives,
// what the screen then holds, and where its cursor is.
fn is_cut(
    rows: u16,
    bytes: &str,
    cut: Cut,
    gives: &[&str],
    (leaves, cursor): (&[&str], (u16, u16)),
) {
    let mut screen = screen(10, rows);
    let taken = given(cut_at_mark(&mut screen, bytes, cut, ""));
    let said = format!("{cut:?} of {bytes:?} on {rows} rows");
    assert_eq!(taken, ended(gives), "{said}");
    assert_eq!(text(&screen), leaves, "{said}");
    assert_eq!(at(&screen), cursor, "{said}");
    assert_eq!(screen.above(usize::MAX), [], "{said}: nothing waits");
    assert_eq!(screen.lost(), 0, "{said}");
    resize(&mut screen, 10, rows + 9);
    assert_eq!(
        text(&screen).concat(),
        leaves.concat(),
        "{said}: a taller screen shows nothing that was taken"
    );
}

#[test]
fn the_rows_above_the_cursor_are_taken_and_its_row_is_the_first() {
    let cut = Cut::AboveCursor;
    is_cut(3, "", cut, &[], (&["", "", ""], (0, 0)));
    is_cut(3, "abc", cut, &[], (&["abc", "", ""], (3, 0)));
    is_cut(3, "a\r\nb\r\n", cut, &["a", "b"], (&["", "", ""], (0, 0)));
    is_cut(
        3,
        "a\r\nb\r\ncd",
        cut,
        &["a", "b"],
        (&["cd", "", ""], (2, 0)),
    );
    is_cut(
        3,
        "a\r\nb\r\nc\r\nd\r\ne",
        cut,
        &["a", "b", "c", "d"],
        (&["e", "", ""], (1, 0)),
    );
    is_cut(1, "abc", cut, &[], (&["abc"], (3, 0)));
    is_cut(1, "a\r\nb\r\nc", cut, &["a", "b"], (&["c"], (1, 0)));
    is_cut(3, "\r\n\r\nc", cut, &["", ""], (&["c", "", ""], (1, 0)));
}

#[test]
fn what_is_under_the_cursor_and_on_its_row_goes_up_with_it() {
    is_cut(
        4,
        "a\r\nbcdef\r\nc\r\nd\x1b[2;3H",
        Cut::AboveCursor,
        &["a"],
        (&["bcdef", "c", "d", ""], (2, 0)),
    );
}

#[test]
fn all_that_was_written_is_taken_and_the_screen_is_empty() {
    let cut = Cut::All;
    is_cut(3, "", cut, &[], (&["", "", ""], (0, 0)));
    is_cut(3, "abc", cut, &["abc"], (&["", "", ""], (0, 0)));
    is_cut(
        3,
        "a\r\nb\r\nc",
        cut,
        &["a", "b", "c"],
        (&["", "", ""], (0, 0)),
    );
    is_cut(
        3,
        "a\r\nb\r\nc\r\nd\r\n",
        cut,
        &["a", "b", "c", "d"],
        (&["", "", ""], (0, 0)),
    );
    is_cut(1, "abc", cut, &["abc"], (&[""], (0, 0)));
    is_cut(1, "a\r\nb\r\n", cut, &["a", "b"], (&[""], (0, 0)));
}

// The row of a cursor at its first column is where the next thing
// goes, unless something is on it or under it. A tab is nothing: it
// draws none, and its row is given only once the cursor is past it.
#[test]
fn an_empty_row_the_cursor_has_only_come_to_is_not_taken() {
    let cut = Cut::All;
    is_cut(4, "a\r\n", cut, &["a"], (&["", "", "", ""], (0, 0)));
    is_cut(4, "a\r\n\r\n", cut, &["a", ""], (&["", "", "", ""], (0, 0)));
    is_cut(4, "a\r\n\t\r", cut, &["a"], (&["", "", "", ""], (0, 0)));
    is_cut(4, "a\r\n\t\x1b[H", cut, &["a"], (&["", "", "", ""], (0, 0)));
    is_cut(4, "a\r\nb\r", cut, &["a", "b"], (&["", "", "", ""], (0, 0)));
    is_cut(4, "a\r\n  ", cut, &["a", ""], (&["", "", "", ""], (0, 0)));
    is_cut(
        4,
        "a\r\n\r\nc\x1b[2;1H",
        cut,
        &["a", "", "c"],
        (&["", "", "", ""], (0, 0)),
    );
    is_cut(
        4,
        "a\r\nb\r\nc\x1b[H",
        cut,
        &["a", "b", "c"],
        (&["", "", "", ""], (0, 0)),
    );
}

// What draws nothing and is on the screen all the same (a tab, a
// blank in a color) goes too: nothing of the last program's is under
// the next one's text.
#[test]
fn an_empty_screen_holds_no_cell_of_what_was_there() {
    let mut cut = screen(10, 3);
    drop(cut_at_mark(
        &mut cut,
        "a\r\n\t\x1b[31m \x1b[m\r",
        Cut::All,
        "\x1b[Cx",
    ));
    assert_eq!(cut.rows()[0].cells(), [Cell::BLANK, Cell::new('x')]);
    assert_eq!(text(&cut), [" x", "", ""]);
}

#[test]
fn a_second_lift_at_the_same_byte_takes_only_what_the_first_left() {
    let lifts = |cuts| {
        let mut screen = screen(10, 3);
        let given: [_; 2] = cuts_at_mark(&mut screen, "a\r\nb\r\nc\r\nd", cuts, "");
        (given.map(crate::lifting::given), text(&screen))
    };
    let above = ended(&["a", "b", "c"]);
    let none = ended(&[]);
    assert_eq!(
        lifts([Cut::AboveCursor, Cut::AboveCursor]),
        ([above.clone(), none.clone()], ended_text(&["d", "", ""]))
    );
    assert_eq!(
        lifts([Cut::AboveCursor, Cut::All]),
        ([above, ended(&["d"])], ended_text(&["", "", ""]))
    );
    let all = ended(&["a", "b", "c", "d"]);
    assert_eq!(
        lifts([Cut::All, Cut::All]),
        ([all.clone(), none.clone()], ended_text(&["", "", ""]))
    );
    assert_eq!(
        lifts([Cut::All, Cut::AboveCursor]),
        ([all, none], ended_text(&["", "", ""]))
    );
}

fn ended_text(rows: &[&str]) -> Vec<String> {
    rows.iter().map(|row| (*row).to_owned()).collect()
}

// `Feed::lift` first, as at a stop for rows that wait: it leaves the
// start of the line that goes on, which the mark's lift then gives.
#[test]
fn what_an_earlier_lift_left_waiting_is_given_once() {
    let mut screen = screen(5, 2);
    feed(&mut screen, "one\r\nabcdefghijklm");
    assert_eq!(all_said(&as_rows(screen.lift())), ended(&["one"]));
    assert_eq!(all_said(&screen.above(9)), [("abcde".to_owned(), true)]);
    let taken = given(cut_at_mark(&mut screen, "", Cut::All, ""));
    assert_eq!(
        taken,
        [
            ("abcde".to_owned(), true),
            ("fghij".to_owned(), true),
            ("klm".to_owned(), false)
        ]
    );
    assert_eq!(as_rows(screen.lift()), []);
}

// The mark is a line's end. What was given of the line ends there,
// trimmed as any last row is, and the cursor's row begins a line: a
// wider screen joins nothing to it.
#[test]
fn a_line_wrapped_onto_the_cursors_row_is_cut_in_two() {
    for (bytes, above) in [
        ("abcdefghijklm", vec![("abcde", true), ("fghij", false)]),
        ("abcdefg   klm", vec![("abcde", true), ("fg", false)]),
    ] {
        for rows in [1, 2, 4] {
            let mut screen = screen(5, rows);
            let taken = given(cut_at_mark(&mut screen, bytes, Cut::AboveCursor, ""));
            let above: Vec<_> = above
                .iter()
                .map(|(row, on)| ((*row).to_owned(), *on))
                .collect();
            assert_eq!(taken, above, "{bytes:?} on {rows} rows");
            resize(&mut screen, 20, rows);
            assert_eq!(text(&screen)[0], "klm");
            assert_eq!(at(&screen), (3, 0));
        }
    }
}

// As zsh's own mark for a line with no end leaves it: blanks to the
// row's edge and one past, which wraps, and the cursor at the first
// column of the row after.
#[test]
fn a_row_wrapped_onto_an_empty_row_ends_its_line() {
    let mut screen = screen(5, 3);
    let taken = cut_at_mark(&mut screen, "ab%    \r \r", Cut::All, "$ ");
    assert_eq!(given(taken), ended(&["ab%"]));
    assert_eq!(text(&screen), ["$", "", ""]);
    assert_eq!(at(&screen), (2, 0));
}

// The wrap a full row owes is owed still where the row stays, and
// is not where it was taken.
#[test]
fn a_wrap_still_owed_goes_with_the_cursors_row() {
    let mut stays = screen(5, 3);
    drop(cut_at_mark(&mut stays, "a\r\nbcdef", Cut::AboveCursor, ""));
    assert_eq!(at(&stays), (4, 0));
    feed(&mut stays, "g");
    assert_eq!(
        all_said(&stays.rows())[..2],
        [("bcdef".to_owned(), true), ("g".to_owned(), false)]
    );
    let mut taken = screen(5, 3);
    drop(cut_at_mark(&mut taken, "a\r\nbcdef", Cut::All, "g"));
    assert_eq!(text(&taken), ["g", "", ""]);
    assert_eq!(at(&taken), (1, 0));
}

#[test]
fn a_saved_cursor_stays_on_its_row_and_is_held_at_the_first_where_that_went() {
    let restored = |bytes: &str, cut| {
        let mut screen = screen(5, 4);
        drop(cut_at_mark(&mut screen, bytes, cut, "\x1b8*"));
        text(&screen)
    };
    let above = Cut::AboveCursor;
    assert_eq!(
        restored("a\r\nb\r\nc\x1b7d\r\ne\x1b[A", above),
        ["c*", "e", "", ""],
        "on the cursor's row"
    );
    assert_eq!(
        restored("a\r\nb\r\nc\r\nd\x1b7\x1b[2A", above),
        ["b", "c", "d*", ""],
        "under it"
    );
    assert_eq!(
        restored("abc\x1b7\r\nb\r\nc", above),
        ["c  *", "", "", ""],
        "on a row that was taken, its column kept"
    );
    assert_eq!(
        restored("abcde\x1b7\r\nb", above),
        ["b   *", "", "", ""],
        "with a wrap owed on a row that was taken, which is owed no more"
    );
    assert_eq!(
        restored("a\r\nabcde\x1b7", above),
        ["abcde", "*", "", ""],
        "with a wrap owed on the row that stays"
    );
    assert_eq!(restored("a\r\nbc\x1b7\r\nd", Cut::All), ["  *", "", "", ""]);
    assert_eq!(
        restored("a\r\nb", Cut::All),
        ["*", "", "", ""],
        "none saved"
    );
}

#[test]
fn a_wide_character_at_the_edge_is_cut_from_its_line_or_kept_whole() {
    let kinds =
        |row: &Row| -> Vec<CellKind> { row.cells().iter().map(|cell| cell.kind()).collect() };
    let mut wrapped = screen(4, 3);
    let bytes = format!("abc{WIDE}d");
    let taken = cut_at_mark(&mut wrapped, &bytes, Cut::AboveCursor, "").unwrap();
    assert_eq!(all_said(&taken), ended(&["abc"]));
    assert_eq!(
        kinds(&wrapped.rows()[0]),
        [CellKind::Wide, CellKind::WideSpacer, CellKind::Ordinary]
    );
    // Written over, it looks for its spacer above the first row,
    // where there is no row.
    feed(&mut wrapped, "\r\x1b[Cz\ry");
    assert_eq!(text(&wrapped)[0], "yzd");

    let mut whole = screen(4, 3);
    let at_the_edge = cut_at_mark(&mut whole, &format!("ab{WIDE}"), Cut::All, "").unwrap();
    assert_eq!(
        kinds(&at_the_edge[0]),
        [
            CellKind::Ordinary,
            CellKind::Ordinary,
            CellKind::Wide,
            CellKind::WideSpacer
        ]
    );
    let all = cut_at_mark(&mut whole, &bytes, Cut::All, "").unwrap();
    assert_eq!(Lines::of(&all), [format!("abc{WIDE}d")]);
}

// The rows are given as any lift gives them, colors and marks and
// all. The rows that come in are plain, and the colors a program has
// set are set still.
#[test]
fn rows_keep_their_colors_and_blanks_come_in_plain_whatever_is_set() {
    for cut in Cut::BOTH {
        let mut screen = screen(4, 3);
        let bytes = "\x1b[1;31ma\x1b[44m \x1b[K\r\n\x1b[7m";
        let taken = cut_at_mark(&mut screen, bytes, cut, "").unwrap();
        let blue = Cell::BLANK.with_background(Ansi::Blue.color());
        let blue_and_set = blue.with(Mark::Bold).with_foreground(Ansi::Red.color());
        let red = Cell::new('a')
            .with(Mark::Bold)
            .with_foreground(Ansi::Red.color());
        assert_eq!(taken, [Row::new(vec![red, blue_and_set, blue, blue])]);
        assert_eq!(screen.rows(), vec![Row::default(); 3], "{cut:?}");
        feed(&mut screen, "b");
        let set = Cell::new('b')
            .with(Mark::Bold)
            .with(Mark::Inverse)
            .with_foreground(Ansi::Red.color())
            .with_background(Ansi::Blue.color());
        assert_eq!(screen.rows()[0], Row::new(vec![set]), "{cut:?}");
    }
}

// Three rows, each blanked in blue at four columns and then nine
// wide, with no color set.
fn blanked_in_blue_and_widened() -> ScreenBuffer {
    let mut screen = screen(4, 3);
    feed(&mut screen, "\x1b[44m\r\n\n\n\n\n\x1b[m");
    resize(&mut screen, 9, 3);
    screen
}

// A program that erases its screen with no color set finds none
// left: the library Flux had before left such a row blue, as its
// blanking stopped at the last cell written since the blanking
// before.
#[test]
fn a_programs_erase_leaves_no_color_on_a_row_blanked_in_one_and_made_wider() {
    let mut screen = blanked_in_blue_and_widened();
    feed(&mut screen, "\x1b[H\x1b[J");
    assert_eq!(screen.rows(), vec![Row::default(); 3]);
}

// Of the rows taken none comes back so: not at once, nor when the
// library uses the row again.
#[test]
fn a_row_blanked_in_a_color_and_made_wider_is_taken_with_its_color() {
    for cut in Cut::BOTH {
        let mut screen = blanked_in_blue_and_widened();
        drop(cut_at_mark(&mut screen, "", cut, "").unwrap());
        for _ in 0_u8..5 {
            assert_eq!(screen.rows()[1..], vec![Row::default(); 2], "{cut:?}");
            feed(&mut screen, "\r\n\n\n");
        }
    }
}

// A region a program left set does not hold a lift to its rows, and
// is set still: a line feed at its foot moves its rows alone.
#[test]
fn a_scroll_region_is_neither_minded_nor_disturbed() {
    for cut in Cut::BOTH {
        let mut screen = screen(5, 5);
        let bytes = "1\r\n2\r\n3\r\n4\r\n5\x1b[2;3r\x1b[4;1H";
        let taken = given(cut_at_mark(&mut screen, bytes, cut, ""));
        match cut {
            Cut::AboveCursor => {
                assert_eq!(taken, ended(&["1", "2", "3"]));
                assert_eq!(text(&screen), ["4", "5", "", "", ""]);
            }
            Cut::All => {
                assert_eq!(taken, ended(&["1", "2", "3", "4", "5"]));
                assert_eq!(text(&screen), ["", "", "", "", ""]);
            }
        }
        feed(&mut screen, "\x1b[Ha\r\nb\r\nc\r\nd\x1b[4;1He");
        assert_eq!(text(&screen), ["a", "c", "d", "e", ""], "{cut:?}");
    }
}

// A region that starts lower than the first row leaves the cursor
// above it. A line feed then only goes down a row, into the region
// too, and the region scrolls once the cursor is at its foot: as on
// any terminal whose cursor is above a region that a program never
// put back.
#[test]
fn a_line_feed_above_a_region_left_set_goes_down_to_its_foot_before_it_scrolls() {
    for cut in Cut::BOTH {
        let mut screen = screen(5, 5);
        let bytes = "1\r\n2\r\n3\x1b[3;4r\x1b[2;1H";
        drop(cut_at_mark(
            &mut screen,
            bytes,
            cut,
            "\x1b[3;1Hx\r\ny\x1b[H",
        ));
        let was = text(&screen);
        for row in 1..=3 {
            feed(&mut screen, "\n");
            assert_eq!(at(&screen), (0, row), "{cut:?}");
            assert_eq!(text(&screen), was, "{cut:?}: no row moved");
        }
        feed(&mut screen, "\n");
        assert_eq!(at(&screen), (0, 3), "{cut:?}");
        assert_eq!(text(&screen)[..2], was[..2], "{cut:?}");
        assert_eq!(text(&screen)[2..], ["y", "", ""], "{cut:?}");
    }
}

#[test]
fn origin_mode_is_on_still_and_the_cursor_is_at_the_screens_top_all_the_same() {
    for cut in Cut::BOTH {
        let mut screen = screen(5, 5);
        let bytes = "1\r\n2\r\n3\x1b[2;4r\x1b[?6h\x1b[2;1H";
        drop(cut_at_mark(&mut screen, bytes, cut, ""));
        assert_eq!(at(&screen), (0, 0), "{cut:?}");
        feed(&mut screen, "\x1b[H");
        assert_eq!(at(&screen), (0, 1), "{cut:?}: home is the region's");
    }
}

#[test]
fn modes_tab_stops_and_the_cursors_shape_are_as_they_were() {
    for cut in Cut::BOTH {
        let mut screen = screen(20, 3);
        let bytes = "\x1b[?1h\x1b[?2004h\x1b[?25l\x1b[4 q\x1b[3g\x1b[1;6H\x1bH\r\na";
        feed(&mut screen, bytes);
        let (modes, was) = (screen.modes(), screen.cursor());
        drop(cut_at_mark(&mut screen, "", cut, ""));
        assert_eq!(screen.modes(), modes);
        assert_eq!(screen.cursor().shown(), was.shown());
        assert_eq!(screen.cursor().asked(), Some(CursorShape::Underline));
        feed(&mut screen, "\r\t");
        assert_eq!(at(&screen), (5, 0), "{cut:?}: the one stop left");
    }
}

// A program that died there leaves the shell's prompt on it.
#[test]
fn nothing_is_taken_on_the_alternate_screen_nor_of_the_main_one_behind_it() {
    let main = "1\r\n2\r\n3\r\n4\r\n5";
    let mut untouched = screen(10, 3);
    feed(&mut untouched, main);
    for cut in Cut::BOTH {
        let mut screen = screen(10, 3);
        feed(&mut screen, main);
        let bytes = "\x1b[?1049h\x1b[Hvim\r\n$ ";
        assert_eq!(cut_at_mark(&mut screen, bytes, cut, ""), None);
        assert_eq!(screen.in_front(), Screen::Alternate);
        assert_eq!(text(&screen), ["vim", "$", ""]);
        assert_eq!(at(&screen), (2, 1));
        feed(&mut screen, "\x1b[?1049l");
        assert_eq!(screen.rows(), untouched.rows());
        assert_eq!(screen.above(9), untouched.above(9));
        assert_eq!(screen.cursor(), untouched.cursor());
        let taken = cut_at_mark(&mut screen, "", Cut::All, "");
        assert_eq!(given(taken), ended(&["1", "2", "3", "4", "5"]));
    }
}

// The feed holds nothing back in a batch: at the mark's byte the
// screen has all that came before it, and what comes after goes on
// the screen the lift left.
#[test]
fn a_mark_in_a_batch_takes_what_was_fed_before_it() {
    let mut screen = screen(10, 3);
    let mut feed = screen.feed(b"a\r\n\x1b[?2026hb\r\n\x1b]133;D\x07c\x1b[?2026l\x1b[6n");
    let mut told = Vec::new();
    let mut taken = Vec::new();
    while let Some(one) = feed.step() {
        if matches!(one, Happened::Osc { .. }) {
            taken.extend(feed.lift_all().unwrap());
        }
        told.push(one);
    }
    drop(feed);
    assert_eq!(all_said(&taken), ended(&["a", "b"]));
    assert_eq!(text(&screen), ["c", "", ""]);
    assert_eq!(told[0], Happened::Batch(Batch::Began));
    assert_eq!(
        told[2..],
        [Happened::Batch(Batch::Ended), replied(b"\x1b[1;2R")]
    );
}

#[test]
fn a_new_size_straight_after_wraps_what_is_left_and_brings_nothing_back() {
    let after = |cut, columns, rows| {
        let mut screen = screen(6, 3);
        let taken = cut_at_mark(&mut screen, "1\r\n2\r\n3\r\nabcdefgh", cut, "");
        drop(taken.unwrap());
        resize(&mut screen, columns, rows);
        (text(&screen).join("|"), at(&screen))
    };
    let above = Cut::AboveCursor;
    assert_eq!(after(above, 6, 5), ("gh||||".to_owned(), (2, 0)));
    assert_eq!(after(above, 12, 3), ("gh||".to_owned(), (2, 0)));
    assert_eq!(after(above, 4, 3), ("gh||".to_owned(), (2, 0)));
    assert_eq!(after(above, 6, 1), ("gh".to_owned(), (2, 0)));
    for (columns, rows) in [(6, 9), (12, 3), (3, 3), (6, 1), (12, 9), (3, 1)] {
        let (text, cursor) = after(Cut::All, columns, rows);
        assert_eq!(text.replace('|', ""), "");
        assert_eq!(cursor, (0, 0));
    }
}

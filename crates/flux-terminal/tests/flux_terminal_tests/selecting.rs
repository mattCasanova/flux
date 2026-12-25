use flux_blocks::By;
use flux_math::{PaneHeights, RowPart, RowsDown, RowsUp};
use flux_paneframe::{PaneFrame, Selecting, Spot};
use flux_terminal::Terminal;

use crate::generated::SEEDS;
use crate::helpers::{Dice, WIDE, setup, size, terminal};

const CLEAR: &[u8] = b"\x1b[H\x1b[2J";

fn feed(terminal: &mut Terminal, bytes: &str) {
    assert_eq!(terminal.feed(bytes.as_bytes()), b"");
}

fn frame(terminal: &mut Terminal) -> PaneFrame {
    feed(terminal, "\x1b[m");
    terminal.latest().frame.expect("a frame after a feed")
}

const fn spot(row: usize, column: u16) -> Spot {
    Spot {
        down: RowsDown::of_rows(row),
        column,
    }
}

// From a cell of what it shows now to another, each as its row and column.
fn drags(terminal: &mut Terminal, from: (usize, u16), to: (usize, u16), by: By) {
    let at = spot(from.0, from.1);
    terminal.select(Selecting::Begins { at, by });
    terminal.select(Selecting::GoesTo(spot(to.0, to.1)));
}

fn text(terminal: &Terminal) -> Option<String> {
    terminal.selected_text()
}

// The rows of a frame that are marked, with the text that is.
fn marked(terminal: &mut Terminal) -> Vec<(usize, String)> {
    let shown = frame(terminal);
    let rows = shown.rows().iter().enumerate();
    rows.filter_map(|(row, cells)| {
        let columns = shown.selected_on(row)?;
        let cells = cells.cells().iter().enumerate();
        let its =
            cells.filter(|(column, _)| columns.contains(&u16::try_from(*column).expect("few")));
        Some((row, its.map(|(_, cell)| cell.character()).collect()))
    })
    .collect()
}

#[test]
fn characters_are_taken_from_one_place_to_another_whichever_was_first() {
    let mut pane = terminal(size(10, 4));
    feed(&mut pane, "one two  \r\nthree\r\n\r\nfour");
    for (from, to, taken) in [
        ((0, 4), (0, 6), "tw"),
        ((0, 6), (0, 4), "tw"),
        ((0, 4), (1, 2), "two\nth"),
        ((1, 2), (0, 4), "two\nth"),
        ((0, 9), (3, 9), "\nthree\n\nfour"),
        ((1, 0), (1, 9), "three"),
    ] {
        drags(&mut pane, from, to, By::Character);
        assert_eq!(text(&pane).as_deref(), Some(taken), "{from:?} to {to:?}");
    }
    drags(&mut pane, (1, 2), (1, 2), By::Character);
    assert_eq!((text(&pane), marked(&mut pane)), (None, vec![]));
}

#[test]
fn a_line_that_wrapped_is_one_line_and_a_wide_character_is_taken_whole() {
    let mut pane = terminal(size(5, 4));
    feed(&mut pane, "abcdefgh\r\nnext");
    drags(&mut pane, (0, 3), (2, 2), By::Character);
    assert_eq!(text(&pane).as_deref(), Some("defgh\nne"));
    let its = |row, text: &str| (row, text.to_owned());
    assert_eq!(
        marked(&mut pane),
        [its(0, "de"), its(1, "fgh"), its(2, "ne")]
    );
    let mut wide = terminal(size(9, 2));
    feed(&mut wide, &format!("a{WIDE}{WIDE}b"));
    for (from, to) in [((0, 2), (0, 4)), ((0, 4), (0, 2))] {
        drags(&mut wide, from, to, By::Character);
        assert_eq!(text(&wide), Some(format!("{WIDE}{WIDE}")));
    }
}

#[test]
fn by_words_and_by_lines_each_end_takes_all_of_its_own() {
    let mut pane = terminal(size(8, 6));
    feed(&mut pane, "cp \"a-b/c.rs\" (two)\r\nend");
    for (from, to, by, taken) in [
        ((0, 5), (0, 5), By::Word, "a-b/c.rs"),
        ((1, 2), (1, 2), By::Word, "a-b/c.rs"),
        ((0, 3), (0, 3), By::Word, "\""),
        ((0, 2), (0, 2), By::Word, " "),
        ((1, 0), (1, 7), By::Word, "a-b/c.rs\" (two"),
        ((1, 7), (0, 0), By::Word, "cp \"a-b/c.rs\" (two"),
        ((1, 0), (1, 0), By::Line, "cp \"a-b/c.rs\" (two)\n"),
        ((3, 1), (1, 0), By::Line, "cp \"a-b/c.rs\" (two)\nend\n"),
    ] {
        drags(&mut pane, from, to, by);
        assert_eq!(text(&pane).as_deref(), Some(taken), "{from:?} to {to:?}");
    }
}

#[test]
fn it_stays_on_its_text_as_more_is_written_the_view_moves_and_the_width_changes() {
    let mut pane = terminal(size(12, 3));
    feed(&mut pane, "0 zero\r\n1 one two\r\n2 two");
    drags(&mut pane, (1, 2), (1, 9), By::Character);
    let its = |row, text: &str| vec![(row, text.to_owned())];
    assert_eq!(marked(&mut pane), its(1, "one two"));
    feed(&mut pane, "\r\n3\r\n4\r\n5\r\n6");
    assert_eq!(text(&pane).as_deref(), Some("one two"));
    assert_eq!(marked(&mut pane), []);
    pane.scroll(RowsUp::new(100.0));
    assert_eq!(marked(&mut pane), its(1, "one two"));
    pane.resize(size(5, 3));
    pane.scroll(RowsUp::new(100.0));
    assert_eq!(text(&pane).as_deref(), Some("one two"));
    pane.scroll(RowsUp::new(-1.0));
    let shown: Vec<String> = marked(&mut pane)
        .into_iter()
        .map(|(_, text)| text)
        .collect();
    assert_eq!(shown.concat(), "one two");
    feed(&mut pane, "\x1b[H\x1b[2J");
    assert_eq!(text(&pane).as_deref(), Some("one two"), "a clear keeps it");
}

#[test]
fn it_goes_where_its_text_goes() {
    let begun = |lines: usize| {
        let mut pane = Terminal::new(size(10, 3), setup().with_scrollback_lines(lines));
        feed(&mut pane, "one\r\ntwo\r\nthree");
        drags(&mut pane, (1, 0), (1, 3), By::Character);
        assert_eq!(text(&pane).as_deref(), Some("two"));
        pane
    };
    for (written, stays) in [
        ("\x1b[2;1Htwx", false),
        ("\x1b[2;1H\x1b[K", false),
        ("\x1b[2;1Htwo", true),
        ("\x1b[1;1Hx", true),
        ("\x1b[2;4H and more", true),
        ("\x1b[3J", true),
        ("\x1bc", false),
        ("\r\n4\r\n5\r\n6\r\n7\r\n\x1b[3J", false),
    ] {
        let mut pane = begun(100);
        feed(&mut pane, written);
        let left = stays.then(|| "two".to_owned());
        assert_eq!(text(&pane), left, "{written:?}");
    }
    let mut few = begun(2);
    feed(&mut few, "\r\n4\r\n5\r\n6\r\n7");
    assert_eq!(text(&few), None, "its line went past the budget");
}

#[test]
fn on_the_alternate_screen_it_is_that_screens_and_goes_with_it() {
    let mut pane = terminal(size(10, 3));
    feed(&mut pane, "main\r\nrows");
    drags(&mut pane, (0, 0), (0, 4), By::Character);
    feed(&mut pane, "\x1b[?1049h\x1b[Hvim\r\n~");
    assert_eq!((text(&pane), marked(&mut pane)), (None, vec![]));
    feed(&mut pane, "\x1b[?1049l");
    assert_eq!(text(&pane).as_deref(), Some("main"), "it was behind it");
    feed(&mut pane, "\x1b[?1049h\x1b[Hvim\r\n~");
    drags(&mut pane, (0, 1), (1, 1), By::Character);
    assert_eq!(text(&pane).as_deref(), Some("im\n~"));
    feed(&mut pane, "\x1b[3;1Hstatus");
    assert_eq!(text(&pane).as_deref(), Some("im\n~"));
    feed(&mut pane, "\x1b[?1049l");
    assert_eq!(text(&pane), None);
}

#[test]
fn a_change_of_it_is_a_frame_once_and_none_is_one_that_changes_nothing() {
    let mut pane = terminal(size(10, 3));
    feed(&mut pane, "one two");
    let _first = frame(&mut pane);
    let mut takes = |what| {
        pane.select(what);
        pane.latest().frame.is_some()
    };
    let by = By::Character;
    assert!(!takes(Selecting::GoesTo(spot(0, 3))), "nothing was begun");
    assert!(!takes(Selecting::Begins { at: spot(0, 0), by }));
    assert!(takes(Selecting::GoesTo(spot(0, 3))));
    assert!(!takes(Selecting::GoesTo(spot(0, 3))));
    assert!(takes(Selecting::Ends));
    assert!(!takes(Selecting::Ends));
}

// Of any lines at any width, scrolled anywhere: what is marked in view is what
// is copied, and at another width it is the same text.
#[test]
fn what_is_marked_is_what_is_copied_at_any_width() {
    for seed in 0..SEEDS {
        let mut dice = Dice::new(seed);
        let columns = u16::try_from(3 + dice.roll(12)).expect("few");
        let mut pane = Terminal::in_pane(
            size(columns, 40),
            PaneHeights {
                over: RowPart::new(0.5),
                ..PaneHeights::NONE
            },
            setup(),
        );
        for line in 0..12_u8 {
            let long = "word ".repeat(dice.roll(6));
            feed(&mut pane, &format!("{line}{long}{WIDE}\r\n"));
        }
        let rows = frame(&mut pane).rows().len().min(24);
        let mut any = || {
            (
                dice.roll(rows),
                u16::try_from(dice.roll(columns.into())).expect("few"),
            )
        };
        let (from, to) = (any(), any());
        drags(&mut pane, from, to, By::Character);
        let taken = text(&pane).unwrap_or_default();
        let shown: String = marked(&mut pane)
            .into_iter()
            .map(|(_, text)| text)
            .collect();
        let bare = |text: &str| text.replace([' ', '\n'], "");
        assert_eq!(bare(&shown), bare(&taken), "seed {seed}");
        pane.resize(size(20, 40));
        assert_eq!(text(&pane).unwrap_or_default(), taken, "seed {seed}");
        assert_eq!(pane.feed(CLEAR), b"");
        assert_eq!(text(&pane).unwrap_or_default(), taken, "seed {seed}");
    }
}

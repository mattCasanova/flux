use flux_cells::Row;
use flux_math::GridSize;
use flux_screenbuffer::{Happened, ScreenBuffer, Waiting};

use crate::helpers::{as_rows, happened, text};
use crate::lifting::{Dice, all_said, feed, lifted_when_told};

// A screen that rows are left above from one feed to the next
// (`ScreenBuffer::with_rows_waiting`): what it says of them, how many
// it keeps, and how the oldest are let go unread.

const SIZE: GridSize = GridSize {
    columns: 10,
    rows: 4,
};
// Six hundred columns are four and a half times the 133 that the
// most rows may be left above, so less than a quarter as many may.
const WIDE: GridSize = GridSize {
    columns: 600,
    rows: 4,
};

// How many rows may be left above a screen of 133 columns or fewer,
// and above one of six hundred: the same count of cells.
const LEFT: usize = 18_000;
const LEFT_WIDE: usize = LEFT * 133 / 600;
// A screen says that rows wait from a thousand past those, and keeps
// two thousand past them.
const SAID_PAST: usize = 1_000;
const KEPT_PAST: usize = 2_000;

fn left_above(size: GridSize) -> ScreenBuffer {
    ScreenBuffer::with_rows_waiting(size)
}

fn waiting(screen: &mut ScreenBuffer) -> Waiting {
    screen
        .feed(&[])
        .waiting()
        .expect("the main screen is in front")
}

fn let_go(screen: &mut ScreenBuffer, lines: usize) -> usize {
    screen.feed(&[]).let_go(lines)
}

// So many rows above a screen of four rows, each the end of a line.
fn rows_above(screen: &mut ScreenBuffer, count: usize) {
    feed(screen, &"\n".repeat(3));
    for part in vec![b'\n'; count].chunks(900) {
        drop(happened(screen, part));
    }
    assert_eq!(screen.above(usize::MAX).len(), count);
}

fn ends(rows: &[Row]) -> usize {
    rows.iter().filter(|row| !row.wraps()).count()
}

// Each line it writes begins with its number.
fn written(dice: &mut Dice, number: &mut usize, size: GridSize) -> String {
    let columns = usize::from(size.columns);
    let mut all = String::new();
    for _ in 0..dice.roll(40) {
        *number += 1;
        all.push_str(&number.to_string());
        match dice.roll(6) {
            0 => all.push_str(&"w".repeat(dice.roll(4 * columns))),
            // No end: what is written next goes on from it.
            1 => continue,
            _ => {}
        }
        all.push_str("\r\n");
    }
    all
}

#[test]
fn the_lines_that_wait_are_counted_as_the_rows_above_the_screen_end_them() {
    for seed in 0..60 {
        let mut dice = Dice::new(seed);
        let mut screen = left_above(SIZE);
        let mut number = 0;
        let mut size = SIZE;
        for step in 0..120_usize {
            match dice.roll(12) {
                0 => drop(as_rows(screen.lift())),
                1 => drop(let_go(&mut screen, dice.roll(9))),
                2 => {
                    size.columns = u16::try_from(2 + dice.roll(30)).expect("a small width");
                    drop(screen.resize(size));
                }
                3 => feed(&mut screen, "\x1b[3J"),
                4 => feed(&mut screen, "\x1b[?1049h\x1b[2S\x1b[?1049l"),
                _ => feed(&mut screen, &written(&mut dice, &mut number, size)),
            }
            let above = screen.above(usize::MAX);
            assert_eq!(
                waiting(&mut screen).lines(),
                ends(&above),
                "seed {seed}, step {step}"
            );
        }
    }
}

// The oldest lines go and no other: whole, in order, and the rows
// left are as they were.
#[test]
fn the_oldest_lines_are_let_go_whole_and_the_rest_are_as_they_were() {
    for seed in 0..60 {
        let mut dice = Dice::new(seed);
        let mut screen = left_above(SIZE);
        let mut number = 0;
        for step in 0..60_usize {
            feed(&mut screen, &written(&mut dice, &mut number, SIZE));
            let before = screen.above(usize::MAX);
            let on_screen = text(&screen);
            let asked = dice.roll(12);
            let went = let_go(&mut screen, asked);
            assert_eq!(went, asked.min(ends(&before)), "seed {seed}, step {step}");
            let rows_gone = before
                .iter()
                .enumerate()
                .filter(|(_, row)| !row.wraps())
                .nth(went.wrapping_sub(1))
                .map_or(0, |(row, _)| row + 1);
            let left = screen.above(usize::MAX);
            assert_eq!(all_said(&left), all_said(&before[rows_gone..]));
            assert_eq!(text(&screen), on_screen);
            assert_eq!(waiting(&mut screen).lines(), ends(&left));
        }
        assert_eq!(screen.lost(), 0, "what is let go is not lost");
    }
}

#[test]
fn letting_go_of_more_lines_than_wait_leaves_the_line_still_being_written() {
    let mut screen = left_above(SIZE);
    feed(&mut screen, "1\r\n2\r\n3\r\n");
    feed(&mut screen, &"w".repeat(45));
    assert_eq!(waiting(&mut screen).lines(), 3);
    assert_eq!(let_go(&mut screen, 9), 3);
    let left = screen.above(usize::MAX);
    assert_eq!(left.len(), 1);
    assert!(left[0].wraps());
    assert_eq!(let_go(&mut screen, 9), 0);
    assert_eq!(screen.above(usize::MAX), left);
}

#[test]
fn as_many_rows_may_stay_as_a_screen_of_its_width_may_have_left_above_it() {
    for (size, most) in [(SIZE, LEFT), (WIDE, LEFT_WIDE)] {
        let mut screen = left_above(size);
        rows_above(&mut screen, most);
        assert!(waiting(&mut screen).may_stay(), "{size:?}");
        feed(&mut screen, "\n");
        assert!(!waiting(&mut screen).may_stay(), "{size:?}");
        assert_eq!(let_go(&mut screen, 1), 1);
        assert!(waiting(&mut screen).may_stay(), "{size:?}");
    }
}

// Lines are worth leaving unmade where as many of them as are kept
// could all wait, long as they are: then those before them are never
// made.
#[test]
fn lines_are_worth_leaving_where_all_that_are_kept_could_wait() {
    let mut short = left_above(SIZE);
    rows_above(&mut short, 500);
    assert!(waiting(&mut short).are_worth_leaving(LEFT));
    assert!(!waiting(&mut short).are_worth_leaving(LEFT + 1));

    // Each of two rows.
    let mut long = left_above(SIZE);
    feed(&mut long, &"twelve wide.\r\n".repeat(400));
    feed(&mut long, "1\r\n2\r\n3\r\n");
    assert_eq!(waiting(&mut long).lines(), 400);
    assert!(waiting(&mut long).are_worth_leaving(LEFT / 2));
    assert!(!waiting(&mut long).are_worth_leaving(LEFT / 2 + 1));

    let mut wide = left_above(WIDE);
    rows_above(&mut wide, 500);
    assert!(waiting(&mut wide).are_worth_leaving(LEFT_WIDE));
    assert!(!waiting(&mut wide).are_worth_leaving(LEFT_WIDE + 1));
}

// A line of a thousand rows above the screen and no end is lifted a
// thousand rows at a time (`lift`): it is not left.
#[test]
fn a_line_still_being_written_is_left_while_under_a_thousand_of_its_rows_wait() {
    let mut screen = left_above(SIZE);
    feed(&mut screen, "1\r\n");
    // One character past the row's end, or the row is not yet left.
    feed(&mut screen, &"w".repeat(10 * (999 + 3) + 1));
    assert_eq!(screen.above(usize::MAX).len(), 1 + 999);
    assert!(waiting(&mut screen).are_worth_leaving(1));
    feed(&mut screen, &"w".repeat(10));
    assert!(!waiting(&mut screen).are_worth_leaving(1));
    assert_eq!(as_rows(screen.lift()).len(), 1 + 1_000);
}

#[test]
fn a_screen_made_plain_has_no_rows_left_above_it() {
    let mut screen = ScreenBuffer::new(SIZE);
    assert!(waiting(&mut screen).may_stay(), "none wait");
    rows_above(&mut screen, 1);
    let one = waiting(&mut screen);
    assert_eq!(one.lines(), 1);
    assert!(!one.may_stay());
    assert!(!one.are_worth_leaving(1));
}

#[test]
fn behind_the_alternate_screen_nothing_waits_and_nothing_is_let_go() {
    let mut screen = left_above(SIZE);
    rows_above(&mut screen, 7);
    let above = screen.above(usize::MAX);
    feed(&mut screen, "\x1b[?1049h");
    assert_eq!(screen.feed(&[]).waiting(), None);
    assert_eq!(let_go(&mut screen, 3), 0);
    feed(&mut screen, "\x1b[?1049l");
    assert_eq!(screen.above(usize::MAX), above);
    assert_eq!(waiting(&mut screen).lines(), 7);
}

// A prompt's own rows are not let go while its shell may draw them
// again: those a lift would leave (`lift_above_prompt`).
#[test]
fn the_rows_of_a_prompt_that_have_left_the_screen_are_not_let_go() {
    let mut screen = left_above(SIZE);
    feed(&mut screen, "1\r\n2\r\n3\r\n");
    screen.feed(&[]).prompt_starts();
    feed(&mut screen, "> a\r\nb\r\nc\r\nd\r\ne");
    let above = screen.above(usize::MAX);
    assert_eq!(above.len(), 4, "three lines and the prompt's first row");
    assert_eq!(let_go(&mut screen, 9), 3);
    assert_eq!(all_said(&screen.above(usize::MAX)), all_said(&above[3..]));
}

// And the prompt is where it was on the screen, with fewer lines
// above it.
#[test]
fn a_prompt_keeps_its_place_as_the_oldest_lines_above_it_go() {
    let mut screen = left_above(SIZE);
    feed(&mut screen, "1\r\n2\r\n3\r\n4\r\n5\r\n");
    screen.feed(&[]).prompt_starts();
    feed(&mut screen, "> ");
    assert_eq!(screen.above(usize::MAX).len(), 2);
    let (row, lines_above) = (screen.prompt_row(), screen.lines_above_prompt());
    assert_eq!((row, lines_above), (Some(3), Some(5)));
    assert_eq!(let_go(&mut screen, 9), 2);
    assert_eq!(screen.prompt_row(), row);
    assert_eq!(screen.lines_above_prompt(), Some(3));
}

// A shell at its prompt may clear the screen and draw the prompt at
// its top. The row over a prompt ends its line, whatever it said
// (`ScreenBuffer::lines_above_prompt` counts by that), and there that
// row is one that waits: what was counted is no count of it.
#[test]
fn the_row_over_a_prompt_drawn_again_at_the_top_is_counted_again() {
    let mut screen = left_above(SIZE);
    feed(&mut screen, "1\r\n2\r\n");
    feed(&mut screen, &"w".repeat(41));
    screen.feed(&[]).prompt_starts();
    feed(&mut screen, "> ");
    let above = screen.above(usize::MAX);
    assert_eq!((above.len(), ends(&above)), (3, 2), "and a row with no end");
    assert_eq!(waiting(&mut screen).lines(), 2);
    feed(&mut screen, "\x1b[H\x1b[J");
    let after = screen.above(usize::MAX);
    assert_eq!((after.len(), ends(&after)), (3, 3), "the same rows");
    assert_eq!(waiting(&mut screen).lines(), 3);
}

// A reset behind the alternate screen takes the main one's rows with
// nobody told of each: those there after are others.
#[test]
fn rows_written_after_a_reset_behind_the_alternate_screen_are_counted_anew() {
    let mut screen = left_above(SIZE);
    rows_above(&mut screen, 7);
    assert_eq!(waiting(&mut screen).lines(), 7);
    feed(&mut screen, "\x1b[?1049h");
    feed(&mut screen, "\x1bc");
    // One line, of as many rows above the screen.
    feed(&mut screen, &"w".repeat(10 * (7 + 3) + 1));
    let above = screen.above(usize::MAX);
    assert_eq!((above.len(), ends(&above)), (7, 0));
    assert_eq!(waiting(&mut screen).lines(), 0);
}

// A flood is told of only where more wait than may be left and a
// thousand more: whoever is told then lets some go, or lifts.
#[test]
fn rows_are_said_to_wait_a_thousand_past_what_may_be_left() {
    for (size, most) in [(SIZE, LEFT), (WIDE, LEFT_WIDE)] {
        let mut screen = left_above(size);
        rows_above(&mut screen, most + SAID_PAST - 1);
        let more = [b'\n'; 5_000];
        let mut feed = screen.feed(&more);
        assert_eq!(feed.step(), Some(Happened::RowsWait), "{size:?}");
        let said_at = feed.screen().above(usize::MAX).len();
        assert!(
            (most + SAID_PAST..=most + KEPT_PAST).contains(&said_at),
            "{size:?}: {said_at}"
        );
        // Let go down to what may be left, it is told again only
        // when there is no room again for what comes.
        assert_eq!(feed.let_go(said_at - most), said_at - most);
        assert_eq!(feed.step(), Some(Happened::RowsWait), "{size:?}");
        assert_eq!(as_rows(feed.lift()).len(), most + KEPT_PAST, "{size:?}");
        assert_eq!(feed.step(), None);
        drop(feed);
        assert_eq!(screen.lost(), 0);
    }
}

#[test]
fn whoever_is_told_and_takes_none_loses_the_rows_past_two_thousand_more() {
    let mut screen = left_above(SIZE);
    rows_above(&mut screen, LEFT);
    let more = [b'\n'; 5_000];
    assert_eq!(
        happened(&mut screen, &more),
        [Happened::RowsWait],
        "said once"
    );
    assert_eq!(screen.above(usize::MAX).len(), LEFT + KEPT_PAST);
    assert_eq!(screen.lost(), 5_000 - KEPT_PAST);
}

// Whoever lifts each time it is told has every row, as from any
// screen: the rows are given later and are the same rows.
#[test]
fn a_flood_lifted_when_told_is_given_whole() {
    let lines = (0..45_000_usize).fold(String::new(), |all, line| format!("{all}{line}\r\n"));
    let mut plain = ScreenBuffer::new(SIZE);
    let (held_to, _) = lifted_when_told(&mut plain, &[lines.as_bytes()]);
    for parts in [
        vec![lines.as_bytes()],
        lines.as_bytes().chunks(64 * 1024).collect(),
    ] {
        let mut screen = left_above(SIZE);
        let (mut rows, waits) = lifted_when_told(&mut screen, &parts);
        assert!(waits > 0);
        rows.extend(as_rows(screen.lift()));
        assert_eq!(all_said(&rows), all_said(&held_to));
        assert_eq!(screen.lost(), 0);
    }
}

// A wider screen may have fewer rows left above it, and a new size
// gives those past what it keeps, as it gives any that it moves past
// the bound.
#[test]
fn a_wider_screen_gives_the_rows_past_what_it_keeps() {
    let mut screen = left_above(SIZE);
    for line in 0..LEFT {
        feed(&mut screen, &format!("{line}\r\n"));
    }
    let above = screen.above(usize::MAX);
    assert_eq!(above.len(), LEFT - 3);
    let given = screen.resize(WIDE);
    let kept = LEFT_WIDE + KEPT_PAST;
    assert_eq!(all_text(&given), all_text(&above[..above.len() - kept]));
    assert_eq!(
        all_text(&screen.above(usize::MAX)),
        all_text(&above[above.len() - kept..])
    );
    assert_eq!(screen.lost(), 0);
    // And a narrower one keeps as many as it did.
    drop(screen.resize(SIZE));
    rows_past(&mut screen, LEFT + KEPT_PAST);
}

fn all_text(rows: &[Row]) -> Vec<String> {
    all_said(rows)
        .into_iter()
        .map(|(text, _)| text.trim_end().to_owned())
        .collect()
}

// Line feeds until so many rows are above the screen, with nobody
// lifting: none is lost before.
fn rows_past(screen: &mut ScreenBuffer, kept: usize) {
    let more = kept - screen.above(usize::MAX).len();
    for part in vec![b'\n'; more].chunks(900) {
        drop(happened(screen, part));
    }
    assert_eq!(screen.above(usize::MAX).len(), kept);
    assert_eq!(screen.lost(), 0);
    feed(screen, "\n\n");
    assert_eq!(screen.above(usize::MAX).len(), kept);
}

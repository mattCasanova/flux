// The header that stays at a view's top while the view is in its block.

use flux_blocks::{Column, CommandLine, End, HiddenBytes, Scrollback, Stuck};
use flux_cells::Row;
use flux_math::{RowsTall, RowsUp};

const ENDED: End = End::Known {
    exit_code: 0,
    ran_for: None,
};
const STRIP: f32 = 2.0;

fn rows(texts: &[&str]) -> Vec<Row> {
    texts.iter().map(|text| Row::from(*text)).collect()
}

fn hidden(text: &str) -> HiddenBytes {
    text.as_bytes().to_vec().into()
}

fn line(text: &str) -> CommandLine {
    CommandLine::Said(hidden(text))
}

// With strips two rows tall, and how far down each thing has its top:
// a row of no prompt (0); `$a`, which printed two lines (its strip at 1,
// its line at 3); `$b`, left with Ctrl+C (6, 8); one that wrote nothing,
// nor did what ran at it (9); and one on the screen still (11, 13).
fn kept(budget: usize) -> Scrollback {
    let mut kept = Scrollback::new(budget);
    kept.keep(&rows(&["hi"]));
    kept.start_prompt(0, Some(hidden("/a")));
    kept.start(&rows(&["$a"]), line("a"), None);
    kept.end(&rows(&["1", "2"]), ENDED);
    kept.start_prompt(0, None);
    kept.keep(&rows(&["$b"]));
    kept.start_prompt(0, None);
    kept.start(&[], line("nothing"), None);
    kept.end(&[], ENDED);
    kept.start_prompt(0, Some(hidden("/c")));
    kept
}

const ON_SCREEN: [&str; 2] = ["$c", "x"];

fn stuck_at(column: &Column<'_>, down: f32) -> Option<Stuck> {
    let first = column.top_of_last(RowsTall::of_rows(100));
    let top = column.moved(first, RowsUp::new(-down)).unwrap_or(first);
    column.in_view(top, RowsTall::of_rows(3)).stuck().cloned()
}

// The command it heads, the row typed at its prompt, and how much of it
// is off the top.
type Said = (String, Option<String>, f32);

fn said(stuck: Option<Stuck>) -> Option<Said> {
    let Stuck { heads, typed, lift } = stuck?;
    let CommandLine::Said(ran) = heads.command?.line().clone() else {
        return None;
    };
    let text = |row: Row| row.cells().iter().map(|cell| cell.character()).collect();
    Some((
        String::from_utf8_lossy(ran.as_bytes()).into_owned(),
        typed.map(text),
        lift.get(),
    ))
}

#[expect(
    clippy::unnecessary_wraps,
    reason = "it reads beside what is said, which may be nothing"
)]
fn of(command: &str, typed: Option<&str>, lift: f32) -> Option<Said> {
    Some((command.to_owned(), typed.map(str::to_owned), lift))
}

#[test]
fn a_header_sticks_once_its_strip_is_off_the_top_and_while_the_top_is_in_its_block() {
    let kept = kept(100);
    let under = rows(&ON_SCREEN);
    let column = kept.column(&under, 80).with_strips(RowsTall::new(STRIP));
    for down in [0.0, 0.5, 1.0] {
        assert_eq!(stuck_at(&column, down), None, "{down} down");
    }
    for down in [1.25, 2.5, 3.0] {
        assert_eq!(
            said(stuck_at(&column, down)),
            of("a", Some("$a"), 0.0),
            "{down} down"
        );
    }
}

// Its strip and its line are three rows, and the next strip is at 6.
#[test]
fn the_next_strip_coming_up_pushes_it_off_the_top() {
    let kept = kept(100);
    let under = rows(&ON_SCREEN);
    let column = kept.column(&under, 80).with_strips(RowsTall::new(STRIP));
    for (down, lift) in [(3.5, 0.5), (4.0, 1.0), (5.5, 2.5)] {
        assert_eq!(
            said(stuck_at(&column, down)),
            of("a", Some("$a"), lift),
            "{down} down"
        );
    }
    assert_eq!(stuck_at(&column, 6.0), None);
}

#[test]
fn a_prompt_nothing_was_run_at_does_not_stick() {
    let kept = kept(100);
    let under = rows(&ON_SCREEN);
    let column = kept.column(&under, 80).with_strips(RowsTall::new(STRIP));
    for down in [6.5, 8.0, 8.5, 11.5, 12.0] {
        assert_eq!(stuck_at(&column, down), None, "{down} down");
    }
}

// The line under its strip is the next prompt's.
#[test]
fn a_command_that_wrote_nothing_sticks_with_no_line_until_the_next_strip_pushes_it_off() {
    let kept = kept(100);
    let under = rows(&ON_SCREEN);
    let column = kept.column(&under, 80).with_strips(RowsTall::new(STRIP));
    assert_eq!(said(stuck_at(&column, 9.5)), of("nothing", None, 0.5));
    assert_eq!(said(stuck_at(&column, 10.5)), of("nothing", None, 1.5));
    assert_eq!(stuck_at(&column, 11.0), None);
}

#[test]
fn nothing_sticks_where_strips_have_no_height_or_the_prompt_is_headed_elsewhere() {
    let kept = kept(100);
    let under = rows(&ON_SCREEN);
    let plain = kept.column(&under, 80);
    assert_eq!(stuck_at(&plain, 2.0), None);
    let column = kept.column(&under, 80).with_strips(RowsTall::new(STRIP));
    let heads_a = stuck_at(&column, 2.5).expect("a's").heads.prompt.block;
    let elsewhere = kept
        .column(&under, 80)
        .with_strips(RowsTall::new(STRIP))
        .but_for(Some(heads_a));
    // With no strip of its own, its line is at 1.
    for down in [0.5, 1.5, 2.5] {
        assert_eq!(stuck_at(&elsewhere, down), None, "{down} down");
    }
}

// Three lines are kept of five: `hi` and `$a` have gone, and its strip
// stands above what is left of its block, with the next at 4.
#[test]
fn a_header_whose_line_has_gone_sticks_without_it() {
    let kept = kept(3);
    let under = rows(&ON_SCREEN);
    let column = kept.column(&under, 80).with_strips(RowsTall::new(STRIP));
    assert_eq!(stuck_at(&column, 0.0), None);
    assert_eq!(said(stuck_at(&column, 1.0)), of("a", None, 0.0));
    assert_eq!(said(stuck_at(&column, 2.5)), of("a", None, 0.5));
}

#[test]
fn a_running_command_whose_strip_has_left_the_top_is_headed_at_rest() {
    let mut kept = Scrollback::new(100);
    kept.start_prompt(0, Some(hidden("/a")));
    kept.start(&rows(&["$ make"]), line("make"), None);
    kept.keep(&rows(&["1", "2", "3"]));
    let under = rows(&["4", "5", "6"]);
    let column = kept.column(&under, 80).with_strips(RowsTall::new(STRIP));
    let rest = column.rest(RowsTall::of_rows(3));
    let stuck = column.in_view(rest, RowsTall::of_rows(3)).stuck().cloned();
    assert_eq!(said(stuck), of("make", Some("$ make"), 0.0));
}

// A pane's own clear: the rows above its shell's prompt are taken, and the
// prompt is at the screen's top with what is typed at it.

use flux_cells::Row;
use flux_screenbuffer::ScreenBuffer;

use crate::helpers::{screen, text};

const PROMPT: &str = "a prompt of two rows\r\n> ";
const LOOK: &str = "\x1b[0m\x1b[27m\x1b[24m";

fn feed(screen: &mut ScreenBuffer, bytes: &str) {
    let mut feed = screen.feed(bytes.as_bytes());
    while feed.step().is_some() {}
}

fn prompt_starts(screen: &mut ScreenBuffer) {
    screen.feed(b"").prompt_starts();
}

// As zsh draws its prompt again, from a cursor a row under its first.
fn drawn_again(line: &str) -> String {
    format!("\r\r\x1b[A{LOOK}\x1b[J{PROMPT}{line}")
}

fn said(rows: &[Row]) -> Vec<String> {
    let characters = |row: &Row| {
        row.cells()
            .iter()
            .copied()
            .map(flux_cells::Cell::character)
            .collect()
    };
    rows.iter().map(characters).collect()
}

fn place(screen: &ScreenBuffer) -> (u16, u16) {
    (screen.cursor().column(), screen.cursor().row())
}

// Two lines of output and a prompt with `ls` typed at it.
fn at_a_prompt(rows: u16) -> ScreenBuffer {
    let mut screen = screen(30, rows);
    feed(&mut screen, "one\r\ntwo\r\n");
    prompt_starts(&mut screen);
    feed(&mut screen, &format!("{PROMPT}ls"));
    screen
}

#[test]
fn the_rows_above_the_prompt_are_taken_and_the_prompt_is_at_the_top() {
    let mut screen = at_a_prompt(6);
    let taken = screen.lift_above_prompt().expect("a prompt is there");
    assert_eq!(said(&taken), ["one", "two"]);
    let left = ["a prompt of two rows", "> ls", "", "", "", ""];
    assert_eq!(text(&screen), left);
    assert_eq!(
        place(&screen),
        (4, 1),
        "the cursor is where it was typed at"
    );
    assert_eq!(screen.prompt_row(), Some(0));
    assert_eq!(screen.lines_above_prompt(), Some(0));
    assert_eq!(screen.above(usize::MAX), [], "nothing waits");
    assert_eq!(screen.lost(), 0);
}

#[test]
fn the_rows_that_wait_above_the_screen_go_with_them_oldest_first() {
    let mut screen = screen(30, 4);
    feed(&mut screen, "one\r\ntwo\r\nthree\r\nfour\r\n");
    prompt_starts(&mut screen);
    feed(&mut screen, &format!("{PROMPT}ls"));
    assert!(!screen.above(usize::MAX).is_empty(), "rows wait");
    let taken = screen.lift_above_prompt().expect("a prompt is there");
    assert_eq!(said(&taken), ["one", "two", "three", "four"]);
    assert_eq!(text(&screen), ["a prompt of two rows", "> ls", "", ""]);
    assert_eq!(screen.above(usize::MAX), []);
}

#[test]
fn a_shell_that_draws_its_prompt_again_after_draws_it_where_it_is() {
    let mut screen = at_a_prompt(6);
    let _taken = screen.lift_above_prompt();
    feed(&mut screen, &drawn_again("ls -l"));
    let left = ["a prompt of two rows", "> ls -l", "", "", "", ""];
    assert_eq!(text(&screen), left);
    assert_eq!(place(&screen), (7, 1));
    assert_eq!(screen.prompt_row(), Some(0));
}

#[test]
fn a_prompt_already_at_the_top_gives_no_row_and_stays() {
    let mut screen = at_a_prompt(6);
    let _taken = screen.lift_above_prompt();
    assert_eq!(screen.lift_above_prompt(), Some(Vec::new()));
    assert_eq!(text(&screen)[..2], ["a prompt of two rows", "> ls"]);
    assert_eq!(place(&screen), (4, 1));
}

#[test]
fn nothing_is_taken_with_no_prompt_or_with_the_alternate_screen_in_front() {
    let mut plain = screen(30, 6);
    feed(&mut plain, "one\r\ntwo\r\n");
    assert_eq!(plain.lift_above_prompt(), None, "no prompt was told");
    assert_eq!(text(&plain)[..2], ["one", "two"]);

    let mut left = at_a_prompt(6);
    left.feed(b"").prompt_is_left();
    assert_eq!(left.lift_above_prompt(), None, "the prompt was left");

    let mut behind = at_a_prompt(6);
    feed(&mut behind, "\x1b[?1049hvim");
    assert_eq!(behind.lift_above_prompt(), None);
    feed(&mut behind, "\x1b[?1049l");
    assert_eq!(
        text(&behind)[..2],
        ["one", "two"],
        "the main one is as it was"
    );
}

#[test]
fn a_prompt_that_starts_above_the_screen_is_not_one_to_clear_to() {
    let mut screen = screen(30, 3);
    feed(&mut screen, "one\r\n");
    prompt_starts(&mut screen);
    feed(&mut screen, &format!("{PROMPT}ls\r\nmore\r\nand more"));
    assert_eq!(
        screen.prompt_row(),
        None,
        "its first row has left the screen"
    );
    assert_eq!(screen.lift_above_prompt(), None);
}

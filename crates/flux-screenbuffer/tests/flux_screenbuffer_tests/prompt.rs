// A prompt drawn again, by hand: what a real zsh cannot be made to do
// when it is wanted. `flux-shell`'s `tests/pty/widths.rs` has the real
// one, whose bytes these are.

use flux_math::GridSize;
use flux_screenbuffer::ScreenBuffer;

use crate::helpers::{as_rows, screen, text};

const PROMPT: &str = "a prompt of two rows\r\n> ";
const LOOK: &str = "\x1b[0m\x1b[27m\x1b[24m";

fn feed(screen: &mut ScreenBuffer, bytes: &str) {
    let mut feed = screen.feed(bytes.as_bytes());
    while feed.step().is_some() {}
}

fn prompt_starts(screen: &mut ScreenBuffer) {
    screen.feed(b"").prompt_starts();
}

fn resize(screen: &mut ScreenBuffer, columns: u16, rows: u16) {
    assert_eq!(screen.resize(GridSize { columns, rows }), []);
}

// As zsh draws the prompt whole, from a cursor so many rows under its
// first.
fn drawn(up: usize, line: &str) -> String {
    format!("\r\r{}{LOOK}\x1b[J{PROMPT}{line}", "\x1b[A".repeat(up))
}

// Two lines of output and a prompt with `ls` typed at it.
fn at_a_prompt(columns: u16, rows: u16) -> ScreenBuffer {
    let mut screen = screen(columns, rows);
    feed(&mut screen, "one\r\ntwo\r\n");
    prompt_starts(&mut screen);
    feed(&mut screen, &drawn(0, "ls"));
    screen
}

fn written(screen: &ScreenBuffer) -> Vec<String> {
    let mut rows = text(screen);
    let last = rows.iter().rposition(|row| !row.is_empty());
    rows.truncate(last.map_or(0, |last| last + 1));
    rows
}

fn place(screen: &ScreenBuffer) -> (u16, u16) {
    (screen.cursor().column(), screen.cursor().row())
}

const RIGHT: [&str; 4] = ["one", "two", "a prompt of two rows", "> ls"];

#[test]
fn a_shell_that_never_draws_again_has_its_prompt_wrapped_as_any_text() {
    let mut screen = at_a_prompt(30, 6);
    resize(&mut screen, 8, 6);
    let narrow = ["one", "two", "a prompt", " of two ", "rows", "> ls"];
    assert_eq!(
        (written(&screen), place(&screen)),
        (narrow.map(str::to_owned).to_vec(), (4, 5))
    );
    resize(&mut screen, 30, 6);
    assert_eq!(written(&screen), RIGHT);
    feed(&mut screen, " -l");
    assert_eq!(
        written(&screen)[3],
        "> ls -l",
        "and typing goes on at its end"
    );
}

// Three sizes, and then the three draws for them, each counting its
// rows at the size before its own.
#[test]
fn draws_that_come_late_and_for_other_widths_are_each_done_where_the_prompt_is() {
    let draws = [drawn(1, "ls"), drawn(3, "ls"), drawn(2, "ls")].concat();
    for at in 0..draws.len() {
        let mut screen = at_a_prompt(30, 12);
        for columns in [8, 12, 40] {
            resize(&mut screen, columns, 12);
        }
        let (first, rest) = draws.split_at(at);
        feed(&mut screen, first);
        feed(&mut screen, rest);
        assert_eq!(
            (written(&screen), place(&screen)),
            (RIGHT.map(str::to_owned).to_vec(), (4, 3)),
            "split at {at}"
        );
    }
}

// zsh's own, after a menu of three rows at a width of 12, on a screen
// that is wide by then.
#[test]
fn a_shell_goes_up_no_further_than_its_prompt() {
    let mut screen = at_a_prompt(30, 12);
    feed(
        &mut screen,
        "\r\r\n\x1b[Ja\r\nb\r\nc\x1b[5A\r\x1b[2Cls\x1b[K",
    );
    assert_eq!(written(&screen)[..2], RIGHT[..2]);
}

// Each erases below, at the first column and with a look set, and is
// back on the typed line's row after: a plain menu, a colored one, and
// what `fzf --height` leaves by, from the row under the prompt.
#[test]
fn what_is_drawn_and_erased_under_a_prompt_is_not_taken_for_the_prompt() {
    for (named, under) in [
        ("a menu", "\r\r\n\x1b[Jmenu\x1b[A"),
        ("a colored menu", "\r\r\n\x1b[31m\x1b[Jmenu\x1b[A"),
        ("a menu with its looks off", "\r\r\n\x1b[0m\x1b[Jmenu\x1b[A"),
        (
            "the looks in another order",
            "\r\r\n\x1b[24m\x1b[27m\x1b[0m\x1b[Jmenu\x1b[A",
        ),
        ("fzf", "\r\n\r\n1/9\r\n> \x1b[m\x1b[2A\r\x1b[J\x1b[A"),
    ] {
        let mut screen = at_a_prompt(30, 12);
        feed(&mut screen, under);
        resize(&mut screen, 40, 12);
        feed(&mut screen, &drawn(1, "ls"));
        assert_eq!(written(&screen), RIGHT, "{named}");
    }
}

// zsh told of them (a job's notice), and not told: then it goes up from
// under them, onto the last, as in any terminal, and no further at any
// size after.
#[test]
fn what_others_print_at_a_prompt_is_not_erased_by_the_draws_after() {
    let told = ["\r\r\n[1] done\r\n", LOOK, "\x1b[J", PROMPT, "ls"].concat();
    let cases = [
        (told.as_str(), vec!["> ls", "[1] done"]),
        ("log 1\r\nlog 2\r\n", vec!["> lslog 1"]),
    ];
    for (printed, whole) in cases {
        let mut screen = at_a_prompt(30, 14);
        feed(&mut screen, printed);
        let expected = [&RIGHT[..3], &whole, &RIGHT[2..]].concat();
        // The rows zsh is under its prompt's first at each: of 20
        // cells, and then the row typed at.
        for (columns, up) in [(8, 1), (12, 3), (40, 2)] {
            resize(&mut screen, columns, 14);
            feed(&mut screen, &drawn(up, "ls"));
        }
        assert_eq!(written(&screen), expected, "{printed:?}");
    }
}

// Home, and an erase of all below: what some write for a clear.
#[test]
fn a_clear_by_an_erase_from_home_has_the_prompt_at_the_top() {
    let mut screen = at_a_prompt(30, 6);
    feed(
        &mut screen,
        &["\x1b[H\x1b[J", LOOK, "\x1b[J", PROMPT, "ls"].concat(),
    );
    assert_eq!(written(&screen), RIGHT[2..]);
    for (columns, up) in [(8, 1), (40, 3)] {
        resize(&mut screen, columns, 6);
        feed(&mut screen, &drawn(up, "ls"));
    }
    assert_eq!(written(&screen), RIGHT[2..]);
    // From the top, and not the row the first prompt was on.
    feed(&mut screen, "\x1b[H\x1b[J");
    feed(&mut screen, &drawn(0, "ls"));
    assert_eq!(written(&screen), RIGHT[2..]);
}

// Its first rows are above the screen, and are erased with the rest.
#[test]
fn a_prompt_taller_than_the_screen_leaves_none_of_it_above() {
    let mut screen = at_a_prompt(30, 3);
    resize(&mut screen, 4, 3);
    feed(&mut screen, &drawn(1, "ls"));
    feed(&mut screen, &drawn(5, "ls"));
    resize(&mut screen, 30, 3);
    feed(&mut screen, &drawn(5, "ls"));
    assert_eq!(written(&screen), RIGHT[1..]);
    let kept: Vec<String> = screen
        .above(9)
        .iter()
        .map(|row| row.cells().iter().map(|cell| cell.character()).collect())
        .collect();
    assert_eq!(kept, RIGHT[..1]);
}

#[test]
fn a_clear_a_lift_and_an_erase_of_the_rows_above_move_the_prompt_with_its_rows() {
    let mut cleared = at_a_prompt(30, 6);
    feed(
        &mut cleared,
        &["\x1b[H\x1b[2J", LOOK, "\x1b[J", PROMPT, "ls"].concat(),
    );
    assert_eq!(as_rows(cleared.lift()).len(), 4);
    resize(&mut cleared, 40, 6);
    feed(&mut cleared, &drawn(1, "ls"));
    assert_eq!(written(&cleared), RIGHT[2..]);

    for erase in [true, false] {
        let mut screen = at_a_prompt(30, 3);
        if erase {
            feed(&mut screen, "\x1b[3J");
        } else {
            assert_eq!(as_rows(screen.lift()).len(), 1);
        }
        resize(&mut screen, 8, 5);
        feed(&mut screen, &drawn(1, "ls"));
        let narrow = ["two", "a prompt", " of two ", "rows", "> ls"];
        assert_eq!(written(&screen), narrow, "{erase}");
    }
}

// The main screen cannot be read there, so the first draw after is
// done where the shell has it, and the next where that one was.
#[test]
fn after_a_new_size_behind_the_alternate_screen_the_shell_is_followed_once() {
    let mut screen = at_a_prompt(30, 12);
    feed(&mut screen, "\x1b[?1049h");
    resize(&mut screen, 40, 12);
    feed(&mut screen, "\x1b[2J\x1b[?1049l");
    feed(&mut screen, &drawn(1, "ls"));
    feed(&mut screen, &drawn(4, "ls"));
    assert_eq!(written(&screen), RIGHT);
}

#[test]
fn with_no_prompt_a_program_erases_from_where_it_goes() {
    let mut left = at_a_prompt(30, 12);
    left.feed(b"").prompt_is_left();
    feed(&mut left, &drawn(3, "ls"));
    assert_eq!(written(&left), RIGHT[2..]);
}

// So its line can be told by a number no new size and no lift changes.
#[test]
fn a_prompt_is_so_many_lines_down_at_any_width_and_until_its_own_row_is_lifted() {
    let mut screen = at_a_prompt(30, 6);
    let above = |of: &ScreenBuffer| (of.lines_above_prompt(), of.lines_above_cursor());
    assert_eq!(above(&screen), (Some(2), Some(3)));
    resize(&mut screen, 8, 6);
    assert_eq!(above(&screen), (Some(2), Some(3)));
    feed(&mut screen, "\x1b[?1049h");
    assert_eq!(above(&screen), (None, None), "it is out of reach");
    feed(&mut screen, "\x1b[?1049l\x1b[H\x1b[J");
    assert_eq!(above(&screen), (Some(0), Some(0)), "erased from the top");
    feed(&mut screen, &"x\r\n".repeat(1_500));
    assert_eq!(screen.lines_above_prompt(), Some(0));
    assert_ne!(as_rows(screen.lift()), []);
    assert_eq!(screen.lines_above_prompt(), None);
    prompt_starts(&mut screen);
    assert_eq!(screen.lines_above_prompt(), screen.lines_above_cursor());
}

#[test]
fn a_prompt_is_on_a_row_of_the_screen_until_that_is_above_it() {
    let mut screen = at_a_prompt(30, 6);
    assert_eq!(screen.prompt_row(), Some(2));
    feed(&mut screen, "\x1b[?1049h");
    assert_eq!(screen.prompt_row(), None);
    feed(&mut screen, "\x1b[?1049l");
    feed(&mut screen, "\r\n\r\n\r\n");
    assert_eq!(screen.prompt_row(), Some(1), "a row has left the screen");
    feed(&mut screen, "\r\n\r\n");
    assert_eq!(screen.prompt_row(), None);
    let mut left = at_a_prompt(30, 6);
    left.feed(b"").prompt_is_left();
    assert_eq!(left.prompt_row(), None);
}

// Each row a menu wraps to pushes one off the screen's top, and the
// prompt's own is the first there. The library's cursor stays behind.
#[test]
fn a_prompt_of_no_text_on_the_first_row_is_drawn_once_over_a_menu_that_wraps() {
    const MENU: &str = "aa_1/  aa_2/  aa_3/";
    let draw = format!("ls aa_\r\r\n\x1b[J{MENU}\x1b[A{LOOK}\rls aa_\x1b[K");
    for rows in [3, 24] {
        let mut screen = screen(80, rows);
        prompt_starts(&mut screen);
        feed(&mut screen, &draw);
        resize(&mut screen, 12, rows);
        assert_eq!(place(&screen).0, 6);
        let line = &text(&screen)[usize::from(place(&screen).1)];
        assert_eq!(line, "ls aa_", "the cursor is in its line still");
        feed(&mut screen, &format!("\r\r{LOOK}\x1b[Jls aa_"));
        assert_eq!(written(&screen), ["ls aa_"]);
    }
}

// The proof the design of blocks stands on (`shell-design.md`, T2c):
// with a real zsh, the screen as it is at each mark's own byte.

use flux_screenbuffer::{Cleared, Screen};

use crate::running::{PLAIN, PROMPT, SIZE, Zsh, is_end, is_prompt_end, is_start};

#[test]
fn none_of_a_commands_output_is_there_at_its_start_and_all_of_it_at_its_end() {
    let Some(mut zsh) = Zsh::at_a_prompt(PLAIN) else {
        return;
    };
    zsh.run("print 'o'ne; print 't'wo");
    let start = zsh.last(is_start);
    assert_eq!(start.screen[0], "> print 'o'ne; print 't'wo");
    assert_eq!((start.column, start.row), (0, 1), "below the line typed");
    assert!(!start.shows("one"), "{start:?}");
    let end = zsh.last(is_end);
    assert_eq!(end.screen[1..3], ["one", "two"]);
    assert_eq!((end.column, end.row), (0, 3), "below the output");
}

#[test]
fn typing_starts_where_the_cursor_is_at_a_prompts_end() {
    let Some(mut zsh) = Zsh::at_a_prompt(PLAIN) else {
        return;
    };
    zsh.run("print hello");
    for moment in &zsh.moments {
        if is_prompt_end(&moment.mark) {
            assert_eq!(moment.up_to_the_cursor(), PROMPT);
            assert_eq!(moment.screen[moment.row], PROMPT.trim_end());
        }
    }
    assert_eq!(zsh.last(is_prompt_end).row, 2);
}

#[test]
fn a_prompt_of_two_rows_with_one_at_its_right_ends_where_typing_starts() {
    let Some(zsh) = Zsh::at_a_prompt("PS1=$'top\\nleft> '\nRPS1='right'\nunset HISTFILE\n") else {
        return;
    };
    let end = zsh.last(is_prompt_end);
    assert_eq!(end.up_to_the_cursor(), "left> ");
    assert!(end.screen[end.row].ends_with("right"), "{end:?}");
    assert_eq!(end.screen[end.row - 1], "top");
    let start = &zsh.moments[1];
    assert_eq!((start.column, start.row), (0, end.row - 1), "{start:?}");
}

// Each row is in what left the screen by the end mark or on the
// screen at it, once and in order, and none was there at the start.
#[test]
fn output_longer_than_the_screen_is_whole_between_its_two_marks() {
    let Some(mut zsh) = Zsh::at_a_prompt(PLAIN) else {
        return;
    };
    zsh.run("print before");
    zsh.run("for i in {1..500}; do print row $i; done");
    let start = zsh.last(is_start);
    assert!(!start.shows("row 1"), "{start:?}");
    let on_screen_at_start = start.row;
    let end = zsh.last(is_end);
    let mut column: Vec<&String> = zsh.lifted[start.lifted..end.lifted].iter().collect();
    column.extend(&end.screen[..end.row]);
    let output = &column[on_screen_at_start..];
    let expected: Vec<String> = (1_u16..=500).map(|i| format!("row {i}")).collect();
    assert_eq!(output, expected.iter().collect::<Vec<_>>());
    assert_eq!(end.row, usize::from(SIZE.rows) - 1);
}

// zsh marks output that ends no line with a `%` of its own and goes
// to the next row, before any hook runs.
#[test]
fn output_that_ends_no_line_is_there_at_the_end_mark_which_is_on_the_row_below() {
    let Some(mut zsh) = Zsh::at_a_prompt(PLAIN) else {
        return;
    };
    zsh.run("print -n part");
    let end = zsh.last(is_end);
    assert_eq!(end.screen[1].trim_end(), "part%");
    assert_eq!((end.column, end.row), (0, 2));
}

// Marks go the same way, so none can overtake it.
#[test]
fn what_a_command_writes_to_the_terminal_itself_is_there_at_its_end() {
    let Some(mut zsh) = Zsh::at_a_prompt(PLAIN) else {
        return;
    };
    zsh.run("print 'o'ne; print 't'wo > /dev/tty; print -n 'th'ree; print -n 'f'our > /dev/tty");
    let start = zsh.last(is_start);
    assert!(!start.shows("two"));
    let output = &zsh.last(is_end).screen[start.row..];
    assert_eq!(output[..2], ["one", "two"]);
    assert_eq!(output[2].trim_end(), "threefour%");
}

#[test]
fn a_clear_falls_between_the_two_marks_of_its_command() {
    let Some(mut zsh) = Zsh::at_a_prompt(PLAIN) else {
        return;
    };
    zsh.run("print before");
    let marks = zsh.moments.len();
    zsh.run("clear; print after");
    let screens: Vec<usize> = zsh
        .cleared
        .iter()
        .filter(|(what, _)| *what == Cleared::Screen)
        .map(|(_, marks_before)| *marks_before)
        .collect();
    assert_eq!(screens, [marks + 1], "after the start and before the end");
    assert!(zsh.last(is_start).shows("before"));
    let end = zsh.last(is_end);
    assert_eq!(end.screen[0], "after");
    assert!(!end.shows("before"), "{end:?}");
    assert_eq!(zsh.last(is_prompt_end).row, 1);
}

// As vim does: the alternate screen, drawn on and left.
#[test]
fn a_program_on_the_alternate_screen_leaves_the_main_one_as_it_was_at_its_start() {
    let Some(mut zsh) = Zsh::at_a_prompt(PLAIN) else {
        return;
    };
    zsh.run("print before");
    zsh.send(concat!(
        r"printf '\e[?1049h\e[2J\e[H~\r\n~\r\n--EDITING--'; read -k1; printf '\e[?1049l'",
        "\r"
    ));
    // Drawn, and not only typed: the first row is the program's own.
    zsh.until("the program's screen", |zsh| {
        zsh.rows()[..3] == ["~", "~", "--EDITING--"]
    });
    let prompts = zsh
        .moments
        .iter()
        .filter(|m| is_prompt_end(&m.mark))
        .count();
    zsh.send("q");
    zsh.until_prompts(prompts + 1);
    let (start, end) = (zsh.last(is_start), zsh.last(is_end));
    assert_eq!((start.in_front, end.in_front), (Screen::Main, Screen::Main));
    assert_eq!(end.screen[..start.row], start.screen[..start.row]);
    assert_eq!(end.row, start.row, "it printed nothing on the main screen");
    assert!(end.shows("before"));
    assert!(!end.screen.contains(&"--EDITING--".to_owned()), "{end:?}");
}

#[test]
fn a_program_that_dies_on_the_alternate_screen_has_its_end_mark_there() {
    let Some(mut zsh) = Zsh::at_a_prompt(PLAIN) else {
        return;
    };
    zsh.run(r"printf '\e[?1049h'");
    assert_eq!(zsh.last(is_start).in_front, Screen::Main);
    assert_eq!(zsh.last(is_end).in_front, Screen::Alternate);
}

// The first command opens a batch and never closes it, so its end
// mark and the next prompt's two are inside it.
#[test]
fn a_mark_inside_a_batched_update_is_read_with_the_screen_at_its_byte() {
    let Some(mut zsh) = Zsh::at_a_prompt(PLAIN) else {
        return;
    };
    zsh.run(r"printf '\e[?2026h'; print 'in'side");
    assert!(!zsh.last(is_start).in_a_batch);
    let end = zsh.last(is_end);
    assert!(end.in_a_batch);
    assert_eq!(end.screen[1], "inside");
    let prompt = zsh.last(is_prompt_end);
    assert!(prompt.in_a_batch);
    assert_eq!(prompt.up_to_the_cursor(), PROMPT);
    zsh.run(r"printf '\e[?2026l'");
    assert!(zsh.last(is_start).in_a_batch);
    assert!(!zsh.last(is_end).in_a_batch);
}

// The line editor has drawn such text by the time it calls anyone.
#[test]
fn a_prompt_with_text_on_its_line_already_ends_before_that_text() {
    let Some(mut zsh) = Zsh::at_a_prompt(PLAIN) else {
        return;
    };
    zsh.run("print -z 'caf\u{e9} 'waits");
    let end = zsh.last(is_prompt_end);
    assert_eq!(end.up_to_the_cursor(), PROMPT);
    assert!(!end.shows("waits "), "{end:?}");
    zsh.until("the text on the line", |zsh| {
        zsh.rows().contains(&"> caf\u{e9} waits".to_owned())
    });
    // And the cursor is where it was: what is typed goes after it.
    let count = zsh.moments.len();
    zsh.send("!");
    zsh.until_shown("waits!");
    zsh.interrupt();
    assert_eq!(zsh.told_since(count), ["A", "B"]);
}

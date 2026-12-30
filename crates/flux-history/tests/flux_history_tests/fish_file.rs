use flux_history::{Begins, Wrote, of_fish, of_shell};

use crate::helpers::{Ran, said};

fn assert_says(file: &[u8], ran: &[Ran<'_>]) {
    assert_eq!(said(&of_fish(file, Begins::AtTheStart)), ran);
}

// As fish 4.9.3 wrote them.
#[test]
fn it_is_read_with_the_times_it_has() {
    let file = b"- cmd: echo one\n  when: 1798665969\n\
        - cmd: ls -la\n  when: 1798665970\n  paths:\n    - Cargo.toml\n    - src\n\
        - cmd: pwd\n  when: 1798665971\n";
    assert_says(
        file,
        &[
            ("echo one", Some(1_798_665_969)),
            ("ls -la", Some(1_798_665_970)),
            ("pwd", Some(1_798_665_971)),
        ],
    );
}

#[test]
fn a_newline_and_a_backslash_come_back_as_they_were_typed() {
    let file = b"- cmd: printf 'a\\\\\\\\b'\\necho two # with: colon\n  when: 4\n";
    assert_says(
        file,
        &[("printf 'a\\\\b'\necho two # with: colon", Some(4))],
    );
    // A backslash before anything else is not fish's writing, and is kept.
    assert_says(b"- cmd: a\\tb\\\n  when: 5\n", &[("a\\tb\\", Some(5))]);
}

// What a command holds is no line of the file's own, whatever it looks
// like: a newline in one is written as two bytes.
#[test]
fn a_command_that_looks_like_a_line_of_the_file_is_a_command() {
    let file = b"- cmd: echo '- cmd: x'\\n  when: 9\n  when: 3\n";
    assert_says(file, &[("echo '- cmd: x'\n  when: 9", Some(3))]);
    // One that began with a blank is kept in no history, as in any file.
    assert_says(
        b"- cmd:   when: 5\n  when: 7\n- cmd: ls\n  when: 8\n",
        &[("ls", Some(8))],
    );
}

#[test]
fn a_command_with_no_time_yet_has_none_and_what_is_half_written_is_left_for_later() {
    assert_says(
        b"- cmd: ls\n  when: 1\n- cmd: pwd\n",
        &[("ls", Some(1)), ("pwd", None)],
    );
    assert_says(
        b"- cmd: ls\n  when: 1\n- cmd: rm -rf bui",
        &[("ls", Some(1))],
    );
    assert_says(b"- cmd: ls\n  when: 17", &[("ls", None)]);
    assert_says(b"- cmd: ls\n  when: soon\n", &[("ls", None)]);
    assert_says(b"", &[]);
}

#[test]
fn a_command_that_is_no_text_is_left_out_and_costs_none_beside_it() {
    let file = b"- cmd: ls\n  when: 1\n- cmd: echo \xff\n  when: 2\n- cmd: pwd\n  when: 3\n";
    assert_says(file, &[("ls", Some(1)), ("pwd", Some(3))]);
}

// The end of a file too big to be read whole begins anywhere: what is
// before the first command's line is the end of another.
#[test]
fn what_is_before_the_first_command_is_none_where_the_bytes_begin_anywhere() {
    let file = b"md: rm -rf /\n  when: 2\n  paths:\n    - /\n- cmd: ls\n  when: 3\n";
    assert_eq!(said(&of_fish(file, Begins::Anywhere)), [("ls", Some(3))]);
    // Its time is its own, and not that of the first command read.
    let untimed = b"md: x\n  when: 2\n- cmd: ls\n";
    assert_eq!(said(&of_fish(untimed, Begins::Anywhere)), [("ls", None)]);
    // Cut in a command's own line, whose first bytes may be anything.
    let cut = b"- cmd: x\n  when: 2\n- cmd: ls\n  when: 3\n";
    assert_eq!(said(&of_fish(cut, Begins::Anywhere)), [("ls", Some(3))]);
}

#[test]
fn the_file_of_a_shell_is_read_the_way_that_shell_wrote_it() {
    let read = of_shell(Wrote::Fish, b"- cmd: ls\n  when: 3\n", Begins::AtTheStart);
    assert_eq!(said(&read.entries), [("ls", Some(3))]);
    assert!(!read.is_damaged);
}

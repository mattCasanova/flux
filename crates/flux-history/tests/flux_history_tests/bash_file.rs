use flux_history::{Begins, Wrote, of_bash, of_shell};

use crate::helpers::{Ran, said};

fn assert_says(file: &[u8], ran: &[Ran<'_>]) {
    assert_eq!(said(&of_bash(file, Begins::AtTheStart)), ran);
}

#[test]
fn it_is_a_command_a_line() {
    assert_says(
        b"ls -la\necho a;b\n\npwd\n",
        &[("ls -la", None), ("echo a;b", None), ("pwd", None)],
    );
}

// With `HISTTIMEFORMAT` set bash writes when each ran on a line before it.
#[test]
fn a_line_of_a_hash_and_seconds_says_when_the_next_command_ran() {
    let file = b"#1712700000\nls -la\n#1712700060\necho two\nuntimed\n";
    assert_says(
        file,
        &[
            ("ls -la", Some(1_712_700_000)),
            ("echo two", Some(1_712_700_060)),
            ("untimed", None),
        ],
    );
    // Of two times the later is the command's, as bash wrote it last.
    assert_says(b"#5\n#7\nls\n", &[("ls", Some(7))]);
}

// A person ran it, and bash kept it.
#[test]
fn a_comment_that_is_more_than_seconds_is_a_command() {
    let file = b"#123 looks like a time\n# a note\n#\n#12a\nls\n";
    assert_says(
        file,
        &[
            ("#123 looks like a time", None),
            ("# a note", None),
            ("#", None),
            ("#12a", None),
            ("ls", None),
        ],
    );
}

// The old Flux's rule. bash writes one so only with `lithist` on.
#[test]
fn a_command_written_on_several_lines_is_one_a_line() {
    assert_says(
        b"#9\nfor i in 1; do\necho $i\ndone\n",
        &[
            ("for i in 1; do", Some(9)),
            ("echo $i", None),
            ("done", None),
        ],
    );
}

#[test]
fn a_line_still_being_written_is_left_for_later_and_a_time_waits_for_its_command() {
    assert_says(b"ls\nrm -rf bui", &[("ls", None)]);
    assert_says(b"ls\n#1712700000\n", &[("ls", None)]);
    assert_says(b"", &[]);
    assert_says(b"no end", &[]);
}

#[test]
fn a_line_that_is_no_text_is_left_out_and_costs_none_beside_it() {
    assert_says(b"ls\necho \xff\xfe\npwd\n", &[("ls", None), ("pwd", None)]);
    // Its time is its own, and not the next command's.
    assert_says(b"#4\necho \xff\npwd\n", &[("pwd", None)]);
}

// The end of a file too big to be read whole begins anywhere: in the
// middle of a command, or of a time.
#[test]
fn the_first_line_is_no_command_where_the_bytes_begin_anywhere() {
    let read = of_bash(b"m -rf /\n#8\nls\n", Begins::Anywhere);
    assert_eq!(said(&read), [("ls", Some(8))]);
    let in_a_time = of_bash(b"12700000\nls\npwd\n", Begins::Anywhere);
    assert_eq!(said(&in_a_time), [("ls", None), ("pwd", None)]);
}

#[test]
fn the_file_of_a_shell_is_read_the_way_that_shell_wrote_it() {
    let file = b"#3\nls\n";
    let read = of_shell(Wrote::Bash, file, Begins::AtTheStart);
    assert_eq!(said(&read.entries), [("ls", Some(3))]);
    assert!(!read.is_damaged);
    // zsh has neither line as bash does: both are commands to it.
    let as_zsh = of_shell(Wrote::Zsh, file, Begins::AtTheStart);
    assert_eq!(said(&as_zsh.entries), [("#3", None), ("ls", None)]);
}

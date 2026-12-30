use flux_history::{Begins, OfShell, of_zsh};

use crate::helpers::{Ran, said};

fn whole(file: &[u8]) -> OfShell {
    of_zsh(file, Begins::AtTheStart)
}

fn assert_says(file: &[u8], ran: &[Ran<'_>], is_damaged: bool) {
    let read = whole(file);
    assert_eq!(said(&read.entries), ran);
    assert_eq!(read.is_damaged, is_damaged, "{ran:?}");
}

#[test]
fn it_is_read_with_the_times_it_has() {
    let file = b": 1712700000:0;ls -la\n\
        : 1712700060:12;for f in *; do\\\n  echo $f\\\ndone\n\
        plain old line\n\
        : 1712700100:0;echo a;b\n\
        \n\
        two\\\nlines\n";
    let ran = [
        ("ls -la", Some(1_712_700_000)),
        ("for f in *; do\n  echo $f\ndone", Some(1_712_700_060)),
        ("plain old line", None),
        ("echo a;b", Some(1_712_700_100)),
        ("two\nlines", None),
    ];
    assert_says(file, &ran, false);
}

// "à" is 0xC3 0xA0, and zsh writes the 0xA0 as 0x83 0x80. "é", 0xC3 0xA9,
// has none it hides.
#[test]
fn bytes_zsh_hid_are_put_back() {
    let file = b": 7:0;echo voil\xc3\x83\x80 caf\xc3\xa9\n";
    assert_says(file, &[("echo voil\u{e0} caf\u{e9}", Some(7))], false);
    // The ends of what is hidden: 0x83 itself (written 0x83 0xA3) and 0xA2
    // (0x83 0x82), each a part of a character here.
    let ends = b"\xe2\x83\xa3\x80 \xc2\x83\x82\n";
    assert_says(ends, &[("\u{20c0} \u{a2}", None)], false);
    // NUL, which no command holds.
    assert_says(b"a\x83\x20b\n", &[], false);
}

#[test]
fn a_mark_with_nothing_to_hide_is_left_out_and_is_damage() {
    // Before a line's end, and as the file's last byte.
    let file = b"echo a\x83\necho b\n: 3:0;echo c\n\x83";
    let ran = [("echo a", None), ("echo b", None), ("echo c", Some(3))];
    assert_says(file, &ran, true);
    // Before a letter, which is kept and not turned into another.
    assert_says(b"echo \x83a\n", &[("echo a", None)], true);
    assert_says(b"ls\n\x83pwd\n", &[("ls", None), ("pwd", None)], true);
    // Of two the first hides nothing, and the second is read as ever.
    assert_says(b"\xc3\x83\x83\x80b\n", &[("\u{e0}b", None)], true);
    assert_says(b"a\x83\x83b\n", &[("ab", None)], true);
}

#[test]
fn a_command_still_being_written_is_left_for_later() {
    let ls = [("ls", Some(1))];
    assert_says(b": 1:0;ls\n: 2:0;for f in *; do\\\n", &ls, false);
    assert_says(b": 1:0;ls\n: 2:0;for f in *; do\\\n  ech", &ls, false);
    assert_says(b": 1:0;ls\n: 2:0;rm -rf bui", &ls, false);
}

#[test]
fn a_command_that_is_no_text_is_left_out_and_costs_none_beside_it() {
    let ran = [("ls", None), ("pwd", None)];
    assert_says(b"ls\necho \xff\xfe\npwd\n", &ran, false);
}

// The end of a file too big to be read whole begins anywhere, in the middle
// of a command of several lines too.
#[test]
fn what_is_left_of_the_first_command_is_no_command_where_the_bytes_begin_anywhere() {
    let file = b"f; do\\\n  rm $f\\\ndone\n: 5:0;ls\n";
    let read = of_zsh(file, Begins::Anywhere);
    assert_eq!(said(&read.entries), [("ls", Some(5))]);
    assert_eq!(whole(file).entries.len(), 2);
    assert_eq!(of_zsh(b"m -rf\\\n", Begins::Anywhere), OfShell::default());
}

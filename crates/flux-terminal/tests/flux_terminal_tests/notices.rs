// The notices a program puts up for the person: iTerm's `OSC 9` and rxvt's
// `OSC 777;notify`.

use flux_paneframe::Facts;
use flux_terminal::Terminal;

use crate::helpers::{SIZE, setup};
use crate::marks::marked;
use crate::strips::feed;

fn after(terminal: &mut Terminal, body: &str) -> Facts {
    let answers = terminal.feed(format!("\x1b]{body}\x1b\\").as_bytes());
    assert_eq!(answers, b"", "{body:?} is answered nothing");
    terminal.latest().facts
}

// The last notice's title and words, and how many there have been.
fn noticed(facts: &Facts) -> (u64, Option<(Option<String>, String)>) {
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
    let notice = facts.notice.as_ref().map(|notice| {
        let title = notice.title.as_ref().map(|title| text(title.as_bytes()));
        (title, text(notice.body.as_bytes()))
    });
    (facts.noticed, notice)
}

fn one(title: Option<&str>, body: &str) -> (u64, Option<(Option<String>, String)>) {
    (1, Some((title.map(str::to_owned), body.to_owned())))
}

#[test]
fn a_notice_in_either_form_is_among_the_facts_with_a_shell_s_marks_or_none() {
    for marks in [false, true] {
        for (body, notice) in [
            ("9;Build finished", one(None, "Build finished")),
            ("9;a; b;c", one(None, "a; b;c")),
            ("777;notify;Tests;3 failed", one(Some("Tests"), "3 failed")),
            ("777;notify;Tests;a;b; c", one(Some("Tests"), "a;b; c")),
            ("777;notify;only this", one(None, "only this")),
            ("777;notify;Tests;", one(None, "Tests")),
            ("777;notify;;the words", one(None, "the words")),
        ] {
            let mut terminal = if marks {
                marked()
            } else {
                Terminal::new(SIZE, setup())
            };
            assert_eq!(noticed(&terminal.latest().facts), (0, None));
            assert_eq!(noticed(&after(&mut terminal, body)), notice, "{body:?}");
        }
    }
}

// Ghostty's rule. Windows Terminal says its folder with `9;9`, which must
// never be shown as a notice.
#[test]
fn one_of_conemu_s_commands_is_no_notice_and_words_that_only_start_as_one_are() {
    let mut terminal = Terminal::new(SIZE, setup());
    for command in [
        "9;1;500", "9;9;/tmp", "9;12", "9;4;1;50", "9;4", "9;5;", "9;04;3",
    ] {
        assert_eq!(
            noticed(&after(&mut terminal, command)),
            (0, None),
            "{command:?}"
        );
    }
    for words in ["9;13", "9;0", "9;3 files changed", "9;4x", "9;123456"] {
        let mut fresh = Terminal::new(SIZE, setup());
        let said = one(None, words.trim_start_matches("9;"));
        assert_eq!(noticed(&after(&mut fresh, words)), said, "{words:?}");
    }
}

#[test]
fn what_is_no_notice_or_has_no_words_that_show_is_none() {
    let mut terminal = Terminal::new(SIZE, setup());
    for nothing in [
        "9",
        "9;",
        "9; ",
        "9;\u{200b}",
        "777",
        "777;notify",
        "777;notify;",
        "777;notify;;",
        "777;notify; ; ",
        "777;other;a;b",
        "777;Notify;a;b",
        "99;words",
        "7777;notify;a;b",
        "0;a title",
        "7501;state=working",
    ] {
        assert_eq!(
            noticed(&after(&mut terminal, nothing)),
            (0, None),
            "{nothing:?}"
        );
    }
}

#[test]
fn the_words_are_one_plain_line_of_a_set_length_whatever_a_program_sends() {
    let mut terminal = Terminal::new(SIZE, setup());
    let hidden = after(&mut terminal, "9;  run\u{202e}ning\u{200b} tests\u{feff}  ");
    assert_eq!(noticed(&hidden), one(None, "running tests"));
    let long = after(
        &mut terminal,
        &format!("777;notify;{};{}", "t".repeat(61), "b".repeat(201)),
    );
    let (count, notice) = noticed(&long);
    let (title, body) = notice.expect("a notice");
    assert_eq!(count, 2);
    assert_eq!(title, Some(format!("{}\u{2026}", "t".repeat(59))));
    assert_eq!(body, format!("{}\u{2026}", "b".repeat(199)));
    let whole = after(&mut terminal, &format!("9;{}", "\u{e9}".repeat(200)));
    assert_eq!(noticed(&whole).1, Some((None, "\u{e9}".repeat(200))));
    let not_text = terminal.feed(b"\x1b]9;caf\xff\x07");
    assert_eq!(not_text, b"");
    let said = noticed(&terminal.latest().facts).1;
    assert_eq!(said, Some((None, "caf\u{fffd}".to_owned())));
}

#[test]
fn each_notice_is_counted_and_the_last_stands_and_one_is_new_facts() {
    let mut terminal = marked();
    assert!(!terminal.has_new_facts());
    feed(&mut terminal, "\x1b]9;first\x07");
    assert!(terminal.has_new_facts(), "a pane nobody sees is woken");
    assert_eq!(noticed(&terminal.latest().facts), one(None, "first"));
    feed(&mut terminal, "\x1b]9;first\x07");
    assert!(
        terminal.has_new_facts(),
        "the same words again are another notice"
    );
    feed(
        &mut terminal,
        "\x1b]777;notify;t;second\x1b\\\x1b]9;4;1;50\x07plain text",
    );
    let facts = terminal.latest().facts;
    assert_eq!(
        noticed(&facts),
        (3, Some((Some("t".to_owned()), "second".to_owned())))
    );
    assert!(!terminal.has_new_facts());
}

#[test]
fn a_notice_that_comes_a_byte_at_a_time_is_read_as_one_that_comes_whole() {
    let mut terminal = Terminal::new(SIZE, setup());
    for byte in "\x1b]777;notify;Tests;3 failed\x1b\\\x1b]9;done\x07".bytes() {
        assert_eq!(terminal.feed(&[byte]), b"");
    }
    let facts = terminal.latest().facts;
    assert_eq!(noticed(&facts), (2, Some((None, "done".to_owned()))));
}

#[test]
fn a_notice_s_words_are_in_no_print_of_the_facts() {
    let mut terminal = Terminal::new(SIZE, setup());
    let facts = after(&mut terminal, "777;notify;SECRET;SECRET");
    let printed = format!("{facts:?}");
    assert!(!printed.contains("SECRET"), "{printed}");
}

// What a program asks of the clipboard (OSC 52) is read and told, once, to
// whoever holds the terminal. The terminal decides nothing, and answers the
// program nothing.

use flux_paneframe::{ClipboardAsk, NotRead};
use flux_terminal::Terminal;

use crate::helpers::{SIZE, setup};

// The old Flux's: a mebibyte, counted out of its base64.
const MOST: usize = 1_048_576;

fn osc(body: &str) -> String {
    format!("\x1b]{body}\x07")
}

fn asked_of(terminal: &mut Terminal, written: &str) -> Vec<ClipboardAsk> {
    let answered = terminal.feed(written.as_bytes());
    assert_eq!(answered, b"", "a program is answered nothing");
    terminal.latest().copies
}

fn asked(body: &str) -> Vec<ClipboardAsk> {
    asked_of(&mut Terminal::new(SIZE, setup()), &osc(body))
}

fn write(text: &str) -> Vec<ClipboardAsk> {
    vec![ClipboardAsk::Write(text.to_owned())]
}

fn unreadable(why: NotRead) -> Vec<ClipboardAsk> {
    vec![ClipboardAsk::Unreadable(why)]
}

#[test]
fn text_in_base64_is_a_write_with_its_padding_or_without() {
    assert_eq!(asked("52;c;Rmx1eA=="), write("Flux"));
    assert_eq!(asked("52;c;Rmx1eA"), write("Flux"));
    assert_eq!(asked("52;c;w6kg4pyT"), write("é ✓"));
    // No text: the clipboard is emptied, as xterm does.
    assert_eq!(asked("52;c;"), write(""));
    let ended_by_st = asked_of(&mut Terminal::new(SIZE, setup()), "\x1b]52;c;QQ==\x1b\\");
    assert_eq!(ended_by_st, write("A"));
}

// `c`, `p`, `s` and no letter all name the one clipboard, alone or among
// others; letters that name only other places do not.
#[test]
fn the_clipboard_is_named_by_c_p_s_or_nothing() {
    for which in ["c", "p", "s", "", "pc", "q0s", "c0"] {
        assert_eq!(asked(&format!("52;{which};QQ==")), write("A"), "{which:?}");
    }
    for which in ["q", "0", "x7", "C"] {
        let no_clipboard = unreadable(NotRead::NoClipboard);
        assert_eq!(
            asked(&format!("52;{which};QQ==")),
            no_clipboard,
            "{which:?}"
        );
        assert_eq!(
            asked(&format!("52;{which};?")),
            no_clipboard,
            "no read either"
        );
    }
}

#[test]
fn a_question_mark_is_a_read_which_the_terminal_answers_nothing() {
    assert_eq!(asked("52;c;?"), [ClipboardAsk::Read]);
    assert_eq!(asked("52;;?"), [ClipboardAsk::Read]);
    // `?` in base64 is no question.
    assert_eq!(asked("52;c;Pw=="), write("?"));
}

#[test]
fn what_is_not_base64_or_not_text_is_unreadable_and_says_why() {
    for not_base64 in ["52;c;Rm x1", "52;c;Q", "52;c;??", "52;c;QQ==="] {
        assert_eq!(
            asked(not_base64),
            unreadable(NotRead::NotBase64),
            "{not_base64}"
        );
    }
    assert_eq!(asked("52;c;/w=="), unreadable(NotRead::NotText));
    assert_eq!(
        NotRead::NotBase64.to_string(),
        "its text is not base64",
        "what the log says of it"
    );
}

#[test]
fn an_ask_with_too_few_or_too_many_parts_is_unreadable() {
    for (body, parts) in [("52", 1), ("52;c", 2), ("52;c;QQ==;QQ==", 4)] {
        assert_eq!(asked(body), unreadable(NotRead::Parts(parts)), "{body}");
    }
    assert_eq!(
        NotRead::Parts(4).to_string(),
        "it has 4 parts, not the three of `52;c;text`"
    );
}

// The most is counted in the bytes that come out of the base64: the most is
// taken, one more is not, and what is refused is not decoded.
#[test]
fn text_of_the_most_bytes_is_a_write_and_one_more_is_too_long() {
    let ask = |bytes: usize| {
        let tail = ["", "QQ==", "QUE="][bytes % 3];
        format!("52;c;{}{tail}", "QUFB".repeat(bytes / 3))
    };
    assert_eq!(asked(&ask(MOST)), write(&"A".repeat(MOST)));
    assert_eq!(asked(&ask(MOST + 1)), [ClipboardAsk::TooLong]);
    // Not decoded: this is not base64 at all.
    let not_base64 = format!("52;c;{}", "!".repeat(MOST / 3 * 4 + 8));
    assert_eq!(asked(&not_base64), [ClipboardAsk::TooLong]);
}

#[test]
fn an_osc_that_asks_nothing_of_the_clipboard_is_no_ask() {
    let mut terminal = Terminal::new(SIZE, setup());
    for other in ["2;a title", "520;c;QQ==", "5;c;QQ==", ";52;c;QQ=="] {
        let answered = terminal.feed(osc(other).as_bytes());
        assert_eq!(answered, b"", "{other}");
        assert_eq!(terminal.latest().copies, [], "{other}");
    }
}

// A program that writes without end, with nobody taking, costs the memory
// of one write.
#[test]
fn of_the_writes_before_a_take_only_the_last_keeps_its_text() {
    let mut terminal = Terminal::new(SIZE, setup());
    let written = [
        osc("52;c;YQ=="),
        osc("52;c;?"),
        osc("52;c;Yg=="),
        osc("52;c;Yw=="),
        osc("52;q;Yw=="),
    ];
    let mut copies = Vec::new();
    for one in &written {
        let _answered = terminal.feed(one.as_bytes());
    }
    copies.extend(terminal.latest().copies);
    assert_eq!(
        copies,
        [
            ClipboardAsk::Replaced,
            ClipboardAsk::Read,
            ClipboardAsk::Replaced,
            ClipboardAsk::Write("c".to_owned()),
            ClipboardAsk::Unreadable(NotRead::NoClipboard),
        ]
    );
    // After a take, a write is the first again.
    assert_eq!(asked_of(&mut terminal, &osc("52;c;ZA==")), write("d"));
}

#[test]
fn an_ask_is_given_once_and_is_news_until_it_is() {
    let mut terminal = Terminal::new(SIZE, setup());
    let _taken = terminal.latest();
    assert!(!terminal.has_new_facts());
    let _answered = terminal.feed(osc("52;c;QQ==").as_bytes());
    assert!(
        terminal.has_new_facts(),
        "a pane nobody sees is woken for it"
    );
    assert_eq!(terminal.latest().copies, write("A"));
    assert!(!terminal.has_new_facts());
    assert_eq!(terminal.latest().copies, []);
}

#[test]
fn the_text_is_not_in_what_is_printed_of_an_ask_nor_how_much_of_it() {
    let printed = |ask: ClipboardAsk| format!("{ask:?}");
    assert_eq!(printed(ClipboardAsk::Write("secret".to_owned())), "Write");
    assert_eq!(printed(ClipboardAsk::Replaced), "Replaced");
    assert_eq!(printed(ClipboardAsk::Read), "Read");
    assert_eq!(printed(ClipboardAsk::TooLong), "TooLong");
    assert_eq!(
        printed(ClipboardAsk::Unreadable(NotRead::Parts(2))),
        "Unreadable(Parts(2))"
    );
}

// A program's title: a value of its own, beside the OSC that set it.

use flux_math::GridSize;
use flux_screenbuffer::{Happened, NotWhole, Screen, ScreenBuffer, Title};
use flux_testlog::logged_by;

use crate::helpers::{as_rows, happened, replied, screen, set, told};

const NONE: Happened = Happened::Titled(Title::Set(None));

fn put_back(title: &str) -> Happened {
    Happened::Titled(Title::PutBack(Some(title.to_owned())))
}

// What is told of titles in these bytes, less the OSCs that set them.
fn titles(screen: &mut ScreenBuffer, bytes: &[u8]) -> Vec<Happened> {
    let all = happened(screen, bytes).into_iter();
    all.filter(|one| matches!(one, Happened::Titled(_)))
        .collect()
}

#[test]
fn both_ways_to_set_one_are_alike_however_ended_and_an_icons_name_is_none() {
    for bytes in [
        &b"\x1b]0;notes.md\x07"[..],
        b"\x1b]2;notes.md\x07",
        b"\x1b]2;notes.md\x1b\\",
        b"\x1b]2;  notes.md \x07",
    ] {
        let mut screen = screen(20, 2);
        assert_eq!(titles(&mut screen, bytes), [set("notes.md")]);
        assert_eq!(titles(&mut screen, bytes), [set("notes.md")], "said again");
    }
    assert_eq!(titles(&mut screen(20, 2), b"\x1b]1;notes.md\x07"), []);
}

#[test]
fn an_empty_one_is_none_and_one_with_a_semicolon_is_whole() {
    let mut screen = screen(20, 2);
    assert_eq!(titles(&mut screen, b"\x1b]2;\x07"), [NONE]);
    assert_eq!(titles(&mut screen, b"\x1b]0;   \x07"), [NONE]);
    assert_eq!(titles(&mut screen, b"\x1b]2;a;b;;c\x07"), [set("a;b;;c")]);
    assert_eq!(titles(&mut screen, b"\x1b]2\x07"), [], "it sets nothing");
}

// The library's rule: a part of it that is no text is left out.
#[test]
fn bytes_that_are_no_text_are_no_title() {
    let mut screen = screen(20, 2);
    assert_eq!(titles(&mut screen, b"\x1b]2;a\xffb\x07"), [NONE]);
    assert_eq!(titles(&mut screen, b"\x1b]2;a\xff;b\x07"), [set("b")]);
    let kept = "\x1b]2;caf\u{e9} \u{202e}\u{6f22}\x07";
    let as_it_came = [set("caf\u{e9} \u{202e}\u{6f22}")];
    assert_eq!(titles(&mut screen, kept.as_bytes()), as_it_came);
}

#[test]
fn a_long_one_is_cut_between_two_characters_and_goes_on_being_cut_when_put_back() {
    let mut screen = screen(20, 2);
    // Of three bytes each, so 2,048 falls inside one.
    let long = format!("\x1b]2;{}\x07", "\u{6f22}".repeat(100_000));
    let cut = "\u{6f22}".repeat(682);
    assert_eq!(titles(&mut screen, long.as_bytes()), [set(&cut)]);
    let kept = b"\x1b[22t\x1b]2;x\x07\x1b[23t";
    assert_eq!(titles(&mut screen, kept), [set("x"), put_back(&cut)]);
}

// It is refused as an OSC, and the library has read as much as it keeps.
#[test]
fn one_of_too_many_parts_is_what_the_parser_kept_of_it() {
    let mut screen = screen(20, 2);
    let parts = "a;".repeat(20);
    assert_eq!(
        happened(&mut screen, format!("\x1b]2;{parts}\x07").as_bytes()),
        [
            Happened::OscNotWhole(NotWhole::TooManyParts),
            set(&["a"; 15].join(";"))
        ]
    );
}

#[test]
fn one_set_in_parts_over_two_feeds_is_told_at_its_last_byte() {
    let whole = "\x1b]2;caf\u{e9}\x07".as_bytes();
    for at in 1..whole.len() {
        let mut screen = screen(20, 2);
        assert_eq!(titles(&mut screen, &whole[..at]), [], "split at {at}");
        assert_eq!(titles(&mut screen, &whole[at..]), [set("caf\u{e9}")]);
    }
}

#[test]
fn one_kept_is_put_back_in_turn_and_with_none_kept_nothing_is_told() {
    let mut screen = screen(20, 2);
    assert_eq!(titles(&mut screen, b"\x1b[23t"), []);
    let none = Happened::Titled(Title::PutBack(None));
    assert_eq!(titles(&mut screen, b"\x1b[22;0;0t\x1b[23;0;0t"), [none]);
    assert_eq!(titles(&mut screen, b"\x1b]2;a\x07\x1b[22t"), [set("a")]);
    assert_eq!(titles(&mut screen, b"\x1b]2;b\x07\x1b[22t"), [set("b")]);
    assert_eq!(titles(&mut screen, b"\x1b]2;c\x07"), [set("c")]);
    assert_eq!(
        titles(&mut screen, b"\x1b[23t\x1b[23t\x1b[23t"),
        [put_back("b"), put_back("a")]
    );
    assert_eq!(titles(&mut screen, b"\x1b[22t\x1bc\x1b[23t"), [], "reset");
}

// The library sends its title again at each new bound on its rows.
#[test]
fn nothing_but_a_program_tells_one() {
    let mut screen = screen(4, 2);
    assert_eq!(titles(&mut screen, b"\x1b]2;a\x07"), [set("a")]);
    let lines = "x\r\n".repeat(5_000);
    assert_eq!(titles(&mut screen, lines.as_bytes()), []);
    let _rows = as_rows(screen.lift());
    let _past = screen.resize(GridSize {
        columns: 9,
        rows: 3,
    });
    assert_eq!(titles(&mut screen, b"\x1b[2Jy\x1b[6n"), []);
}

#[test]
fn it_is_told_with_the_screen_at_its_byte_and_never_among_the_answers() {
    let mut screen = screen(20, 2);
    let all = told(&mut screen, b"a\x1b[6n\x1b[?1049h\x1b]2;vim\x07b\x1b[6n");
    let title = all.iter().find(|one| one.happened == set("vim"));
    let title = title.expect("it is told");
    assert_eq!(
        (title.in_front, title.rows[0].as_str()),
        (Screen::Alternate, "")
    );
    let answers: Vec<&Happened> = all
        .iter()
        .map(|one| &one.happened)
        .filter(|one| matches!(one, Happened::Replied(_)))
        .collect();
    assert_eq!(answers, [&replied(b"\x1b[1;2R"), &replied(b"\x1b[1;3R")]);
}

#[test]
fn one_is_printed_and_logged_by_its_length_alone() {
    let mut screen = screen(20, 2);
    let bytes = b"\x1b]2;SECRET\x07\x1b[22t\x1b[23t";
    let (all, lines) = logged_by(|| happened(&mut screen, bytes));
    let printed = format!("{all:?}");
    assert!(printed.contains("Titled(Set(6 bytes))"), "{printed}");
    assert!(printed.contains("Titled(PutBack(6 bytes))"), "{printed}");
    assert!(!printed.contains("SECRET"));
    for line in lines {
        assert!(
            !line.text.contains("SECRET") || line.target.starts_with("alacritty_terminal"),
            "{line:?}"
        );
    }
}

use flux_color::Color;
use flux_palette::Palette;
use flux_terminal::{Terminal, TerminalSetup};
use flux_testlog::{at, logged};
use log::Level;

use crate::helpers::{FOREGROUND, SIZE, palette, setup};

fn terminal() -> Terminal {
    Terminal::new(SIZE, setup())
}

// What a terminal with the made-up palette gives back for `bytes`,
// as text: an answer is all ASCII.
fn answered(bytes: &[u8]) -> String {
    text(terminal().feed(bytes))
}

fn text(answers: Vec<u8>) -> String {
    String::from_utf8(answers).expect("an answer is text")
}

// What is answered, with each line the terminal's own crate said at
// debug of a color's OSC.
fn answered_and_said(bytes: &[u8]) -> (String, Vec<String>) {
    let mut terminal = terminal();
    let (answers, lines) = logged(|| terminal.feed(bytes));
    let said = at(&lines, Level::Debug)
        .into_iter()
        .filter(|line| line.contains("OSC"))
        .map(str::to_owned)
        .collect();
    (text(answers), said)
}

fn unasked(why: &str) -> String {
    format!("a part of an OSC that names a color is answered nothing: {why}")
}

#[test]
fn the_default_foreground_the_background_and_the_cursors_color_are_each_answered_as_the_palettes() {
    assert_eq!(answered(b"\x1b]10;?\x07"), "\x1b]10;rgb:1212/3434/5656\x07");
    assert_eq!(answered(b"\x1b]11;?\x07"), "\x1b]11;rgb:abab/cdcd/efef\x07");
    assert_eq!(answered(b"\x1b]12;?\x07"), "\x1b]12;rgb:fefe/dcdc/baba\x07");
}

#[test]
fn an_answer_is_ended_as_its_question_was() {
    for (question, answer) in [
        ("10;?", "10;rgb:1212/3434/5656"),
        ("11;?", "11;rgb:abab/cdcd/efef"),
        ("12;?", "12;rgb:fefe/dcdc/baba"),
        ("4;1;?", "4;1;rgb:1111/2c2c/4d4d"),
    ] {
        assert_eq!(
            answered(format!("\x1b]{question}\x07").as_bytes()),
            format!("\x1b]{answer}\x07"),
            "{question}, ended by a bell"
        );
        assert_eq!(
            answered(format!("\x1b]{question}\x1b\\").as_bytes()),
            format!("\x1b]{answer}\x1b\\"),
            "{question}, ended by ST"
        );
    }
}

// The first and the last of the palette's sixteen, the cube's two
// corners and one from its middle, and the darkest and the lightest
// gray: each by the table a cell is drawn by.
#[test]
fn one_of_the_256_is_answered_by_its_number() {
    for (number, color) in [
        (0_u8, "0101/2121/4141"),
        (15, "f1f1/c6c6/f5f5"),
        (16, "0000/0000/0000"),
        (110, "8787/afaf/d7d7"),
        (231, "ffff/ffff/ffff"),
        (232, "0808/0808/0808"),
        (255, "eeee/eeee/eeee"),
    ] {
        assert_eq!(
            answered(format!("\x1b]4;{number};?\x07").as_bytes()),
            format!("\x1b]4;{number};rgb:{color}\x07"),
            "{number}"
        );
    }
}

#[test]
fn every_one_of_the_256_is_answered_as_the_palette_says_it() {
    let palette = palette();
    for number in 0..=u8::MAX {
        let [r, g, b] = palette.indexed(number).to_rgb();
        assert_eq!(
            answered(format!("\x1b]4;{number};?\x07").as_bytes()),
            format!("\x1b]4;{number};rgb:{r:02x}{r:02x}/{g:02x}{g:02x}/{b:02x}{b:02x}\x07"),
            "{number}"
        );
    }
}

#[test]
fn several_numbers_in_one_osc_are_each_answered_in_the_order_asked() {
    assert_eq!(
        answered(b"\x1b]4;15;?;0;?;232;?\x1b\\"),
        "\x1b]4;15;rgb:f1f1/c6c6/f5f5\x1b\\\x1b]4;0;rgb:0101/2121/4141\x1b\\\x1b]4;232;rgb:0808/0808/0808\x1b\\"
    );
}

// Seven pairs is the most one OSC holds: the parser keeps sixteen
// parts of one, and an OSC that comes with that many may have lost
// its end.
#[test]
fn seven_numbers_in_one_osc_are_answered_and_eight_are_an_osc_that_did_not_come_whole() {
    let pairs =
        |count: u8| (0..count).fold(String::new(), |pairs, number| format!("{pairs};{number};?"));
    let seven = answered(format!("\x1b]4{}\x07", pairs(7)).as_bytes());
    assert_eq!(seven.matches("\x1b]4;").count(), 7);
    assert!(
        seven.ends_with("\x1b]4;6;rgb:6161/6363/8989\x07"),
        "{seven:?}"
    );
    let (eight, said) = answered_and_said(format!("\x1b]4{}\x07", pairs(8)).as_bytes());
    assert_eq!(eight, "");
    assert_eq!(
        said,
        ["an OSC is not read, as it did not come whole: TooManyParts"]
    );
}

// xterm's rule, and the library's: a part after the first is of the
// next color in its order.
#[test]
fn a_question_after_the_first_in_one_osc_is_of_the_next_color() {
    assert_eq!(
        answered(b"\x1b]10;?;?;?\x07"),
        "\x1b]10;rgb:1212/3434/5656\x07\x1b]11;rgb:abab/cdcd/efef\x07\x1b]12;rgb:fefe/dcdc/baba\x07"
    );
    assert_eq!(
        answered(b"\x1b]11;?;?\x07"),
        "\x1b]11;rgb:abab/cdcd/efef\x07\x1b]12;rgb:fefe/dcdc/baba\x07"
    );
    assert_eq!(
        answered(b"\x1b]10;#000000;?\x07"),
        "\x1b]11;rgb:abab/cdcd/efef\x07",
        "the foreground is set, and the background asked"
    );
}

#[test]
fn a_question_past_the_cursors_color_is_answered_nothing_and_said_by_its_kind() {
    assert_eq!(
        answered_and_said(b"\x1b]12;?;?;?\x07"),
        (
            "\x1b]12;rgb:fefe/dcdc/baba\x07".to_owned(),
            vec![unasked("PastTheCursor")]
        )
    );
}

// Each with a secret where a program could put one: what is said
// names the kind and holds no byte of the OSC.
#[test]
fn a_question_that_is_not_well_formed_is_answered_nothing_and_said_by_its_kind_alone() {
    for (payload, why) in [
        ("11", "NoQuestion"),
        ("11;", "NoQuestion"),
        ("11;SECRET", "NoQuestion"),
        ("11;??", "NoQuestion"),
        ("11;?SECRET", "NoQuestion"),
        ("11; ?", "NoQuestion"),
        ("10;#123456", "NoQuestion"),
        ("12;rgb:12/34/56", "NoQuestion"),
        ("4;1;SECRET", "NoQuestion"),
        ("4;1;#123456", "NoQuestion"),
        ("4;256;?", "NoNumber"),
        ("4;1000;?", "NoNumber"),
        ("4;-1;?", "NoNumber"),
        ("4;+1;?", "NoNumber"),
        ("4;1.0;?", "NoNumber"),
        ("4;0x1;?", "NoNumber"),
        ("4; 1;?", "NoNumber"),
        ("4;;?", "NoNumber"),
        ("4;SECRET;?", "NoNumber"),
        ("4;\u{661};?", "NoNumber"),
        ("4", "NotInPairs"),
        ("4;", "NotInPairs"),
        ("4;1", "NotInPairs"),
        ("4;?", "NotInPairs"),
        ("4;1;?;2", "NotInPairs"),
        ("4;1;?;SECRET", "NotInPairs"),
    ] {
        for end in ["\x07", "\x1b\\"] {
            assert_eq!(
                answered_and_said(format!("\x1b]{payload}{end}").as_bytes()),
                (String::new(), vec![unasked(why)]),
                "{payload:?}"
            );
        }
    }
}

// A pair is read by itself: one that sets a color, or names no
// number, costs the pairs beside it nothing.
#[test]
fn a_pair_that_asks_nothing_leaves_the_pairs_beside_it_answered() {
    assert_eq!(
        answered_and_said(b"\x1b]4;0;?;1;#123456;999;?;15;?\x07"),
        (
            "\x1b]4;0;rgb:0101/2121/4141\x07\x1b]4;15;rgb:f1f1/c6c6/f5f5\x07".to_owned(),
            vec![unasked("NoQuestion"), unasked("NoNumber")]
        )
    );
}

// Each is another OSC, or none: a title, a shell's mark, a color
// taken back, xterm's colors past the cursor's, and codes that are
// 4 or 11 only to someone who reads them as numbers.
#[test]
fn an_osc_that_names_no_color_flux_has_is_answered_nothing_and_nothing_is_said() {
    for payload in [
        "", "?", "2;?", "0;11;?", "133;A", "13;?", "14;?", "19;?", "104", "104;1", "110", "111",
        "112", "04;1;?", "011;?", "+11;?", " 11;?", "11 ;?", "1;1;?", "41;1;?",
    ] {
        assert_eq!(
            answered_and_said(format!("\x1b]{payload}\x07").as_bytes()),
            (String::new(), Vec::new()),
            "{payload:?}"
        );
    }
}

// The number answered is the one read, never the digits written:
// nothing a program wrote is sent back to it, where its shell would
// read it as typed.
#[test]
fn nothing_a_program_wrote_is_sent_back_in_an_answer() {
    assert_eq!(
        answered(b"\x1b]4;007;?\x07"),
        "\x1b]4;7;rgb:7171/6e6e/9595\x07"
    );
    assert_eq!(
        answered(b"\x1b]4;0000000000000000000000255;?\x07"),
        "\x1b]4;255;rgb:eeee/eeee/eeee\x07"
    );
    let questions: [&[u8]; 6] = [
        b"\x1b]11;?;SECRET\x07",
        b"\x1b]10;SECRET;?\x07",
        b"\x1b]4;1;?;2;SECRET;3;?\x07",
        b"\x1b]4;1;?;SECRET;?\x07",
        b"\x1b]11;?\x1b\\SECRET",
        b"\x1b]11;\xff\xfe;?\x07",
    ];
    for question in questions {
        let answer = answered(question);
        assert!(!answer.is_empty(), "{question:?} asks something");
        assert!(!answer.contains("SECRET"), "{answer:?}");
        for part in answer.split_inclusive(['\x07', '\\']) {
            let color = part
                .trim_start_matches("\x1b]")
                .trim_end_matches(['\x07', '\\'])
                .trim_end_matches('\x1b');
            assert!(
                color
                    .bytes()
                    .all(|byte| byte.is_ascii_hexdigit() || b";rgb:/".contains(&byte)),
                "{part:?}"
            );
        }
    }
}

// What is drawn is the theme's, whatever a program set: so that is
// what it is told.
#[test]
fn a_program_that_set_a_color_itself_is_still_answered_the_palettes() {
    let mut terminal = terminal();
    assert_eq!(
        terminal.feed(b"\x1b]10;#ffffff\x07\x1b]11;rgb:00/00/00\x07\x1b]12;#ff0000\x07"),
        b""
    );
    assert_eq!(terminal.feed(b"\x1b]4;1;#00ff00;232;rgb:ff/ff/ff\x07"), b"");
    assert_eq!(
        text(terminal.feed(b"\x1b]10;?;?;?\x07\x1b]4;1;?;232;?\x07")),
        "\x1b]10;rgb:1212/3434/5656\x07\x1b]11;rgb:abab/cdcd/efef\x07\x1b]12;rgb:fefe/dcdc/baba\x07\x1b]4;1;rgb:1111/2c2c/4d4d\x07\x1b]4;232;rgb:0808/0808/0808\x07"
    );
    assert_eq!(terminal.feed(b"\x1b]104\x07\x1b]110\x07\x1b]111\x07"), b"");
    assert_eq!(
        text(terminal.feed(b"\x1b]11;?\x07")),
        "\x1b]11;rgb:abab/cdcd/efef\x07"
    );
}

// A theme may work a color out, and such a one need be no whole
// byte a channel: it is answered as its nearest, which is how it is
// written as "#rrggbb".
#[test]
fn a_channel_is_answered_as_its_nearest_byte_said_twice() {
    let palette = Palette::new(FOREGROUND, Color::new(0.5, 0.0, 1.0, 0.25));
    let mut terminal = Terminal::new(SIZE, TerminalSetup::new(palette));
    assert_eq!(
        text(terminal.feed(b"\x1b]11;?\x07")),
        "\x1b]11;rgb:8080/0000/ffff\x07"
    );
}

const PLACE_COLOR_AND_WHAT: &[u8] = b"ab\x1b[6n\x1b]11;?\x07\x1b[c\x1b]4;232;?\x1b\\\x1b[5n";
const PLACE_COLOR_AND_WHAT_ANSWERED: &str =
    "\x1b[1;3R\x1b]11;rgb:abab/cdcd/efef\x07\x1b[?6c\x1b]4;232;rgb:0808/0808/0808\x1b\\\x1b[0n";

// The cursor's place, a color, what the terminal is, another color
// and that the terminal is well: a program reads the answers in the
// order it asked.
#[test]
fn a_colors_answer_leaves_in_its_place_among_the_screens_own() {
    assert_eq!(
        answered(PLACE_COLOR_AND_WHAT),
        PLACE_COLOR_AND_WHAT_ANSWERED
    );
}

// The terminal's name and version (`CSI > q`) are the screen's own
// answer, as its place and its state are, and leave in their place
// among the others however the question is cut.
#[test]
fn the_terminals_name_is_answered_in_its_place_wherever_the_bytes_are_split() {
    let asked = b"\x1b]11;?\x07\x1b[>q\x1b[5n";
    let expected = format!(
        "\x1b]11;rgb:abab/cdcd/efef\x07\x1bP>|Flux {}\x1b\\\x1b[0n",
        env!("CARGO_PKG_VERSION")
    );
    assert_eq!(answered(asked), expected);
    let mut a_byte_a_feed = terminal();
    let mut answers = Vec::new();
    for byte in asked {
        answers.extend(a_byte_a_feed.feed(&[*byte]));
    }
    assert_eq!(text(answers), expected);
}

#[test]
fn the_answers_are_in_the_order_asked_wherever_the_bytes_are_split() {
    let mut a_byte_a_feed = terminal();
    let mut answers = Vec::new();
    for byte in PLACE_COLOR_AND_WHAT {
        answers.extend(a_byte_a_feed.feed(&[*byte]));
    }
    assert_eq!(text(answers), PLACE_COLOR_AND_WHAT_ANSWERED);
    for at in 1..PLACE_COLOR_AND_WHAT.len() {
        let (first, rest) = PLACE_COLOR_AND_WHAT.split_at(at);
        let mut terminal = terminal();
        let mut in_two = terminal.feed(first);
        in_two.extend(terminal.feed(rest));
        assert_eq!(text(in_two), PLACE_COLOR_AND_WHAT_ANSWERED, "split at {at}");
    }
}

#[test]
fn a_question_split_across_two_feeds_is_answered_by_the_feed_that_ends_it() {
    let mut terminal = terminal();
    assert_eq!(terminal.feed(b"\x1b]11"), b"");
    assert_eq!(terminal.feed(b";?"), b"");
    assert_eq!(
        text(terminal.feed(b"\x07")),
        "\x1b]11;rgb:abab/cdcd/efef\x07"
    );
    assert_eq!(
        terminal.feed(b"\x1b]12;?\x1b"),
        b"\x1b]12;rgb:fefe/dcdc/baba\x1b\\"
    );
    assert_eq!(terminal.feed(b"\\"), b"");
}

// The library sends its own word of a color's question to the
// screen's listener, which leaves it: each question is answered
// here, from its OSC, and nowhere else.
#[test]
fn a_question_is_answered_once() {
    for question in ["10;?", "11;?", "12;?", "4;1;?"] {
        let answer = answered(format!("\x1b]{question}\x07").as_bytes());
        assert_eq!(answer.matches("\x1b]").count(), 1, "{answer:?}");
        assert_eq!(answer.matches("rgb:").count(), 1, "{answer:?}");
        assert_eq!(answer.matches('\x07').count(), 1, "{answer:?}");
    }
}

// The parser tells an OSC cut short as one ended by ST, and the
// library reads it so: a question cut short by a cancel, or by the
// escape of another sequence, is answered as one that ended.
#[test]
fn a_question_cut_short_is_answered_as_one_ended_by_st() {
    assert_eq!(
        answered(b"\x1b]11;?\x18"),
        "\x1b]11;rgb:abab/cdcd/efef\x1b\\"
    );
    assert_eq!(
        answered(b"\x1b]11;?\x1b[5n"),
        "\x1b]11;rgb:abab/cdcd/efef\x1b\\\x1b[0n"
    );
}

#[test]
fn a_question_changes_nothing_on_the_screen() {
    let mut terminal = terminal();
    drop(terminal.latest());
    drop(terminal.feed(b"ab"));
    let before = terminal.latest().frame;
    assert_ne!(terminal.feed(b"\x1b]11;?\x07\x1b]4;1;?\x07"), b"");
    let after = terminal.latest().frame;
    assert_eq!(after, before, "the same rows, and the cursor where it was");
}

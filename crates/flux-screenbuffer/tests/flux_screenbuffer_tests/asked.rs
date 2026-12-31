use flux_screenbuffer::{Happened, ScreenBuffer};

use crate::helpers::{happened, screen};

// Every question a program can put to the terminal that Flux knows of,
// and what it is answered: the list `COMPATIBILITY.md` is written
// from. A row that changes here is a change in what Flux tells a
// program it is, and the page changes with it.

// What is answered, as text: an answer is all ASCII.
fn answers(screen: &mut ScreenBuffer, bytes: &[u8]) -> Vec<String> {
    happened(screen, bytes)
        .into_iter()
        .filter_map(|one| match one {
            Happened::Replied(answer) => {
                Some(String::from_utf8(answer).expect("an answer is text"))
            }
            _ => None,
        })
        .collect()
}

fn answered(bytes: &[u8]) -> Vec<String> {
    answers(&mut screen(20, 4), bytes)
}

// What a mode asked about is answered as.
const SET: u8 = 1;
const NOT_SET: u8 = 2;

// The private modes a program can set, each with whether a new
// screen has it set. Asked (`CSI ? n $ p`), each says 1 for set and 2
// for not, and says the other once the program has changed it.
const MODES_A_PROGRAM_SETS: [(u16, bool, &str); 14] = [
    (1, false, "the arrow keys as an application reads them"),
    (6, false, "rows counted from the scroll region's top"),
    (7, true, "a line that reaches the edge wraps"),
    (12, false, "the cursor blinks"),
    (25, true, "the cursor is shown"),
    (1000, false, "the mouse: clicks"),
    (1002, false, "the mouse: drags"),
    (1003, false, "the mouse: every move"),
    (1004, false, "told when the window gains or loses focus"),
    (1005, false, "the mouse in UTF-8"),
    (1006, false, "the mouse in SGR form"),
    (
        1007,
        true,
        "the wheel as arrow keys on the alternate screen",
    ),
    (1049, false, "the alternate screen"),
    (2004, false, "a paste is bracketed"),
];

#[test]
fn each_mode_a_program_sets_is_answered_as_it_stands_and_as_the_program_leaves_it() {
    for (mode, at_first, what) in MODES_A_PROGRAM_SETS {
        let ask = format!("\x1b[?{mode}$p");
        let says = |set: bool| {
            vec![format!(
                "\x1b[?{mode};{}$y",
                if set { SET } else { NOT_SET }
            )]
        };
        let mut screen = screen(20, 4);
        assert_eq!(
            answers(&mut screen, ask.as_bytes()),
            says(at_first),
            "{what}"
        );
        let set = format!("\x1b[?{mode}h{ask}");
        assert_eq!(
            answers(&mut screen, set.as_bytes()),
            says(true),
            "{what}, set"
        );
        let reset = format!("\x1b[?{mode}l{ask}");
        assert_eq!(
            answers(&mut screen, reset.as_bytes()),
            says(false),
            "{what}, reset"
        );
    }
}

// Synchronized output is answered 2, "there, and not set", which is
// what a program asks to learn: that Flux has it. It is answered 2
// while a batch is open as well, where other terminals say 1: the
// library answers for it and is not told of a batch. No program is
// known to ask in the middle of its own batch.
#[test]
fn synchronized_output_is_answered_as_there_and_not_set_even_inside_a_batch() {
    let mut screen = screen(20, 4);
    assert_eq!(answers(&mut screen, b"\x1b[?2026$p"), ["\x1b[?2026;2$y"]);
    assert_eq!(
        answers(&mut screen, b"\x1b[?2026h\x1b[?2026$p"),
        ["\x1b[?2026;2$y"]
    );
    assert_eq!(
        answers(&mut screen, b"\x1b[?2026l\x1b[?2026$p"),
        ["\x1b[?2026;2$y"]
    );
}

// The two modes that are not private (`CSI n $ p`): insert, and a
// line feed that is a new line too.
#[test]
fn the_two_public_modes_are_answered_as_they_stand() {
    for mode in [4_u16, 20] {
        let ask = format!("\x1b[{mode}$p");
        let mut screen = screen(20, 4);
        assert_eq!(
            answers(&mut screen, ask.as_bytes()),
            [format!("\x1b[{mode};2$y")]
        );
        let set = format!("\x1b[{mode}h{ask}");
        assert_eq!(
            answers(&mut screen, set.as_bytes()),
            [format!("\x1b[{mode};1$y")]
        );
    }
}

// Modes other terminals have and Flux does not, each answered 0,
// "not known": the screen in reverse, the old mouse forms, the mouse
// in pixels, width by grapheme cluster, word of a light or dark
// theme, a new size told in the stream, and Windows' own input mode.
#[test]
fn a_mode_flux_does_not_have_is_answered_as_not_known() {
    for mode in [
        5_u16, 9, 47, 1001, 1015, 1016, 1047, 1048, 2027, 2031, 2048, 9001,
    ] {
        assert_eq!(
            answered(format!("\x1b[?{mode}$p").as_bytes()),
            [format!("\x1b[?{mode};0$y")],
            "{mode}"
        );
    }
    assert_eq!(answered(b"\x1b[2$p"), ["\x1b[2;0$y"]);
}

// What the terminal is and where things are, each with its one
// answer on a screen of 20 by 4 that nobody has told its pixels.
#[test]
fn each_question_of_what_the_terminal_is_has_its_one_answer() {
    let name = format!("\x1bP>|Flux {}\x1b\\", env!("CARGO_PKG_VERSION"));
    let questions: [(&[u8], &str, &str); 9] = [
        (b"\x1b[c", "\x1b[?6c", "what it is (DA1): a VT102"),
        (b"\x1b[0c", "\x1b[?6c", "the same, with its 0 written"),
        (b"\x1bZ", "\x1b[?6c", "the same, the old way (DECID)"),
        (
            b"\x1b[>c",
            "\x1b[>0;2600;1c",
            "which one (DA2): the library's version",
        ),
        (b"\x1b[>q", &name, "its name and version (XTVERSION)"),
        (b"\x1b[5n", "\x1b[0n", "whether it is well"),
        (b"\x1b[6n", "\x1b[1;1R", "where the cursor is"),
        (b"\x1b[18t", "\x1b[8;4;20t", "its size in cells"),
        (
            b"\x1b[14t",
            "\x1b[4;0;0t",
            "its size in pixels, not known here",
        ),
    ];
    for (question, answer, what) in questions {
        assert_eq!(answered(question), [answer], "{what}");
    }
}

// Questions Flux gives no answer to, which a program reads as "not
// here" once it has waited: a third way of asking what the terminal
// is, the cursor's place with its page, a printer, the Kitty keyboard
// (off until Flux has it), modifyOtherKeys, one cell's pixels, the
// screen's size in cells as a whole display, the title (never: it is
// a program's text sent back as if typed), a setting asked by name
// (DECRQSS), a terminfo entry (XTGETTCAP), Kitty's graphics, and
// whether the theme is light or dark.
#[test]
fn a_question_flux_does_not_answer_gets_nothing() {
    let questions: [&[u8]; 12] = [
        b"\x1b[=c",
        b"\x1b[?6n",
        b"\x1b[?15n",
        b"\x1b[?u",
        b"\x1b[?4m",
        b"\x1b[16t",
        b"\x1b[19t",
        b"\x1b[21t",
        b"\x1bP$qm\x1b\\",
        b"\x1bP+q544e\x1b\\",
        b"\x1b_Gi=1,a=q;\x1b\\",
        b"\x1b[?996n",
    ];
    for question in questions {
        assert_eq!(
            answered(question),
            Vec::<String>::new(),
            "{:?}",
            String::from_utf8_lossy(question)
        );
    }
}

// The keys of a box that holds several lines, each by what it leaves.

use flux_history::History;
use flux_input::{KeyInput, Modifiers, NamedKey};
use flux_testscene::{named, typed};
use flux_views::{BoxKey, BoxPaste, InputBox};

use crate::box_rows::holding;

const NONE: Modifiers = Modifiers {
    shift: false,
    control: false,
    alt: false,
    super_key: false,
};
const CTRL: Modifiers = Modifiers {
    control: true,
    ..NONE
};
const SHIFT: Modifiers = Modifiers {
    shift: true,
    ..NONE
};

fn presses(input_box: &mut InputBox, key: &KeyInput, held: Modifiers) -> BoxKey {
    input_box.key(key, held, &History::new(), 40)
}

// The text, with the caret at the bar in it.
fn at(marked: &str) -> InputBox {
    let (before, after) = marked.split_once('|').expect("a bar");
    let mut input_box = holding(&[before, after].concat());
    for _ in after.chars() {
        presses(&mut input_box, &named(NamedKey::ArrowLeft), NONE);
    }
    input_box
}

fn shown(input_box: &InputBox) -> String {
    let mut marked = input_box.clone();
    assert!(marked.composed("|"));
    marked.text().to_owned()
}

#[test]
fn a_key_goes_over_line_ends_or_keeps_to_the_line_the_caret_is_in() {
    let key = |name| named(name);
    for (before, pressed, held, after) in [
        ("ab\n|cd", key(NamedKey::ArrowLeft), NONE, "ab|\ncd"),
        ("ab|\ncd", key(NamedKey::ArrowRight), NONE, "ab\n|cd"),
        ("ab\n|cd", key(NamedKey::Backspace), NONE, "ab|cd"),
        ("ab|\ncd", key(NamedKey::Delete), NONE, "ab|cd"),
        ("ab|\ncd", typed("d"), CTRL, "ab|cd"),
        ("ab\ncd|e\nf", key(NamedKey::Home), NONE, "ab\n|cde\nf"),
        ("ab\ncd|e\nf", key(NamedKey::End), NONE, "ab\ncde|\nf"),
        ("ab\ncd|e\nf", typed("a"), CTRL, "ab\n|cde\nf"),
        ("ab\ncd|e\nf", typed("e"), CTRL, "ab\ncde|\nf"),
        ("ab\ncd|e\nf", typed("k"), CTRL, "ab\ncd|\nf"),
        ("ab\ncd|\nf", typed("k"), CTRL, "ab\ncd|f"),
        ("ab\n|\nf", typed("k"), CTRL, "ab\n|f"),
        ("ab\ncd|e\nf", typed("u"), CTRL, "ab\n|e\nf"),
        ("ab\ncd e|\nf", typed("w"), CTRL, "ab\ncd |\nf"),
        ("ab\n\t|cd", typed("w"), CTRL, "|cd"),
        ("ab\ncd|", key(NamedKey::Backspace), CTRL, "|"),
        ("ab|cd", key(NamedKey::Enter), SHIFT, "ab\n|cd"),
        ("|", key(NamedKey::Enter), SHIFT, "\n|"),
    ] {
        let mut input_box = at(before);
        let did = presses(&mut input_box, &pressed, held);
        assert_eq!(did, BoxKey::Edited, "{before:?} {pressed:?}");
        assert_eq!(shown(&input_box), after, "{before:?} {pressed:?}");
    }
    for (before, pressed, held) in [
        ("ab\n|cd", key(NamedKey::Home), NONE),
        ("ab|\ncd", key(NamedKey::End), NONE),
        ("ab\n|cd", typed("u"), CTRL),
        ("ab\ncd|", typed("k"), CTRL),
        ("ab\ncd|", key(NamedKey::ArrowRight), NONE),
        ("|ab\ncd", key(NamedKey::ArrowLeft), NONE),
    ] {
        let mut input_box = at(before);
        let did = presses(&mut input_box, &pressed, held);
        assert_eq!(did, BoxKey::Nothing, "{before:?} {pressed:?}");
        assert_eq!(shown(&input_box), before);
    }
}

// The line is what lies between two line ends, however it is wrapped.
#[test]
fn home_and_end_go_by_the_line_and_not_the_row() {
    let long = "x".repeat(100);
    let mut input_box = at(&format!("a\n{long}|{long}\nb"));
    presses(&mut input_box, &named(NamedKey::Home), NONE);
    assert_eq!(shown(&input_box), format!("a\n|{long}{long}\nb"));
    presses(&mut input_box, &named(NamedKey::End), NONE);
    assert_eq!(shown(&input_box), format!("a\n{long}{long}|\nb"));
}

// As in the old Flux: whatever else is held with Shift.
#[test]
fn enter_runs_all_of_it_and_with_shift_ends_a_line() {
    let mut input_box = at("one|\ntwo");
    let enter = named(NamedKey::Enter);
    assert_eq!(presses(&mut input_box, &enter, NONE), BoxKey::Submit);
    assert_eq!(input_box.text(), "one\ntwo");
    for others in [
        SHIFT,
        Modifiers {
            control: true,
            ..SHIFT
        },
        Modifiers { alt: true, ..SHIFT },
    ] {
        assert_eq!(presses(&mut input_box, &enter, others), BoxKey::Edited);
    }
    assert_eq!(shown(&input_box), "one\n\n\n|\ntwo");
}

#[test]
fn a_paste_keeps_its_line_ends_and_tabs_and_drops_other_control_characters() {
    let mut input_box = at("a|b");
    let did = input_box.paste("1\r\n2\r3\n\t4\u{1b}[m\u{7f}\u{2028}5\n");
    assert_eq!(did, BoxPaste::Edited);
    assert_eq!(shown(&input_box), "a1\n2\n3\n\t4[m\u{2028}5\n|b");
}

#[test]
fn no_key_types_a_tab_or_a_line_end() {
    let mut input_box = at("a|");
    for (key, text) in [
        (NamedKey::F5, "\t"),
        (NamedKey::F5, "\n"),
        (NamedKey::F5, "\r"),
    ] {
        let with_its_text = KeyInput {
            text: Some(text.to_owned()),
            ..named(key)
        };
        let did = presses(&mut input_box, &with_its_text, NONE);
        assert_eq!((did, input_box.text()), (BoxKey::Nothing, "a"));
    }
}

#[test]
fn what_the_shell_hands_back_keeps_its_lines_and_goes_before_the_text() {
    let mut input_box = at("c|d");
    assert!(input_box.put_in_front("a\n\tb"));
    assert_eq!(shown(&input_box), "a\n\tbc|d");
}

const MOST: usize = 64 * 1024;

#[test]
fn a_paste_that_would_be_more_than_the_most_puts_in_nothing_and_no_key_goes_past_it() {
    let mut input_box = holding(&"x".repeat(MOST - 3));
    assert_eq!(input_box.paste("\u{6f22}y"), BoxPaste::TooLong);
    assert_eq!(input_box.text().len(), MOST - 3);
    // By what goes in: a line's end is one, and a control character none.
    assert_eq!(input_box.paste("a\r\nb\u{7}"), BoxPaste::Edited);
    assert_eq!(input_box.text().len(), MOST);
    let full = input_box.text().to_owned();
    for (key, held) in [(typed("y"), NONE), (named(NamedKey::Enter), SHIFT)] {
        assert_eq!(presses(&mut input_box, &key, held), BoxKey::Nothing);
    }
    assert!(!input_box.composed("y"));
    assert_eq!(input_box.text(), full);
    let enter = named(NamedKey::Enter);
    assert_eq!(presses(&mut input_box, &enter, NONE), BoxKey::Submit);
    let back = named(NamedKey::Backspace);
    assert_eq!(presses(&mut input_box, &back, NONE), BoxKey::Edited);
    assert_eq!(presses(&mut input_box, &typed("y"), NONE), BoxKey::Edited);
}

// Each is within the most, and both are a person's.
#[test]
fn what_is_handed_back_goes_in_before_however_much_there_is() {
    let mut input_box = holding(&"x".repeat(MOST));
    assert!(input_box.put_in_front(&"y".repeat(MOST)));
    assert_eq!(input_box.text().len(), 2 * MOST);
    let more = presses(&mut input_box, &typed("z"), NONE);
    assert_eq!(more, BoxKey::Nothing);
    let back = named(NamedKey::Backspace);
    assert_eq!(presses(&mut input_box, &back, NONE), BoxKey::Edited);
    assert_eq!(input_box.text().len(), 2 * MOST - 1);
}

// Bytes of the line, and what is put in their place.
#[test]
fn a_part_of_the_text_is_replaced_as_one_edit_with_the_caret_after_it() {
    for (before, over, by, after) in [
        ("ls fo|", 3..5, "foo.txt", "ls foo.txt|"),
        ("ls fo| x", 3..5, "foo", "ls foo| x"),
        ("|ab\ncd", 1..4, "\u{e9}\n\n", "a\u{e9}\n\n|d"),
        ("ab|", 0..2, "", "|"),
        ("ab|", 1..1, "x", "ax|b"),
        ("|ab", 0..1, "a", "a|b"),
    ] {
        let mut input_box = at(before);
        assert!(input_box.replace(over, by), "{before:?}");
        assert_eq!(shown(&input_box), after, "{before:?}");
    }
    let mut input_box = at("ab|");
    assert!(!input_box.replace(1..2, "b"), "it is as it was");
    assert!(!input_box.replace(0..1, "a\u{1b}"), "no box holds that");
    assert_eq!(shown(&input_box), "ab|");
}

#[test]
fn what_would_be_more_than_a_box_holds_replaces_nothing() {
    let most = flux_history::MOST_COMMAND_BYTES;
    let mut input_box = holding(&"a".repeat(most));
    assert!(!input_box.replace(0..1, "bc"));
    assert!(input_box.replace(0..2, "bc"));
    assert_eq!(input_box.text().len(), most);
    assert_eq!(input_box.caret(), 2);
}

#[test]
fn bytes_that_are_no_part_of_the_text_are_logged_and_replace_nothing() {
    let mut input_box = holding("\u{e9}b");
    for over in [0..1, 2..9] {
        let (is_edited, lines) = flux_testlog::logged(|| input_box.replace(over, "x"));
        assert!(!is_edited);
        assert_eq!(lines.len(), 1, "{lines:?}");
    }
    assert_eq!(input_box.text(), "\u{e9}b");
}

#[test]
fn a_tab_by_itself_asks_for_the_word_to_be_completed_and_changes_nothing() {
    let mut input_box = at("ls f|o");
    // It comes with the character it types.
    let tab = KeyInput {
        text: Some("\t".to_owned()),
        ..named(NamedKey::Tab)
    };
    assert_eq!(presses(&mut input_box, &tab, NONE), BoxKey::Completes);
    for held in [SHIFT, CTRL] {
        assert_eq!(presses(&mut input_box, &tab, held), BoxKey::Nothing);
    }
    assert_eq!(shown(&input_box), "ls f|o");
    assert!(input_box.compose(&flux_input::Composing {
        text: "x".to_owned(),
        marked: None,
    }));
    assert_eq!(presses(&mut input_box, &tab, NONE), BoxKey::Nothing);
}

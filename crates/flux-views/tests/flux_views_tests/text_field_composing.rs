use std::ops::Range;

use flux_drawlist::{DrawList, Icon};
use flux_input::{Composing, Modifiers, NamedKey};
use flux_math::Rect;
use flux_testlog::logged;
use flux_testscene::{Given, given, named, typed};
use flux_views::{Answer, Hit, SidebarHit, TextField, View as _};

use crate::helpers::AsContext as _;

// Its words start at 28 and have 163 points; a character of the
// made-up measure is 6.5 wide, and the words' box ends at 59.45.
const BOUNDS: Rect = Rect::new(8.0, 34.0, 183.0, 34.0);
const PLACEHOLDER: &str = "Search tabs...";
const FOOT: f32 = 59.45;
const NONE: Modifiers = Modifiers {
    shift: false,
    control: false,
    alt: false,
    super_key: false,
};
const CMD: Modifiers = Modifiers {
    super_key: true,
    ..NONE
};

// With the keys, holding `text`, the caret `back` characters from
// its end.
fn holding(text: &str, back: usize) -> TextField {
    let mut field = TextField::new(Icon::Search, PLACEHOLDER, Hit::Sidebar(SidebarHit::Search));
    assert!(field.focus());
    field.insert(text);
    for _ in 0..back {
        field.move_left();
    }
    field
}

fn composing(text: &str, marked: Option<Range<usize>>) -> Composing {
    Composing {
        text: text.to_owned(),
        marked,
    }
}

// A dead key's accent, the input method's caret after it.
fn accent() -> Composing {
    composing("´", Some(2..2))
}

fn drawn(field: &TextField, given: &Given) -> DrawList {
    let mut list = DrawList::new();
    field.draw(BOUNDS, given.context(None), &mut list);
    list
}

fn said(field: &TextField) -> Vec<(String, f32)> {
    drawn(field, &given())
        .texts()
        .map(|text| (text.content.clone(), text.origin.x))
        .collect()
}

// The default theme's caret is the color of its text, so the two
// are told apart by shape: the caret is the one tall rect, and a
// line under text being composed is thin, in the text's color, at
// the foot of the words' box.
fn is_caret(rect: Rect) -> bool {
    rect.size.height > 2.0
}

// Each line under text being composed: from where to where, and
// how thick.
fn lines_under(field: &TextField) -> Vec<(f32, f32, f32)> {
    let given = given();
    drawn(field, &given)
        .rects()
        .filter(|&(rect, _)| !is_caret(rect))
        .map(|(rect, color)| {
            assert_eq!(color, given.theme.ui.input_text);
            assert!((rect.bottom() - FOOT).abs() < 1e-3, "{rect:?}");
            (rect.origin.x, rect.right(), rect.size.height)
        })
        .collect()
}

fn caret(field: &TextField) -> Option<f32> {
    let given = given();
    drawn(field, &given)
        .rects()
        .find(|&(rect, _)| is_caret(rect))
        .map(|(rect, color)| {
            assert_eq!(color, given.theme.cursor);
            rect.origin.x
        })
}

fn area(field: &TextField) -> Option<Rect> {
    field.caret_area(BOUNDS, given().context(None))
}

#[test]
fn text_being_composed_is_shown_at_the_caret_with_a_line_under_it_and_is_not_typed() {
    let mut field = holding("flx", 1);
    assert!(field.compose(&accent()));
    assert_eq!(field.text(), "flx", "none of it is the field's text");
    assert_eq!(
        said(&field),
        [("fl´".to_owned(), 28.0), ("x".to_owned(), 47.5)]
    );
    assert_eq!(lines_under(&field), [(41.0, 47.5, 1.0)]);
    assert_eq!(caret(&field), Some(48.5), "after it, as the method says");
}

#[test]
fn composed_text_goes_in_at_the_caret_and_nothing_is_being_composed() {
    let mut field = holding("flx", 1);
    assert!(field.compose(&accent()));
    assert!(field.compose(&Composing::ended()));
    assert!(field.composed("é"));
    assert_eq!(field.text(), "fléx");
    assert_eq!(
        said(&field),
        [("flé".to_owned(), 28.0), ("x".to_owned(), 47.5)]
    );
    assert_eq!(lines_under(&field), []);
}

// winit sends an empty one before each commit; were one to go
// missing, what was being composed must not stay beside what it
// became.
#[test]
fn composed_text_takes_the_place_of_what_was_being_composed() {
    let mut field = holding("", 0);
    assert!(field.compose(&accent()));
    assert!(field.composed("é"));
    assert_eq!(field.text(), "é");
    assert_eq!(said(&field), [("é".to_owned(), 28.0)]);
    assert_eq!(lines_under(&field), []);
}

#[test]
fn composing_with_no_text_ends_it_and_leaves_the_field_as_it_was() {
    let mut field = holding("ab", 0);
    let before = drawn(&field, &given());
    assert!(field.compose(&accent()));
    assert!(field.compose(&Composing::ended()));
    assert!(!field.compose(&Composing::ended()), "it had ended");
    assert_eq!(drawn(&field, &given()), before);
    assert_eq!(field.text(), "ab");
}

#[test]
fn a_later_composing_takes_the_earlier_ones_place() {
    let mut field = holding("", 0);
    assert!(field.compose(&composing("a", Some(1..1))));
    assert!(field.compose(&composing("a b", Some(3..3))));
    assert!(!field.compose(&composing("a b", Some(3..3))), "the same");
    assert_eq!(said(&field), [("a b".to_owned(), 28.0)]);
    assert_eq!(lines_under(&field), [(28.0, 47.5, 1.0)]);
    assert_eq!(field.text(), "");
}

#[test]
fn while_composing_an_empty_field_shows_no_placeholder() {
    let mut field = holding("", 0);
    assert!(field.compose(&accent()));
    assert_eq!(said(&field), [("´".to_owned(), 28.0)]);
}

#[test]
fn the_input_methods_caret_inside_the_text_is_where_the_caret_is_drawn() {
    let mut field = holding("", 0);
    assert!(field.compose(&composing("a b", Some(1..1))));
    assert_eq!(
        said(&field),
        [("a".to_owned(), 28.0), (" b".to_owned(), 34.5)]
    );
    assert_eq!(caret(&field), Some(35.5));
    assert_eq!(lines_under(&field), [(28.0, 47.5, 1.0)]);
}

#[test]
fn a_marked_part_has_a_thicker_line_and_there_is_no_caret() {
    let mut field = holding("", 0);
    assert!(field.compose(&composing("にほんご", Some(6..12))));
    assert_eq!(
        lines_under(&field),
        [(28.0, 54.0, 1.0), (41.0, 54.0, 2.0)],
        "all of it, then the part marked"
    );
    assert_eq!(caret(&field), None);
}

#[test]
fn an_input_method_that_shows_no_caret_gets_none() {
    let mut field = holding("ab", 0);
    assert!(field.compose(&composing("c", None)));
    assert_eq!(said(&field), [("abc".to_owned(), 28.0)]);
    assert_eq!(lines_under(&field), [(41.0, 47.5, 1.0)]);
    assert_eq!(caret(&field), None);
}

#[test]
fn blur_drops_what_was_being_composed_and_keeps_what_was_typed() {
    let mut field = holding("ab", 0);
    assert!(field.compose(&accent()));
    assert!(field.blur());
    assert!(field.focus());
    assert_eq!(field.text(), "ab");
    assert_eq!(said(&field), [("ab".to_owned(), 28.0)]);
    assert_eq!(lines_under(&field), []);
}

#[test]
fn escape_drops_what_was_being_composed_and_the_field_keeps_the_keys() {
    let mut field = holding("ab", 0);
    assert!(field.compose(&accent()));
    assert_eq!(field.key(&named(NamedKey::Escape), NONE), Answer::Edited);
    assert!(field.focused());
    assert_eq!(field.text(), "ab");
    assert_eq!(lines_under(&field), []);
    assert_eq!(
        field.key(&named(NamedKey::Escape), NONE),
        Answer::Escape,
        "with nothing being composed, Escape is the owner's again"
    );
}

// A key the input method left alone: a modifier's own press on a
// Mac, a chord's key, or a named key it did not want.
#[test]
fn while_composing_no_other_key_is_the_fields() {
    let mut field = holding("ab", 0);
    assert!(field.compose(&accent()));
    let shown = drawn(&field, &given());
    for (key, modifiers) in [
        (typed("c"), NONE),
        (named(NamedKey::Backspace), NONE),
        (named(NamedKey::Backspace), CMD),
        (named(NamedKey::ArrowLeft), NONE),
        (named(NamedKey::Enter), NONE),
        (named(NamedKey::Shift), NONE),
        (named(NamedKey::Alt), NONE),
    ] {
        assert_eq!(field.key(&key, modifiers), Answer::Nothing, "{key:?}");
    }
    assert_eq!(field.text(), "ab");
    assert_eq!(drawn(&field, &given()), shown, "still being composed");
}

#[test]
fn a_field_without_the_keys_takes_nothing_from_an_input_method() {
    let mut field = holding("ab", 0);
    assert!(field.blur());
    assert!(!field.compose(&accent()));
    assert!(!field.composed("é"));
    assert_eq!(field.text(), "ab");
    assert_eq!(said(&field), [("ab".to_owned(), 28.0)]);
}

#[test]
fn composed_text_keeps_only_what_one_line_holds() {
    let mut field = holding("", 0);
    assert!(field.composed("日\n本"));
    assert_eq!(field.text(), "日本");
    assert!(!field.composed("\n"));
}

#[test]
fn text_composed_at_the_end_of_a_long_line_stays_in_view_with_its_line() {
    let mut field = holding("abcdefghijklmnopqrstuvwxyz0123", 0);
    assert!(field.compose(&composing("日本", Some(6..6))));
    // 24 characters are 156 points, of the 160 beside the caret's room.
    assert_eq!(
        said(&field),
        [("ijklmnopqrstuvwxyz0123日本".to_owned(), 28.0)]
    );
    assert_eq!(lines_under(&field), [(171.0, 184.0, 1.0)]);
}

#[test]
fn a_line_under_text_longer_than_the_field_starts_where_the_words_do() {
    let mut field = holding("", 0);
    let long = "abcdefghijklmnopqrstuvwxyz0123";
    assert!(field.compose(&composing(long, Some(30..30))));
    assert_eq!(lines_under(&field), [(28.0, 184.0, 1.0)]);
}

#[test]
fn without_the_keys_a_field_has_no_caret_area() {
    let mut field = holding("ab", 0);
    assert!(field.blur());
    assert_eq!(area(&field), None);
}

#[test]
fn the_caret_area_is_the_caret_as_drawn() {
    assert_eq!(
        area(&holding("", 0)),
        Some(Rect::new(29.0, 43.0, 1.5, 16.0))
    );
    assert_eq!(
        area(&holding("flux", 2)),
        Some(Rect::new(42.0, 43.0, 1.5, 16.0))
    );
}

// The system opens its list at this area's foot: under where the
// text being composed starts, and not following its end along.
#[test]
fn while_composing_the_caret_area_is_the_text_being_composed() {
    let mut field = holding("fl", 0);
    assert!(field.compose(&composing("a b", Some(3..3))));
    assert_eq!(area(&field), Some(Rect::new(41.0, 43.0, 19.5, 16.0)));
}

#[test]
fn a_marked_part_that_cuts_a_character_is_said_in_the_log_and_drawn_unmarked() {
    let mut field = holding("", 0);
    let (changed, lines) = logged(|| field.compose(&composing("´e", Some(1..1))));
    assert!(changed);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert_eq!(said(&field), [("´e".to_owned(), 28.0)]);
    assert_eq!(lines_under(&field), [(28.0, 41.0, 1.0)]);
    assert_eq!(caret(&field), None);
}

#[test]
fn pasted_text_goes_in_at_the_caret_as_one_line() {
    let mut field = holding("flx", 1);
    assert!(field.paste("u\r\nx a\tb\n"));
    assert_eq!(
        field.text(),
        "flux abx",
        "line ends and the tab are left out"
    );
    assert!(!field.paste("\n"));
    assert!(!field.paste(""));
    assert_eq!(field.text(), "flux abx");
}

#[test]
fn a_paste_ends_what_was_being_composed_and_a_field_without_the_keys_takes_none() {
    let mut field = holding("", 0);
    assert!(field.compose(&accent()));
    assert!(field.paste("ab"));
    assert_eq!(field.text(), "ab");
    assert_eq!(lines_under(&field), []);
    assert!(field.blur());
    assert!(!field.paste("cd"));
    assert_eq!(field.text(), "ab");
}

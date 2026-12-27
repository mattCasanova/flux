use std::ops::Range;

use flux_engine::Router;
use flux_input::{Composed, Composing, Input, KeyInput, Modifiers, NamedKey, Press};
use flux_keys::Action;
use flux_math::Rect;
use flux_testlog::logged;
use flux_testscene::{named, typed};
use flux_window::App as _;

use crate::drive::{
    Drive as _, IN_THE_MAIN_AREA, ON_THE_FIRST_ROW, ON_THE_SEARCH, PLACEHOLDER, chord_of, click,
    flux, in_front, press, said,
};
use crate::engine::{Running, running};

fn composing(text: &str, marked: Option<Range<usize>>) -> Input {
    Input::Composing(Composing {
        text: text.to_owned(),
        marked,
    })
}

// A dead key's accent, the input method's caret after it.
fn accent() -> Input {
    composing("´", Some(2..2))
}

fn ended() -> Input {
    Input::Composing(Composing::ended())
}

fn composed(text: &str) -> Input {
    Input::Composed(Composed {
        text: text.to_owned(),
    })
}

fn searched(router: &Router) -> &str {
    router.sidebar().search().text()
}

fn searching() -> Router {
    let mut router = flux();
    assert!(click(&mut router, ON_THE_SEARCH), "the caret comes");
    router
}

// The default theme's caret is the color of its text: the caret is
// the tall rect in it, and a line under text being composed a thin
// one.
fn rects_in_the_carets_color(router: &Router) -> Vec<Rect> {
    router
        .drawn()
        .rects()
        .filter(|&(_, color)| color == router.theme().cursor)
        .map(|(rect, _)| rect)
        .collect()
}

fn has_caret(router: &Router) -> bool {
    rects_in_the_carets_color(router)
        .iter()
        .any(|rect| rect.size.height > 2.0)
}

fn is_composing(router: &Router) -> bool {
    rects_in_the_carets_color(router)
        .iter()
        .any(|rect| rect.size.height <= 2.0)
}

#[test]
fn composing_then_composed_leaves_the_composed_text_in_the_search_field() {
    let mut router = searching();
    assert!(router.given(composing("ni", Some(2..2))));
    assert_eq!(searched(&router), "", "not typed yet");
    assert_eq!(said(&router), ["ni", "~"], "and shown where it will go");
    assert!(is_composing(&router));
    assert!(router.given(ended()));
    assert!(router.given(composed("你")));
    assert_eq!(searched(&router), "你");
    assert_eq!(said(&router), ["你", "No tab found"]);
    assert!(!is_composing(&router));
}

// What winit 0.30.13 sends on a Mac for Option+e and then e, read
// from its source (`platform_impl/macos/view.rs`): no key press of
// either e, and both key releases but the first, which it holds
// back while text is composed.
#[test]
fn a_dead_key_and_its_letter_type_the_one_character_once() {
    let mut router = searching();
    let option = Modifiers {
        alt: true,
        ..Modifiers::default()
    };
    let release = |key: KeyInput| {
        Input::Key(KeyInput {
            press: Press::Released,
            ..key
        })
    };
    for sent in [
        Input::Key(named(NamedKey::Alt)),
        Input::Modifiers(option),
        accent(),
        release(named(NamedKey::Alt)),
        Input::Modifiers(Modifiers::default()),
    ] {
        let _redrawn = router.given(sent);
    }
    assert_eq!(searched(&router), "", "the accent alone types nothing");
    assert_eq!(said(&router), ["´", "~"]);
    for sent in [ended(), composed("é"), release(typed("e"))] {
        let _redrawn = router.given(sent);
    }
    assert_eq!(searched(&router), "é");
    assert_eq!(said(&router), ["é", "No tab found"]);
    assert!(!is_composing(&router));
}

#[test]
fn a_chord_pressed_while_composing_runs_its_action_and_composing_goes_on() {
    let mut router = searching();
    assert!(router.given(accent()));
    assert!(press(&mut router, chord_of(Action::NewTab)));
    assert_eq!(in_front(&router), [false, true], "a tab opened");
    assert_eq!(searched(&router), "");
    assert!(is_composing(&router));
    assert!(!router.given(Input::Modifiers(Modifiers::default())));
    assert!(router.given(ended()));
    assert!(router.given(composed("é")));
    assert_eq!(searched(&router), "é");
}

#[test]
fn with_nothing_focused_what_an_input_method_sends_goes_nowhere() {
    let mut router = flux();
    let before = router.drawn();
    for sent in [accent(), ended(), composed("é")] {
        assert!(!router.given(sent.clone()), "{sent:?}");
    }
    assert_eq!(searched(&router), "");
    assert_eq!(router.drawn(), before);
    assert_eq!(said(&router), [PLACEHOLDER, "~"]);
}

#[test]
fn escape_while_composing_drops_it_and_a_second_leaves_the_field() {
    let mut router = searching();
    assert!(router.given(Input::Key(typed("a"))));
    assert!(router.given(accent()));
    assert!(router.given(Input::Key(named(NamedKey::Escape))));
    assert!(!is_composing(&router));
    assert!(has_caret(&router), "the keys are still the field's");
    assert_eq!(searched(&router), "a");
    assert!(router.given(Input::Key(named(NamedKey::Escape))));
    assert!(!has_caret(&router));
}

#[test]
fn a_key_that_types_does_nothing_while_text_is_composed() {
    let mut router = searching();
    assert!(router.given(accent()));
    assert!(!router.given(Input::Key(typed("x"))));
    assert!(!router.given(Input::Key(named(NamedKey::Backspace))));
    assert_eq!(searched(&router), "");
    assert!(is_composing(&router));
}

#[test]
fn whatever_takes_the_keys_from_the_field_drops_what_was_being_composed() {
    for elsewhere in [IN_THE_MAIN_AREA, ON_THE_FIRST_ROW] {
        let mut router = searching();
        assert!(router.given(accent()));
        assert!(click(&mut router, elsewhere), "{elsewhere:?}");
        assert!(click(&mut router, ON_THE_SEARCH));
        assert!(!is_composing(&router), "{elsewhere:?}");
        assert_eq!(said(&router), [PLACEHOLDER, "~"]);
    }
    let mut router = searching();
    assert!(router.given(accent()));
    router.act(Action::ToggleSidebar);
    router.act(Action::ToggleSidebar);
    assert!(click(&mut router, ON_THE_SEARCH));
    assert!(!is_composing(&router), "hidden and shown again");
}

fn caret_areas(running: &Running) -> Vec<Rect> {
    running.window.caret_areas.borrow().clone()
}

fn click_on(running: &mut Running, at: flux_math::Point) {
    running.engine.input(Input::PointerMoved(at));
    running.engine.input(crate::drive::LEFT_PRESS);
    running.engine.input(crate::drive::LEFT_RELEASE);
}

const EMPTY_FIELDS_CARET: Rect = Rect::new(63.0, 43.0, 1.5, 16.0);

#[test]
fn the_window_is_told_the_carets_area_when_it_changes_and_not_again() {
    let mut running = running();
    running.engine.input(Input::PointerMoved(IN_THE_MAIN_AREA));
    assert_eq!(caret_areas(&running), [], "nothing has the keys");
    click_on(&mut running, ON_THE_SEARCH);
    assert_eq!(caret_areas(&running), [EMPTY_FIELDS_CARET]);
    running.engine.input(Input::PointerMoved(ON_THE_FIRST_ROW));
    running.engine.input(Input::Key(named(NamedKey::Shift)));
    assert_eq!(caret_areas(&running), [EMPTY_FIELDS_CARET], "not again");
    running.engine.input(Input::Key(typed("f")));
    let after_f = Rect::new(69.5, 43.0, 1.5, 16.0);
    assert_eq!(caret_areas(&running), [EMPTY_FIELDS_CARET, after_f]);
}

#[test]
fn while_text_is_composed_the_window_is_told_where_all_of_it_is() {
    let mut running = running();
    click_on(&mut running, ON_THE_SEARCH);
    running.engine.input(composing("ni", Some(2..2)));
    let under_ni = Rect::new(62.0, 43.0, 13.0, 16.0);
    assert_eq!(caret_areas(&running), [EMPTY_FIELDS_CARET, under_ni]);
    running.engine.input(ended());
    running.engine.input(composed("你"));
    assert_eq!(
        caret_areas(&running).last(),
        Some(&Rect::new(69.5, 43.0, 1.5, 16.0)),
        "the caret again, after what was composed"
    );
}

// The window keeps the last area while nothing has the keys, so a
// caret that comes back where it was is not told again.
#[test]
fn a_caret_that_goes_and_comes_back_where_it_was_is_not_told_again() {
    let mut running = running();
    click_on(&mut running, ON_THE_SEARCH);
    running.engine.input(Input::Key(named(NamedKey::Escape)));
    click_on(&mut running, ON_THE_SEARCH);
    assert_eq!(caret_areas(&running), [EMPTY_FIELDS_CARET]);
}

// At every level: `logged` keeps trace and debug lines too. Each is
// logged as an input, and the line says only how long its text is.
#[test]
fn no_line_of_the_log_holds_what_an_input_method_sent() {
    const SECRET: &str = "s3cret";
    let mut running = running();
    click_on(&mut running, ON_THE_SEARCH);
    for sent in [composing(SECRET, Some(6..6)), ended(), composed(SECRET)] {
        let ((), lines) = logged(|| running.engine.input(sent));
        assert!(
            lines.iter().any(|(_, line)| line.contains("hidden")),
            "the input is logged: {lines:?}"
        );
        for (_, line) in &lines {
            assert!(!line.contains(SECRET), "what was composed is logged");
        }
    }
    let ((), lines) = logged(|| running.engine.draw());
    for (_, line) in &lines {
        assert!(!line.contains(SECRET), "what was composed is logged");
    }
}

use std::ops::Range;

use flux_engine::Switchboard;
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

fn searched(state: &Switchboard) -> &str {
    state.sidebar().search().text()
}

fn searching() -> Switchboard {
    let mut state = flux();
    assert!(click(&mut state, ON_THE_SEARCH), "the caret comes");
    state
}

// The default theme's caret is the color of its text: the caret is
// the tall rect in it, and a line under text being composed a thin
// one.
fn rects_in_the_carets_color(state: &Switchboard) -> Vec<Rect> {
    state
        .drawn()
        .rects()
        .filter(|&(_, color)| color == state.theme().cursor)
        .map(|(rect, _)| rect)
        .collect()
}

fn has_caret(state: &Switchboard) -> bool {
    rects_in_the_carets_color(state)
        .iter()
        .any(|rect| rect.size.height > 2.0)
}

fn is_composing(state: &Switchboard) -> bool {
    rects_in_the_carets_color(state)
        .iter()
        .any(|rect| rect.size.height <= 2.0)
}

#[test]
fn composing_then_composed_leaves_the_composed_text_in_the_search_field() {
    let mut state = searching();
    assert!(state.given(composing("ni", Some(2..2))));
    assert_eq!(searched(&state), "", "not typed yet");
    assert_eq!(said(&state), ["ni", "~"], "and shown where it will go");
    assert!(is_composing(&state));
    assert!(state.given(ended()));
    assert!(state.given(composed("你")));
    assert_eq!(searched(&state), "你");
    assert_eq!(said(&state), ["你", "~"]);
    assert!(!is_composing(&state));
}

// What winit 0.30.13 sends on a Mac for Option+e and then e, read
// from its source (`platform_impl/macos/view.rs`): no key press of
// either e, and both key releases but the first, which it holds
// back while text is composed.
#[test]
fn a_dead_key_and_its_letter_type_the_one_character_once() {
    let mut state = searching();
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
        let _redrawn = state.given(sent);
    }
    assert_eq!(searched(&state), "", "the accent alone types nothing");
    assert_eq!(said(&state), ["´", "~"]);
    for sent in [ended(), composed("é"), release(typed("e"))] {
        let _redrawn = state.given(sent);
    }
    assert_eq!(searched(&state), "é");
    assert_eq!(said(&state), ["é", "~"]);
    assert!(!is_composing(&state));
}

#[test]
fn a_chord_pressed_while_composing_runs_its_action_and_composing_goes_on() {
    let mut state = searching();
    assert!(state.given(accent()));
    assert!(press(&mut state, chord_of(Action::NewTab)));
    assert_eq!(in_front(&state), [false, true], "a tab opened");
    assert_eq!(searched(&state), "");
    assert!(is_composing(&state));
    assert!(!state.given(Input::Modifiers(Modifiers::default())));
    assert!(state.given(ended()));
    assert!(state.given(composed("é")));
    assert_eq!(searched(&state), "é");
}

#[test]
fn with_nothing_focused_what_an_input_method_sends_goes_nowhere() {
    let mut state = flux();
    let before = state.drawn();
    for sent in [accent(), ended(), composed("é")] {
        assert!(!state.given(sent.clone()), "{sent:?}");
    }
    assert_eq!(searched(&state), "");
    assert_eq!(state.drawn(), before);
    assert_eq!(said(&state), [PLACEHOLDER, "~"]);
}

#[test]
fn escape_while_composing_drops_it_and_a_second_leaves_the_field() {
    let mut state = searching();
    assert!(state.given(Input::Key(typed("a"))));
    assert!(state.given(accent()));
    assert!(state.given(Input::Key(named(NamedKey::Escape))));
    assert!(!is_composing(&state));
    assert!(has_caret(&state), "the keys are still the field's");
    assert_eq!(searched(&state), "a");
    assert!(state.given(Input::Key(named(NamedKey::Escape))));
    assert!(!has_caret(&state));
}

#[test]
fn a_key_that_types_does_nothing_while_text_is_composed() {
    let mut state = searching();
    assert!(state.given(accent()));
    assert!(!state.given(Input::Key(typed("x"))));
    assert!(!state.given(Input::Key(named(NamedKey::Backspace))));
    assert_eq!(searched(&state), "");
    assert!(is_composing(&state));
}

#[test]
fn whatever_takes_the_keys_from_the_field_drops_what_was_being_composed() {
    for elsewhere in [IN_THE_MAIN_AREA, ON_THE_FIRST_ROW] {
        let mut state = searching();
        assert!(state.given(accent()));
        assert!(click(&mut state, elsewhere), "{elsewhere:?}");
        assert!(click(&mut state, ON_THE_SEARCH));
        assert!(!is_composing(&state), "{elsewhere:?}");
        assert_eq!(said(&state), [PLACEHOLDER, "~"]);
    }
    let mut state = searching();
    assert!(state.given(accent()));
    state.act(Action::ToggleSidebar);
    state.act(Action::ToggleSidebar);
    assert!(click(&mut state, ON_THE_SEARCH));
    assert!(!is_composing(&state), "hidden and shown again");
}

fn caret_areas(running: &Running) -> Vec<Rect> {
    running.window.caret_areas.borrow().clone()
}

fn click_on(running: &mut Running, at: flux_math::Point) {
    running.engine.input(Input::PointerMoved(at));
    running.engine.input(crate::drive::LEFT_PRESS);
    running.engine.input(crate::drive::LEFT_RELEASE);
}

const EMPTY_FIELDS_CARET: Rect = Rect::new(29.0, 43.0, 1.5, 16.0);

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
    let after_f = Rect::new(35.5, 43.0, 1.5, 16.0);
    assert_eq!(caret_areas(&running), [EMPTY_FIELDS_CARET, after_f]);
}

#[test]
fn while_text_is_composed_the_window_is_told_where_all_of_it_is() {
    let mut running = running();
    click_on(&mut running, ON_THE_SEARCH);
    running.engine.input(composing("ni", Some(2..2)));
    let under_ni = Rect::new(28.0, 43.0, 13.0, 16.0);
    assert_eq!(caret_areas(&running), [EMPTY_FIELDS_CARET, under_ni]);
    running.engine.input(ended());
    running.engine.input(composed("你"));
    assert_eq!(
        caret_areas(&running).last(),
        Some(&Rect::new(35.5, 43.0, 1.5, 16.0)),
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

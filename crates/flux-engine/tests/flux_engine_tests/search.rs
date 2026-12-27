use flux_engine::Router;
use flux_input::{Input, Modifiers, NamedKey};
use flux_keys::{Action, Chord, KeySpec};
use flux_math::{Point, Rect};
use flux_testscene::{named, typed};

use crate::drive::{
    Drive as _, IN_THE_MAIN_AREA, IN_THE_RIGHT_PANE, LEFT_PRESS, ON_THE_EDGE, ON_THE_FIRST_ROW,
    ON_THE_PLUS, ON_THE_SEARCH, ON_THE_WINDOWS_BUTTONS, PLACEHOLDER, chord_of, click, flux, ids,
    in_front, press, said, with_tabs,
};

// Every tab here is in the home folder, which nothing typed here is in.
const NO_TAB: &str = "No tab found";

fn type_key(router: &mut Router, text: &str) -> bool {
    router.given(Input::Key(typed(text)))
}

fn press_named(router: &mut Router, key: NamedKey) -> bool {
    router.given(Input::Key(named(key)))
}

// The search field's caret, told by its color: nothing else is
// drawn as a rect in the cursor's.
fn caret(router: &Router) -> Option<Rect> {
    router
        .drawn()
        .rects()
        .find(|&(_, color)| color == router.theme().cursor)
        .map(|(rect, _)| rect)
}

fn searched(router: &Router) -> &str {
    router.sidebar().search().text()
}

fn searching() -> Router {
    let mut router = flux();
    assert!(click(&mut router, ON_THE_SEARCH), "the caret comes");
    router
}

#[test]
fn typing_goes_nowhere_until_the_search_field_is_pressed() {
    let mut router = flux();
    assert_eq!(caret(&router), None);
    assert!(!type_key(&mut router, "a"));
    assert_eq!(searched(&router), "");
    assert_eq!(said(&router), [PLACEHOLDER, "~"]);
}

#[test]
fn a_press_on_the_search_field_puts_the_caret_in_it_before_its_placeholder() {
    let router = searching();
    assert_eq!(caret(&router), Some(Rect::new(63.0, 43.0, 1.5, 16.0)));
    assert_eq!(said(&router), [PLACEHOLDER, "~"]);
}

#[test]
fn a_second_press_on_the_search_field_draws_nothing_new() {
    let mut router = searching();
    assert!(!router.given(LEFT_PRESS));
    assert!(caret(&router).is_some());
}

#[test]
fn what_is_typed_takes_the_placeholder_s_place_and_the_caret_follows_it() {
    let mut router = searching();
    assert!(type_key(&mut router, "f"));
    assert!(type_key(&mut router, "l"));
    assert_eq!(said(&router), ["fl", NO_TAB]);
    assert_eq!(caret(&router).map(|caret| caret.origin.x), Some(76.0));
    assert!(press_named(&mut router, NamedKey::Backspace));
    assert_eq!(said(&router), ["f", NO_TAB]);
    assert!(press_named(&mut router, NamedKey::Backspace));
    assert_eq!(said(&router), [PLACEHOLDER, "~"]);
    assert!(!press_named(&mut router, NamedKey::Backspace), "none left");
}

#[test]
fn the_pointer_coming_onto_the_search_field_or_off_it_draws_nothing_new() {
    let mut router = flux();
    assert!(!router.given(Input::PointerMoved(ON_THE_SEARCH)));
    let along_it = Point::new(60.0, 45.0);
    assert!(!router.given(Input::PointerMoved(along_it)));
    assert!(!router.given(Input::PointerMoved(IN_THE_MAIN_AREA)));
    assert!(!router.given(Input::PointerMoved(ON_THE_SEARCH)));
    assert!(router.given(Input::PointerMoved(ON_THE_FIRST_ROW)), "a row");
    assert!(router.given(Input::PointerMoved(ON_THE_SEARCH)), "off it");
}

#[test]
fn a_press_on_the_edge_takes_the_caret_from_the_search_field() {
    let mut router = searching();
    assert!(click(&mut router, ON_THE_EDGE));
    assert_eq!(caret(&router), None);
}

#[test]
fn a_click_on_a_pane_takes_the_keys_from_the_search_field() {
    let mut router = flux();
    router.act(Action::SplitRight);
    assert!(click(&mut router, ON_THE_SEARCH));
    assert!(
        click(&mut router, IN_THE_RIGHT_PANE),
        "the pane has the focus already, and the caret still goes"
    );
    let typed = router.drawn();
    let _typing = press(
        &mut router,
        Chord::new(Modifiers::default(), KeySpec::Char('a')),
    );
    assert_eq!(router.drawn(), typed, "the field no longer has the keys");
}

#[test]
fn a_capital_typed_with_shift_held_goes_in_as_a_capital() {
    let mut router = searching();
    let shift = Modifiers {
        shift: true,
        ..Modifiers::default()
    };
    assert!(!router.given(Input::Modifiers(shift)));
    assert!(type_key(&mut router, "F"));
    assert_eq!(searched(&router), "F");
}

// Every tab here is in the home folder, `~`.
#[test]
fn what_is_typed_leaves_out_the_tabs_it_is_not_found_in_and_enter_goes_to_the_first() {
    let mut router = with_tabs(2);
    assert_eq!(in_front(&router), [false, true]);
    assert!(click(&mut router, ON_THE_SEARCH));
    assert!(type_key(&mut router, "zz"));
    assert_eq!(said(&router), ["zz", NO_TAB]);
    assert!(!press_named(&mut router, NamedKey::Enter), "none to go to");
    assert!(press_named(&mut router, NamedKey::Backspace));
    assert!(press_named(&mut router, NamedKey::Backspace));
    assert!(type_key(&mut router, "~"));
    assert_eq!(said(&router), ["~", "~", "~"]);
    assert!(press_named(&mut router, NamedKey::Enter));
    assert_eq!(in_front(&router), [true, false]);
    assert_eq!(caret(&router), None, "the search is over");
}

#[test]
fn a_chord_runs_its_action_while_searching_and_types_nothing() {
    let mut router = searching();
    assert!(type_key(&mut router, "a"));
    assert!(press(&mut router, chord_of(Action::NewTab)));
    assert_eq!(ids(&router).len(), 2, "a tab opened");
    assert_eq!(searched(&router), "a", "the chord's letter was not typed");
    assert!(
        caret(&router).is_some(),
        "and the keys are still the field's"
    );
    assert!(!router.given(Input::Modifiers(Modifiers::default())));
    assert!(type_key(&mut router, "b"));
    assert_eq!(searched(&router), "ab");
}

#[test]
fn escape_takes_the_caret_away_and_keeps_what_was_typed() {
    let mut router = searching();
    assert!(type_key(&mut router, "a"));
    assert!(press_named(&mut router, NamedKey::Escape));
    assert_eq!(caret(&router), None);
    assert_eq!(said(&router), ["a", "~"]);
    assert!(!type_key(&mut router, "b"), "typing goes nowhere again");
    assert_eq!(searched(&router), "a");
    assert!(
        !press_named(&mut router, NamedKey::Escape),
        "nothing to leave"
    );
    assert!(!router.quitting());
}

#[test]
fn a_press_anywhere_else_takes_the_caret_away() {
    for elsewhere in [IN_THE_MAIN_AREA, ON_THE_WINDOWS_BUTTONS, ON_THE_FIRST_ROW] {
        let mut router = searching();
        assert!(click(&mut router, elsewhere), "{elsewhere:?}");
        assert_eq!(caret(&router), None, "{elsewhere:?}");
        assert!(!type_key(&mut router, "a"));
        assert_eq!(searched(&router), "");
    }
}

#[test]
fn a_press_on_the_plus_takes_the_caret_away_and_opens_its_tab() {
    let mut router = searching();
    assert!(click(&mut router, ON_THE_PLUS));
    assert_eq!(caret(&router), None);
    assert_eq!(ids(&router).len(), 2);
}

#[test]
fn hiding_the_sidebar_takes_the_keys_from_its_search_field() {
    let mut router = searching();
    router.act(Action::ToggleSidebar);
    assert!(!type_key(&mut router, "a"), "into a field no one can see");
    router.act(Action::ToggleSidebar);
    assert_eq!(searched(&router), "");
    assert_eq!(caret(&router), None, "shown again, it waits for a press");
}

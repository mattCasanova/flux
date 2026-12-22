use std::path::PathBuf;

use flux_config::{Config, Sidebar};
use flux_engine::{State, WindowShape};
use flux_input::{Button, Input, Modifiers, Press};
use flux_keys::{Action, Chord, KeySpec, Keymap};
use flux_math::{Point, Rect};

use crate::drive::{
    Drive as _, HOME, IN_THE_MAIN_AREA, ON_THE_BUTTON, WASH, WINDOW, chord_of, click, flux, hidden,
    press, said, sidebar_drawn, theme, washes, with_sidebar,
};

const ON_THE_WINDOWS_BUTTONS: Point = Point::new(20.0, 17.0);

#[test]
fn flux_opens_with_the_sidebar_shown() {
    assert_eq!(
        sidebar_drawn(&flux()),
        Some(Rect::new(0.0, 34.0, 230.0, 566.0))
    );
}

#[test]
fn the_sidebar_opens_as_the_settings_say() {
    let mut state = with_sidebar(Sidebar {
        shown: false,
        width: 269.0,
    });
    assert_eq!(sidebar_drawn(&state), None);
    state.act(Action::ToggleSidebar);
    assert_eq!(
        sidebar_drawn(&state),
        Some(Rect::new(0.0, 34.0, 269.0, 566.0))
    );
}

#[test]
fn running_toggle_sidebar_hides_it_then_shows_it() {
    let mut state = flux();
    state.act(Action::ToggleSidebar);
    assert_eq!(sidebar_drawn(&state), None);
    state.act(Action::ToggleSidebar);
    assert!(sidebar_drawn(&state).is_some());
}

#[test]
fn the_sidebar_chord_runs_toggle_sidebar() {
    let mut state = flux();
    assert!(press(&mut state, chord_of(Action::ToggleSidebar)));
    assert_eq!(sidebar_drawn(&state), None);
}

#[test]
fn b_alone_is_typing_and_changes_nothing() {
    let mut state = flux();
    assert!(!press(
        &mut state,
        Chord::new(Modifiers::default(), KeySpec::Char('b'))
    ));
    assert!(sidebar_drawn(&state).is_some());
}

#[test]
fn a_click_on_the_button_runs_toggle_sidebar_both_ways() {
    let mut state = flux();
    assert!(click(&mut state, ON_THE_BUTTON));
    assert_eq!(sidebar_drawn(&state), None);
    assert!(click(&mut state, ON_THE_BUTTON));
    assert!(sidebar_drawn(&state).is_some());
}

#[test]
fn a_click_in_the_main_area_changes_nothing() {
    let mut state = flux();
    assert!(!click(&mut state, IN_THE_MAIN_AREA));
    assert!(sidebar_drawn(&state).is_some());
}

#[test]
fn the_button_is_where_the_window_says_its_own_buttons_end() {
    let mut state = flux();
    assert!(!click(&mut state, ON_THE_WINDOWS_BUTTONS));
    assert!(sidebar_drawn(&state).is_some());

    let mut elsewhere = State::new(
        WindowShape {
            buttons_width: 0.0,
            ..WINDOW
        },
        Keymap::defaults(),
        Some(PathBuf::from(HOME)),
        theme(),
        Config::default().sidebar,
    );
    assert!(click(&mut elsewhere, ON_THE_WINDOWS_BUTTONS));
    assert_eq!(sidebar_drawn(&elsewhere), None);
}

#[test]
fn the_pointer_coming_onto_the_button_redraws_it_marked() {
    let mut state = hidden();
    assert_eq!(washes(&state), []);
    assert!(state.given(Input::PointerMoved(ON_THE_BUTTON)));
    assert_eq!(washes(&state), [WASH]);
}

#[test]
fn the_pointer_moving_on_the_button_draws_nothing_new() {
    let mut state = hidden();
    assert!(state.given(Input::PointerMoved(ON_THE_BUTTON)));
    assert!(!state.given(Input::PointerMoved(Point::new(95.0, 20.0))));
    assert_eq!(washes(&state), [WASH]);
}

#[test]
fn the_pointer_going_off_the_button_redraws_it_bare() {
    let mut state = hidden();
    assert!(state.given(Input::PointerMoved(ON_THE_BUTTON)));
    assert!(state.given(Input::PointerMoved(IN_THE_MAIN_AREA)));
    assert_eq!(washes(&state), []);
}

#[test]
fn the_pointer_leaving_the_window_from_the_button_redraws_it_bare() {
    let mut state = hidden();
    assert!(state.given(Input::PointerMoved(ON_THE_BUTTON)));
    assert!(state.given(Input::PointerLeft));
    assert_eq!(washes(&state), []);
}

#[test]
fn the_pointer_moving_anywhere_else_draws_nothing() {
    let mut state = hidden();
    assert!(!state.given(Input::PointerMoved(IN_THE_MAIN_AREA)));
    assert!(!state.given(Input::PointerMoved(Point::new(700.0, 17.0))));
    assert!(!state.given(Input::PointerLeft));
    assert_eq!(washes(&state), []);
}

#[test]
fn the_pointer_on_the_button_shows_its_tooltip_with_the_keys_at_once() {
    let mut state = hidden();
    assert_eq!(said(&state), [""; 0]);
    assert!(state.given(Input::PointerMoved(ON_THE_BUTTON)));
    assert_eq!(
        said(&state),
        [
            "Toggle sidebar",
            &chord_of(Action::ToggleSidebar).to_symbols()
        ]
    );
    assert!(state.given(Input::PointerMoved(IN_THE_MAIN_AREA)));
    assert_eq!(said(&state), [""; 0]);
}

#[test]
fn the_tooltip_shows_a_remapped_key() {
    let e = Chord::new(
        chord_of(Action::ToggleSidebar).modifiers,
        KeySpec::Char('e'),
    );
    let mut state = State::new(
        WINDOW,
        Keymap::new(&[(Action::ToggleSidebar, e)]),
        Some(PathBuf::from(HOME)),
        theme(),
        Sidebar {
            shown: false,
            ..Config::default().sidebar
        },
    );
    assert!(state.given(Input::PointerMoved(ON_THE_BUTTON)));
    assert_eq!(said(&state), ["Toggle sidebar", &e.to_symbols()]);
}

#[test]
fn the_button_is_marked_while_the_sidebar_is_shown() {
    let mut state = flux();
    assert_eq!(washes(&state), [WASH]);
    state.act(Action::ToggleSidebar);
    assert_eq!(washes(&state), []);
}

// The pointer is still on the button, so the mark stays.
#[test]
fn a_click_that_hides_the_sidebar_leaves_the_button_marked_under_the_pointer() {
    let mut state = flux();
    assert!(click(&mut state, ON_THE_BUTTON));
    assert_eq!(sidebar_drawn(&state), None);
    assert_eq!(washes(&state), [WASH]);
    assert!(state.given(Input::PointerMoved(IN_THE_MAIN_AREA)));
    assert_eq!(washes(&state), []);
}

#[test]
fn a_click_after_the_pointer_left_the_window_changes_nothing() {
    let mut state = flux();
    assert!(state.given(Input::PointerMoved(ON_THE_BUTTON)));
    assert!(state.given(Input::PointerLeft));
    let pressed = state.given(Input::Button {
        button: Button::Left,
        press: Press::Pressed,
    });
    assert!(!pressed);
    assert!(sidebar_drawn(&state).is_some());
}

#[test]
fn a_remapped_key_runs_the_action_and_the_old_one_does_not() {
    let default = chord_of(Action::ToggleSidebar);
    let e = Chord::new(default.modifiers, KeySpec::Char('e'));
    let remapped = Keymap::new(&[(Action::ToggleSidebar, e)]);
    let mut state = State::new(
        WINDOW,
        remapped,
        Some(PathBuf::from(HOME)),
        theme(),
        Config::default().sidebar,
    );
    assert!(!press(&mut state, default));
    assert!(sidebar_drawn(&state).is_some());
    assert!(press(&mut state, e));
    assert_eq!(sidebar_drawn(&state), None);
}

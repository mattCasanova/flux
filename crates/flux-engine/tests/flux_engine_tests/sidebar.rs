use flux_config::{Config, Sidebar};
use flux_engine::WindowShape;
use flux_input::{Button, Input, Modifiers, Press};
use flux_keys::{Action, Chord, KeySpec, Keymap};
use flux_math::{Point, Rect};

use crate::drive::{
    Drive as _, IN_THE_MAIN_AREA, ON_THE_BUTTON, ON_THE_WINDOWS_BUTTONS, WASH, WINDOW, chord_of,
    click, flux, flux_with, hidden, press, said, sidebar_drawn, washes, with_sidebar,
};

#[test]
fn flux_opens_with_the_sidebar_shown() {
    assert_eq!(
        sidebar_drawn(&flux()),
        Some(Rect::new(0.0, 34.0, 230.0, 566.0))
    );
}

#[test]
fn the_sidebar_opens_as_the_settings_say() {
    let mut router = with_sidebar(Sidebar {
        shown: false,
        rail: false,
        width: 269.0,
        ..Config::default().sidebar
    });
    assert_eq!(sidebar_drawn(&router), None);
    router.act(Action::ToggleSidebar);
    assert_eq!(
        sidebar_drawn(&router),
        Some(Rect::new(0.0, 34.0, 269.0, 566.0))
    );
}

#[test]
fn running_toggle_sidebar_hides_it_then_shows_it() {
    let mut router = flux();
    router.act(Action::ToggleSidebar);
    assert_eq!(sidebar_drawn(&router), None);
    router.act(Action::ToggleSidebar);
    assert!(sidebar_drawn(&router).is_some());
}

#[test]
fn the_sidebar_chord_runs_toggle_sidebar() {
    let mut router = flux();
    assert!(press(&mut router, chord_of(Action::ToggleSidebar)));
    assert_eq!(sidebar_drawn(&router), None);
}

#[test]
fn b_alone_is_typing_and_changes_nothing() {
    let mut router = flux();
    assert!(!press(
        &mut router,
        Chord::new(Modifiers::default(), KeySpec::Char('b'))
    ));
    assert!(sidebar_drawn(&router).is_some());
}

#[test]
fn a_click_on_the_button_runs_toggle_sidebar_both_ways() {
    let mut router = flux();
    assert!(click(&mut router, ON_THE_BUTTON));
    assert_eq!(sidebar_drawn(&router), None);
    assert!(click(&mut router, ON_THE_BUTTON));
    assert!(sidebar_drawn(&router).is_some());
}

#[test]
fn a_click_in_the_main_area_changes_nothing() {
    let mut router = flux();
    assert!(!click(&mut router, IN_THE_MAIN_AREA));
    assert!(sidebar_drawn(&router).is_some());
}

#[test]
fn the_button_is_at_the_far_end_whatever_the_window_s_own_buttons_take() {
    let mut router = flux();
    assert!(!click(&mut router, ON_THE_WINDOWS_BUTTONS));
    assert!(sidebar_drawn(&router).is_some());

    let mut elsewhere = flux_with(
        WindowShape {
            buttons_width: 0.0,
            ..WINDOW
        },
        Keymap::defaults(),
        Config::default().sidebar,
    );
    assert!(!click(&mut elsewhere, ON_THE_WINDOWS_BUTTONS));
    assert!(sidebar_drawn(&elsewhere).is_some());
    assert!(click(&mut elsewhere, ON_THE_BUTTON));
    assert_eq!(sidebar_drawn(&elsewhere), None);
}

#[test]
fn the_pointer_coming_onto_the_button_redraws_it_marked() {
    let mut router = hidden();
    assert_eq!(washes(&router), []);
    assert!(router.given(Input::PointerMoved(ON_THE_BUTTON)));
    assert_eq!(washes(&router), [WASH]);
}

#[test]
fn the_pointer_moving_on_the_button_draws_nothing_new() {
    let mut router = hidden();
    assert!(router.given(Input::PointerMoved(ON_THE_BUTTON)));
    assert!(!router.given(Input::PointerMoved(Point::new(943.0, 20.0))));
    assert_eq!(washes(&router), [WASH]);
}

#[test]
fn the_pointer_going_off_the_button_redraws_it_bare() {
    let mut router = hidden();
    assert!(router.given(Input::PointerMoved(ON_THE_BUTTON)));
    assert!(router.given(Input::PointerMoved(IN_THE_MAIN_AREA)));
    assert_eq!(washes(&router), []);
}

#[test]
fn the_pointer_leaving_the_window_from_the_button_redraws_it_bare() {
    let mut router = hidden();
    assert!(router.given(Input::PointerMoved(ON_THE_BUTTON)));
    assert!(router.given(Input::PointerLeft));
    assert_eq!(washes(&router), []);
}

#[test]
fn the_pointer_moving_anywhere_else_draws_nothing() {
    let mut router = hidden();
    assert!(!router.given(Input::PointerMoved(IN_THE_MAIN_AREA)));
    assert!(!router.given(Input::PointerMoved(Point::new(700.0, 17.0))));
    assert!(!router.given(Input::PointerLeft));
    assert_eq!(washes(&router), []);
}

#[test]
fn the_pointer_on_the_button_shows_its_tooltip_with_the_keys_at_once() {
    let mut router = hidden();
    assert_eq!(said(&router), [""; 0]);
    assert!(router.given(Input::PointerMoved(ON_THE_BUTTON)));
    assert_eq!(
        said(&router),
        [
            "Toggle sidebar",
            &chord_of(Action::ToggleSidebar).to_symbols()
        ]
    );
    assert!(router.given(Input::PointerMoved(IN_THE_MAIN_AREA)));
    assert_eq!(said(&router), [""; 0]);
}

#[test]
fn the_tooltip_shows_a_remapped_key() {
    let e = Chord::new(
        chord_of(Action::ToggleSidebar).modifiers,
        KeySpec::Char('e'),
    );
    let mut router = flux_with(
        WINDOW,
        Keymap::new(&[(Action::ToggleSidebar, e)]),
        Sidebar {
            shown: false,
            ..Config::default().sidebar
        },
    );
    assert!(router.given(Input::PointerMoved(ON_THE_BUTTON)));
    assert_eq!(said(&router), ["Toggle sidebar", &e.to_symbols()]);
}

#[test]
fn the_button_is_marked_while_the_sidebar_is_shown() {
    let mut router = flux();
    assert_eq!(washes(&router), [WASH]);
    router.act(Action::ToggleSidebar);
    assert_eq!(washes(&router), []);
}

// The pointer is still on the button, so the mark stays.
#[test]
fn a_click_that_hides_the_sidebar_leaves_the_button_marked_under_the_pointer() {
    let mut router = flux();
    assert!(click(&mut router, ON_THE_BUTTON));
    assert_eq!(sidebar_drawn(&router), None);
    assert_eq!(washes(&router), [WASH]);
    assert!(router.given(Input::PointerMoved(IN_THE_MAIN_AREA)));
    assert_eq!(washes(&router), []);
}

#[test]
fn a_click_after_the_pointer_left_the_window_changes_nothing() {
    let mut router = flux();
    assert!(router.given(Input::PointerMoved(ON_THE_BUTTON)));
    assert!(router.given(Input::PointerLeft));
    let pressed = router.given(Input::Button {
        button: Button::Left,
        press: Press::Pressed,
    });
    assert!(!pressed);
    assert!(sidebar_drawn(&router).is_some());
}

#[test]
fn a_remapped_key_runs_the_action_and_the_old_one_does_not() {
    let default = chord_of(Action::ToggleSidebar);
    let e = Chord::new(default.modifiers, KeySpec::Char('e'));
    let remapped = Keymap::new(&[(Action::ToggleSidebar, e)]);
    let mut router = flux_with(WINDOW, remapped, Config::default().sidebar);
    assert!(!press(&mut router, default));
    assert!(sidebar_drawn(&router).is_some());
    assert!(press(&mut router, e));
    assert_eq!(sidebar_drawn(&router), None);
}

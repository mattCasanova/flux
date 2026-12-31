use std::time::Instant;

use flux_config::rows::{SIDEBAR_RAIL, SIDEBAR_VISIBLE};
use flux_config::{Config, Sidebar};
use flux_engine::Router;
use flux_input::{Input, PointerShape};
use flux_keys::Action;
use flux_math::{Point, Rect};
use flux_testscene::{HalfItsSize, typed};

use crate::drive::{
    Drive as _, LEFT_RELEASE, ON_THE_PLUS, ON_THE_SEARCH, WASH, WINDOW, any_moment, cells,
    chord_of, click, every_pane, flux, handed, ids, noting, press, said, sidebar_drawn, washes,
    with_sidebar,
};

const RAIL: Rect = Rect::new(0.0, 34.0, 48.0, 566.0);
const FULL: Rect = Rect::new(0.0, 34.0, 230.0, 566.0);
const ON_THE_FIRST_SLOT: Point = Point::new(24.0, 90.0);
const BY_THE_RAIL_S_SIDE: Point = Point::new(49.0, 300.0);

fn rail_from_the_settings() -> Router {
    with_sidebar(Sidebar {
        rail: true,
        ..Config::default().sidebar
    })
}

#[test]
fn the_rail_s_key_and_its_menu_line_shrink_the_sidebar_and_bring_it_back() {
    let mut by_key = flux();
    assert!(press(&mut by_key, chord_of(Action::SidebarRail)));
    assert_eq!(sidebar_drawn(&by_key), Some(RAIL));
    assert_eq!(said(&by_key), [""; 0], "no field and no titles");
    assert_eq!(washes(&by_key), [WASH], "it is shown, so its button is on");
    assert!(press(&mut by_key, chord_of(Action::SidebarRail)));
    assert_eq!(sidebar_drawn(&by_key), Some(FULL));

    let mut by_menu = flux();
    assert!(by_menu.pick(Action::SidebarRail, handed(Instant::now())));
    assert_eq!(sidebar_drawn(&by_menu), Some(RAIL));
}

#[test]
fn the_sidebar_s_own_key_hides_a_rail_and_shows_a_rail_again() {
    let mut router = flux();
    router.act(Action::SidebarRail);
    assert!(press(&mut router, chord_of(Action::ToggleSidebar)));
    assert_eq!(sidebar_drawn(&router), None);
    assert!(press(&mut router, chord_of(Action::ToggleSidebar)));
    assert_eq!(sidebar_drawn(&router), Some(RAIL));
}

#[test]
fn from_hidden_the_rail_s_key_shows_a_rail() {
    let mut router = flux();
    router.act(Action::ToggleSidebar);
    assert!(press(&mut router, chord_of(Action::SidebarRail)));
    assert_eq!(sidebar_drawn(&router), Some(RAIL));
}

#[test]
fn the_settings_make_it_start_as_a_rail_shown_or_hidden() {
    assert_eq!(sidebar_drawn(&rail_from_the_settings()), Some(RAIL));
    let mut hidden = with_sidebar(Sidebar {
        shown: false,
        rail: true,
        width: 269.0,
        ..Config::default().sidebar
    });
    assert_eq!(sidebar_drawn(&hidden), None);
    hidden.act(Action::ToggleSidebar);
    assert_eq!(sidebar_drawn(&hidden), Some(RAIL));
    hidden.act(Action::SidebarRail);
    assert_eq!(
        sidebar_drawn(&hidden),
        Some(Rect::new(0.0, 34.0, 269.0, 566.0)),
        "as wide in full as the settings say"
    );
}

// Beside a rail the main area is 952 of the window's 1000 points,
// which is 119 columns of 8, and beside the full panel 770, which is
// 96.
#[test]
fn the_shells_are_told_the_room_a_rail_gives_up_and_the_old_size_again() {
    let (mut router, shells) = noting(WINDOW, Config::default().sidebar, &HalfItsSize);
    let pane = every_pane(&router)[0];
    router.act(Action::SidebarRail);
    assert_eq!(shells.told(), [(pane, cells(119, 35))]);
    router.act(Action::SidebarRail);
    assert_eq!(shells.told(), [(pane, cells(96, 35))]);
}

#[test]
fn a_shell_started_beside_a_rail_has_its_room_from_the_first() {
    let sidebar = Sidebar {
        rail: true,
        ..Config::default().sidebar
    };
    let (router, shells) = noting(WINDOW, sidebar, &HalfItsSize);
    let pane = every_pane(&router)[0];
    assert_eq!(shells.size_of(pane), Some(cells(119, 35)));
}

#[test]
fn a_press_on_an_icon_brings_its_tab_in_front_and_one_on_the_plus_opens_one() {
    let mut router = rail_from_the_settings();
    assert!(click(&mut router, ON_THE_PLUS));
    assert_eq!(ids(&router).len(), 2);
    assert_eq!(router.tabs().current(), 1);
    assert!(click(&mut router, ON_THE_FIRST_SLOT));
    assert_eq!(router.tabs().current(), 0);
}

// Flux opens as it was left (Matt, 2026-12-31). Each key has the file
// say the one thing it changed: a rail that is hidden is still a rail,
// and the rail's key shows it again as one.
#[test]
fn each_key_of_the_sidebar_has_the_settings_file_say_what_it_changed_and_no_more() {
    let mut router = flux();
    router.act(Action::SidebarRail);
    assert_eq!(router.asked_to_save(), [SIDEBAR_RAIL.set_to(true)]);
    router.act(Action::ToggleSidebar);
    assert_eq!(router.asked_to_save(), [SIDEBAR_VISIBLE.set_to(false)]);
    router.act(Action::SidebarRail);
    assert_eq!(router.asked_to_save(), [SIDEBAR_VISIBLE.set_to(true)]);
    assert_eq!(sidebar_drawn(&router), Some(RAIL));
    router.act(Action::SidebarRail);
    assert_eq!(router.asked_to_save(), [SIDEBAR_RAIL.set_to(false)]);
    assert_eq!(sidebar_drawn(&router), Some(FULL));
}

#[test]
fn a_rail_has_no_edge_to_take_hold_of() {
    let mut router = rail_from_the_settings();
    let _pressed = click(&mut router, BY_THE_RAIL_S_SIDE);
    let _released = router.given(LEFT_RELEASE);
    assert_eq!(router.shape(), PointerShape::Arrow);
    assert!(!router.given(Input::PointerMoved(Point::new(300.0, 300.0))));
    assert_eq!(sidebar_drawn(&router), Some(RAIL));
    assert_eq!(router.sidebar_width_at_rest(), Some(230.0));
}

#[test]
fn a_rail_takes_the_keys_from_the_search_field() {
    let mut router = flux();
    assert!(click(&mut router, ON_THE_SEARCH));
    assert!(router.sidebar().has_keys());
    router.act(Action::SidebarRail);
    assert_eq!(sidebar_drawn(&router), Some(RAIL));
    assert!(!router.sidebar().has_keys());
    assert_eq!(router.caret_area(any_moment()), None);
    assert!(!router.given(Input::Key(typed("a"))));
    assert_eq!(router.sidebar().search().text(), "");
}

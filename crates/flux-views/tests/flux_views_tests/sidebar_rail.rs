use std::path::PathBuf;

use flux_drawlist::{DrawList, Icon};
use flux_input::Modifiers;
use flux_keys::Action;
use flux_math::{Padding, Point, Rect};
use flux_mux::Mux;
use flux_testscene::{Given, HOME, given_tabs, typed};
use flux_views::{Hit, MainArea, Root, Sidebar, SidebarForm, SidebarHit, View};

use crate::helpers::AsContext as _;

const WINDOW: Rect = Rect::new(0.0, 0.0, 1000.0, 600.0);
const BOUNDS: Rect = Rect::new(0.0, 34.0, 48.0, 566.0);
const FULL_BOUNDS: Rect = Rect::new(0.0, 34.0, 230.0, 566.0);
const RAIL: Sidebar = Sidebar::new(SidebarForm::Rail, 230.0);
const FULL: Sidebar = Sidebar::new(SidebarForm::Full, 230.0);
const ON_THE_PLUS: Point = Point::new(24.0, 51.0);
const FIRST_SLOT: Rect = Rect::new(6.0, 74.0, 36.0, 44.0);
const SECOND_SLOT: Rect = Rect::new(6.0, 120.0, 36.0, 44.0);
const THIRD_SLOT: Rect = Rect::new(6.0, 166.0, 36.0, 44.0);

// Three tabs with the second in front.
fn three() -> Given {
    given_tabs(3, 1)
}

fn drawn(sidebar: &Sidebar, bounds: Rect, given: &Given, pointer: Option<Point>) -> DrawList {
    let mut list = DrawList::new();
    sidebar.draw(bounds, given.context(pointer), &mut list);
    list
}

fn tab_icons(list: &DrawList) -> Vec<Rect> {
    list.icons()
        .filter(|(icon, ..)| *icon == Icon::SquareTerminal)
        .map(|(_, rect, _)| rect)
        .collect()
}

fn middle(rect: Rect) -> Point {
    Point::new(
        rect.origin.x + rect.size.width / 2.0,
        rect.origin.y + rect.size.height / 2.0,
    )
}

fn hit(given: &Given, at: Point) -> Option<Hit> {
    RAIL.hit(BOUNDS, given.context(None), at)
}

// The background, the head, its line and the edge line, as in full,
// and then the marks.
#[test]
fn a_rail_is_its_head_and_a_slot_a_tab_with_the_one_in_front_marked() {
    let given = three();
    let ui = &given.theme.ui;
    let list = drawn(&RAIL, BOUNDS, &given, Some(middle(THIRD_SLOT)));
    assert_eq!(
        list.rects().collect::<Vec<_>>(),
        [
            (BOUNDS, ui.tab_bg),
            (Rect::new(0.0, 34.0, 48.0, 34.0), given.theme.background),
            (Rect::new(0.0, 67.0, 48.0, 1.0), ui.divider),
            (Rect::new(47.0, 34.0, 1.0, 566.0), ui.divider),
            (square_in(SECOND_SLOT), ui.tab_focused_bg),
            (square_in(THIRD_SLOT), ui.tab_bg.between(ui.tab_focused_bg)),
        ]
    );
}

// A slot is 36 wide and 44 tall, and its mark as tall as it is wide, in
// its middle.
fn square_in(slot: Rect) -> Rect {
    Rect::new(slot.origin.x, slot.origin.y + 4.0, 36.0, 36.0)
}

#[test]
fn a_rail_draws_the_plus_and_an_icon_a_tab_and_no_words() {
    let given = three();
    let ui = &given.theme.ui;
    let list = drawn(&RAIL, BOUNDS, &given, None);
    let icon = |y| Rect::new(16.0, y, 16.0, 16.0);
    assert_eq!(
        list.icons().collect::<Vec<_>>(),
        [
            (Icon::Plus, icon(43.0), ui.tab_text),
            (Icon::SquareTerminal, icon(88.0), ui.tab_text),
            (Icon::SquareTerminal, icon(134.0), ui.tab_focused_text),
            (Icon::SquareTerminal, icon(180.0), ui.tab_text),
        ]
    );
    assert_eq!(list.texts().count(), 0);
}

#[test]
fn each_tab_s_icon_is_at_the_same_place_in_the_rail_and_in_full() {
    let given = three();
    let rail = tab_icons(&drawn(&RAIL, BOUNDS, &given, None));
    let full = tab_icons(&drawn(&FULL, FULL_BOUNDS, &given, None));
    assert_eq!(rail.len(), 3);
    assert_eq!(rail, full);
}

#[test]
fn a_point_on_a_slot_hits_its_tab_s_row() {
    let given = three();
    for (row, slot) in [FIRST_SLOT, SECOND_SLOT, THIRD_SLOT]
        .into_iter()
        .enumerate()
    {
        assert_eq!(
            hit(&given, middle(slot)),
            Some(Hit::Sidebar(SidebarHit::Row(row)))
        );
    }
    assert_eq!(
        hit(&given, Point::new(24.0, 211.0)),
        Some(Hit::Sidebar(SidebarHit::Ground)),
        "under the last"
    );
}

#[test]
fn the_plus_over_the_icons_is_hit_marked_and_has_its_tooltip() {
    let given = three();
    let new_tab = Some(Hit::Button(Action::NewTab));
    for at in [ON_THE_PLUS, Point::new(10.0, 37.0), Point::new(37.0, 64.0)] {
        assert_eq!(hit(&given, at), new_tab, "{at:?}");
    }
    let washes: Vec<Rect> = drawn(&RAIL, BOUNDS, &given, Some(ON_THE_PLUS))
        .shaped()
        .map(|(rect, ..)| rect)
        .collect();
    // After it, the mark behind the tab in front.
    assert_eq!(washes.first(), Some(&Rect::new(10.0, 37.0, 28.0, 28.0)));
    let mut window = DrawList::new();
    Root {
        sidebar: &RAIL,
        main_area: &MainArea::new(Padding::NONE),
        window_buttons_width: 78.0,
        foot_is: flux_views::FootIs::Off,
        zoom: 1.0,
    }
    .draw(WINDOW, given.context(Some(ON_THE_PLUS)), &mut window);
    let said: Vec<&str> = window.texts().map(|text| text.content.as_str()).collect();
    assert_eq!(said, ["New tab"]);
}

#[test]
fn no_point_of_a_rail_or_beside_it_is_its_search_field_or_its_edge() {
    let given = three();
    for y in [34.0, 51.0, 66.0, 90.0, 300.0, 599.0] {
        for x in 0..=60_u16 {
            let at = Point::new(f32::from(x), y);
            let found = hit(&given, at);
            assert!(
                !matches!(
                    found,
                    Some(Hit::Sidebar(SidebarHit::Search | SidebarHit::Edge))
                ),
                "{found:?} at {at:?}"
            );
        }
    }
}

#[test]
fn the_rail_s_action_shrinks_it_and_brings_it_back_and_from_hidden_shows_a_rail() {
    for (from, to) in [
        (SidebarForm::Full, SidebarForm::Rail),
        (SidebarForm::Rail, SidebarForm::Full),
        (SidebarForm::Hidden { as_rail: false }, SidebarForm::Rail),
        (SidebarForm::Hidden { as_rail: true }, SidebarForm::Rail),
    ] {
        let mut sidebar = Sidebar::new(from, 230.0);
        sidebar.toggle_rail();
        assert_eq!(sidebar, Sidebar::new(to, 230.0), "from {from:?}");
    }
}

#[test]
fn it_takes_no_room_hidden_the_icons_as_a_rail_and_its_width_in_full() {
    for (form, room) in [
        (SidebarForm::Hidden { as_rail: true }, 0.0),
        (SidebarForm::Rail, 48.0),
        (SidebarForm::Full, 269.0),
    ] {
        let sidebar = Sidebar::new(form, 269.0);
        assert!((sidebar.room() - room).abs() < f32::EPSILON, "{form:?}");
        assert!(
            (sidebar.width() - 269.0).abs() < f32::EPSILON,
            "{form:?}: the width in full is kept"
        );
    }
}

#[test]
fn becoming_a_rail_takes_the_keys_from_the_search_field_and_keeps_its_words() {
    let mut mux = Mux::new(Some(PathBuf::from(HOME)));
    let mut sidebar = FULL;
    assert!(sidebar.press(SidebarHit::Search, &mut mux));
    assert!(sidebar.key(&typed("ab"), Modifiers::default()));
    sidebar.toggle_rail();
    assert!(!sidebar.has_keys());
    sidebar.toggle_rail();
    assert!(!sidebar.has_keys(), "in full again, it waits for a press");
    assert_eq!(sidebar.search().text(), "ab");
}

#[test]
fn becoming_a_rail_lets_go_of_the_edge() {
    let mut mux = Mux::new(None);
    let mut sidebar = FULL;
    assert!(!sidebar.press(SidebarHit::Edge, &mut mux));
    sidebar.toggle_rail();
    assert!(!sidebar.holds_pointer());
    assert!(!sidebar.drag(300.0));
}

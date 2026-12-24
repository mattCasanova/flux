use flux_keys::Action;
use flux_math::{Point, Rect};
use flux_mux::{Axis, Mux};
use flux_testscene::CELL;
use flux_views::{Hit, MainArea, MenuHit, SidebarHit};

#[test]
fn a_button_and_a_row_show_the_pointer_and_nothing_else_of_the_sidebar_does() {
    assert!(Hit::Button(Action::NewTab).shows_the_pointer());
    assert!(Hit::Sidebar(SidebarHit::Row(0)).shows_the_pointer());
    assert!(!Hit::Sidebar(SidebarHit::Search).shows_the_pointer());
    assert!(!Hit::Sidebar(SidebarHit::Edge).shows_the_pointer());
    assert!(!Hit::Sidebar(SidebarHit::Ground).shows_the_pointer());
    assert!(Hit::Menu(MenuHit::Row(0)).shows_the_pointer());
    assert!(!Hit::Menu(MenuHit::Ground).shows_the_pointer());
}

#[test]
fn a_pane_and_a_gap_show_nothing_of_a_pointer_resting_on_them() {
    let mut mux = Mux::new(None);
    let room = Rect::new(0.0, 0.0, 1000.0, 600.0);
    MainArea::split(Axis::Across, room, CELL, &mut mux).unwrap_or_else(|error| panic!("{error}"));
    let on_the_gap = Point::new(500.0, 300.0);
    let tab = mux.current_tab().unwrap_or_else(|| panic!("a tab"));
    assert!(!Hit::Pane(tab.focus()).shows_the_pointer());
    let gap = tab.divider_at(on_the_gap, room);
    assert_eq!(
        gap.map(|gap| Hit::Gap(gap).shows_the_pointer()),
        Some(false)
    );
}

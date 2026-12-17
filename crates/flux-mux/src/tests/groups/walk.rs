//! Walking the tabs with groups: the nth tab, the ring of next and
//! previous, the groups themselves, and a click. Each with the open
//! group away from the start of the list, where a flat index and a
//! place in the group differ.

use super::{grouped, on_screen, shape};
use crate::{MuxState, Page};

/// Groups [0 1] [2 3 4] [5 6], with group 1 open on its first tab.
fn second_group_open() -> MuxState {
    let mut mux = grouped(&[2, 3, 2]);
    assert!(mux.select_tab(2));
    assert_eq!(mux.open_group(), Some(1));
    mux
}

/// Tab n is the nth shell of the open group, not of the list; past
/// the group's end nothing happens.
#[test]
fn the_nth_tab_is_counted_in_the_open_group() {
    let mut mux = second_group_open();
    assert!(mux.select_in_group(2));
    assert_eq!(mux.current_tab, 4);
    assert!(mux.select_in_group(0));
    assert_eq!(mux.current_tab, 2);
    assert!(!mux.select_in_group(0), "already in front");
    assert!(!mux.select_in_group(3), "past the group's end");
    assert_eq!(mux.current_tab, 2);

    // Again in the last group, which starts at 5.
    assert!(mux.select_group(2));
    assert!(mux.select_in_group(0));
    assert_eq!(mux.current_tab, 5);
    assert!(mux.select_in_group(1));
    assert_eq!(mux.current_tab, 6);
    assert!(!mux.select_in_group(2));
    assert_eq!(mux.open_group(), Some(2));
}

/// Next and previous go round the open group's shells and never
/// into another group.
#[test]
fn the_ring_stays_in_the_open_group() {
    let mut mux = second_group_open();
    let mut seen = Vec::new();
    for step in [1, 1, 1, -1, -1] {
        assert!(mux.cycle_tab(step));
        seen.push(mux.current_tab);
    }
    assert_eq!(seen, [3, 4, 2, 4, 3]);

    // Again in the last group.
    mux.select_group(2);
    let mut seen = Vec::new();
    for step in [1, 1, -1] {
        assert!(mux.cycle_tab(step));
        seen.push(mux.current_tab);
    }
    assert_eq!(seen, [5, 6, 5]);

    // A group of one shell and no page has nothing to step to.
    let mut mux = grouped(&[2, 1]);
    assert!(!mux.cycle_tab(1));
    assert_eq!(mux.current_tab, 2);
}

/// With a page, the ring is the open group's shells and then the
/// page: from the group's last shell, next is the page, then the
/// group's first. The open group does not change on the page.
#[test]
fn the_ring_takes_in_the_page_after_the_open_group() {
    let mut mux = second_group_open();
    mux.open_page(Page::Settings);
    assert_eq!(mux.current_tab, 7);
    assert_eq!(mux.open_group(), Some(1));
    let mut seen = Vec::new();
    for step in [1, 1, 1, 1, 1, -1, -1] {
        assert!(mux.cycle_tab(step));
        seen.push(mux.current_tab);
        assert_eq!(mux.open_group(), Some(1), "after {seen:?}");
    }
    assert_eq!(seen, [2, 3, 4, 7, 2, 7, 4]);

    // Again from the last group: its ring is 5, 6 and the page.
    mux.select_group(2);
    assert_eq!(mux.current_tab, 6);
    let mut seen = Vec::new();
    for step in [1, 1, 1] {
        assert!(mux.cycle_tab(step));
        seen.push(mux.current_tab);
    }
    assert_eq!(seen, [7, 5, 6]);
}

/// A step onto the page from a shell, by a click or by next,
/// remembers that shell, as opening the page does: the open group is
/// the one stepped from, and the check holds.
#[test]
fn a_step_onto_the_page_remembers_the_shell_it_left() {
    let mut mux = second_group_open();
    mux.open_page(Page::Settings);
    assert_eq!(mux.shell_behind(), Some(2), "opened from group 1");
    assert!(mux.select_group(2));
    assert!(mux.select_tab(7), "a click on the page");
    assert_eq!((mux.open_group(), mux.shell_behind()), (Some(2), Some(6)));
    mux.check_groups().unwrap();

    // By next, from group 0's last shell.
    assert!(mux.select_tab(1));
    assert!(mux.cycle_tab(1));
    assert_eq!(mux.current_tab, 7);
    assert_eq!((mux.open_group(), mux.shell_behind()), (Some(0), Some(1)));
    mux.check_groups().unwrap();
}

/// From a page every walk leaves it: the nth tab of the group behind
/// it, and the groups counted from that group.
#[test]
fn a_step_from_a_page_leaves_it() {
    let mut mux = second_group_open();
    mux.select_tab(3);
    mux.open_page(Page::Settings);
    assert!(mux.select_in_group(0));
    assert_eq!(mux.current_tab, 2, "group 1's first");

    mux.open_page(Page::Settings);
    assert!(mux.select_group(1), "the group behind the page");
    assert_eq!(mux.current_tab, 2, "its front, as last shown");

    mux.open_page(Page::Settings);
    assert!(mux.cycle_group(1));
    assert_eq!((mux.open_group(), mux.current_tab), (Some(2), 6));
    mux.open_page(Page::Settings);
    assert!(mux.cycle_group(-1));
    assert_eq!((mux.open_group(), mux.current_tab), (Some(1), 2));

    // Again from the last group, which starts at 5.
    mux.select_tab(5);
    mux.open_page(Page::Settings);
    assert!(mux.select_in_group(1));
    assert_eq!(mux.current_tab, 6);
}

/// Going to a group shows the tab last in front there, and the
/// groups go round both ways; with one group there is nowhere to go.
#[test]
fn a_group_comes_forward_on_its_front_tab() {
    let mut mux = second_group_open();
    assert!(mux.select_group(0));
    assert_eq!(mux.current_tab, 1, "group 0's last tab was made last");
    assert!(!mux.select_group(0), "already in front");
    assert!(!mux.select_group(3), "no such group");
    assert!(mux.cycle_group(-1));
    assert_eq!((mux.open_group(), mux.current_tab), (Some(2), 6));
    assert!(mux.cycle_group(1));
    assert_eq!((mux.open_group(), mux.current_tab), (Some(0), 1));
    assert!(mux.cycle_group(1));
    assert_eq!((mux.open_group(), mux.current_tab), (Some(1), 2));

    let mut one = grouped(&[3]);
    assert!(!one.cycle_group(1));
    assert!(!one.cycle_group(-1));
    one.open_page(Page::Settings);
    assert!(!one.cycle_group(1), "nor from a page");
    assert_eq!(one.focused_tab().unwrap().page(), Some(Page::Settings));
}

/// A click on a tab makes it its group's front: leave the group and
/// come back, and the clicked tab shows.
#[test]
fn a_clicked_tab_is_the_one_that_comes_back() {
    let mut mux = second_group_open();
    assert!(mux.select_tab(3));
    let clicked = on_screen(&mux);
    assert!(mux.select_group(0));
    assert!(mux.select_group(1));
    assert_eq!(on_screen(&mux), clicked);

    // A click into another group makes that group the open one.
    assert!(mux.select_tab(0));
    assert_eq!(mux.open_group(), Some(0));
    assert_eq!(shape(&mux)[0].1, mux.tabs[0].id);
}

/// The groups as the sidebar reads them: name, tabs and front.
#[test]
fn every_group_is_listed_with_its_tabs_and_front() {
    let mut mux = second_group_open();
    assert!(mux.name_group(1, Some("web".into())));
    let listed: Vec<_> = mux
        .groups()
        .into_iter()
        .map(|group| (group.name, group.tabs, group.front))
        .collect();
    assert_eq!(
        listed,
        [(None, 0..2, 1), (Some("web"), 2..5, 2), (None, 5..7, 6)]
    );
    assert!(MuxState::new().groups().is_empty());
    assert_eq!(MuxState::new().open_group(), None);
}

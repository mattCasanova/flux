//! Closing a tab with groups: what comes in front, and what each
//! group keeps in front. A close always names a place in the whole
//! list.

use super::{grouped, on_screen, shape};
use crate::Page;

/// The tab on screen is its group's only one: the group goes, and in
/// front comes the next group's front tab, or the previous group's
/// when the last group went. That neighbour has three shells, its
/// front on the middle one: neither end will do.
#[test]
fn a_group_that_goes_hands_the_screen_to_its_neighbours_front() {
    // The first group goes: the next one's front, id 2.
    let mut mux = grouped(&[1, 3, 1]);
    mux.select_tab(2);
    mux.select_tab(0);
    assert!(!mux.close_tab(0));
    assert_eq!((on_screen(&mux), mux.groups().len()), (2, 2));

    // A middle group goes: the next one's front, id 3.
    let mut mux = grouped(&[1, 1, 3]);
    mux.select_tab(3);
    mux.select_tab(1);
    mux.close_tab(1);
    assert_eq!((on_screen(&mux), mux.groups().len()), (3, 2));

    // The last group goes: the previous one's front, id 2.
    let mut mux = grouped(&[1, 3, 1]);
    mux.select_tab(2);
    mux.select_tab(4);
    mux.close_tab(4);
    assert_eq!((on_screen(&mux), mux.open_group()), (2, Some(1)));
    mux.check_groups().unwrap();
}

/// The tab on screen closes in a group with others: in front comes
/// the shell that took its slot, if it is in the same group, else the
/// group's new last. Never a tab of the next group.
#[test]
fn a_tab_closing_on_screen_stays_in_its_group() {
    let mut mux = grouped(&[3, 2]);
    mux.select_tab(1);
    mux.close_tab(1);
    assert_eq!((on_screen(&mux), mux.open_group()), (2, Some(0)));
    // Id 2 is now group 0's last, and the next in the list is group
    // 1's first.
    mux.close_tab(1);
    assert_eq!((on_screen(&mux), mux.open_group()), (0, Some(0)));
    assert_eq!(shape(&mux), [(vec![0], 0), (vec![3, 4], 4)]);
}

/// A tab not on screen that was its group's front: the group's front
/// passes to the shell that took its slot, else to its new last. The
/// tab on screen does not change.
#[test]
fn a_background_front_passes_its_place_on() {
    let mut mux = grouped(&[3, 2]);
    mux.select_tab(1);
    mux.select_tab(4);
    mux.close_tab(1);
    assert_eq!(shape(&mux), [(vec![0, 2], 2), (vec![3, 4], 4)]);
    assert_eq!((on_screen(&mux), mux.current_tab), (4, 3));

    // Now the front is the group's last: the new last takes it.
    mux.select_tab(1);
    mux.select_tab(3);
    mux.close_tab(1);
    assert_eq!(shape(&mux), [(vec![0], 0), (vec![3, 4], 4)]);
    assert_eq!(on_screen(&mux), 4);
    mux.check_groups().unwrap();
}

/// The shell remembered behind a page closes: the one that takes its
/// group's front is remembered instead, so the open group stays.
#[test]
fn the_shell_behind_a_page_is_followed_in_its_group() {
    let mut mux = grouped(&[1, 3, 1]);
    mux.select_tab(2);
    mux.open_page(Page::Settings);
    mux.close_tab(2);
    assert_eq!(mux.focused_tab().unwrap().page(), Some(Page::Settings));
    assert_eq!(mux.open_group(), Some(1));
    assert_eq!(mux.tabs[mux.shell_behind().unwrap()].id, 3);
    mux.check_groups().unwrap();

    // Its group's only shell: the next group's front, not the last
    // shell before the page.
    let mut mux = grouped(&[1, 1, 1, 1]);
    mux.select_tab(1);
    mux.open_page(Page::Settings);
    mux.close_tab(1);
    assert_eq!(mux.open_group(), Some(1));
    assert_eq!(mux.tabs[mux.shell_behind().unwrap()].id, 2);
    mux.check_groups().unwrap();
}

/// A tab closes before the one on screen, in an earlier group: the
/// same tab stays on screen at its new place.
#[test]
fn a_close_further_up_leaves_the_screen_alone() {
    let mut mux = grouped(&[2, 2]);
    mux.select_tab(2);
    mux.close_tab(0);
    assert_eq!((on_screen(&mux), mux.current_tab), (2, 1));
    assert_eq!(shape(&mux), [(vec![1], 1), (vec![2, 3], 2)]);

    // An earlier group's only tab: the group goes, the screen stays.
    let mut mux = grouped(&[1, 2]);
    mux.select_tab(1);
    mux.close_tab(0);
    assert_eq!((on_screen(&mux), mux.current_tab), (1, 0));
    assert_eq!(shape(&mux), [(vec![1, 2], 1)]);
}

/// A page closing changes no group, in front or not.
#[test]
fn a_page_closing_changes_no_group() {
    let mut mux = grouped(&[2, 2]);
    mux.select_tab(1);
    let before = shape(&mux);
    mux.open_page(Page::Settings);
    assert!(!mux.close_tab(4));
    assert_eq!(shape(&mux), before);
    assert_eq!(on_screen(&mux), 1, "back to the shell behind it");

    mux.open_page(Page::Settings);
    mux.select_tab(3);
    let before = shape(&mux);
    assert!(!mux.close_tab(4));
    assert_eq!((shape(&mux), on_screen(&mux)), (before, 3));
}

/// The last shell of all closes: no group is left, and the window's
/// work is done.
#[test]
fn no_shell_left_means_no_group() {
    let mut mux = grouped(&[1]);
    mux.open_page(Page::Settings);
    mux.select_tab(0);
    assert!(mux.close_tab(0));
    assert!(mux.groups().is_empty());
    assert_eq!(mux.open_group(), None);
    mux.check_groups().unwrap();
}

/// [A B], the page opened from B, then A comes in front: the page is
/// left, so no shell is behind it now, and B closing leaves no dead
/// tab remembered. Back on the page, A is behind it.
#[test]
fn a_shell_in_front_forgets_the_shell_behind_the_page() {
    let mut mux = grouped(&[2]);
    mux.open_page(Page::Settings);
    assert!(mux.select_tab(0));
    mux.check_groups().unwrap();
    mux.close_tab(1);
    mux.check_groups().unwrap();
    assert!(mux.select_tab(1), "the page");
    assert_eq!(mux.shell_behind(), Some(0));
}

//! The check the groups are held to: each clause refuses the state
//! that breaks it, by name. The states are made by hand, as no
//! mutator makes them. A change that finds them broken logs why.

use super::super::support::mux_with_tabs;
use super::grouped;
use crate::{MuxState, Page};

fn refused(mux: &MuxState, clause: &str) {
    let error = format!("{:#}", mux.check_groups().unwrap_err());
    assert!(error.contains(clause), "wanted {clause:?} in {error:?}");
}

#[test]
fn groups_and_shells_come_and_go_together() {
    let mut mux = grouped(&[1]);
    mux.tabs.clear();
    refused(&mux, "there are 1 groups and 0 shells");
    let mut shells = grouped(&[1]);
    let mut bare = mux_with_tabs(0);
    bare.tabs = std::mem::take(&mut shells.tabs);
    refused(&bare, "there are 0 groups and 1 shells");
    let mut mux = mux_with_tabs(0);
    mux.check_groups().unwrap();
    mux.open_page(Page::Settings);
    mux.check_groups().unwrap();
}

#[test]
fn a_group_holds_a_tab() {
    let mut mux = grouped(&[1, 1]);
    let front = mux.tabs[0].id;
    mux.force_group(0, 0, front);
    refused(&mux, "group 0 holds no tab");
}

#[test]
fn the_groups_hold_every_shell_once() {
    let mut mux = grouped(&[2, 1]);
    let front = mux.tabs[1].id;
    mux.force_group(0, 1, front);
    refused(&mux, "the groups hold 2 tabs and there are 3 shells");
    mux.force_group(0, 3, front);
    refused(&mux, "the groups hold 4 tabs and there are 3 shells");
}

#[test]
fn no_page_sits_before_a_shell() {
    let mut mux = grouped(&[2]);
    mux.open_page(Page::Settings);
    mux.tabs.swap(1, 2);
    refused(&mux, "the page at 1 sits before a shell");
}

#[test]
fn a_front_is_one_of_its_own_groups_tabs() {
    let mut mux = grouped(&[2, 1]);
    let elsewhere = mux.tabs[2].id;
    mux.force_group(0, 2, elsewhere);
    refused(&mux, "group 0's front, tab 2, is not one of its tabs 0..2");
    // The last group too, whose tabs end the list.
    let mut mux = grouped(&[1, 2]);
    let elsewhere = mux.tabs[0].id;
    mux.force_group(1, 2, elsewhere);
    refused(&mux, "group 1's front, tab 0, is not one of its tabs 1..3");
}

#[test]
fn the_open_groups_front_is_the_tab_in_front() {
    let mut mux = grouped(&[2]);
    mux.current_tab = 0;
    refused(
        &mux,
        "the open group 0's front is tab Some(1), and tab Some(0) is in front",
    );

    // With a page in front: the shell behind it.
    let mut mux = grouped(&[2]);
    mux.open_page(Page::Settings);
    let other = mux.tabs[0].id;
    mux.force_group(0, 2, other);
    refused(
        &mux,
        "the open group 0's front is tab Some(0), and tab Some(1) is in front",
    );
}

#[test]
fn the_shell_behind_a_page_is_there_while_a_page_is_in_front() {
    let mut mux = grouped(&[2]);
    mux.open_page(Page::Settings);
    mux.force_behind(Some(99));
    refused(
        &mux,
        "the shell remembered behind the page, tab 99, is not there",
    );

    let mut mux = grouped(&[2]);
    mux.force_behind(Some(0));
    refused(
        &mux,
        "tab 0 is remembered behind a page, and no page is in front",
    );
}

#[test]
fn a_change_that_finds_the_groups_broken_says_so() {
    let mut mux = grouped(&[2]);
    mux.tabs.pop();
    let (named, log) = flux_testlog::logged(|| mux.name_group(0, Some("work".into())));
    assert!(named);
    assert_eq!(
        flux_testlog::at(&log, log::Level::Error),
        ["the tab groups do not hold: the groups hold 2 tabs and there are 1 shells"]
    );

    // Whole groups log nothing.
    let mut mux = grouped(&[2]);
    let (_, log) = flux_testlog::logged(|| mux.name_group(0, Some("work".into())));
    assert!(log.is_empty(), "{log:?}");
}

use std::path::PathBuf;

use flux_mux::{Mux, Others, TabId};

fn with_tabs(count: usize) -> (Mux, Vec<TabId>) {
    let mut mux = Mux::new(Some(PathBuf::from("/Users/someone")));
    for _ in 1..count {
        mux.new_tab().unwrap_or_else(|error| panic!("{error}"));
    }
    let ids = ids(&mux);
    (mux, ids)
}

fn ids(mux: &Mux) -> Vec<TabId> {
    mux.tabs().iter().map(flux_mux::Tab::id).collect()
}

#[test]
fn the_tabs_beside_one_are_counted_by_where_they_are() {
    let (mux, ids) = with_tabs(5);
    assert_eq!(mux.others(ids[1], Others::All), 4);
    assert_eq!(mux.others(ids[1], Others::Above), 1);
    assert_eq!(mux.others(ids[1], Others::Below), 3);
    assert_eq!(mux.others(ids[0], Others::Above), 0);
    assert_eq!(mux.others(ids[4], Others::Below), 0);
}

#[test]
fn the_only_tab_has_none_beside_it() {
    let (mux, ids) = with_tabs(1);
    for which in [Others::All, Others::Above, Others::Below] {
        assert_eq!(mux.others(ids[0], which), 0, "{which:?}");
    }
}

#[test]
fn closing_the_others_leaves_the_one_and_brings_it_in_front() {
    let (mut mux, ids) = with_tabs(5);
    assert_eq!(mux.current(), 4);
    assert!(mux.close_others(ids[1], Others::All));
    assert_eq!(self::ids(&mux), [ids[1]]);
    assert_eq!(mux.current(), 0);
}

#[test]
fn closing_those_above_keeps_the_tab_in_front_where_it_is_kept() {
    let (mut mux, ids) = with_tabs(5);
    assert!(mux.close_others(ids[2], Others::Above));
    assert_eq!(self::ids(&mux), [ids[2], ids[3], ids[4]]);
    assert_eq!(mux.current_tab().map(flux_mux::Tab::id), Some(ids[4]));
}

#[test]
fn closing_those_below_takes_the_tab_in_front_and_the_one_comes_there() {
    let (mut mux, ids) = with_tabs(5);
    assert!(mux.close_others(ids[2], Others::Below));
    assert_eq!(self::ids(&mux), [ids[0], ids[1], ids[2]]);
    assert_eq!(mux.current_tab().map(flux_mux::Tab::id), Some(ids[2]));
}

#[test]
fn closing_those_above_takes_the_tab_in_front_and_the_one_comes_there() {
    let (mut mux, ids) = with_tabs(5);
    assert!(mux.select_tab(0));
    assert!(mux.close_others(ids[3], Others::Above));
    assert_eq!(self::ids(&mux), [ids[3], ids[4]]);
    assert_eq!(mux.current(), 0);
}

#[test]
fn with_none_beside_it_nothing_closes_and_nothing_changes() {
    let (mut mux, ids) = with_tabs(3);
    let before = mux.clone();
    assert!(!mux.close_others(ids[0], Others::Above));
    assert!(!mux.close_others(ids[2], Others::Below));
    assert_eq!(mux, before);
}

#[test]
fn a_tab_that_has_gone_closes_none_and_has_none_beside_it() {
    let (mut mux, ids) = with_tabs(3);
    assert!(!mux.close_tab(1));
    let before = mux.clone();
    assert_eq!(mux.others(ids[1], Others::All), 0);
    assert!(!mux.close_others(ids[1], Others::All));
    assert_eq!(mux, before);
}

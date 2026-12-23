use std::error::Error as _;

use flux_mux::{NoSplit, TabsFull};

#[test]
fn a_split_refused_says_why() {
    assert_eq!(NoSplit::NoTab.to_string(), "no tab is open to split");
    assert_eq!(
        NoSplit::TabFull.to_string(),
        "the tab has 32 panes, the most one may have"
    );
    assert_eq!(
        NoSplit::TooSmall.to_string(),
        "the pane in focus is too small to split"
    );
}

#[test]
fn a_full_mux_says_how_many_tabs_there_may_be() {
    assert_eq!(
        TabsFull.to_string(),
        "64 tabs are open, the most there may be"
    );
}

#[test]
fn a_refusal_has_no_cause() {
    assert!(TabsFull.source().is_none());
    for refused in [NoSplit::NoTab, NoSplit::TabFull, NoSplit::TooSmall] {
        assert!(refused.source().is_none(), "{refused}");
    }
}

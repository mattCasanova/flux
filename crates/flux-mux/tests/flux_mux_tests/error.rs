use std::error::Error as _;

use flux_mux::{BadLayout, NoSplit, TabsFull};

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

// A person reads these in a notice: tabs and panes are counted from one.
#[test]
fn a_picture_refused_says_why_counting_as_a_person_does() {
    let said = [
        (BadLayout::NoTabs, "it has no tabs"),
        (
            BadLayout::TooManyTabs { tabs: 65 },
            "it has 65 tabs, and the most there may be is 64",
        ),
        (
            BadLayout::NoSuchTab {
                current: 3,
                tabs: 3,
            },
            "it has tab 4 in front, and only 3 tabs",
        ),
        (
            BadLayout::TooManyPanes { tab: 1 },
            "tab 2 has more than 32 panes, the most one may have",
        ),
        (
            BadLayout::NoSuchPane {
                tab: 0,
                focus: 2,
                panes: 2,
            },
            "tab 1 has the focus on pane 3, and only 2 panes",
        ),
        (
            BadLayout::BadShare { tab: 0, ratio: 1.5 },
            "tab 1 has a split whose first side takes 1.5 of its room, which must be from 0.05 to 0.95",
        ),
    ];
    for (refused, words) in said {
        assert_eq!(refused.to_string(), words);
        assert!(refused.source().is_none());
    }
}

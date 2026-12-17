//! Making groups, naming them, and the most tabs there may be. A tab
//! moved up or down the list is in `steps.rs`.

use super::super::support::{RUN, done, feed, seed};
use super::{grouped, on_screen, shape};
use crate::state::{MAX_GROUPS, MAX_TABS};
use crate::{Attention, GroupsFull, Page, TabsFull};

/// A new group comes right after the open one, not at the end, with
/// one new shell that takes the screen; from a page too.
#[test]
fn a_new_group_comes_after_the_open_one() {
    let mut mux = grouped(&[2, 1]);
    mux.select_tab(0);
    mux.create_group(seed(0, 80, 24)).unwrap();
    assert_eq!(shape(&mux), [(vec![0, 1], 0), (vec![3], 3), (vec![2], 2)]);
    assert_eq!((on_screen(&mux), mux.open_group()), (3, Some(1)));

    mux.open_page(Page::Settings);
    mux.create_tab(seed(0, 80, 24)).unwrap();
    assert_eq!(shape(&mux)[1], (vec![3, 5], 5), "the page's group");
    assert_eq!(mux.tabs.last().unwrap().page(), Some(Page::Settings));

    // With only a page left, a new group is group 0, before it.
    let mut mux = super::super::support::mux_with_tabs(0);
    mux.open_page(Page::Settings);
    mux.create_group(seed(0, 80, 24)).unwrap();
    assert_eq!((shape(&mux), mux.current_tab), (vec![(vec![1], 1)], 0));
}

/// The 65th shell is refused by a new tab and a new group alike,
/// across groups, and nothing is added or started. The refusal is a
/// [`TabsFull`], which a shell that would not start is not.
#[test]
fn the_most_tabs_hold_across_groups() {
    let mut mux = grouped(&[MAX_TABS - 24, 24]);
    let before = (shape(&mux), mux.current_tab, mux.next_pane_id);
    let tab = mux.create_tab(seed(0, 80, 24)).unwrap_err();
    let group = mux.create_group(seed(0, 80, 24)).unwrap_err();
    for error in [tab, group] {
        assert!(error.is::<TabsFull>(), "{error:#}");
        assert_eq!(error.to_string(), "64 tabs are open, the most there may be");
    }
    assert_eq!((shape(&mux), mux.current_tab, mux.next_pane_id), before);

    // A page is not a shell: it does not count.
    mux.open_page(Page::Settings);
    mux.close_tab(0);
    mux.create_tab(seed(0, 80, 24)).unwrap();

    // With room for one more, a domain that is not there.
    mux.close_tab(0);
    let gone = mux.create_tab(seed(99, 80, 24)).unwrap_err();
    assert!(!gone.is::<TabsFull>(), "{gone:#}");
}

/// A tenth group is refused, and nothing is added or started. The
/// refusal is a [`GroupsFull`]. A new tab still goes into the open
/// group, and once a group has gone a new one may come.
#[test]
fn the_most_groups_are_nine() {
    let mut mux = grouped(&[1; MAX_GROUPS]);
    let before = (shape(&mux), mux.current_tab, mux.next_pane_id);
    let error = mux.create_group(seed(0, 80, 24)).unwrap_err();
    assert!(error.is::<GroupsFull>(), "{error:#}");
    assert_eq!(
        error.to_string(),
        "9 groups are open, the most there may be"
    );
    assert_eq!((shape(&mux), mux.current_tab, mux.next_pane_id), before);

    mux.create_tab(seed(0, 80, 24)).unwrap();
    assert_eq!(mux.groups().len(), MAX_GROUPS);
    mux.close_tab(0);
    mux.create_group(seed(0, 80, 24)).unwrap();
    assert_eq!(mux.groups().len(), MAX_GROUPS);
}

/// A name is kept, cut to 64 characters; an empty name or one of
/// blanks gives the group back its number.
#[test]
fn a_group_is_named_or_numbered() {
    let mut mux = grouped(&[1, 1]);
    let name = |mux: &crate::MuxState, k: usize| mux.groups()[k].name.map(str::to_owned);
    assert!(mux.name_group(1, Some("web".into())));
    assert_eq!(name(&mux, 1).as_deref(), Some("web"));
    assert_eq!(name(&mux, 0), None);
    for blank in ["", "  \t "] {
        mux.name_group(1, Some("web".into()));
        assert!(mux.name_group(1, Some(blank.into())));
        assert_eq!(name(&mux, 1), None, "{blank:?}");
    }
    mux.name_group(1, Some("web".into()));
    assert!(mux.name_group(1, None));
    assert_eq!(name(&mux, 1), None);

    let long = "é".repeat(70);
    assert!(mux.name_group(0, Some(long)));
    assert_eq!(name(&mux, 0), Some("é".repeat(64)));
    assert!(!mux.name_group(2, Some("none".into())), "no group 2");
}

/// A command finishing in a group not in front flags that tab and
/// only it, among two hidden tabs.
#[test]
fn a_hidden_group_flags_only_the_tab_that_finished() {
    let mut mux = grouped(&[2, 1]);
    feed(&mut mux, 0, RUN);
    feed(&mut mux, 0, &done(0));
    let flags: Vec<_> = mux.tabs.iter().map(|tab| tab.attention).collect();
    assert_eq!(flags, [Some(Attention::Finished), None, None]);
}

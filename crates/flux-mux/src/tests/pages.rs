//! Page tabs: tabs that show one of Flux's own pages and hold no
//! panes.

use flux_types::Rect;

use super::support::{mux_with_tabs, seed};
use crate::{Page, SplitAxis};

/// A page is a tab like any other in the list: it is opened at
/// the end and comes to the front, opening it again goes back to
/// the one there is, and the tab keys walk onto and past it.
#[test]
fn a_page_is_a_tab_in_the_list() {
    let mut mux = mux_with_tabs(2);
    mux.select_tab(0);
    mux.open_page(Page::Settings);
    assert_eq!((mux.tabs.len(), mux.current_tab), (3, 2));
    assert_eq!(mux.tabs[2].page(), Some(Page::Settings));
    assert_eq!(mux.tabs[0].page(), None);
    mux.select_tab(0);
    mux.open_page(Page::Settings);
    assert_eq!(
        (mux.tabs.len(), mux.current_tab),
        (3, 2),
        "not a second one"
    );
    assert!(mux.cycle_tab(1));
    assert_eq!(mux.current_tab, 0);
    assert!(mux.cycle_tab(-1));
    assert_eq!(mux.current_tab, 2);
}

/// Leaving a page goes back to the shell it was opened from, not
/// to whichever shell stands before it in the list; and a shell
/// tab closing never brings a page to the front uninvited.
#[test]
fn a_page_remembers_the_shell_behind_it() {
    let mut mux = mux_with_tabs(3);
    mux.select_tab(0);
    mux.open_page(Page::Settings);
    assert_eq!(mux.shell_behind(), Some(0), "opened from the first tab");
    assert_eq!(mux.front_shell_tab(), Some(0));
    // Looked at again from the page itself: the answer holds.
    mux.open_page(Page::Settings);
    assert_eq!(mux.shell_behind(), Some(0));
    // The shell it was opened from closes: the shell that took its
    // slot in its group, B. (It was the nearest before the page, C;
    // with groups the shell behind a page follows its group's front,
    // so the open group does not change by itself.)
    mux.close_tab(0);
    assert_eq!(mux.tabs.len(), 3);
    assert_eq!(mux.tabs[mux.current_tab].page(), Some(Page::Settings));
    assert_eq!(mux.shell_behind(), Some(0));

    // [A, B, Settings], B in front, B closes: A, not Settings.
    let mut mux = mux_with_tabs(2);
    mux.open_page(Page::Settings);
    mux.select_tab(1);
    assert!(!mux.close_tab(1));
    assert_eq!(mux.current_tab, 0);
    assert_eq!(mux.tabs[0].page(), None);

    // [A, C, Settings], C in front, C closes: A. (C, made while the
    // page was open, goes in before it: pages sit after every shell.)
    let mut mux = mux_with_tabs(1);
    mux.open_page(Page::Settings);
    mux.create_tab(seed(0, 80, 24)).unwrap();
    assert_eq!(mux.current_tab, 1);
    assert!(!mux.close_tab(1));
    assert_eq!(mux.current_tab, 0);

    // The page itself closing goes back where it was opened from.
    let mut mux = mux_with_tabs(3);
    mux.select_tab(1);
    mux.open_page(Page::Settings);
    assert!(!mux.close_tab(3));
    assert_eq!(mux.current_tab, 1);
}

/// A click onto the page remembers the shell it left, as opening the
/// page does, and closing the page goes back there. (This changed: the
/// page used to keep the shell it was opened from. The shell behind
/// the page now names the open group, which should be the one the
/// person was in.)
#[test]
fn a_click_onto_the_page_remembers_the_shell_it_left() {
    // [A, B, Settings], opened from B; go to A, click the page, close
    // it: A, where it was B.
    let mut mux = mux_with_tabs(2);
    assert_eq!(mux.current_tab, 1);
    mux.open_page(Page::Settings);
    assert!(mux.select_tab(0));
    assert!(mux.select_tab(2));
    assert_eq!(mux.shell_behind(), Some(0));
    assert!(!mux.close_tab(2));
    assert_eq!(mux.current_tab, 0);
}

/// A page has no panes: nothing to focus, lay out, split or zoom,
/// and "close the focused pane" means close its tab.
#[test]
fn a_page_has_no_panes() {
    let mut mux = mux_with_tabs(1);
    mux.open_page(Page::Settings);
    assert!(mux.focused_pane().is_none());
    let tab = mux.focused_tab_mut().unwrap();
    tab.layout(Rect::new(0.0, 0.0, 800.0, 600.0), 1.0);
    assert!(tab.visible_panes().is_empty() && tab.dividers().is_empty());
    assert!(!tab.toggle_zoom(), "nothing to zoom");
    assert!(!tab.focus_direction(1, 0));
    let error = mux
        .split_focused(SplitAxis::Horizontal, seed(0, 40, 24))
        .unwrap_err();
    assert!(
        format!("{error:#}").contains("no pane to split"),
        "{error:#}"
    );
    assert_eq!(
        mux.tabs[0].root.panes().len(),
        1,
        "no shell was started for it"
    );
    assert!(mux.close_focused_pane(), "the caller closes the tab");
}

/// The window's work is done when no shell is left, whether or
/// not a page is still open.
#[test]
fn closing_the_last_shell_leaves_nothing_to_do() {
    let mut mux = mux_with_tabs(2);
    mux.open_page(Page::Settings);
    assert!(!mux.no_shells_left());
    assert!(!mux.close_tab(0), "one shell left");
    assert!(mux.close_tab(0), "only the page is left");
    assert!(mux.no_shells_left());
    // Closing a page is never the end while a shell remains.
    let mut mux = mux_with_tabs(1);
    mux.open_page(Page::Settings);
    assert!(!mux.close_tab(1));
    assert_eq!(mux.current_tab, 0);
}

/// A page takes a tab id like any tab, and the next tab opened
/// gets the one after it. (That tab goes in before the page, so the
/// ids in list order are no longer counted up: pages sit after every
/// shell.)
#[test]
fn a_page_takes_an_id_no_other_tab_has() {
    let mut mux = mux_with_tabs(2);
    mux.open_page(Page::Settings);
    mux.create_tab(seed(0, 80, 24)).unwrap();
    let ids: Vec<u64> = mux.tabs.iter().map(|tab| tab.id).collect();
    assert_eq!(ids, [0, 1, 3, 2]);
}

/// A shell made while a page is the only tab goes in before the page,
/// and is the shell behind it once the page is in front again. (A
/// page used to keep its place, with the new shell after it; pages
/// now sit after every shell, so no page has none before it.)
#[test]
fn a_shell_made_with_only_a_page_open_goes_before_it() {
    let mut mux = mux_with_tabs(0);
    mux.open_page(Page::Settings);
    mux.create_tab(seed(0, 80, 24)).unwrap();
    assert_eq!(mux.current_tab, 0, "the new shell, before the page");
    assert!(mux.select_tab(1), "the page is in front again");
    assert_eq!(
        (mux.shell_behind(), mux.front_shell_tab()),
        (Some(0), Some(0))
    );
}

/// The tab in front closes and a page would take its place: the
/// shell's group's new last comes to the front, never the page. (The
/// list is laid out anew: a shell made while the page was open goes
/// in before it, as pages sit after every shell.)
#[test]
fn a_shell_closing_in_front_never_lands_on_a_page() {
    // [A, B, C, Settings], C in front, C closes: B, not the page.
    let mut mux = mux_with_tabs(2);
    mux.open_page(Page::Settings);
    mux.create_tab(seed(0, 80, 24)).unwrap();
    let b = mux.tabs[1].id;
    assert!(!mux.close_tab(2));
    assert_eq!((mux.current_tab, mux.tabs[1].id), (1, b));

    // [A, C, Settings], A in front, A closes: C, which took its slot.
    let mut mux = mux_with_tabs(1);
    mux.open_page(Page::Settings);
    mux.create_tab(seed(0, 80, 24)).unwrap();
    let c = mux.tabs[1].id;
    mux.select_tab(0);
    assert!(!mux.close_tab(0));
    assert_eq!((mux.current_tab, mux.tabs[0].id), (0, c));
}

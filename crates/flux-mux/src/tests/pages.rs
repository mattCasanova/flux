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
    // The shell it was opened from closes: the nearest before.
    mux.close_tab(0);
    assert_eq!(mux.tabs.len(), 3);
    assert_eq!(mux.tabs[mux.current_tab].page(), Some(Page::Settings));
    assert_eq!(mux.shell_behind(), Some(1));

    // [A, B, Settings], B in front, B closes: A, not Settings.
    let mut mux = mux_with_tabs(2);
    mux.open_page(Page::Settings);
    mux.select_tab(1);
    assert!(!mux.close_tab(1));
    assert_eq!(mux.current_tab, 0);
    assert_eq!(mux.tabs[0].page(), None);

    // [A, Settings, C], C in front, C closes: A.
    let mut mux = mux_with_tabs(1);
    mux.open_page(Page::Settings);
    mux.create_tab(seed(0, 80, 24)).unwrap();
    assert_eq!(mux.current_tab, 2);
    assert!(!mux.close_tab(2));
    assert_eq!(mux.current_tab, 0);

    // The page itself closing goes back where it was opened from.
    let mut mux = mux_with_tabs(3);
    mux.select_tab(1);
    mux.open_page(Page::Settings);
    assert!(!mux.close_tab(3));
    assert_eq!(mux.current_tab, 1);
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
/// gets the one after it.
#[test]
fn a_page_takes_an_id_no_other_tab_has() {
    let mut mux = mux_with_tabs(2);
    mux.open_page(Page::Settings);
    mux.create_tab(seed(0, 80, 24)).unwrap();
    let ids: Vec<u64> = mux.tabs.iter().map(|tab| tab.id).collect();
    assert_eq!(ids, [0, 1, 2, 3]);
}

/// A page in front with no shell remembered and none before it
/// falls back on the first shell after it.
#[test]
fn a_page_with_no_shell_before_it_falls_back_on_the_first_after() {
    let mut mux = mux_with_tabs(0);
    mux.open_page(Page::Settings);
    mux.create_tab(seed(0, 80, 24)).unwrap();
    assert!(mux.select_tab(0), "the page is in front again");
    assert_eq!(
        (mux.shell_behind(), mux.front_shell_tab()),
        (Some(1), Some(1))
    );
}

/// The tab in front closes and a page would take its place: the
/// shell before the page comes to the front, and with none before
/// it, the first after.
#[test]
fn a_shell_closing_onto_a_page_goes_to_the_nearest_shell_before_it() {
    // [A, B, Settings, C], C in front, C closes: B, not A.
    let mut mux = mux_with_tabs(2);
    mux.open_page(Page::Settings);
    mux.create_tab(seed(0, 80, 24)).unwrap();
    let b = mux.tabs[1].id;
    assert!(!mux.close_tab(3));
    assert_eq!((mux.current_tab, mux.tabs[1].id), (1, b));

    // [A, Settings, C], A in front, A closes: C, the only shell.
    let mut mux = mux_with_tabs(1);
    mux.open_page(Page::Settings);
    mux.create_tab(seed(0, 80, 24)).unwrap();
    let c = mux.tabs[2].id;
    mux.select_tab(0);
    assert!(!mux.close_tab(0));
    assert_eq!((mux.current_tab, mux.tabs[1].id), (1, c));
}

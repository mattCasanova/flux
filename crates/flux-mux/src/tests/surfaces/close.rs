//! Closing a surface, and a shell going (closed or exited) in a tab
//! with surfaces: where the focus goes, what becomes of zoom and of
//! the shell under the surfaces, and the last shell, which empties the
//! tab and stays in it.

use flux_terminal::PaneId;
use log::Level;

use super::super::dividers::Splits;
use super::super::support::{mux_with_tabs, seed};
use super::{H, ROOM, V, in_front, no_error, one_error, placed, rect_of, shells, surface_focused};
use crate::{MuxState, Page};

/// Open a surface beside shell `beside`, or at the edge.
fn open(mux: &mut MuxState, beside: Option<PaneId>) -> PaneId {
    match beside {
        Some(shell) => mux.open_surface_beside(shell, 0.3),
        None => mux.open_surface_at_edge(0.25),
    }
    .unwrap()
}

/// Closed with the focus, a surface hands it to the shell it stood
/// over (the second of three, not the first nor the one beside it in
/// layout order); closed without, the focus stays. Either way the
/// leaves left are where they were before it opened, to the pixel,
/// zoom is off, and nothing is logged. At the edge, and beside the
/// second of three shells.
#[test]
fn a_closed_surface_gives_back_its_room_and_the_focus() {
    let (mut mux, ids) = shells(&[(0, H), (1, V)]);
    let before = placed(&mux.tabs[0]);
    for beside in [None, Some(ids[1])] {
        assert!(mux.focus_leaf(ids[1]));
        let id = open(&mut mux, beside);
        no_error(|| assert!(mux.close_surface(id)));
        let tab = &mux.tabs[0];
        let want = (before.clone(), ids[1], false);
        assert_eq!((placed(tab), tab.focus, tab.is_zoomed()), want);
        let id = open(&mut mux, beside);
        assert!(mux.focus_leaf(ids[0]));
        no_error(|| assert!(mux.close_surface(id)));
        let tab = &mux.tabs[0];
        let want = (before.clone(), ids[0], false);
        assert_eq!((placed(tab), tab.focus, tab.is_zoomed()), want);
    }
}

/// The table's rows for zoom, closing a surface at the edge: the
/// zoomed surface itself ends the zoom and hands the focus to the shell
/// under it; a hidden surface leaves a zoomed shell zoomed, over the
/// whole room, unless that shell is then alone.
#[test]
fn closing_a_surface_ends_zoom_only_where_it_must() {
    // The shells' splits; whether the surface (else the first shell)
    // is zoomed; then whether zoom stays, and whether the shell with
    // the focus has the whole room.
    let rows: [(&Splits, bool, bool, bool); 3] = [
        (&[(0, H)], true, false, false),
        (&[(0, H)], false, true, true),
        (&[], false, false, true),
    ];
    for (splits, on_surface, zoomed, whole) in rows {
        let (mut mux, ids) = shells(splits);
        let id = mux.open_surface_at_edge(0.25).unwrap();
        let shell = if on_surface {
            *ids.last().unwrap()
        } else {
            ids[0]
        };
        assert!(on_surface || mux.focus_leaf(shell));
        assert!(mux.tabs[0].toggle_zoom());
        no_error(|| assert!(mux.close_surface(id)));
        let tab = &mux.tabs[0];
        let now = (tab.is_zoomed(), tab.focus, rect_of(tab, shell) == ROOM);
        assert_eq!(now, (zoomed, shell, whole), "{splits:?}, {on_surface}");
    }
}

/// Refused, changing nothing and logging no error: an id that is no
/// surface of the tab in front (one unknown, a shell's, another tab's
/// surface), or no tab. The tab behind keeps its surface.
#[test]
fn closing_what_is_not_a_surface_of_the_tab_in_front_changes_nothing() {
    assert!(!MuxState::new().close_surface(0));
    let (mut mux, ids) = shells(&[(0, H)]);
    let id = mux.open_surface_at_edge(0.25).unwrap();
    mux.create_tab(seed(0, 80, 24)).unwrap();
    let other = mux.open_surface_at_edge(0.25).unwrap();
    assert!(mux.select_tab(0));
    assert!(mux.tabs[0].toggle_zoom());
    let tab = &mux.tabs[0];
    let was = (placed(tab), tab.focus, tab.is_zoomed(), tab.shell_under);
    let behind = placed(&mux.tabs[1]);
    no_error(|| {
        for stranger in [999, ids[0], other] {
            assert!(!mux.close_surface(stranger), "{stranger}");
        }
    });
    let tab = &mux.tabs[0];
    let now = (placed(tab), tab.focus, tab.is_zoomed(), tab.shell_under);
    assert_eq!(now, was);
    assert!(surface_focused(tab, id));
    assert_eq!(
        placed(&mux.tabs[1]),
        behind,
        "the tab behind keeps its surface"
    );
    assert!(surface_focused(&mux.tabs[1], other));
}

/// `close_focused_pane` with a surface in focus closes the surface,
/// hands the focus to the shell under it, and the tab is not empty
/// (with one shell or two). With the last shell in focus and a surface
/// open the tab is empty: true, with nothing taken out and nothing
/// logged.
#[test]
fn closing_the_focused_leaf_closes_a_surface_or_reports_the_last_shell() {
    for splits in [&[(0, H)][..], &[]] {
        let (mut mux, ids) = shells(splits);
        assert!(mux.focus_leaf(ids[0]));
        mux.open_surface_at_edge(0.25).unwrap();
        no_error(|| assert!(!mux.close_focused_pane()));
        let tab = &mux.tabs[0];
        assert_eq!((tab.root.leaf_ids(), tab.focus), (ids.clone(), ids[0]));
    }
    let (mut mux, ids) = shells(&[]);
    let id = mux.open_surface_at_edge(0.25).unwrap();
    assert!(mux.focus_leaf(ids[0]));
    let (empty, log) = flux_testlog::logged(|| mux.close_focused_pane());
    assert!(empty && log.is_empty(), "{log:?}");
    assert_eq!(mux.tabs[0].root.leaf_ids(), vec![ids[0], id]);
}

/// Shells A, B and C, a surface over one of them: that shell exits,
/// and the surface keeps the focus while the shell in front becomes
/// the heir, the next shell in layout order, else the one before (for
/// C, B: not the first). Nothing is logged.
#[test]
fn a_shell_that_exits_under_a_surface_hands_its_place_to_its_heir() {
    for (under, heir) in [(0, 1), (1, 2), (2, 1)] {
        let (mut mux, ids) = shells(&[(0, H), (1, V)]);
        assert!(mux.focus_leaf(ids[under]));
        let id = mux.open_surface_at_edge(0.25).unwrap();
        no_error(|| assert_eq!(mux.remove_pane_anywhere(ids[under]), None));
        let tab = &mux.tabs[0];
        assert!(surface_focused(tab, id), "{under} exited");
        let front = no_error(|| in_front(tab));
        assert_eq!(front, Some(ids[heir]), "{under} exited");
    }
}

/// A shell with the focus goes, a surface beside it and another shell
/// past that: the focus goes to the shell, over the surface. Whether
/// it exits or is closed.
#[test]
fn the_focus_passes_over_a_surface_to_the_next_shell() {
    for closed in [false, true] {
        let (mut mux, ids) = shells(&[(0, H)]);
        let viewer = mux.open_surface_beside(ids[0], 0.4).unwrap();
        assert!(mux.focus_leaf(ids[0]));
        no_error(|| {
            if closed {
                assert!(!mux.close_focused_pane());
            } else {
                assert_eq!(mux.remove_pane_anywhere(ids[0]), None);
            }
        });
        let tab = &mux.tabs[0];
        assert_eq!(
            (tab.focus, tab.root.leaf_ids()),
            (ids[1], vec![viewer, ids[1]])
        );
    }
}

/// Zoomed on a surface, a hidden shell exits: the zoom stands. Then
/// the last shell exits: the tab is empty, and still zoomed, holding
/// both.
#[test]
fn a_zoomed_surface_stays_zoomed_while_a_hidden_shell_exits() {
    let (mut mux, ids) = shells(&[(0, H)]);
    let id = mux.open_surface_at_edge(0.25).unwrap();
    assert!(mux.tabs[0].toggle_zoom());
    no_error(|| assert_eq!(mux.remove_pane_anywhere(ids[0]), None));
    assert!(mux.tabs[0].is_zoomed() && surface_focused(&mux.tabs[0], id));
    no_error(|| assert_eq!(mux.remove_pane_anywhere(ids[1]), Some(0)));
    let tab = &mux.tabs[0];
    assert_eq!(
        (tab.root.leaf_ids(), tab.is_zoomed()),
        (vec![ids[1], id], true)
    );
}

/// One shell and a surface in focus, in a tab not the first: the
/// shell exits. The tab is empty (`Some` of its place), the tree still
/// holds the shell, nothing is logged, and the shell in front is that
/// shell, found with no stand-in.
#[test]
fn the_last_shell_exiting_beside_a_surface_empties_the_tab_and_stays() {
    let mut mux = mux_with_tabs(2);
    let shell = mux.tabs[1].focus;
    mux.tabs[1].layout(ROOM, 1.0);
    let id = mux.open_surface_at_edge(0.25).unwrap();
    let ((gone, front), log) = flux_testlog::logged(|| {
        let gone = mux.remove_pane_anywhere(shell);
        (gone, in_front(&mux.tabs[1]))
    });
    assert_eq!((gone, front), (Some(1), Some(shell)));
    assert!(flux_testlog::at(&log, Level::Error).is_empty(), "{log:?}");
    let tab = &mux.tabs[1];
    assert_eq!(tab.root.leaf_ids(), vec![shell, id]);
    assert!(surface_focused(tab, id));
}

/// One shell and a surface, the focus naming neither (a bug
/// elsewhere): closing the focused leaf reports the tab empty, as for
/// a lone shell, takes nothing out, and says so.
#[test]
fn a_focus_naming_no_leaf_beside_a_surface_is_said() {
    let (mut mux, ids) = shells(&[]);
    let id = mux.open_surface_at_edge(0.25).unwrap();
    mux.tabs[0].focus = 999;
    let empty = one_error("focuses 999, which is none of its leaves", || {
        mux.close_focused_pane()
    });
    assert!(empty);
    assert_eq!(mux.tabs[0].root.leaf_ids(), vec![ids[0], id]);
}

/// A page's tab has no leaf in focus, and that is no bug: closing it
/// reports it empty, for the caller to close, and says nothing.
#[test]
fn closing_a_pages_tab_says_nothing() {
    let mut mux = mux_with_tabs(1);
    mux.open_page(Page::Settings);
    assert!(mux.focused_tab().is_some_and(|tab| tab.page().is_some()));
    assert!(no_error(|| mux.close_focused_pane()));
}

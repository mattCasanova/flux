//! The focus on a surface: `focused_leaf` names it, `focused_pane` is
//! none, and `shell_in_front` (and the tab's title) is the shell that
//! had the focus when a surface took it, whichever way it took it.
//! Moving the focus by place onto a surface and off, and by id.

use flux_terminal::PaneId;
use log::Level;

use super::super::support::{mux_with_tabs, seed};
use super::{H, ROOM, V, in_front, one_error, shells, surface, surface_focused};
use crate::{Leaf, MuxState, Page, PaneNode};

/// Give each shell of the first tab a title: its place, as a word.
fn titled(mux: &mut MuxState) {
    let names = ["first", "second", "third"];
    for (pane, name) in mux.tabs[0].root.panes_mut().into_iter().zip(names) {
        pane.title = Some(name.to_owned());
    }
}

/// A shell with the focus, then a surface opened: the surface is the
/// focused leaf and no pane is; the shell in front, and the title,
/// are the shell's that had the focus, not the first shell's.
#[test]
fn the_shell_in_front_is_the_one_the_surface_took_the_focus_from() {
    let (mut mux, ids) = shells(&[(0, H), (1, V)]);
    titled(&mut mux);
    assert!(mux.focus_leaf(ids[1]));
    let id = mux.open_surface_at_edge(0.25).unwrap();
    let tab = &mux.tabs[0];
    let Some(Leaf::Surface(surface)) = tab.focused_leaf() else {
        panic!("the surface has the focus: {:?}", tab.focused_leaf());
    };
    assert_eq!(surface.id(), id);
    assert!(tab.focused_pane().is_none());
    assert_eq!((in_front(tab), tab.title()), (Some(ids[1]), Some("second")));
    assert_eq!(tab.surfaces(), vec![surface]);
}

/// The app gives a shell the focus by writing `tab.focus`; a surface
/// that takes the focus after that stands over that shell.
#[test]
fn the_apps_own_write_of_the_focus_is_what_a_surface_stands_over() {
    let (mut mux, ids) = shells(&[(0, H)]);
    let id = mux.open_surface_at_edge(0.25).unwrap();
    mux.tabs[0].focus = ids[0];
    assert!(mux.focus_leaf(id));
    let tab = &mux.tabs[0];
    assert!(surface_focused(tab, id));
    assert_eq!(in_front(tab), Some(ids[0]));
}

/// A session restored with the focus on its second shell, then a
/// surface opened: the shell in front is that second shell.
#[test]
fn a_restored_focus_is_what_a_surface_stands_over() {
    let (mux, _) = shells(&[(0, H)]);
    let layout = mux.layout().unwrap();
    assert_eq!(layout.tabs[0].focus, 1);
    let mut back = mux_with_tabs(0);
    back.restore(&layout, |_| seed(0, 80, 24)).unwrap();
    back.tabs[0].layout(ROOM, 1.0);
    let second = back.tabs[0].root.ids()[1];
    let id = back.open_surface_at_edge(0.25).unwrap();
    assert!(surface_focused(&back.tabs[0], id));
    assert_eq!(in_front(&back.tabs[0]), Some(second));
}

/// A tab with a surface in focus moved to another group keeps its
/// leaves, its focus and its shell in front.
#[test]
fn a_tab_moved_to_another_group_keeps_its_surface_and_shell() {
    let (mut mux, ids) = shells(&[(0, H)]);
    assert!(mux.focus_leaf(ids[0]));
    let id = mux.open_surface_at_edge(0.25).unwrap();
    mux.create_group(seed(0, 80, 24)).unwrap();
    assert!(mux.select_tab(0));
    assert!(mux.move_tab(1));
    let tab = mux.focused_tab().unwrap();
    assert_eq!(tab.root.leaf_ids(), vec![ids[0], ids[1], id]);
    assert!(surface_focused(tab, id));
    assert_eq!(in_front(tab), Some(ids[0]));
}

/// From one surface to another, by opening and by `focus_leaf`, the
/// shell under them stays the one that last had the focus (here not
/// the first, so that a stand-in would show), and no error is logged.
/// Two surfaces at the edge: the second at the edge of the whole, the
/// first inside the first side.
#[test]
fn from_surface_to_surface_the_shell_under_stays() {
    let (mut mux, ids) = shells(&[(0, H)]);
    let column = mux.open_surface_at_edge(0.25).unwrap();
    let ((), log) = flux_testlog::logged(|| {
        let edge = mux.open_surface_at_edge(0.25).unwrap();
        let tab = &mux.tabs[0];
        assert_eq!(tab.root.leaf_ids(), vec![ids[0], ids[1], column, edge]);
        let surfaces: Vec<PaneId> = tab.surfaces().iter().map(|s| s.id()).collect();
        assert_eq!(surfaces, vec![column, edge]);
        assert!(surface_focused(tab, edge));
        assert_eq!(in_front(tab), Some(ids[1]));
        assert!(mux.focus_leaf(column));
        assert_eq!(in_front(&mux.tabs[0]), Some(ids[1]));
    });
    assert!(flux_testlog::at(&log, Level::Error).is_empty(), "{log:?}");
}

/// A surface in focus with no shell under it that the tab holds is a
/// bug elsewhere: it is logged, and the first shell stands in.
#[test]
fn a_surface_with_no_shell_under_it_says_so_and_the_first_stands_in() {
    let (mut mux, ids) = shells(&[(0, H)]);
    mux.open_surface_at_edge(0.25).unwrap();
    for under in [None, Some(999)] {
        mux.tabs[0].shell_under = under;
        let (front, log) = flux_testlog::logged(|| in_front(&mux.tabs[0]));
        assert_eq!(front, Some(ids[0]), "under {under:?}");
        let errors = flux_testlog::at(&log, Level::Error);
        assert!(
            errors.len() == 1 && errors[0].contains("the first shell stands in"),
            "{log:?}"
        );
    }
}

/// With a shell in focus the shell in front is that shell; on a page,
/// or with a focus the tab does not hold, there is none, as there is
/// no focused pane, and nothing is logged.
#[test]
fn with_no_surface_the_shell_in_front_is_the_focused_pane() {
    let (mut mux, ids) = shells(&[(0, H)]);
    mux.open_page(Page::Settings);
    let ((), log) = flux_testlog::logged(|| {
        assert_eq!(in_front(&mux.tabs[0]), Some(ids[1]));
        let page = mux.focused_tab().unwrap();
        assert_eq!((in_front(page), page.title()), (None, None));
        mux.tabs[0].focus = 999;
        assert_eq!((in_front(&mux.tabs[0]), mux.tabs[0].title()), (None, None));
    });
    assert!(log.is_empty(), "{log:?}");
}

/// One shell and a surface at the edge: right from the shell reaches
/// the surface, left from the surface the shell; past either there is
/// nowhere to go.
#[test]
fn the_focus_moves_onto_a_surface_and_back_by_place() {
    let (mut mux, ids) = shells(&[]);
    let id = mux.open_surface_at_edge(0.25).unwrap();
    let tab = &mut mux.tabs[0];
    assert!(tab.focus_direction(-1, 0));
    assert_eq!(tab.focus, ids[0]);
    assert!(!tab.focus_direction(-1, 0));
    assert!(tab.focus_direction(1, 0));
    assert!(surface_focused(tab, id));
    assert!(!tab.focus_direction(1, 0));
    assert_eq!(in_front(tab), Some(ids[0]));
}

/// Two stacked shells, then a column the whole height beside them:
/// right from either shell reaches the column, which then stands over
/// that shell; left from the column reaches the nearer shell, and of
/// two as near (the stack split in half) the top one, the first in
/// layout order.
#[test]
fn left_from_a_column_goes_to_the_nearer_shell_and_a_tie_to_the_top() {
    for (ratio, nearer) in [(0.3, 1), (0.5, 0), (0.7, 0)] {
        let (mut mux, ids) = shells(&[(0, V)]);
        if let PaneNode::Split { ratio: r, .. } = &mut mux.tabs[0].root {
            *r = ratio;
        }
        let id = mux.open_surface_at_edge(0.25).unwrap();
        for shell in [0, 1] {
            assert!(mux.focus_leaf(ids[shell]));
            let tab = &mut mux.tabs[0];
            assert!(tab.focus_direction(1, 0));
            assert!(surface_focused(tab, id), "right from shell {shell}");
            assert_eq!(in_front(tab), Some(ids[shell]));
            assert!(tab.focus_direction(-1, 0));
            assert_eq!(tab.focus, ids[nearer], "left at {ratio}");
        }
    }
}

/// A move that starts zoomed ends the zoom and moves among all the
/// leaves.
#[test]
fn a_move_from_a_zoomed_shell_onto_a_surface_ends_the_zoom() {
    let (mut mux, ids) = shells(&[]);
    let id = mux.open_surface_at_edge(0.25).unwrap();
    assert!(mux.focus_leaf(ids[0]));
    let tab = &mut mux.tabs[0];
    assert!(tab.toggle_zoom());
    assert!(tab.focus_direction(1, 0));
    assert!(!tab.is_zoomed() && surface_focused(tab, id));
}

/// `focus_leaf` takes a shell or a surface of the tab in front. An id
/// it does not hold, one of another tab's shells among them, is
/// refused, and nothing changes: the focus, the shell under the
/// surfaces, the zoom. With no tab there is nothing to focus.
#[test]
fn focus_leaf_takes_a_leaf_of_the_tab_in_front_only() {
    assert!(!MuxState::new().focus_leaf(0));
    let mut mux = mux_with_tabs(2);
    let elsewhere = mux.tabs[0].focus;
    let first = mux.tabs[1].focus;
    mux.split_focused(H, seed(0, 40, 24)).unwrap();
    mux.tabs[1].layout(ROOM, 1.0);
    let id = mux.open_surface_at_edge(0.25).unwrap();
    assert!(mux.focus_leaf(first));
    assert_eq!(mux.tabs[1].focus, first);
    assert!(mux.focus_leaf(id));
    assert!(surface_focused(&mux.tabs[1], id));
    assert_eq!(in_front(&mux.tabs[1]), Some(first));
    let tab = &mux.tabs[1];
    let was = (tab.focus, tab.shell_under, tab.root.leaf_ids());
    for stranger in [999, elsewhere] {
        assert!(!mux.focus_leaf(stranger), "{stranger}");
    }
    let tab = &mux.tabs[1];
    assert_eq!((tab.focus, tab.shell_under, tab.root.leaf_ids()), was);
}

/// Under zoom, the focus to another leaf ends the zoom; to the zoomed
/// leaf, or refused, it keeps it.
#[test]
fn focus_leaf_ends_zoom_unless_to_the_zoomed_leaf() {
    let (mut mux, ids) = shells(&[(0, H)]);
    let id = mux.open_surface_at_edge(0.25).unwrap();
    assert!(mux.focus_leaf(ids[1]));
    assert!(mux.tabs[0].toggle_zoom());
    assert!(mux.focus_leaf(ids[1]));
    assert!(!mux.focus_leaf(999));
    assert!(mux.tabs[0].is_zoomed(), "to the zoomed leaf, or refused");
    assert!(mux.focus_leaf(id));
    assert!(!mux.tabs[0].is_zoomed(), "to another leaf");
}

/// A tab of a surface and no shell at all (no call makes one) has no
/// shell in front, and the error says so, not that one stands in.
#[test]
fn a_tab_of_surfaces_alone_has_no_shell_in_front_and_says_so() {
    let mut mux = mux_with_tabs(1);
    let tab = &mut mux.tabs[0];
    tab.root = surface(50);
    tab.focus = 50;
    let front = one_error("holds no shell; no shell is in front", || {
        in_front(&mux.tabs[0])
    });
    assert_eq!(front, None);
}

/// Shells A | B, a column at the edge opened over A, then a viewer
/// beside B: A | B | viewer | column. By place the focus goes from the
/// viewer right to the column and back left, and from the zoomed
/// column left to the viewer, ending the zoom. The shell under the
/// surfaces stays A throughout.
#[test]
fn the_focus_moves_by_place_from_surface_to_surface() {
    let (mut mux, ids) = shells(&[(0, H)]);
    assert!(mux.focus_leaf(ids[0]));
    let column = mux.open_surface_at_edge(0.25).unwrap();
    let viewer = mux.open_surface_beside(ids[1], 0.4).unwrap();
    let tab = &mut mux.tabs[0];
    assert_eq!(tab.root.leaf_ids(), vec![ids[0], ids[1], viewer, column]);
    for (dx, to) in [(1, column), (-1, viewer), (1, column)] {
        assert!(
            tab.focus_direction(dx, 0) && tab.focus == to,
            "{dx} to {to}"
        );
        assert_eq!(tab.shell_under, Some(ids[0]));
    }
    assert!(tab.toggle_zoom() && tab.focus_direction(-1, 0));
    let now = (tab.focus, tab.is_zoomed(), in_front(tab));
    assert_eq!(now, (viewer, false, Some(ids[0])));
}

//! Splitting with surfaces: with a surface in focus `split_focused`
//! splits nothing and starts nothing; `split_pane` splits the shell it
//! is given, wherever the focus is.

use std::sync::Arc;
use std::sync::atomic::{AtomicU16, Ordering};

use flux_terminal::PaneId;
use log::Level;

use super::super::support::{counted_mux, seed};
use flux_types::Rect;

use super::{H, ROOM, V, no_error, rect_of, surface_focused};
use crate::{Leaf, MuxState, Page, Tab};

/// Two tabs, the second in front: shells A | B, then a column at the
/// edge with the focus, over B. How many shells were started, and the
/// ids of A, B and the column.
fn with_column() -> (MuxState, Arc<AtomicU16>, [PaneId; 3]) {
    let (mut mux, spawned) = counted_mux(2);
    let a = mux.tabs[1].focus;
    let b = mux.split_focused(H, seed(0, 40, 24)).unwrap();
    mux.tabs[1].layout(ROOM, 1.0);
    let column = mux.open_surface_at_edge(0.25).unwrap();
    (mux, spawned, [a, b, column])
}

/// What a refused split must leave as it was: the tab in front's
/// leaves, focus, zoom and shell under the surfaces, the next id, and
/// the shells started.
type Kept = (Vec<PaneId>, PaneId, bool, Option<PaneId>, PaneId, u16);

fn kept(mux: &MuxState, spawned: &AtomicU16) -> Kept {
    let tab = &mux.tabs[1];
    (
        tab.root.leaf_ids(),
        tab.focus,
        tab.is_zoomed(),
        tab.shell_under,
        mux.next_pane_id,
        spawned.load(Ordering::SeqCst),
    )
}

/// With a surface in focus, zoomed or not, `split_focused` is an error
/// that says so, logged at debug and not as an error; no shell is
/// started and nothing changes.
#[test]
fn split_focused_on_a_surface_is_refused_and_starts_no_shell() {
    let (mut mux, spawned, _) = with_column();
    for zoom in [false, true] {
        if zoom {
            assert!(mux.tabs[1].toggle_zoom());
        }
        let was = kept(&mux, &spawned);
        let (error, log) =
            flux_testlog::logged(|| mux.split_focused(V, seed(0, 40, 12)).unwrap_err());
        assert!(error.to_string().contains("surface"), "{error}");
        assert!(flux_testlog::at(&log, Level::Error).is_empty(), "{log:?}");
        let said = flux_testlog::at(&log, Level::Debug);
        assert!(
            said.len() == 1 && said[0].contains("no shell to split"),
            "{log:?}"
        );
        assert_eq!(kept(&mux, &spawned), was, "zoomed: {zoom}");
    }
}

/// The rects of `shells` in `tab`.
fn rects(tab: &Tab, shells: [PaneId; 2]) -> [Rect; 2] {
    shells.map(|id| rect_of(tab, id))
}

/// Whether `tab`, laid out after shell `split` of the two `shells` was
/// split down, holds that shell in the top half of its rect in `was`
/// (less the gap) and the other shell where it was.
fn split_down(tab: &Tab, shells: [PaneId; 2], split: usize, was: [Rect; 2]) -> bool {
    let mut want = was;
    let top = &mut want[split];
    top.height = (top.height - 14.0) / 2.0;
    rects(tab, shells) == want
}

/// `split_pane` on a shell while a surface has the focus splits that
/// shell, the first or the second, and no other: laid out, its rect
/// is halved and the other shell's is as it was. The new shell takes
/// the focus. A shell is started for it.
#[test]
fn split_pane_splits_the_shell_named_wherever_the_focus_is() {
    for split in [0, 1] {
        let (mut mux, spawned, [a, b, column]) = with_column();
        let was = rects(&mux.tabs[1], [a, b]);
        let target = [a, b][split];
        let new = no_error(|| mux.split_pane(target, V, seed(0, 40, 12)).unwrap());
        let tab = &mut mux.tabs[1];
        tab.layout(ROOM, 1.0);
        let mut order = vec![a, b, column];
        order.insert(split + 1, new);
        assert_eq!(tab.root.leaf_ids(), order);
        assert!(split_down(tab, [a, b], split, was), "split {split}");
        assert_eq!((tab.focus, spawned.load(Ordering::SeqCst)), (new, 4));
    }
}

/// Under a zoomed surface `split_pane` ends the zoom and splits the
/// shell named, the second here: laid out, as the app does after a
/// split, that shell's rect is halved, the first shell's is as it was,
/// and the new shell is on screen with room of its own inside the
/// tab's.
#[test]
fn split_pane_under_a_zoomed_surface_ends_the_zoom() {
    let (mut mux, _, [a, b, column]) = with_column();
    let was = rects(&mux.tabs[1], [a, b]);
    assert!(mux.tabs[1].toggle_zoom());
    let new = mux.split_pane(b, V, seed(0, 40, 12)).unwrap();
    let tab = &mut mux.tabs[1];
    assert_eq!((tab.is_zoomed(), tab.focus), (false, new));
    tab.layout(ROOM, 1.0);
    assert_eq!(tab.root.leaf_ids(), vec![a, b, new, column]);
    assert!(split_down(tab, [a, b], 1, was));
    let seen: Vec<PaneId> = tab.visible_leaves().iter().map(Leaf::id).collect();
    assert!(seen.contains(&new) && seen.contains(&column), "{seen:?}");
    let rect = tab.focused_pane().unwrap().viewport;
    let inside = rect.x >= ROOM.x
        && rect.y >= ROOM.y
        && rect.x + rect.width <= ROOM.x + ROOM.width
        && rect.y + rect.height <= ROOM.y + ROOM.height;
    assert!(inside && rect.width > 0.0 && rect.height > 0.0, "{rect:?}");
}

/// `split_pane` refuses what is not a shell of the tab in front: a
/// surface's id, an unknown id, a shell of another tab, any shell
/// with a page in front. No shell is started, a zoom stands, nothing
/// changes, and no error is logged.
#[test]
fn split_pane_refuses_what_is_not_a_shell_of_the_tab_in_front() {
    let (mut mux, spawned, [a, _, column]) = with_column();
    let elsewhere = mux.tabs[0].focus;
    assert!(mux.tabs[1].toggle_zoom());
    let was = kept(&mux, &spawned);
    no_error(|| {
        for target in [column, 999, elsewhere] {
            mux.split_pane(target, V, seed(0, 40, 12)).unwrap_err();
        }
    });
    assert_eq!(kept(&mux, &spawned), was);
    mux.open_page(Page::Settings);
    no_error(|| mux.split_pane(a, V, seed(0, 40, 12)).unwrap_err());
    assert_eq!(kept(&mux, &spawned), was);
    assert!(surface_focused(&mux.tabs[1], column));
}

//! The saved layout of a tab with surfaces: its shells alone, as the
//! tab writes with its surfaces closed; the focus is the shell in
//! front, and a zoom is written only where a shell is zoomed over other
//! shells.

use flux_terminal::PaneId;

use super::super::support::{counted_mux, seed};
use super::{H, V, no_error, one_error, shells};
use crate::{Layout, MuxState, NodeLayout};

/// Three shells, `A | (B / C)`, in the folders `/s0`, `/s1` and `/s2`.
fn three() -> (MuxState, Vec<PaneId>) {
    let (mut mux, ids) = shells(&[(0, H), (1, V)]);
    for (n, pane) in mux.tabs[0].root.panes_mut().into_iter().enumerate() {
        let report = format!("\x1b]7;file://localhost/s{n}\x1b\\");
        pane.terminal
            .process_bytes(report.as_bytes(), std::time::Instant::now());
    }
    (mux, ids)
}

/// The folders written for `node`, in order.
fn folders(node: &NodeLayout) -> Vec<String> {
    match node {
        NodeLayout::Pane { cwd } => vec![format!("{cwd:?}")],
        NodeLayout::Split { first, second, .. } => {
            let mut out = folders(first);
            out.extend(folders(second));
            out
        }
    }
}

/// The folders `paths` as [`folders`] writes them.
fn named(paths: &[&str]) -> Vec<String> {
    let path = |at: &&str| format!("{:?}", Some(std::path::Path::new(at)));
    paths.iter().map(path).collect()
}

/// The focus and zoom the tab in front is written with; the picture
/// must pass `validate`.
fn written(mux: &MuxState) -> (usize, bool) {
    let layout = mux.layout().unwrap();
    layout.validate().unwrap();
    (layout.tabs[0].focus, layout.tabs[0].zoomed)
}

/// A column, a viewer beside the second of three shells, and both,
/// each opened with the focus on the second shell: the tab writes what
/// it writes with its surfaces closed, byte for byte, the focus the
/// second shell's place. It passes `validate`; read back, it builds
/// the three shells and no surface.
#[test]
fn a_tab_with_surfaces_writes_its_shells_as_with_them_closed() {
    for (column, viewer) in [(true, false), (false, true), (true, true)] {
        let (mut mux, ids) = three();
        assert!(mux.focus_leaf(ids[1]));
        let mut opened = Vec::new();
        if column {
            opened.push(mux.open_surface_at_edge(0.25).unwrap());
        }
        if viewer {
            opened.push(mux.open_surface_beside(ids[1], 0.3).unwrap());
        }
        let with = mux.layout().unwrap();
        for surface in opened {
            assert!(mux.close_surface(surface));
        }
        let without = mux.layout().unwrap();
        let text = with.to_toml().unwrap();
        assert_eq!((&with, &text), (&without, &without.to_toml().unwrap()));
        assert_eq!(
            (with.tabs[0].focus, folders(&with.tabs[0].root)),
            (1, named(&["/s0", "/s1", "/s2"]))
        );
        let (mut fresh, _) = counted_mux(0);
        fresh
            .restore(&Layout::from_toml(&text).unwrap(), |_| seed(0, 80, 24))
            .unwrap();
        let tab = &fresh.tabs[0];
        assert_eq!((tab.root.panes().len(), tab.surfaces().len()), (3, 0));
    }
}

/// A surface first in its split (the shell it opened beside, A, has
/// exited) is written as nothing, and the shells after it as they
/// stand: as with it closed.
#[test]
fn a_surface_first_in_its_split_is_written_as_nothing() {
    let (mut mux, ids) = three();
    let viewer = mux.open_surface_beside(ids[0], 0.3).unwrap();
    assert_eq!(mux.remove_pane_anywhere(ids[0]), None);
    assert_eq!(mux.tabs[0].root.leaf_ids(), vec![viewer, ids[1], ids[2]]);
    let with = mux.layout().unwrap();
    assert!(mux.close_surface(viewer));
    assert_eq!(with, mux.layout().unwrap());
    assert_eq!(folders(&with.tabs[0].root), named(&["/s1", "/s2"]));
}

/// A shell zoomed over other shells, a column open, is written zoomed.
/// A zoomed column is not, and its focus is the shell under it (C, the
/// third). A lone shell zoomed beside a column is not either, and the
/// picture passes `validate`.
#[test]
fn a_zoom_is_written_only_on_a_shell_over_other_shells() {
    let (mut mux, ids) = three();
    mux.open_surface_at_edge(0.25).unwrap();
    assert!(mux.tabs[0].toggle_zoom());
    assert_eq!(written(&mux), (2, false));
    assert!(mux.focus_leaf(ids[0]) && mux.tabs[0].toggle_zoom());
    assert_eq!(written(&mux), (0, true));

    let (mut mux, ids) = shells(&[]);
    mux.open_surface_at_edge(0.25).unwrap();
    assert!(mux.focus_leaf(ids[0]) && mux.tabs[0].toggle_zoom());
    assert!(mux.tabs[0].is_zoomed());
    assert_eq!(written(&mux), (0, false));
}

/// A lone shell zoomed with no surface to hide (no call makes one):
/// written not zoomed, and said; the file reads back. Beside a surface
/// the same zoom is written not zoomed, and nothing is said; one of
/// two shells zoomed is written zoomed, and nothing is said.
#[test]
fn a_lone_shell_zoomed_over_nothing_is_written_not_zoomed_and_said() {
    let (mut mux, ids) = shells(&[]);
    mux.tabs[0].zoomed = Some(ids[0]);
    assert!(mux.tabs[0].is_zoomed());
    let layout = one_error("zoomed on its one pane", || mux.layout().unwrap());
    assert!(!layout.tabs[0].zoomed);
    let text = layout.to_toml().unwrap();
    assert_eq!(Layout::from_toml(&text).unwrap(), layout);

    let (mut mux, ids) = shells(&[]);
    mux.open_surface_at_edge(0.25).unwrap();
    assert!(mux.focus_leaf(ids[0]) && mux.tabs[0].toggle_zoom());
    let layout = no_error(|| mux.layout().unwrap());
    assert!(!layout.tabs[0].zoomed);

    let (mut mux, _) = shells(&[(0, H)]);
    assert!(mux.tabs[0].toggle_zoom());
    let layout = no_error(|| mux.layout().unwrap());
    assert!(layout.tabs[0].zoomed);
}

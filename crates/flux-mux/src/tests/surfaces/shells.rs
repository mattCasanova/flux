//! What walks a mux's shells, with surfaces open: it sees the shells
//! alone, as it would with the surfaces closed. A guard only: it shows
//! that surfaces add nothing here, not that they work.

use std::time::Instant;

use flux_terminal::PaneId;

use super::super::support::{RUN, done, mux_with_tabs};
use super::ROOM;
use crate::{Attention, MuxState};

/// Two tabs of one shell, the second in front, a column open in each:
/// the focus is on a surface in both. The ids of the two shells.
fn two_with_columns() -> (MuxState, [PaneId; 2]) {
    let mut mux = mux_with_tabs(2);
    let shells = [mux.tabs[0].focus, mux.tabs[1].focus];
    for tab in [0, 1] {
        assert!(tab == mux.current_tab || mux.select_tab(tab));
        mux.tabs[tab].layout(ROOM, 1.0);
        mux.open_surface_at_edge(0.25).unwrap();
    }
    assert!(mux.tabs.iter().all(|tab| tab.focused_pane().is_none()));
    (mux, shells)
}

/// Feed `bytes` to shell `id` of tab `tab`, then track activity:
/// the panes it says ended.
fn feed_shell(mux: &mut MuxState, tab: usize, id: PaneId, bytes: &[u8]) -> Vec<PaneId> {
    let pane = mux.tabs[tab].root.find_mut(id).unwrap();
    pane.terminal.process_bytes(bytes, Instant::now());
    mux.track_activity()
}

/// `no_shells_left` is false, and `all_panes_mut` lists each shell
/// once, with its tab, and no surface.
#[test]
fn the_shells_are_listed_and_the_surfaces_are_not() {
    let (mut mux, [first, second]) = two_with_columns();
    assert!(!mux.no_shells_left());
    let all: Vec<(usize, PaneId)> = mux
        .all_panes_mut()
        .into_iter()
        .map(|(tab, pane)| (tab, pane.id))
        .collect();
    assert_eq!(all, vec![(0, first), (1, second)]);
}

/// A command finishes in the tab in front while a surface has the
/// focus, and the bell rings there: no flag. In the tab behind, with a
/// surface in focus too, a failed command flags it. Each shell is
/// named as ended when its command ends, and not before.
#[test]
fn a_command_beside_a_surface_flags_its_tab_as_without_one() {
    let (mut mux, [first, second]) = two_with_columns();
    assert_eq!(feed_shell(&mut mux, 1, second, RUN), vec![]);
    assert_eq!(feed_shell(&mut mux, 1, second, &done(0)), vec![second]);
    mux.note_bell(1);
    assert_eq!(mux.tabs[1].attention, None);
    assert_eq!(feed_shell(&mut mux, 0, first, RUN), vec![]);
    assert_eq!(feed_shell(&mut mux, 0, first, &done(2)), vec![first]);
    assert_eq!(mux.tabs[0].attention, Some(Attention::Failed));
}

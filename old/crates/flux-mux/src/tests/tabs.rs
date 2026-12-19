//! Tabs: making them, their titles, choosing and closing them.

use std::sync::Arc;
use std::sync::atomic::{AtomicU16, Ordering};

use flux_terminal::SpawnSpec;

use super::support::{FakeDomain, mux_with_tabs, seed};
use crate::{MuxState, NewPane, SplitAxis};

/// A title set while a pane was unfocused is the tab's title once
/// that pane is focused — it used to be dropped.
#[test]
fn a_tabs_title_is_its_focused_panes_title() {
    let mut mux = mux_with_tabs(1);
    mux.split_focused(SplitAxis::Horizontal, seed(0, 80, 24))
        .unwrap();
    let ids = mux.tabs[0].root.ids();
    let (first, second) = (ids[0], ids[1]);
    assert_eq!(mux.tabs[0].focus, second, "the new pane has focus");
    assert_eq!(mux.tabs[0].title(), None);

    // The unfocused pane sets a title; then the focused one does.
    mux.tabs[0].root.find_mut(first).unwrap().title = Some("build".into());
    assert_eq!(mux.tabs[0].title(), None);
    mux.tabs[0].root.find_mut(second).unwrap().title = Some("editor".into());
    assert_eq!(mux.tabs[0].title(), Some("editor"));

    mux.tabs[0].focus = first;
    assert_eq!(mux.tabs[0].title(), Some("build"));
}

#[test]
fn create_tab_spawns_through_the_domain_and_focuses_it() {
    let spawned = Arc::new(AtomicU16::new(0));
    let mut mux = MuxState::new();
    mux.add_domain(Box::new(FakeDomain {
        id: 7,
        spawned: spawned.clone(),
        specs: Arc::default(),
    }));
    assert!(mux.focused_pane().is_none(), "no tabs yet");

    mux.create_tab(seed(7, 80, 24)).unwrap();
    assert_eq!(spawned.load(Ordering::SeqCst), 1);
    assert_eq!(mux.tabs.len(), 1);
    assert_eq!(mux.current_tab, 0);

    let pane = mux.focused_pane_mut().unwrap();
    pane.pty.write(b"ls\r").unwrap();
    pane.terminal
        .process_bytes(b"output\r\n", std::time::Instant::now());

    // A second tab takes focus; ids stay distinct.
    mux.create_tab(seed(7, 80, 24)).unwrap();
    assert_eq!(mux.current_tab, 1);
    assert_ne!(mux.tabs[0].root.ids(), mux.tabs[1].root.ids());
    assert_ne!(mux.tabs[0].id, mux.tabs[1].id);
}

/// What the caller asks to run is what the domain is asked to
/// start, for a new tab and for a split alike.
#[test]
fn the_spec_reaches_the_domain_unchanged() {
    let specs = Arc::new(std::sync::Mutex::new(Vec::new()));
    let mut mux = MuxState::new();
    mux.add_domain(Box::new(FakeDomain {
        id: 0,
        spawned: Arc::new(AtomicU16::new(0)),
        specs: specs.clone(),
    }));
    let in_tmp = SpawnSpec {
        command: Some(vec!["htop".into()]),
        cwd: Some("/tmp".into()),
        env: vec![("A".into(), "b".into())],
    };
    mux.create_tab(NewPane {
        spec: in_tmp.clone(),
        ..seed(0, 80, 24)
    })
    .unwrap();
    mux.split_focused(SplitAxis::Horizontal, seed(0, 40, 24))
        .unwrap();
    assert_eq!(*specs.lock().unwrap(), [in_tmp, SpawnSpec::default()]);
}

#[test]
fn select_and_cycle_wrap_and_ignore_out_of_range() {
    let mut mux = mux_with_tabs(3);
    assert_eq!(mux.current_tab, 2, "newest tab focused");
    assert!(mux.select_tab(0));
    assert!(!mux.select_tab(0), "already focused");
    assert!(!mux.select_tab(9), "out of range is a no-op");
    assert_eq!(mux.current_tab, 0);
    assert!(mux.cycle_tab(-1));
    assert_eq!(mux.current_tab, 2, "wraps backward");
    assert!(mux.cycle_tab(1));
    assert_eq!(mux.current_tab, 0, "wraps forward");
    let mut single = mux_with_tabs(1);
    assert!(!single.cycle_tab(1), "single tab has nothing to cycle");
}

#[test]
fn close_tab_keeps_focus_sensible() {
    let mut mux = mux_with_tabs(3);
    mux.select_tab(1);
    assert!(!mux.close_tab(0));
    assert_eq!(mux.current_tab, 0);
    assert_eq!(mux.tabs.len(), 2);
    mux.select_tab(1);
    assert!(!mux.close_tab(1));
    assert_eq!(mux.current_tab, 0);
    assert!(mux.close_tab(0));
    assert!(mux.focused_pane().is_none());
}

#[test]
fn create_tab_with_unknown_domain_errors() {
    let mut mux = MuxState::new();
    let result = mux.create_tab(seed(99, 80, 24));
    let err = result.expect_err("unknown domain must error");
    assert!(err.to_string().contains("no domain"), "{err}");
}

/// Draining every shell needs every pane, each with the number of
/// the tab it is in.
#[test]
fn every_pane_is_listed_with_the_number_of_its_tab() {
    let mut mux = mux_with_tabs(2);
    mux.split_focused(SplitAxis::Horizontal, seed(0, 40, 24))
        .unwrap();
    let want: Vec<_> = [0, 1, 1].into_iter().zip(0..3).collect();
    let listed: Vec<_> = mux
        .all_panes_mut()
        .into_iter()
        .map(|(tab, pane)| (tab, pane.id))
        .collect();
    assert_eq!(listed, want);
}

/// The number one past the last tab names no tab, as any larger
/// number does: nothing is chosen and nothing is closed.
#[test]
fn the_number_just_past_the_last_tab_names_no_tab() {
    let mut mux = mux_with_tabs(2);
    let chosen = mux.select_tab(2);
    let nothing_left = mux.close_tab(2);
    assert_eq!(
        (chosen, nothing_left, mux.current_tab, mux.tabs.len()),
        (false, false, 1, 2)
    );
}

#[test]
fn two_tabs_are_enough_to_cycle_and_none_is_not() {
    let mut mux = mux_with_tabs(2);
    let mut seen = Vec::new();
    for step in [1, 1, -1] {
        seen.push((mux.cycle_tab(step), mux.current_tab));
    }
    assert_eq!(seen, [(true, 0), (true, 1), (true, 0)]);
    assert!(!MuxState::new().cycle_tab(1), "no tabs: nothing to cycle");
}

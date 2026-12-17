//! Groups in the last session: saved as they change, brought back at
//! launch, and kept out of a second Flux's hands.

use crate::keys::Action;

use super::scratch::Scratch;
use super::test_app::TestApp;

/// Each group's name, its tabs, and its tab last in front.
fn groups_of(t: &TestApp) -> Vec<(Option<String>, std::ops::Range<usize>, usize)> {
    let groups = t.app.term.mux.groups();
    let group = |g: crate::mux::GroupView<'_>| (g.name.map(str::to_string), g.tabs, g.front);
    groups.into_iter().map(group).collect()
}

/// Quit with two groups, the second named, each with another tab in
/// front than its last, and the closed one's neither its first (what
/// a file with no front gives); launch again: the same groups, names
/// and front tabs, the same tab on screen, and a row for each group.
#[test]
fn groups_names_and_front_tabs_come_back_at_launch() {
    let scratch = Scratch::new("groups");
    let Some(mut t) = TestApp::launch(&scratch) else {
        return;
    };
    t.act(Action::NewTab);
    t.act(Action::NewGroup);
    t.act(Action::NewTab);
    t.act(Action::NewTab);
    assert!(t.app.term.mux.name_group(1, Some("sites".into())));
    t.app.select_tab(3);
    t.app.select_tab(0);
    let saved = groups_of(&t);
    assert_eq!(
        saved,
        [(None, 0..2, 0), (Some("sites".into()), 2..5, 3)],
        "group 1's front is its first tab, group 2's its middle one"
    );
    t.quit();

    let mut again = TestApp::launch(&scratch).unwrap();
    assert_eq!(groups_of(&again), saved);
    assert_eq!(again.current_tab(), 0);
    let (list, ..) = again.app.sidebar.last_drawn.clone().unwrap();
    assert_eq!(list.open_box, Some(0..3), "group 1's row and its tabs");
    again.act(Action::Group2);
    assert_eq!(again.current_tab(), 3);
}

/// Every change to the groups is saved before long, with no quit: a
/// Flux that dies comes back with the groups as they last were, the
/// closed one's front among them.
#[test]
fn every_change_to_the_groups_is_saved_without_a_quit() {
    let scratch = Scratch::new("groups-crash");
    let Some(mut t) = TestApp::launch(&scratch) else {
        return;
    };
    t.act(Action::NewTab);
    t.settle();
    let changes = [
        Action::NewGroup,
        Action::NewTab,
        Action::MoveTabUp,
        Action::Group1,
        Action::MoveTabDown,
        Action::NextGroup,
        Action::PrevGroup,
        Action::MoveTabDown,
        Action::Group1,
    ];
    for change in changes {
        t.act(change);
        let due = t.app.term.session_save_due.is_some();
        assert!(due, "{change:?} is to be saved");
        t.settle();
    }
    let layout = t.app.term.mux.layout().unwrap();
    let groups = groups_of(&t);
    let closed = (groups[1].1.clone(), groups[1].2);
    assert_eq!(closed, (1..4, 2), "the closed group's front: not its first");
    t.crash();

    let again = TestApp::launch(&scratch).unwrap();
    assert_eq!(again.app.term.mux.layout().unwrap(), layout);
    assert_eq!(groups_of(&again), groups);
}

/// A second Flux keeps its groups to itself: starting, switching and
/// moving them never touches the first one's saved layout.
#[test]
fn a_second_flux_saves_none_of_its_groups() {
    let scratch = Scratch::new("groups-second");
    let Some(mut first) = TestApp::launch(&scratch) else {
        return;
    };
    first.act(Action::NewGroup);
    first.settle();
    let saved = scratch.saved();

    let mut second = TestApp::launch(&scratch).unwrap();
    assert!(second.app.term.session.is_none(), "the first one owns it");
    let changes = [
        Action::NewGroup,
        Action::NewTab,
        Action::MoveTabUp,
        Action::Group1,
    ];
    for change in changes {
        second.act(change);
        assert!(second.app.term.session_save_due.is_none(), "{change:?}");
        second.settle();
    }
    assert_eq!(scratch.saved(), saved, "not while the first runs");
    first.quit();
    let saved = scratch.saved();
    second.act(Action::NewGroup);
    second.settle();
    second.quit();
    assert_eq!(scratch.saved(), saved, "nor once it has quit");
}

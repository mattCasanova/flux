//! The tab on screen moved up and down the list, by its keys, the
//! palette and the menu bar: what each does to the groups, the
//! sidebar's rows, the pointer over them and the session.

use flux_renderer::{SidebarList, SidebarRow};
use winit::keyboard::NamedKey;

use crate::keys::Action;
use crate::menu::Entry;

use super::groups::two_groups;
use super::scratch::Scratch;
use super::test_app::TestApp;

/// How an action is asked for.
#[derive(Debug, Clone, Copy)]
pub(super) enum Way {
    Key,
    Palette,
    Menu,
}

impl TestApp {
    /// Run `action` the way `way` asks for it.
    pub(super) fn ask(&mut self, action: Action, way: Way) {
        match way {
            Way::Key => self.act(action),
            Way::Palette => {
                self.act(Action::CommandPalette);
                self.type_text(action.info().label);
                assert_eq!(self.app.overlays.palette.picked(), Some(action));
                self.key(NamedKey::Enter);
            }
            Way::Menu => self.app.run_menu_action(action, self.app.now()),
        }
    }

    /// The ids in the list's order, each group's places, and the tab
    /// on screen.
    pub(super) fn arranged(&self) -> (Vec<u64>, Vec<std::ops::Range<usize>>, usize) {
        let ids = self.app.term.mux.tabs.iter().map(|tab| tab.id);
        (ids.collect(), self.group_tabs(), self.current_tab())
    }
}

/// Group 1 holding tabs 0 and 1, group 2 tabs 2 and 3, the last on
/// screen.
fn four_tabs(launched: Option<&Scratch>) -> Option<TestApp> {
    let mut t = match launched {
        Some(scratch) => TestApp::launch(scratch)?,
        None => TestApp::new()?,
    };
    t.act(Action::NewTab);
    t.act(Action::NewGroup);
    t.act(Action::NewTab);
    assert_eq!((t.group_tabs(), t.current_tab()), (vec![0..2, 2..4], 3));
    Some(t)
}

/// By key, by the palette and by the menu bar, each move does to the
/// tabs what the mux's own step does to a twin, and the session is to
/// be saved after it: up inside the group, up into the group above,
/// up again, then down twice, the second into the group below.
#[test]
fn each_way_of_asking_moves_the_tab_as_the_mux_does() {
    use Action::{MoveTabDown as Down, MoveTabUp as Up};
    for way in [Way::Key, Way::Palette, Way::Menu] {
        let scratch = Scratch::new(&format!("move-tab-{way:?}"));
        let (Some(mut t), Some(mut twin)) = (four_tabs(Some(&scratch)), four_tabs(None)) else {
            return;
        };
        t.settle();
        for action in [Up, Up, Up, Down, Down] {
            t.ask(action, way);
            assert!(
                twin.app
                    .term
                    .mux
                    .step_tab(if action == Up { -1 } else { 1 })
            );
            assert_eq!(t.arranged(), twin.arranged(), "{action:?} by {way:?}");
            let due = t.app.term.session_save_due.is_some();
            assert!(due, "{action:?} by {way:?} is to be saved");
            t.settle();
        }
        assert_eq!(t.group_tabs(), [0..2, 2..4], "{way:?}");
        assert_eq!(t.tab_id(2), twin.tab_id(2), "{way:?}");
    }
}

/// With one tab neither move has anywhere to go: nothing changes and
/// nothing is to be saved, however it is asked for.
#[test]
fn with_one_tab_a_move_does_nothing_and_saves_nothing() {
    for way in [Way::Key, Way::Palette, Way::Menu] {
        let scratch = Scratch::new(&format!("move-one-{way:?}"));
        let Some(mut t) = TestApp::launch(&scratch) else {
            return;
        };
        t.settle();
        let before = t.arranged();
        for action in [Action::MoveTabUp, Action::MoveTabDown] {
            t.ask(action, way);
            assert_eq!(t.arranged(), before, "{action:?} by {way:?}");
            let due = t.app.term.session_save_due.is_some();
            assert!(!due, "{action:?} by {way:?} is to be saved");
        }
    }
}

/// Each move is found by the words of its own label: "Move tab up"
/// takes the tab up the list, "Move tab down" down. (Asked for by
/// `action.info().label`, a pair of swapped labels would not show.)
#[test]
fn each_move_is_named_for_the_way_it_goes() {
    let Some(mut t) = four_tabs(None) else { return };
    for (words, to) in [("Move tab up", 2), ("Move tab down", 3)] {
        t.act(Action::CommandPalette);
        t.type_text(words);
        t.key(NamedKey::Enter);
        assert_eq!(t.current_tab(), to, "{words}");
    }
}

/// The Shell menu lists the move up, then the move down beneath it.
#[test]
fn the_shell_menu_lists_up_above_down() {
    let menus = crate::menu::menus();
    let shell = menus.iter().find(|menu| menu.title == "Shell");
    let entries = &shell.expect("a Shell menu").entries;
    let at = |action| {
        entries
            .iter()
            .position(|entry| *entry == Entry::Action(action))
    };
    let up = at(Action::MoveTabUp).expect("the move up is in the Shell menu");
    assert_eq!(at(Action::MoveTabDown), Some(up + 1));
}

/// Each row's words, top to bottom: a tab's title, a group's name.
fn words(list: &SidebarList) -> Vec<String> {
    let words = |row: &SidebarRow| match row {
        SidebarRow::Tab(entry) => entry.title.clone(),
        SidebarRow::Group(group) => group.name.clone(),
    };
    list.rows.iter().map(words).collect()
}

/// The rows handed to the renderer follow the tab: after a move up
/// inside "Group 2" its row is one higher in the box; after a hop into
/// "Group 1" it is that group's last row, inside its box. Each time it
/// is the row lit as on screen.
#[test]
fn the_sidebar_rows_follow_the_moved_tab() {
    let scratch = Scratch::new("move-rows");
    let Some(mut t) = four_tabs(None) else { return };
    for (index, folder) in ["a", "b", "c", "d"].into_iter().enumerate() {
        t.cd(index, &scratch.folder(folder));
    }
    t.app.update_sidebar();
    let (list, focused) = t.drawn_list();
    let rows = ["Group 1", "Group 2", "c", "d"];
    assert_eq!(
        (words(&list), focused, list.open_box),
        (rows.map(String::from).to_vec(), 3, Some(1..4))
    );

    t.act(Action::MoveTabUp);
    let (list, focused) = t.drawn_list();
    let rows = ["Group 1", "Group 2", "d", "c"];
    assert_eq!(
        (words(&list), focused, list.open_box),
        (rows.map(String::from).to_vec(), 2, Some(1..4))
    );

    t.act(Action::MoveTabUp);
    let (list, focused) = t.drawn_list();
    let rows = ["Group 1", "a", "b", "d", "Group 2"];
    assert_eq!(
        (words(&list), focused, list.open_box),
        (rows.map(String::from).to_vec(), 3, Some(0..4))
    );
}

/// A hop leaves the tab on screen with its find bar open and its panes
/// as they were laid out. The rows changed under a pointer that did
/// not move: where there was no row, the hop put one, and the pointer
/// is over it now, with its close button showing.
#[test]
fn a_hop_keeps_the_find_bar_and_looks_under_the_pointer_again() {
    let Some(mut t) = four_tabs(None) else { return };
    t.app.select_tab(1);
    // Group 1 open, its last tab on screen: four rows.
    let moving = t.tab_id(1);
    let (x, y) = t.sidebar_entry(3);
    let below = y + f64::from(t.sidebar_row(3).height);
    t.move_to(x, below);
    assert!(t.app.sidebar.offers_nothing());
    t.act(Action::Find);
    // A viewport no layout would give: one laid out again loses it.
    let unlaid = flux_types::Rect::new(1.0, 2.0, 3.0, 4.0);
    t.app.term.mux.focused_pane_mut().unwrap().viewport = unlaid;
    let told = t.resize_count(1);

    t.act(Action::MoveTabDown);
    assert_eq!(t.group_tabs(), [0..1, 1..4]);
    assert_eq!((t.current_tab(), t.tab_id(1)), (1, moving), "on screen");
    assert!(t.find_bar_open(), "a move is not a switch");
    let viewport = t.app.term.mux.focused_pane().unwrap().viewport;
    assert_eq!(viewport, unlaid, "no pane laid out again");
    assert_eq!(t.resize_count(1), told, "its shell told nothing");
    // Group 2 is open now, three tabs under its row: five rows.
    assert_eq!(t.app.sidebar.hovered_row(), Some(4), "the row now there");
    let (x, y) = t.sidebar_close_shown(4).expect("its close button");
    let last = t.tab_id(3);
    t.click(x, y);
    assert_eq!(t.tabs(), 3);
    assert!((0..3).all(|index| t.tab_id(index) != last), "it closed");
}

/// A group's only tab hops into the group below and takes its group
/// with it: the group it joined is open, boxed with the tab in it, and
/// the tab is on screen where it stood.
#[test]
fn a_hop_out_of_a_group_of_its_own_ends_it() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::NewGroup);
    t.act(Action::NewGroup);
    t.app.select_tab(0);
    let moving = t.tab_id(0);
    t.act(Action::MoveTabDown);
    assert_eq!(t.group_tabs(), [0..2, 2..3], "the first group went");
    assert_eq!(t.app.term.mux.open_group(), Some(0));
    assert_eq!((t.current_tab(), t.tab_id(0)), (0, moving));
    let (list, ..) = t.drawn_list();
    assert_eq!(list.open_box, Some(0..3), "its row and two tabs");
}

/// A move while a selection is dragged across the sidebar leaves the
/// hover empty, as the pointer's own moves do then: no close button
/// comes back under the pointer.
#[test]
fn a_move_during_a_selection_drag_shows_no_close_button() {
    let Some(mut t) = two_groups() else { return };
    let (x, y) = t.in_pane();
    t.move_to(x, y);
    t.mouse_down();
    let (x, y) = t.sidebar_entry(3);
    t.move_to(x, y);
    assert!(t.app.mouse.dragging(), "a selection is being dragged");
    assert!(t.app.sidebar.offers_nothing());
    t.act(Action::MoveTabUp);
    t.act(Action::MoveTabUp);
    assert_eq!(t.group_tabs(), [0..2, 2..3]);
    assert!(t.app.sidebar.offers_nothing());
    assert!((0..4).all(|row| t.sidebar_close_shown(row).is_none()));
    t.mouse_up();
}

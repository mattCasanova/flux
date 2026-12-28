use flux_keys::Action;
use flux_keys::menu::{Entry, MENUS, Role};

fn listed() -> Vec<Action> {
    MENUS
        .iter()
        .flat_map(|menu| menu.entries)
        .filter_map(|entry| match entry {
            Entry::Action(action) => Some(*action),
            Entry::System(_) | Entry::Separator => None,
        })
        .collect()
}

#[test]
fn every_action_is_in_exactly_one_menu() {
    let listed = listed();
    for action in Action::ALL {
        let times = listed.iter().filter(|listed| *listed == action).count();
        assert_eq!(times, 1, "{action:?} is in {times} menus");
    }
    assert_eq!(listed.len(), Action::ALL.len());
}

#[test]
fn no_menu_is_empty_or_starts_ends_or_doubles_a_line_between() {
    for menu in &MENUS {
        let entries = menu.entries;
        assert!(!entries.is_empty(), "{} is empty", menu.title);
        assert_ne!(entries.first(), Some(&Entry::Separator), "{}", menu.title);
        assert_ne!(entries.last(), Some(&Entry::Separator), "{}", menu.title);
        assert!(
            !entries
                .windows(2)
                .any(|pair| pair == [Entry::Separator, Entry::Separator]),
            "{} has two lines together",
            menu.title
        );
    }
}

// The old Flux's place for it: after Shell, before View.
#[test]
fn what_edits_a_line_is_in_the_edit_menu_which_is_third() {
    let titles: Vec<&str> = MENUS.iter().map(|menu| menu.title).collect();
    let all = ["Flux", "Shell", "Edit", "View", "Go", "Window", "Help"];
    assert_eq!(titles, all);
    let edits = [
        Action::Undo,
        Action::Redo,
        Action::Cut,
        Action::Copy,
        Action::Paste,
        Action::CopyBlockOutput,
        Action::RerunBlock,
    ];
    let its = MENUS[2].entries.iter().filter_map(|entry| match entry {
        Entry::Action(action) => Some(*action),
        Entry::System(_) | Entry::Separator => None,
    });
    assert_eq!(its.collect::<Vec<Action>>(), edits);
    assert_eq!(MENUS[2].role, Role::Plain);
}

#[test]
fn the_view_menu_s_sidebar_lines_are_together_the_rail_s_second() {
    let view = MENUS.iter().find(|menu| menu.title == "View");
    let lines = view.map(|menu| &menu.entries[2..4]);
    assert_eq!(
        lines,
        Some(
            [
                Entry::Action(Action::ToggleSidebar),
                Entry::Action(Action::SidebarRail),
            ]
            .as_slice()
        )
    );
}

#[test]
fn the_app_menu_is_first_and_ends_in_flux_s_own_quit() {
    let roles: Vec<Role> = MENUS.iter().map(|menu| menu.role).collect();
    assert_eq!(roles.first(), Some(&Role::App));
    assert_eq!(roles.iter().filter(|role| **role == Role::App).count(), 1);
    assert_eq!(
        roles.iter().filter(|role| **role == Role::Window).count(),
        1
    );
    assert_eq!(
        MENUS[0].entries.last(),
        Some(&Entry::Action(Action::Quit)),
        "Quit ends the app menu"
    );
}

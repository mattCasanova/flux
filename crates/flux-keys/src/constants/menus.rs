use super::Action;
use crate::menu::{Entry, Menu, Role, SystemItem};

// The old Flux's menu bar, left to right, less the lines whose
// actions Flux has not yet. Every action is in one menu and no more: a
// test keeps a new one from being left out.
pub const MENUS: [Menu; 7] = [
    Menu {
        title: "Flux",
        role: Role::App,
        entries: &[
            Entry::System(SystemItem::About),
            Entry::Separator,
            Entry::Action(Action::OpenSettings),
            Entry::Action(Action::PickTheme),
            Entry::Separator,
            Entry::System(SystemItem::Services),
            Entry::Separator,
            Entry::System(SystemItem::Hide),
            Entry::System(SystemItem::HideOthers),
            Entry::System(SystemItem::ShowAll),
            Entry::Separator,
            // Flux's own, not the system's: the system's ends the
            // app without asking, whatever is running in it.
            Entry::Action(Action::Quit),
        ],
    },
    Menu {
        title: "Shell",
        role: Role::Plain,
        entries: &[
            Entry::Action(Action::NewTab),
            Entry::Action(Action::SplitRight),
            Entry::Action(Action::SplitDown),
            Entry::Separator,
            Entry::Action(Action::ClosePane),
            Entry::Action(Action::CloseTab),
        ],
    },
    Menu {
        title: "Edit",
        role: Role::Plain,
        entries: &[
            Entry::Action(Action::Undo),
            Entry::Action(Action::Redo),
            Entry::Separator,
            Entry::Action(Action::Cut),
            Entry::Action(Action::Copy),
            Entry::Action(Action::Paste),
            Entry::Separator,
            Entry::Action(Action::CopyBlockOutput),
            Entry::Action(Action::RerunBlock),
        ],
    },
    Menu {
        title: "View",
        role: Role::Plain,
        entries: &[
            Entry::Action(Action::CommandPalette),
            Entry::Separator,
            Entry::Action(Action::ToggleSidebar),
            Entry::Action(Action::SidebarRail),
            Entry::Action(Action::ToggleFooter),
            Entry::Action(Action::ZoomPane),
            Entry::Separator,
            Entry::Action(Action::FontBigger),
            Entry::Action(Action::FontSmaller),
            Entry::Action(Action::FontReset),
            Entry::Separator,
            Entry::Action(Action::ScrollLineUp),
            Entry::Action(Action::ScrollLineDown),
            Entry::Action(Action::ScrollPageUp),
            Entry::Action(Action::ScrollPageDown),
            Entry::Separator,
            Entry::Action(Action::ClearPane),
            Entry::Separator,
            Entry::System(SystemItem::Fullscreen),
        ],
    },
    Menu {
        title: "Go",
        role: Role::Plain,
        entries: &[
            Entry::Action(Action::NextTab),
            Entry::Action(Action::PrevTab),
            Entry::Separator,
            Entry::Action(Action::Tab1),
            Entry::Action(Action::Tab2),
            Entry::Action(Action::Tab3),
            Entry::Action(Action::Tab4),
            Entry::Action(Action::Tab5),
            Entry::Action(Action::Tab6),
            Entry::Action(Action::Tab7),
            Entry::Action(Action::Tab8),
            Entry::Action(Action::LastTab),
            Entry::Separator,
            Entry::Action(Action::FocusPaneLeft),
            Entry::Action(Action::FocusPaneRight),
            Entry::Action(Action::FocusPaneUp),
            Entry::Action(Action::FocusPaneDown),
            Entry::Separator,
            Entry::Action(Action::PrevBlock),
            Entry::Action(Action::NextBlock),
        ],
    },
    Menu {
        title: "Window",
        role: Role::Window,
        entries: &[
            Entry::System(SystemItem::Minimize),
            Entry::System(SystemItem::Zoom),
        ],
    },
    Menu {
        title: "Help",
        role: Role::Help,
        entries: &[Entry::Action(Action::ShowShortcuts)],
    },
];

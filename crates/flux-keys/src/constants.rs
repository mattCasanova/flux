use flux_input::{Modifiers, NamedKey};

use crate::action::actions;
use crate::chord::{Chord, KeySpec, Spelling};

actions! {
    Panes: "Panes" {
        ClosePane => "close_pane", "Close pane";
    }
    View: "View" {
        ToggleSidebar => "toggle_sidebar", "Toggle sidebar";
    }
}

// Flux's own keys lead with Cmd on a Mac. On Linux, Super belongs to
// the desktop and Ctrl alone to the shell (Ctrl+B moves the cursor
// back), so they lead with Ctrl+Shift.
pub(crate) const MAC_LEADER: Modifiers = Modifiers {
    shift: false,
    control: false,
    alt: false,
    super_key: true,
};
pub(crate) const LINUX_LEADER: Modifiers = Modifiers {
    shift: true,
    control: true,
    alt: false,
    super_key: false,
};

// The old Flux's defaults for the actions there are so far. W closes
// the thing in front of you: the pane, and the tab or Flux with it
// when it is the last.
pub(crate) const fn default_chords(leader: Modifiers) -> [(Action, Chord); 2] {
    [
        (Action::ClosePane, Chord::new(leader, KeySpec::Char('w'))),
        (
            Action::ToggleSidebar,
            Chord::new(leader, KeySpec::Char('b')),
        ),
    ]
}

// Each named key a chord can hold: as the settings file spells it, and
// as it is shown.
pub(crate) const NAMED_KEYS: [(NamedKey, &str, &str); 25] = [
    (NamedKey::ArrowUp, "up", "Up"),
    (NamedKey::ArrowDown, "down", "Down"),
    (NamedKey::ArrowLeft, "left", "Left"),
    (NamedKey::ArrowRight, "right", "Right"),
    (NamedKey::Enter, "enter", "Enter"),
    (NamedKey::Tab, "tab", "Tab"),
    (NamedKey::Escape, "escape", "Esc"),
    (NamedKey::Backspace, "backspace", "Backspace"),
    (NamedKey::Delete, "delete", "Delete"),
    (NamedKey::Home, "home", "Home"),
    (NamedKey::End, "end", "End"),
    (NamedKey::PageUp, "pageup", "PageUp"),
    (NamedKey::PageDown, "pagedown", "PageDown"),
    (NamedKey::F1, "f1", "F1"),
    (NamedKey::F2, "f2", "F2"),
    (NamedKey::F3, "f3", "F3"),
    (NamedKey::F4, "f4", "F4"),
    (NamedKey::F5, "f5", "F5"),
    (NamedKey::F6, "f6", "F6"),
    (NamedKey::F7, "f7", "F7"),
    (NamedKey::F8, "f8", "F8"),
    (NamedKey::F9, "f9", "F9"),
    (NamedKey::F10, "f10", "F10"),
    (NamedKey::F11, "f11", "F11"),
    (NamedKey::F12, "f12", "F12"),
];
pub(crate) const KEY_ALIASES: [(&str, &str); 3] =
    [("return", "enter"), ("esc", "escape"), ("del", "delete")];
pub(crate) const SPACE: &str = "space";
pub(crate) const SPACE_LABEL: &str = "Space";

// How the settings file may spell each modifier.
pub(crate) const SUPER_NAMES: [&str; 4] = ["cmd", "super", "command", "meta"];
pub(crate) const CONTROL_NAMES: [&str; 2] = ["ctrl", "control"];
pub(crate) const ALT_NAMES: [&str; 3] = ["alt", "opt", "option"];
pub(crate) const SHIFT_NAMES: [&str; 1] = ["shift"];

// How Flux writes a chord out, and how it shows one.
pub(crate) const CONFIG_SPELLING: Spelling = Spelling {
    super_key: "cmd",
    control: "ctrl",
    alt: "alt",
    shift: "shift",
};
pub(crate) const MAC_LABELS: Spelling = Spelling {
    super_key: "Cmd",
    control: "Ctrl",
    alt: "Alt",
    shift: "Shift",
};
pub(crate) const LINUX_LABELS: Spelling = Spelling {
    super_key: "Super",
    control: "Ctrl",
    alt: "Alt",
    shift: "Shift",
};
pub(crate) const MAC_SIGNS: Spelling = Spelling {
    super_key: "⌘",
    control: "⌃",
    alt: "⌥",
    shift: "⇧",
};

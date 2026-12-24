use flux_input::{Modifiers, NamedKey};

use crate::action::actions;
use crate::chord::{Chord, KeySpec, Spelling};
use crate::key_bytes::Old;
use crate::menu::{Entry, Menu, Role, SystemItem};

actions! {
    Tabs: "Tabs" {
        NewTab => "new_tab", "New tab";
        CloseTab => "close_tab", "Close tab";
        NextTab => "next_tab", "Next tab";
        PrevTab => "prev_tab", "Previous tab";
    }
    Panes: "Panes" {
        SplitRight => "split_right", "Split right";
        SplitDown => "split_down", "Split down";
        ClosePane => "close_pane", "Close pane";
        FocusPaneLeft => "focus_pane_left", "Focus pane to the left";
        FocusPaneRight => "focus_pane_right", "Focus pane to the right";
        FocusPaneUp => "focus_pane_up", "Focus pane above";
        FocusPaneDown => "focus_pane_down", "Focus pane below";
    }
    Edit: "Edit" {
        Paste => "paste", "Paste";
    }
    View: "View" {
        ToggleSidebar => "toggle_sidebar", "Toggle sidebar";
        Quit => "quit", "Quit Flux";
    }
}

// The old Flux's menu bar, left to right, less the lines whose
// actions Flux has not yet. Help comes back with the first action
// of its own. Every action is in one menu and no more: a test keeps
// a new one from being left out.
pub const MENUS: [Menu; 6] = [
    Menu {
        title: "Flux",
        role: Role::App,
        entries: &[
            Entry::System(SystemItem::About),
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
        entries: &[Entry::Action(Action::Paste)],
    },
    Menu {
        title: "View",
        role: Role::Plain,
        entries: &[
            Entry::Action(Action::ToggleSidebar),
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
            Entry::Action(Action::FocusPaneLeft),
            Entry::Action(Action::FocusPaneRight),
            Entry::Action(Action::FocusPaneUp),
            Entry::Action(Action::FocusPaneDown),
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
];

// The old Flux's actions this one does not have yet. A `[keys]` line
// naming one is no mistake: it waits for the action. Each leaves this
// list for the table above when it comes.
pub(crate) const LATER_ACTIONS: [&str; 40] = [
    "rename_tab",
    "new_group",
    "next_group",
    "prev_group",
    "move_tab_up",
    "move_tab_down",
    "rename_group",
    "group_1",
    "group_2",
    "group_3",
    "group_4",
    "group_5",
    "group_6",
    "group_7",
    "group_8",
    "group_9",
    "zoom_pane",
    "prev_block",
    "next_block",
    "copy_block_output",
    "clear_pane",
    "rerun_block",
    "copy",
    "undo",
    "redo",
    "find",
    "scroll_line_up",
    "scroll_line_down",
    "scroll_page_up",
    "scroll_page_down",
    "sidebar_rail",
    "show_changes",
    "command_palette",
    "show_shortcuts",
    "font_bigger",
    "font_smaller",
    "font_reset",
    "open_settings",
    "open_config",
    "pick_theme",
];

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

// The leader's second tier: Cmd+Shift on a Mac, Ctrl+Alt on Linux.
pub(crate) const MAC_SIBLING: Modifiers = Modifiers {
    shift: true,
    ..MAC_LEADER
};
pub(crate) const LINUX_SIBLING: Modifiers = Modifiers {
    shift: false,
    control: true,
    alt: true,
    super_key: false,
};
const CONTROL: Modifiers = Modifiers {
    shift: false,
    control: true,
    alt: false,
    super_key: false,
};

// The old Flux's defaults for the actions there are so far. W closes
// the thing in front of you: the pane, and the tab or Flux with it
// when it is the last; with the second tier it closes the whole tab.
// Next and previous tab are a Mac's brackets, and on Linux what
// every terminal and browser there uses.
pub(crate) const fn default_chords(mac: bool) -> [(Action, Chord); 14] {
    let (leader, sibling) = if mac {
        (MAC_LEADER, MAC_SIBLING)
    } else {
        (LINUX_LEADER, LINUX_SIBLING)
    };
    let (next, previous) = if mac {
        (
            Chord::new(MAC_LEADER, KeySpec::Char(']')),
            Chord::new(MAC_LEADER, KeySpec::Char('[')),
        )
    } else {
        (
            Chord::new(CONTROL, KeySpec::Named(NamedKey::PageDown)),
            Chord::new(CONTROL, KeySpec::Named(NamedKey::PageUp)),
        )
    };
    [
        (Action::NewTab, Chord::new(leader, KeySpec::Char('t'))),
        (Action::CloseTab, Chord::new(sibling, KeySpec::Char('w'))),
        (Action::NextTab, next),
        (Action::PrevTab, previous),
        (
            Action::SplitRight,
            Chord::new(leader, KeySpec::Named(NamedKey::Enter)),
        ),
        (
            Action::SplitDown,
            Chord::new(sibling, KeySpec::Named(NamedKey::Enter)),
        ),
        (Action::ClosePane, Chord::new(leader, KeySpec::Char('w'))),
        (
            Action::FocusPaneLeft,
            Chord::new(leader, KeySpec::Named(NamedKey::ArrowLeft)),
        ),
        (
            Action::FocusPaneRight,
            Chord::new(leader, KeySpec::Named(NamedKey::ArrowRight)),
        ),
        (
            Action::FocusPaneUp,
            Chord::new(leader, KeySpec::Named(NamedKey::ArrowUp)),
        ),
        (
            Action::FocusPaneDown,
            Chord::new(leader, KeySpec::Named(NamedKey::ArrowDown)),
        ),
        (Action::Paste, Chord::new(leader, KeySpec::Char('v'))),
        (
            Action::ToggleSidebar,
            Chord::new(leader, KeySpec::Char('b')),
        ),
        (Action::Quit, Chord::new(leader, KeySpec::Char('q'))),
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

// What a key sends a program. Every sequence begins with an escape:
// `CSI` (`ESC [`) most, and `SS3` (`ESC O`) the keys with a letter
// of their own when no modifier is held.
pub(crate) const ESCAPE: u8 = 0x1b;
pub(crate) const CSI: &str = "\x1b[";
pub(crate) const CSI_LEAD: u8 = b'[';
pub(crate) const SS3_LEAD: u8 = b'O';

// The Kitty protocol's number for the modifiers held, less one. Cmd
// has none here: it is Flux's own and is never sent.
pub(crate) const SHIFT_HELD: u8 = 1;
pub(crate) const ALT_HELD: u8 = 2;
pub(crate) const CONTROL_HELD: u8 = 4;

// The four keys that are also control characters, each with the
// byte it sends the old way. Its code the new way is that byte's
// number.
pub(crate) const CONTROL_KEYS: [(NamedKey, u8); 4] = [
    (NamedKey::Enter, b'\r'),
    (NamedKey::Tab, b'\t'),
    (NamedKey::Backspace, 0x7f),
    (NamedKey::Escape, ESCAPE),
];
// The one of those four with a modifier the old way has a word for.
pub(crate) const SHIFT_TAB: &[u8] = b"\x1b[Z";
pub(crate) const SPACE_TYPED: char = ' ';

// How each key with no character of its own is written the old way
// (xterm's). Enter, Tab, Space, Backspace, Escape, the modifiers
// and the locks have no such form.
pub(crate) const OLD_FORMS: [(NamedKey, Old); 22] = [
    (NamedKey::ArrowUp, Old::Letter(b'A')),
    (NamedKey::ArrowDown, Old::Letter(b'B')),
    (NamedKey::ArrowRight, Old::Letter(b'C')),
    (NamedKey::ArrowLeft, Old::Letter(b'D')),
    (NamedKey::Home, Old::Letter(b'H')),
    (NamedKey::End, Old::Letter(b'F')),
    (NamedKey::F1, Old::Letter(b'P')),
    (NamedKey::F2, Old::Letter(b'Q')),
    (NamedKey::F3, Old::Letter(F3_LETTER)),
    (NamedKey::F4, Old::Letter(b'S')),
    (NamedKey::Insert, Old::Tilde(2)),
    (NamedKey::Delete, Old::Tilde(3)),
    (NamedKey::PageUp, Old::Tilde(5)),
    (NamedKey::PageDown, Old::Tilde(6)),
    (NamedKey::F5, Old::Tilde(15)),
    (NamedKey::F6, Old::Tilde(17)),
    (NamedKey::F7, Old::Tilde(18)),
    (NamedKey::F8, Old::Tilde(19)),
    (NamedKey::F9, Old::Tilde(20)),
    (NamedKey::F10, Old::Tilde(21)),
    (NamedKey::F11, Old::Tilde(23)),
    (NamedKey::F12, Old::Tilde(24)),
];
// The letters that follow the cursor-key mode: the arrows, Home and
// End. F1 to F4 are `SS3` whatever the mode.
pub(crate) const CURSOR_KEY_LETTERS: [u8; 6] = *b"ABCDHF";
// A modified F3 the old way is `CSI 1 ; 5 R`, the shape of the
// answer to "where is the cursor": the new way gives it a number.
pub(crate) const F3_LETTER: u8 = b'R';
pub(crate) const F3_NUMBER: u8 = 13;

// Option with Left or Right, the old way, on a Mac: the shell's own
// "back a word" and "forward a word", as Terminal.app sends them.
// Readline and zsh know these out of the box, and do not know
// `CSI 1 ; 3 D`. They are sent whichever Option keys the settings
// make Alt: Terminal.app, Ghostty and WezTerm keep them so, and
// `ESC b` is what Alt+B sends.
pub(crate) const MAC_OPTION_ARROWS: [(NamedKey, &[u8]); 2] = [
    (NamedKey::ArrowLeft, b"\x1bb"),
    (NamedKey::ArrowRight, b"\x1bf"),
];

// A paste's two marks where a program asked (2004), and what is
// taken out of the text between them: ESC, its `ESC [` and Ctrl+C.
pub(crate) const PASTE_START: &str = "\x1b[200~";
pub(crate) const PASTE_END: &str = "\x1b[201~";
pub(crate) const NOT_IN_A_MARKED_PASTE: [char; 3] = ['\u{1b}', '\u{9b}', '\u{3}'];
// With no marks, each line's end is sent as the key that ends one.
pub(crate) const LINE_ENDS_AS_ENTER: [(&str, &str); 2] = [("\r\n", "\r"), ("\n", "\r")];
// A file's path typed to a shell with no quote open: a backslash
// before every character but letters, digits and these, and a space.
pub(crate) const PLAIN_SIGNS: [char; 9] = ['_', '-', '.', '/', ',', ':', '@', '%', '+'];
pub(crate) const BEFORE_A_SIGN: char = '\\';
pub(crate) const AFTER_A_PATH: char = ' ';

// What a program that asked (1004) is told of the keyboard.
pub(crate) const KEYBOARD_GAINED: &[u8] = b"\x1b[I";
pub(crate) const KEYBOARD_LOST: &[u8] = b"\x1b[O";

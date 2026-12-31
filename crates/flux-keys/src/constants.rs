use flux_input::{Modifiers, NamedKey};

use crate::action::actions;
use crate::chord::{Chord, KeySpec, Spelling};
use crate::key_bytes::Old;

pub(crate) mod find;
mod menus;

pub use self::menus::MENUS;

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
        Undo => "undo", "Undo";
        Redo => "redo", "Redo";
        Cut => "cut", "Cut";
        Copy => "copy", "Copy";
        Paste => "paste", "Paste";
    }
    View: "View" {
        CommandPalette => "command_palette", "Command palette";
        ShowShortcuts => "show_shortcuts", "Keyboard shortcuts";
        ToggleSidebar => "toggle_sidebar", "Toggle sidebar";
        SidebarRail => "sidebar_rail", "Shrink sidebar to icons";
        ToggleFooter => "toggle_footer", "Toggle footer";
        PickTheme => "pick_theme", "Change theme";
        OpenSettings => "open_settings", "Settings";
        Quit => "quit", "Quit Flux";
    }
    Scroll: "Scroll" {
        ScrollLineUp => "scroll_line_up", "Scroll up one line";
        ScrollLineDown => "scroll_line_down", "Scroll down one line";
        ScrollPageUp => "scroll_page_up", "Scroll up one page";
        ScrollPageDown => "scroll_page_down", "Scroll down one page";
    }
    Blocks: "Blocks" {
        PrevBlock => "prev_block", "Select previous block";
        NextBlock => "next_block", "Select next block";
        CopyBlockOutput => "copy_block_output", "Copy block output";
        RerunBlock => "rerun_block", "Re-run block";
        ClearPane => "clear_pane", "Clear pane";
    }
    // Last, so the palette opens on what a person looks for by name: a
    // digit is quicker than the name of one of these.
    NumberedTabs: "Tab by number" {
        Tab1 => "tab_1", "Go to tab 1";
        Tab2 => "tab_2", "Go to tab 2";
        Tab3 => "tab_3", "Go to tab 3";
        Tab4 => "tab_4", "Go to tab 4";
        Tab5 => "tab_5", "Go to tab 5";
        Tab6 => "tab_6", "Go to tab 6";
        Tab7 => "tab_7", "Go to tab 7";
        Tab8 => "tab_8", "Go to tab 8";
        LastTab => "last_tab", "Go to last tab";
    }
}

// Those a key held down runs again each time the system sends it again, as
// a letter held is typed again: a view goes on scrolling (Matt, 2026-12-28).
// Every other chord runs once a press.
pub(crate) const HELD_RUNS_AGAIN: [Action; 4] = [
    Action::ScrollLineUp,
    Action::ScrollLineDown,
    Action::ScrollPageUp,
    Action::ScrollPageDown,
];

// The tabs a digit goes to, by their place in the list. The ninth digit
// goes to the last tab, however many there are, as a browser's does: so
// no count of tabs is refused for want of a digit.
pub(crate) const NUMBERED_TABS: [Action; 8] = [
    Action::Tab1,
    Action::Tab2,
    Action::Tab3,
    Action::Tab4,
    Action::Tab5,
    Action::Tab6,
    Action::Tab7,
    Action::Tab8,
];

// The old Flux's actions this one does not have yet. A `[keys]` line
// naming one is no mistake: it waits for the action. Each leaves this
// list for the table above when it comes.
pub(crate) const LATER_ACTIONS: [&str; 23] = [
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
    "find",
    "show_changes",
    "font_bigger",
    "font_smaller",
    "font_reset",
    "open_config",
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

const ALT: Modifiers = Modifiers {
    shift: false,
    control: false,
    alt: true,
    super_key: false,
};
const NO_MODIFIER: Modifiers = Modifiers {
    shift: false,
    control: false,
    alt: false,
    super_key: false,
};

const fn letter(held: Modifiers, key: char) -> Chord {
    Chord::new(held, KeySpec::Char(key))
}

const fn named(held: Modifiers, key: NamedKey) -> Chord {
    Chord::new(held, KeySpec::Named(key))
}

const fn next_and_previous(mac: bool) -> (Chord, Chord) {
    if mac {
        (
            Chord::new(MAC_LEADER, KeySpec::Char(']')),
            Chord::new(MAC_LEADER, KeySpec::Char('[')),
        )
    } else {
        (
            Chord::new(CONTROL, KeySpec::Named(NamedKey::PageDown)),
            Chord::new(CONTROL, KeySpec::Named(NamedKey::PageUp)),
        )
    }
}

// The old Flux's defaults for the actions there are so far. W closes
// the thing in front of you: the pane, and the tab or Flux with it
// when it is the last; with the second tier it closes the whole tab.
// Next and previous tab are a Mac's brackets, and on Linux what
// every terminal and browser there uses.
pub(crate) const fn default_chords(mac: bool) -> [(Action, Chord); 42] {
    let (leader, sibling) = if mac {
        (MAC_LEADER, MAC_SIBLING)
    } else {
        (LINUX_LEADER, LINUX_SIBLING)
    };
    let (next, previous) = next_and_previous(mac);
    // Of a line being typed alone: a program that has the keys has these.
    let (undo, redo) = if mac {
        (MAC_LEADER, MAC_SIBLING)
    } else {
        (CONTROL, LINUX_LEADER)
    };
    // The old Flux's: Ctrl alone on Linux, where no shell reads a comma
    // with it.
    let settings = if mac { MAC_LEADER } else { CONTROL };
    // The old Flux's, of its groups: Alt on Linux, where Ctrl with a
    // digit is the shell's and Super the desktop's.
    let digit = if mac { MAC_LEADER } else { ALT };
    [
        (Action::NewTab, letter(leader, 't')),
        (Action::CloseTab, letter(sibling, 'w')),
        (Action::NextTab, next),
        (Action::PrevTab, previous),
        (Action::SplitRight, named(leader, NamedKey::Enter)),
        (Action::SplitDown, named(sibling, NamedKey::Enter)),
        (Action::ClosePane, letter(leader, 'w')),
        (Action::FocusPaneLeft, named(leader, NamedKey::ArrowLeft)),
        (Action::FocusPaneRight, named(leader, NamedKey::ArrowRight)),
        (Action::FocusPaneUp, named(leader, NamedKey::ArrowUp)),
        (Action::FocusPaneDown, named(leader, NamedKey::ArrowDown)),
        (Action::Undo, letter(undo, 'z')),
        (Action::Redo, letter(redo, 'z')),
        (Action::Cut, letter(leader, 'x')),
        (Action::Copy, letter(leader, 'c')),
        (Action::Paste, letter(leader, 'v')),
        (Action::CommandPalette, letter(sibling, 'p')),
        (Action::ShowShortcuts, letter(leader, '/')),
        (Action::ToggleSidebar, letter(leader, 'b')),
        (Action::SidebarRail, letter(sibling, 'b')),
        (Action::ToggleFooter, letter(leader, 'j')),
        // The old Flux's: K for colors.
        (Action::PickTheme, letter(sibling, 'k')),
        (Action::OpenSettings, letter(settings, ',')),
        (Action::Quit, letter(leader, 'q')),
        // The old Flux's, on a Mac and on Linux alike.
        (Action::ScrollLineUp, named(ALT, NamedKey::ArrowUp)),
        (Action::ScrollLineDown, named(ALT, NamedKey::ArrowDown)),
        (Action::ScrollPageUp, named(NO_MODIFIER, NamedKey::PageUp)),
        (
            Action::ScrollPageDown,
            named(NO_MODIFIER, NamedKey::PageDown),
        ),
        // The old Flux's.
        (Action::PrevBlock, named(sibling, NamedKey::ArrowUp)),
        (Action::NextBlock, named(sibling, NamedKey::ArrowDown)),
        (Action::CopyBlockOutput, letter(sibling, 'c')),
        (Action::RerunBlock, letter(leader, 'r')),
        // K for clear, as in the Mac's own terminals.
        (Action::ClearPane, letter(leader, 'k')),
        (Action::Tab1, letter(digit, '1')),
        (Action::Tab2, letter(digit, '2')),
        (Action::Tab3, letter(digit, '3')),
        (Action::Tab4, letter(digit, '4')),
        (Action::Tab5, letter(digit, '5')),
        (Action::Tab6, letter(digit, '6')),
        (Action::Tab7, letter(digit, '7')),
        (Action::Tab8, letter(digit, '8')),
        (Action::LastTab, letter(digit, '9')),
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
// Each file's path typed to a shell has one after it.
pub(crate) const AFTER_A_PATH: char = ' ';

// What a program that asked (1004) is told of the keyboard.
pub(crate) const KEYBOARD_GAINED: &[u8] = b"\x1b[I";
pub(crate) const KEYBOARD_LOST: &[u8] = b"\x1b[O";

// What a program that asked is told of the mouse: xterm's codes for what
// it did, and the two forms a report is written in.
pub(crate) const MOUSE_LEFT: u8 = 0;
// The old form names no button at a release.
pub(crate) const MOUSE_RELEASED: u8 = 3;
// Added to a button's code where the pointer moved.
pub(crate) const MOUSE_MOVED: u8 = 32;
pub(crate) const MOUSE_WHEEL_UP: u8 = 64;
pub(crate) const MOUSE_WHEEL_DOWN: u8 = 65;
pub(crate) const MOUSE_SGR_BEGINS: &str = "\x1b[<";
pub(crate) const MOUSE_SGR_DOWN: char = 'M';
pub(crate) const MOUSE_SGR_UP: char = 'm';
pub(crate) const MOUSE_OLD_BEGINS: &[u8] = b"\x1b[M";
// Each of the old form's three numbers is a byte so much more than it is.
pub(crate) const MOUSE_OLD_OFFSET: u8 = 32;

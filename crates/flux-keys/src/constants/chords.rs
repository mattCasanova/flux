use flux_input::{Modifiers, NamedKey};

use super::Action;
use crate::chord::{Chord, KeySpec};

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

const fn with_shift(held: Modifiers) -> Modifiers {
    Modifiers {
        shift: true,
        ..held
    }
}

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

// What is held with a key, by what the key is for.
struct Held {
    leader: Modifiers,
    sibling: Modifiers,
    // Of a line being typed alone: a program that has the keys has these.
    undo: Modifiers,
    redo: Modifiers,
    // The old Flux's: Ctrl alone on Linux, where no shell reads a comma
    // with it, nor the signs the text's size is changed by.
    settings: Modifiers,
    // The old Flux's, of its groups: Alt on Linux, where Ctrl with a
    // digit is the shell's and Super the desktop's.
    digit: Modifiers,
}

impl Held {
    const fn on(mac: bool) -> Self {
        if mac {
            Self {
                leader: MAC_LEADER,
                sibling: MAC_SIBLING,
                undo: MAC_LEADER,
                redo: MAC_SIBLING,
                settings: MAC_LEADER,
                digit: MAC_LEADER,
            }
        } else {
            Self {
                leader: LINUX_LEADER,
                sibling: LINUX_SIBLING,
                undo: CONTROL,
                redo: LINUX_LEADER,
                settings: CONTROL,
                digit: ALT,
            }
        }
    }
}

// The old Flux's defaults for the actions there are so far. W closes
// the thing in front of you: the pane, and the tab or Flux with it
// when it is the last; with the second tier it closes the whole tab.
// Next and previous tab are a Mac's brackets, and on Linux what
// every terminal and browser there uses.
pub(crate) fn default_chords(mac: bool) -> Vec<(Action, Chord)> {
    let held = Held::on(mac);
    // In the table's order: of two chords for one action the first is
    // the one shown beside it.
    let groups: [&[(Action, Chord)]; 4] = [
        &of_tabs_and_panes(mac, &held),
        &of_a_line_and_the_view(&held),
        &of_scrolling_and_blocks(&held),
        &of_the_numbered_tabs(&held),
    ];
    groups.concat()
}

const fn of_tabs_and_panes(mac: bool, held: &Held) -> [(Action, Chord); 12] {
    let (next, previous) = next_and_previous(mac);
    let (leader, sibling) = (held.leader, held.sibling);
    [
        (Action::NewTab, letter(leader, 't')),
        (Action::CloseTab, letter(sibling, 'w')),
        (Action::NextTab, next),
        (Action::PrevTab, previous),
        // Enter for a new pane, on a Mac and on Linux alike: Matt looked at
        // iTerm's Cmd+D on 2027-01-01 and kept these.
        (Action::SplitRight, named(leader, NamedKey::Enter)),
        (Action::SplitDown, named(sibling, NamedKey::Enter)),
        (Action::ClosePane, letter(leader, 'w')),
        // M for maximize.
        (Action::ZoomPane, letter(sibling, 'm')),
        (Action::FocusPaneLeft, named(leader, NamedKey::ArrowLeft)),
        (Action::FocusPaneRight, named(leader, NamedKey::ArrowRight)),
        (Action::FocusPaneUp, named(leader, NamedKey::ArrowUp)),
        (Action::FocusPaneDown, named(leader, NamedKey::ArrowDown)),
    ]
}

const fn of_a_line_and_the_view(held: &Held) -> [(Action, Chord); 18] {
    let (leader, sibling, settings) = (held.leader, held.sibling, held.settings);
    [
        (Action::Undo, letter(held.undo, 'z')),
        (Action::Redo, letter(held.redo, 'z')),
        (Action::Cut, letter(leader, 'x')),
        (Action::Copy, letter(leader, 'c')),
        (Action::Paste, letter(leader, 'v')),
        (Action::CommandPalette, letter(sibling, 'p')),
        (Action::ShowShortcuts, letter(leader, '/')),
        (Action::ToggleSidebar, letter(leader, 'b')),
        (Action::SidebarRail, letter(sibling, 'b')),
        (Action::ToggleFooter, letter(leader, 'j')),
        // The old Flux's. The sign with no Shift is the key a plus is on;
        // a plus is typed with Shift there, and is a key of its own on
        // other layouts and beside the digits.
        (Action::FontBigger, letter(settings, '=')),
        (Action::FontBigger, letter(with_shift(settings), '+')),
        (Action::FontBigger, letter(settings, '+')),
        (Action::FontSmaller, letter(settings, '-')),
        (Action::FontReset, letter(settings, '0')),
        // The old Flux's: K for colors.
        (Action::PickTheme, letter(sibling, 'k')),
        (Action::OpenSettings, letter(settings, ',')),
        (Action::Quit, letter(leader, 'q')),
    ]
}

const fn of_scrolling_and_blocks(held: &Held) -> [(Action, Chord); 9] {
    let (leader, sibling) = (held.leader, held.sibling);
    [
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
    ]
}

const fn of_the_numbered_tabs(held: &Held) -> [(Action, Chord); 9] {
    let digit = held.digit;
    [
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

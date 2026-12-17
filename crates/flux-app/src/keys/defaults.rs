//! The default chords of each platform, listed by area.

use super::Action;

/// The actions with no default chord, on either platform: they are
/// run from their menu, the palette, or (Rename tab, Rename group) a
/// double-click on a sidebar row, and a person may bind them in
/// `[keys]`. Every other action has a default chord. The owner,
/// 2026-12-17, of the two renames: "maybe we don't need key commands
/// for renaming stuff. Maybe you just have to rename it with the
/// mouse." (`Cmd+I` and `Cmd+Shift+R` were an odd pair.) For the
/// tests that hold every other action to a chord, and these to none.
#[cfg(test)]
pub(crate) const NO_DEFAULT_CHORD: [Action; 2] = [Action::RenameTab, Action::RenameGroup];

/// The modifier the digit keys are held with, on macOS and on Linux.
const DIGIT: (&str, &str) = ("cmd", "alt");

/// The chords that move the tab on screen up and down the list, on
/// macOS and on Linux. Cmd+Shift with Up and Down is the blocks'.
const MOVE_TAB_ON_MAC: (&str, &str) = ("cmd+alt+up", "cmd+alt+down");
const MOVE_TAB_ON_LINUX: (&str, &str) = ("ctrl+shift+pageup", "ctrl+shift+pagedown");

/// The default chords for one platform, with the modifiers they
/// are built from. Each table below lists an area's chords; where
/// an action has more than one, the first is the one shown for it.
pub(super) struct DefaultChords {
    mac: bool,
    /// Cmd on macOS; Ctrl+Shift on Linux.
    leader: &'static str,
    /// The leader's second tier: Cmd+Shift / Ctrl+Alt.
    sibling: &'static str,
}

impl DefaultChords {
    pub(super) const fn of(mac: bool) -> Self {
        Self {
            mac,
            leader: if mac { "cmd" } else { "ctrl+shift" },
            sibling: if mac { "cmd+shift" } else { "ctrl+alt" },
        }
    }

    pub(super) fn tabs(&self) -> Vec<(Action, String)> {
        let Self {
            mac,
            leader,
            sibling,
        } = *self;
        let mut chords = vec![
            (Action::NewTab, format!("{leader}+t")),
            (Action::CloseTab, format!("{sibling}+w")),
        ];
        if mac {
            chords.push((Action::NextTab, "cmd+]".into()));
            chords.push((Action::PrevTab, "cmd+[".into()));
        } else {
            // What every Linux terminal and browser uses.
            chords.push((Action::NextTab, "ctrl+pagedown".into()));
            chords.push((Action::PrevTab, "ctrl+pageup".into()));
        }
        chords
    }

    /// The digits go to the groups, with one modifier, `DIGIT`: Cmd on
    /// macOS, Alt on Linux (where Ctrl with a digit is the shell's, and
    /// Super the desktop's). The steps between groups take the sibling
    /// tier, Cmd+Shift / Ctrl+Alt, with the keys tabs use. Written with
    /// the key as it is without Shift (`]`): on macOS, where Shift is
    /// held, the key reports its symbol (`}`), and the keymap then
    /// looks up the key without Shift (`Keymap::action_for`). The moves
    /// up and down the list are `MOVE_TAB_ON_MAC` and
    /// `MOVE_TAB_ON_LINUX`.
    pub(super) fn groups(&self) -> Vec<(Action, String)> {
        let Self { mac, sibling, .. } = *self;
        let digit = if mac { DIGIT.0 } else { DIGIT.1 };
        let (up, down) = if mac {
            MOVE_TAB_ON_MAC
        } else {
            MOVE_TAB_ON_LINUX
        };
        let mut chords = vec![
            (Action::NewGroup, format!("{sibling}+t")),
            (Action::NextGroup, format!("{sibling}+]")),
            (Action::PrevGroup, format!("{sibling}+[")),
            (Action::MoveTabUp, up.to_owned()),
            (Action::MoveTabDown, down.to_owned()),
        ];
        for (i, group) in Action::GROUPS.into_iter().enumerate() {
            chords.push((group, format!("{digit}+{}", i + 1)));
        }
        chords
    }

    pub(super) fn panes_and_blocks(&self) -> Vec<(Action, String)> {
        let Self {
            leader, sibling, ..
        } = *self;
        vec![
            (Action::SplitRight, format!("{leader}+enter")),
            (Action::SplitDown, format!("{sibling}+enter")),
            (Action::ClosePane, format!("{leader}+w")),
            (Action::ZoomPane, format!("{sibling}+m")),
            (Action::FocusPaneLeft, format!("{leader}+left")),
            (Action::FocusPaneRight, format!("{leader}+right")),
            (Action::FocusPaneUp, format!("{leader}+up")),
            (Action::FocusPaneDown, format!("{leader}+down")),
            // Blocks: the sibling tier of the pane arrows.
            (Action::PrevBlock, format!("{sibling}+up")),
            (Action::NextBlock, format!("{sibling}+down")),
            (Action::CopyBlockOutput, format!("{sibling}+c")),
            // K for clear, as in the Mac's own terminals.
            (Action::ClearPane, format!("{leader}+k")),
            (Action::RerunBlock, format!("{leader}+r")),
        ]
    }

    pub(super) fn edit_and_scroll(&self) -> Vec<(Action, String)> {
        let Self { mac, leader, .. } = *self;
        // At the prompt the editor owns the keyboard, so plain Ctrl+Z
        // is undo on Linux; under a running program it is never
        // consulted (prompt-only) and reaches the shell as SIGTSTP.
        let undo = if mac { "cmd" } else { "ctrl" };
        vec![
            (Action::Copy, format!("{leader}+c")),
            (Action::Paste, format!("{leader}+v")),
            (Action::Undo, format!("{undo}+z")),
            (Action::Redo, format!("{undo}+shift+z")),
            (Action::Find, format!("{leader}+f")),
            (Action::ScrollLineUp, "alt+up".into()),
            (Action::ScrollLineDown, "alt+down".into()),
            (Action::ScrollPageUp, "pageup".into()),
            (Action::ScrollPageDown, "pagedown".into()),
        ]
    }

    pub(super) fn view(&self) -> Vec<(Action, String)> {
        let Self {
            mac,
            leader,
            sibling,
        } = *self;
        // Text size: the chords every terminal and browser uses.
        let zoom = if mac { "cmd" } else { "ctrl" };
        vec![
            (Action::ToggleSidebar, format!("{leader}+b")),
            (Action::SidebarRail, format!("{sibling}+b")),
            // D for diff: the changes column at the tab's right edge.
            (Action::ShowChanges, format!("{sibling}+d")),
            (Action::CommandPalette, format!("{sibling}+p")),
            (Action::ShowShortcuts, format!("{leader}+/")),
            // `=` is the unshifted `+` key; the shifted spelling is
            // bound too, so both "Cmd+=" and "Cmd++" grow the text.
            (Action::FontBigger, format!("{zoom}+=")),
            // `+` typed with Shift (US), and `+` as its own key (German,
            // Nordic and Spanish layouts, the numpad).
            (Action::FontBigger, format!("{zoom}+shift++")),
            (Action::FontBigger, format!("{zoom}++")),
            (Action::FontSmaller, format!("{zoom}+-")),
            (Action::FontReset, format!("{zoom}+0")),
            // The settings chord of every macOS app, and of the Linux
            // editors that have one.
            (Action::OpenSettings, format!("{zoom}+,")),
            // The file behind the settings screen, for what the screen
            // does not show.
            (Action::OpenConfig, format!("{sibling}+,")),
            // K for colors; `{leader}+k` clears the pane.
            (Action::PickTheme, format!("{sibling}+k")),
            // Cmd+Q, as every Mac app; Ctrl+Shift+Q, as GNOME
            // Terminal and Konsole.
            (Action::Quit, format!("{leader}+q")),
        ]
    }
}

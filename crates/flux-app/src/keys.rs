//! The actions a key, a menu item or the palette can run, and what is
//! known of each besides its chord: its name in the config, what it
//! is called on screen, the group it is listed under and when it may
//! fire. One table, `actions!` below, is the only place an action is
//! declared.
//!
//! The rest is in the files beside this one: `keys/chord.rs` reads a
//! chord, `keys/defaults.rs` lists each platform's default chords,
//! and `keys/keymap.rs` lays the config's `[keys]` over them.
//!
//! What `[keys]` in flux.toml takes (F15): each action's name
//! (`new_tab`, `find`, `undo`, …) maps to one chord string like
//! `"cmd+shift+z"` or `"pageup"`. Modifier names: `cmd` / `super`,
//! `ctrl`, `alt` / `opt`, `shift`. Keys: a single character, or `up` /
//! `down` / `left` / `right` / `enter` / `tab` / `escape` /
//! `backspace` / `delete` / `home` / `end` / `pageup` / `pagedown` /
//! `space` / `f1`..`f12`. Bindings the config leaves out keep their
//! defaults; `""` unbinds an action; unknown action names or
//! unparsable chords are logged and ignored (never a hard failure).
//!
//! The keymap only covers Flux-level shortcuts. Editing keys inside the
//! input bar (arrows, Home/End, Backspace, Enter, Tab-for-completion)
//! and everything forwarded to the PTY are not configurable here.

mod chord;
mod defaults;
mod keymap;

pub(crate) use chord::{Chord, KeySpec};
pub(crate) use keymap::Keymap;

/// The group an action is listed under in the cheat sheet and the
/// command palette.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Category {
    Tabs,
    Panes,
    Blocks,
    Edit,
    Scroll,
    View,
}

impl Category {
    /// Heading shown above the group.
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Tabs => "Tabs",
            Self::Panes => "Panes",
            Self::Blocks => "Blocks",
            Self::Edit => "Edit",
            Self::Scroll => "Scroll",
            Self::View => "View",
        }
    }
}

/// When a bound chord is allowed to fire.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Scope {
    /// Always, and before any popup sees the key: tab and pane
    /// management and find must work while the search bar or vim owns
    /// the keyboard.
    Global,
    /// After popups, but also while the PTY owns the keyboard (alt
    /// screen / running command): the clipboard.
    Anywhere,
    /// Only at the prompt. Scrolling, undo and block hops are
    /// editor-side and would steal keys vim wants (`PageUp`!).
    Prompt,
}

/// Everything there is to know about an action besides its chord.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ActionInfo {
    /// The key in `[keys]`: `new_tab`, `split_right`, …
    pub name: &'static str,
    /// What a person calls it: "New tab".
    pub label: &'static str,
    pub category: Category,
    pub scope: Scope,
}

/// The action registry. One row per action is the ONLY place an action
/// is declared: the enum, the list of all actions, config names,
/// labels, grouping and routing all come from this table. Adding an
/// action is one row here, one default chord in `defaults_for`, and
/// one arm in `App::run_action` (the compiler asks for that one).
macro_rules! actions {
    ($(
        $(#[$doc:meta])*
        $variant:ident => $name:literal, $label:literal, $category:ident, $scope:ident;
    )*) => {
        /// Everything a chord can trigger.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub(crate) enum Action {
            $( $(#[$doc])* $variant, )*
        }

        impl Action {
            /// Every action, in registry order (the order lists show).
            pub(crate) const ALL: &'static [Action] = &[ $( Action::$variant, )* ];

            pub(crate) const fn info(self) -> ActionInfo {
                match self {
                    $( Action::$variant => ActionInfo {
                        name: $name,
                        label: $label,
                        category: Category::$category,
                        scope: Scope::$scope,
                    }, )*
                }
            }
        }
    };
}

actions! {
    NewTab          => "new_tab",           "New tab",                 Tabs,   Global;
    CloseTab        => "close_tab",         "Close tab",               Tabs,   Global;
    NextTab         => "next_tab",          "Next tab",                Tabs,   Global;
    PrevTab         => "prev_tab",          "Previous tab",            Tabs,   Global;
    Tab1            => "tab_1",             "Go to tab 1",             Tabs,   Global;
    Tab2            => "tab_2",             "Go to tab 2",             Tabs,   Global;
    Tab3            => "tab_3",             "Go to tab 3",             Tabs,   Global;
    Tab4            => "tab_4",             "Go to tab 4",             Tabs,   Global;
    Tab5            => "tab_5",             "Go to tab 5",             Tabs,   Global;
    Tab6            => "tab_6",             "Go to tab 6",             Tabs,   Global;
    Tab7            => "tab_7",             "Go to tab 7",             Tabs,   Global;
    Tab8            => "tab_8",             "Go to tab 8",             Tabs,   Global;
    Tab9            => "tab_9",             "Go to tab 9",             Tabs,   Global;
    SplitRight      => "split_right",       "Split right",             Panes,  Global;
    SplitDown       => "split_down",        "Split down",              Panes,  Global;
    ClosePane       => "close_pane",        "Close pane",              Panes,  Global;
    ZoomPane        => "zoom_pane",         "Zoom pane",               Panes,  Global;
    FocusPaneLeft   => "focus_pane_left",   "Focus pane to the left",  Panes,  Global;
    FocusPaneRight  => "focus_pane_right",  "Focus pane to the right", Panes,  Global;
    FocusPaneUp     => "focus_pane_up",     "Focus pane above",        Panes,  Global;
    FocusPaneDown   => "focus_pane_down",   "Focus pane below",        Panes,  Global;
    PrevBlock       => "prev_block",        "Select previous block",   Blocks, Prompt;
    NextBlock       => "next_block",        "Select next block",       Blocks, Prompt;
    CopyBlockOutput => "copy_block_output", "Copy last block output",  Blocks, Anywhere;
    Copy            => "copy",              "Copy",                    Edit,   Anywhere;
    Paste           => "paste",             "Paste",                   Edit,   Anywhere;
    Undo            => "undo",              "Undo",                    Edit,   Prompt;
    Redo            => "redo",              "Redo",                    Edit,   Prompt;
    Find            => "find",              "Find in scrollback",      Edit,   Global;
    ScrollLineUp    => "scroll_line_up",    "Scroll up one line",      Scroll, Prompt;
    ScrollLineDown  => "scroll_line_down",  "Scroll down one line",    Scroll, Prompt;
    ScrollPageUp    => "scroll_page_up",    "Scroll up one page",      Scroll, Prompt;
    ScrollPageDown  => "scroll_page_down",  "Scroll down one page",    Scroll, Prompt;
    ToggleSidebar   => "toggle_sidebar",    "Toggle sidebar",          View,   Global;
    SidebarRail     => "sidebar_rail",      "Shrink sidebar to icons", View,   Global;
    CommandPalette  => "command_palette",   "Command palette",         View,   Global;
    ShowShortcuts   => "show_shortcuts",    "Keyboard shortcuts",      View,   Global;
    FontBigger      => "font_bigger",       "Bigger text",             View,   Global;
    FontSmaller     => "font_smaller",      "Smaller text",            View,   Global;
    FontReset       => "font_reset",        "Reset text size",         View,   Global;
    OpenSettings    => "open_settings",     "Settings",                View,   Global;
    OpenConfig      => "open_config",       "Open settings file",      View,   Global;
    PickTheme       => "pick_theme",        "Change theme",            View,   Global;
    Quit            => "quit",              "Quit Flux",               View,   Global;
}

impl Action {
    /// The nine go-to-tab actions, in order: `TABS[0]` is tab 1.
    pub(crate) const TABS: [Self; 9] = [
        Self::Tab1,
        Self::Tab2,
        Self::Tab3,
        Self::Tab4,
        Self::Tab5,
        Self::Tab6,
        Self::Tab7,
        Self::Tab8,
        Self::Tab9,
    ];

    /// For a go-to-tab action, the zero-based tab index.
    pub(crate) fn tab_index(self) -> Option<usize> {
        Self::TABS.iter().position(|a| *a == self)
    }

    /// Runs before any popup gets the key.
    pub(crate) fn is_global(self) -> bool {
        self.info().scope == Scope::Global
    }

    /// Opens or closes a modal overlay, so it runs with one open,
    /// when every other key is the overlay's.
    pub(crate) const fn toggles_overlay(self) -> bool {
        matches!(
            self,
            Self::ShowShortcuts | Self::CommandPalette | Self::PickTheme
        )
    }

    /// Ends Flux, so it runs from under any overlay, and answers
    /// the question quitting asks.
    pub(crate) const fn is_quit(self) -> bool {
        matches!(self, Self::Quit)
    }

    /// May fire while the PTY owns the keyboard (alt screen / running
    /// command).
    pub(crate) fn allowed_in_raw(self) -> bool {
        self.info().scope != Scope::Prompt
    }

    /// The action's name in `[keys]`, also its id in the menu bar.
    pub(crate) const fn name(self) -> &'static str {
        self.info().name
    }

    pub(crate) fn from_name(name: &str) -> Option<Self> {
        if let Some(action) = Self::ALL.iter().copied().find(|a| a.name() == name) {
            return Some(action);
        }
        // `tab_N` has always been read as a number, so `tab_01` in an
        // existing config keeps working.
        let n: usize = name.strip_prefix("tab_")?.parse().ok()?;
        Self::TABS.get(n.checked_sub(1)?).copied()
    }
}

#[cfg(test)]
mod tests;

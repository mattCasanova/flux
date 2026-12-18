//! The actions a key, a menu item or the palette can run, and what is
//! known of each besides its chord: its name in the config, what it
//! is called on screen, the group it is listed under and when it may
//! fire. One table, `actions!` below, is the only place an action is
//! declared.
//!
//! The rest is in the files beside this one: `chord.rs` reads a
//! chord, `defaults.rs` lists each platform's default chords, and
//! `keymap.rs` lays the config's `[keys]` over them. `menu.rs` says
//! which action is in which menu. `key_bytes.rs` turns a key into
//! the bytes a program is sent. That is not an action, and it is
//! not configurable here.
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

/// The bytes a key sends to the program. Not an action: keys in,
/// bytes out.
pub mod key_bytes;

/// Which action is in which menu.
///
/// Plain data, the same on every platform. The system menu bar stays
/// in the app.
pub mod menu;

pub use chord::{Chord, KeySpec};
pub use defaults::NO_DEFAULT_CHORD;
pub use keymap::{Keymap, retired_in};

/// The group an action is listed under in the cheat sheet and the
/// command palette.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Category {
    /// Tabs.
    Tabs,
    /// Groups.
    Groups,
    /// Panes.
    Panes,
    /// Blocks.
    Blocks,
    /// Editing.
    Edit,
    /// Scrolling.
    Scroll,
    /// The window.
    View,
}

impl Category {
    /// Heading shown above the group.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Tabs => "Tabs",
            Self::Groups => "Groups",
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
pub enum Scope {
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
pub struct ActionInfo {
    /// The key in `[keys]`: `new_tab`, `split_right`, …
    pub name: &'static str,
    /// What a person calls it: "New tab".
    pub label: &'static str,
    /// The group it is listed under.
    pub category: Category,
    /// When it may fire.
    pub scope: Scope,
}

/// The action registry. One row per action is the ONLY place an action
/// is declared: the enum, the list of all actions, config names,
/// labels, grouping and routing all come from this table. Adding an
/// action is one row here, in its category's group, one default
/// chord in `defaults_for`, and one arm in the function of
/// `app/keyboard.rs` that runs that category (the compiler asks for
/// that one).
///
/// Each group also writes a module of the category's own, holding an
/// `Action` of just that category's actions (`tabs::Action::NewTab`),
/// and `Action::area` turns an action into its category's own. So
/// `run_action` hands each category to one function, and the match
/// there names every action of the category and no other. An
/// attribute written over a group goes on that group's own `Action`.
macro_rules! actions {
    ($(
        $(#[$group:meta])*
        $category:ident in $area:ident {
            $(
                $(#[$doc:meta])*
                $variant:ident => $name:literal, $label:literal, $scope:ident;
            )*
        }
    )*) => {
        /// Everything a chord can trigger.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum Action {
            $( $(
                #[doc = $label]
                $(#[$doc])*
                $variant,
            )* )*
        }

        $(
            #[doc = concat!("The actions listed under ", stringify!($category), ".")]
            pub mod $area {
                #[doc = concat!("An action listed under ", stringify!($category), ", as `run_action` hands it on.")]
                #[derive(Debug, Clone, Copy, PartialEq, Eq)]
                $(#[$group])*
                pub enum Action {
                    $(
                        #[doc = $label]
                        $variant,
                    )*
                }
            }

            impl From<$area::Action> for Action {
                fn from(action: $area::Action) -> Self {
                    match action {
                        $( $area::Action::$variant => Self::$variant, )*
                    }
                }
            }
        )*

        /// An action as its category's own: what `run_action` matches
        /// on, to hand each category to a function of its own.
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum Area {
            $(
                #[doc = concat!("The actions listed under ", stringify!($category), ".")]
                $category($area::Action),
            )*
        }

        impl Action {
            /// Every action, in registry order (the order lists show).
            pub const ALL: &'static [Action] = &[ $( $( Action::$variant, )* )* ];

            /// The name, the label, the group and when it may fire.
            #[must_use]
            pub const fn info(self) -> ActionInfo {
                match self {
                    $( $( Action::$variant => ActionInfo {
                        name: $name,
                        label: $label,
                        category: Category::$category,
                        scope: Scope::$scope,
                    }, )* )*
                }
            }

            /// The action as its category's own.
            #[must_use]
            pub const fn area(self) -> Area {
                match self {
                    $( $( Action::$variant => Area::$category($area::Action::$variant), )* )*
                }
            }
        }
    };
}

actions! {
    #[expect(
        clippy::enum_variant_names,
        reason = "each variant is named as the action it stands for (`Action::NewTab`), so an action has one name in both enums"
    )]
    Tabs in tabs {
        NewTab          => "new_tab",           "New tab",                 Global;
        CloseTab        => "close_tab",         "Close tab",               Global;
        NextTab         => "next_tab",          "Next tab",                Global;
        PrevTab         => "prev_tab",          "Previous tab",            Global;
        RenameTab       => "rename_tab",        "Rename tab",              Global;
    }
    Groups in groups {
        NewGroup        => "new_group",         "New group",               Global;
        NextGroup       => "next_group",        "Next group",              Global;
        PrevGroup       => "prev_group",        "Previous group",          Global;
        MoveTabUp       => "move_tab_up",       "Move tab up",             Global;
        MoveTabDown     => "move_tab_down",     "Move tab down",           Global;
        RenameGroup     => "rename_group",      "Rename group",            Global;
        Group1          => "group_1",           "Go to group 1",           Global;
        Group2          => "group_2",           "Go to group 2",           Global;
        Group3          => "group_3",           "Go to group 3",           Global;
        Group4          => "group_4",           "Go to group 4",           Global;
        Group5          => "group_5",           "Go to group 5",           Global;
        Group6          => "group_6",           "Go to group 6",           Global;
        Group7          => "group_7",           "Go to group 7",           Global;
        Group8          => "group_8",           "Go to group 8",           Global;
        Group9          => "group_9",           "Go to group 9",           Global;
    }
    Panes in panes {
        SplitRight      => "split_right",       "Split right",             Global;
        SplitDown       => "split_down",        "Split down",              Global;
        ClosePane       => "close_pane",        "Close pane",              Global;
        ZoomPane        => "zoom_pane",         "Zoom pane",               Global;
        FocusPaneLeft   => "focus_pane_left",   "Focus pane to the left",  Global;
        FocusPaneRight  => "focus_pane_right",  "Focus pane to the right", Global;
        FocusPaneUp     => "focus_pane_up",     "Focus pane above",        Global;
        FocusPaneDown   => "focus_pane_down",   "Focus pane below",        Global;
    }
    Blocks in blocks {
        PrevBlock       => "prev_block",        "Select previous block",   Prompt;
        NextBlock       => "next_block",        "Select next block",       Prompt;
        CopyBlockOutput => "copy_block_output", "Copy last block output",  Anywhere;
        ClearPane       => "clear_pane",        "Clear pane",              Prompt;
        RerunBlock      => "rerun_block",       "Re-run block",            Prompt;
    }
    Edit in edit {
        Copy            => "copy",              "Copy",                    Anywhere;
        Paste           => "paste",             "Paste",                   Anywhere;
        Undo            => "undo",              "Undo",                    Prompt;
        Redo            => "redo",              "Redo",                    Prompt;
        Find            => "find",              "Find in scrollback",      Global;
    }
    #[expect(
        clippy::enum_variant_names,
        reason = "each variant is named as the action it stands for (`Action::ScrollLineUp`), so an action has one name in both enums"
    )]
    Scroll in scroll {
        ScrollLineUp    => "scroll_line_up",    "Scroll up one line",      Prompt;
        ScrollLineDown  => "scroll_line_down",  "Scroll down one line",    Prompt;
        ScrollPageUp    => "scroll_page_up",    "Scroll up one page",      Prompt;
        ScrollPageDown  => "scroll_page_down",  "Scroll down one page",    Prompt;
    }
    View in view {
        ToggleSidebar   => "toggle_sidebar",    "Toggle sidebar",          Global;
        SidebarRail     => "sidebar_rail",      "Shrink sidebar to icons", Global;
        ShowChanges     => "show_changes",      "Show changes",            Global;
        CommandPalette  => "command_palette",   "Command palette",         Global;
        ShowShortcuts   => "show_shortcuts",    "Keyboard shortcuts",      Global;
        FontBigger      => "font_bigger",       "Bigger text",             Global;
        FontSmaller     => "font_smaller",      "Smaller text",            Global;
        FontReset       => "font_reset",        "Reset text size",         Global;
        OpenSettings    => "open_settings",     "Settings",                Global;
        OpenConfig      => "open_config",       "Open settings file",      Global;
        PickTheme       => "pick_theme",        "Change theme",            Global;
        Quit            => "quit",              "Quit Flux",               Global;
    }
}

impl Action {
    /// The nine digit actions, in order: `GROUPS[0]` is group 1, on
    /// the 1 key. With one group they go to its tabs instead.
    pub const GROUPS: [Self; 9] = [
        Self::Group1,
        Self::Group2,
        Self::Group3,
        Self::Group4,
        Self::Group5,
        Self::Group6,
        Self::Group7,
        Self::Group8,
        Self::Group9,
    ];

    /// What the sidebar's plus offers, in the menu's order.
    pub const PLUS: [Self; 2] = [Self::NewTab, Self::NewGroup];

    /// For a go-to-group action, the zero-based group index.
    #[must_use]
    pub fn group_index(self) -> Option<usize> {
        Self::GROUPS.iter().position(|a| *a == self)
    }

    /// Runs before any popup gets the key.
    #[must_use]
    pub fn is_global(self) -> bool {
        self.info().scope == Scope::Global
    }

    /// Opens or closes a modal overlay, so it runs with one open,
    /// when every other key is the overlay's.
    #[must_use]
    pub const fn toggles_overlay(self) -> bool {
        matches!(
            self,
            Self::ShowShortcuts | Self::CommandPalette | Self::PickTheme
        )
    }

    /// Its menu row says why it does nothing while a program has the
    /// keys: Re-run block, whose key is then the program's (on the
    /// Mac, a Cmd chord sends the program nothing).
    #[must_use]
    pub const fn says_when_a_program_has_the_keys(self) -> bool {
        matches!(self, Self::RerunBlock)
    }

    /// Ends Flux, so it runs from under any overlay, and answers
    /// the question quitting asks.
    #[must_use]
    pub const fn is_quit(self) -> bool {
        matches!(self, Self::Quit)
    }

    /// Opens or closes the changes column: what a press on the footer
    /// strip's count runs.
    #[must_use]
    pub const fn shows_changes(self) -> bool {
        matches!(self, Self::ShowChanges)
    }

    /// Goes into a name being typed: the one action a name field
    /// takes.
    #[must_use]
    pub const fn pastes(self) -> bool {
        matches!(self, Self::Paste)
    }

    /// May fire while the PTY owns the keyboard (alt screen / running
    /// command).
    #[must_use]
    pub fn allowed_in_raw(self) -> bool {
        self.info().scope != Scope::Prompt
    }

    /// The action's name in `[keys]`, also its id in the menu bar.
    #[must_use]
    pub const fn name(self) -> &'static str {
        self.info().name
    }

    /// The action whose name in `[keys]` is `name`.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|a| a.name() == name)
    }

    /// For a name `[keys]` took once and takes no more, the action that
    /// has its key now: `tab_1` to `tab_9` (read as a number, as they
    /// always were, so `tab_01` too) gave the digit keys to the groups,
    /// `group_1` to `group_9`.
    fn replacing(name: &str) -> Option<Self> {
        let n: usize = name.strip_prefix("tab_")?.parse().ok()?;
        Self::GROUPS.get(n.checked_sub(1)?).copied()
    }
}

#[cfg(test)]
mod tests;

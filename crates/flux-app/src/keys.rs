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
    Groups,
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
        pub(crate) enum Action {
            $( $( $(#[$doc])* $variant, )* )*
        }

        $(
            #[doc = concat!("The actions listed under ", stringify!($category), ".")]
            pub(crate) mod $area {
                #[doc = concat!("An action listed under ", stringify!($category), ", as `run_action` hands it on.")]
                #[derive(Debug, Clone, Copy, PartialEq, Eq)]
                $(#[$group])*
                pub(crate) enum Action {
                    $( $variant, )*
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
        pub(crate) enum Area {
            $( $category($area::Action), )*
        }

        impl Action {
            /// Every action, in registry order (the order lists show).
            pub(crate) const ALL: &'static [Action] = &[ $( $( Action::$variant, )* )* ];

            pub(crate) const fn info(self) -> ActionInfo {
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
            pub(crate) const fn area(self) -> Area {
                match self {
                    $( $( Action::$variant => Area::$category($area::Action::$variant), )* )*
                }
            }
        }
    };
}

actions! {
    Tabs in tabs {
        NewTab          => "new_tab",           "New tab",                 Global;
        CloseTab        => "close_tab",         "Close tab",               Global;
        NextTab         => "next_tab",          "Next tab",                Global;
        PrevTab         => "prev_tab",          "Previous tab",            Global;
        Tab1            => "tab_1",             "Go to tab 1",             Global;
        Tab2            => "tab_2",             "Go to tab 2",             Global;
        Tab3            => "tab_3",             "Go to tab 3",             Global;
        Tab4            => "tab_4",             "Go to tab 4",             Global;
        Tab5            => "tab_5",             "Go to tab 5",             Global;
        Tab6            => "tab_6",             "Go to tab 6",             Global;
        Tab7            => "tab_7",             "Go to tab 7",             Global;
        Tab8            => "tab_8",             "Go to tab 8",             Global;
        Tab9            => "tab_9",             "Go to tab 9",             Global;
    }
    Groups in groups {
        NewGroup        => "new_group",         "New group",               Global;
        NextGroup       => "next_group",        "Next group",              Global;
        PrevGroup       => "prev_group",        "Previous group",          Global;
        MoveTabNextGroup => "move_tab_next_group", "Move tab to next group", Global;
        MoveTabPrevGroup => "move_tab_prev_group", "Move tab to previous group", Global;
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

    /// The nine go-to-group actions, in order: `GROUPS[0]` is group 1.
    pub(crate) const GROUPS: [Self; 9] = [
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

    /// For a go-to-tab action, the zero-based tab index.
    pub(crate) fn tab_index(self) -> Option<usize> {
        Self::TABS.iter().position(|a| *a == self)
    }

    /// For a go-to-group action, the zero-based group index.
    pub(crate) fn group_index(self) -> Option<usize> {
        Self::GROUPS.iter().position(|a| *a == self)
    }

    /// For one of the nine go-to actions of a kind (tabs, groups), the
    /// nine and its place among them, from 0. Lists show each nine as
    /// one row, under the first.
    pub(crate) fn one_of_nine(self) -> Option<(&'static [Self; 9], usize)> {
        let among = |nine: &'static [Self; 9]| {
            nine.iter()
                .position(|a| *a == self)
                .map(|place| (nine, place))
        };
        among(&Self::TABS).or_else(|| among(&Self::GROUPS))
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

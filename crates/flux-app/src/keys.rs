//! Keybinding config (F15) — `[keys]` in flux.toml.
//!
//! Actions are named (`new_tab`, `find`, `undo`, …); each maps to one
//! chord string like `"cmd+shift+z"` or `"pageup"`. Modifier names:
//! `cmd` / `super`, `ctrl`, `alt` / `opt`, `shift`. Keys: a single
//! character, or `up` / `down` / `left` / `right` / `enter` / `tab` /
//! `escape` / `backspace` / `delete` / `home` / `end` / `pageup` /
//! `pagedown` / `space` / `f1`..`f12`. Bindings the config leaves out
//! keep their defaults; `""` unbinds an action; unknown action names or
//! unparsable chords are logged and ignored (never a hard failure).
//!
//! The keymap only covers Flux-level shortcuts. Editing keys inside the
//! input bar (arrows, Home/End, Backspace, Enter, Tab-for-completion)
//! and everything forwarded to the PTY are not configurable here.

use std::collections::HashMap;

use winit::keyboard::{Key, ModifiersState, NamedKey};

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

/// The key half of a chord.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum KeySpec {
    /// A character key, lowercased.
    Char(char),
    Named(NamedKey),
}

/// A modifier set + key. Modifiers must match exactly (Cmd+Shift+Z is
/// not Cmd+Z), so a binding never fires on a superset chord.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "the four modifier keys are held or not, each on its own"
)]
pub(crate) struct Chord {
    pub cmd: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub key: KeySpec,
}

impl Chord {
    /// The chord's modifiers, as winit reports them held.
    pub(crate) fn modifiers(&self) -> ModifiersState {
        let mut mods = ModifiersState::empty();
        mods.set(ModifiersState::SUPER, self.cmd);
        mods.set(ModifiersState::CONTROL, self.ctrl);
        mods.set(ModifiersState::ALT, self.alt);
        mods.set(ModifiersState::SHIFT, self.shift);
        mods
    }

    /// Parse `"cmd+shift+z"`. Order-insensitive; case-insensitive.
    pub(crate) fn parse(text: &str) -> Result<Self, String> {
        let mut chord = Self {
            cmd: false,
            ctrl: false,
            alt: false,
            shift: false,
            key: KeySpec::Char(' '),
        };
        let mut key: Option<KeySpec> = None;
        // A literal '+' key is written as the last token: "cmd++".
        let parts: Vec<&str> = if let Some(prefix) = text.strip_suffix("++") {
            let mut p: Vec<&str> = prefix.split('+').collect();
            p.push("+");
            p
        } else {
            text.split('+').collect()
        };
        for raw in parts {
            let part = raw.trim().to_ascii_lowercase();
            match part.as_str() {
                "cmd" | "super" | "command" | "meta" => chord.cmd = true,
                "ctrl" | "control" => chord.ctrl = true,
                "alt" | "opt" | "option" => chord.alt = true,
                "shift" => chord.shift = true,
                "" => return Err(format!("empty token in chord {text:?}")),
                _ => {
                    if key.is_some() {
                        return Err(format!("chord {text:?} has two keys"));
                    }
                    key = Some(
                        parse_key(&part)
                            .ok_or_else(|| format!("unknown key {part:?} in {text:?}"))?,
                    );
                }
            }
        }
        chord.key = key.ok_or_else(|| format!("chord {text:?} has no key"))?;
        Ok(chord)
    }

    /// The chord a key event represents, if it is bindable at all.
    pub(crate) fn from_event(key: &Key, mods: ModifiersState) -> Option<Self> {
        let key = match key {
            Key::Character(s) => {
                let mut chars = s.chars();
                let c = chars.next()?;
                if chars.next().is_some() {
                    return None;
                }
                KeySpec::Char(c.to_ascii_lowercase())
            }
            Key::Named(NamedKey::Space) => KeySpec::Char(' '),
            Key::Named(named) => KeySpec::Named(*named),
            _ => return None,
        };
        Some(Self {
            cmd: mods.super_key(),
            ctrl: mods.control_key(),
            alt: mods.alt_key(),
            shift: mods.shift_key(),
            key,
        })
    }
}

fn parse_key(part: &str) -> Option<KeySpec> {
    let mut chars = part.chars();
    if let (Some(c), None) = (chars.next(), chars.next()) {
        return Some(KeySpec::Char(c));
    }
    // Aliases first, then the canonical names.
    let canonical = match part {
        "return" => "enter",
        "esc" => "escape",
        "del" => "delete",
        "space" => return Some(KeySpec::Char(' ')),
        other => other,
    };
    NAMED_KEYS
        .iter()
        .find(|(_, config, _)| *config == canonical)
        .map(|(key, _, _)| KeySpec::Named(*key))
}

/// Chord → action lookup, built from defaults + `[keys]` overrides.
#[derive(Debug, Clone)]
pub(crate) struct Keymap {
    bindings: HashMap<Chord, Action>,
    /// The chord shown for an action in the cheat sheet and palette.
    /// A default may bind extra chords to the same action (`cmd+=`,
    /// `cmd++` and `cmd+shift++` all grow the text); the first one
    /// bound is the one named.
    primary: HashMap<Action, Chord>,
}

impl Keymap {
    /// Platform defaults: Cmd-based on macOS, Ctrl(+Shift) elsewhere.
    pub(crate) fn defaults() -> Self {
        Self::defaults_for(cfg!(target_os = "macos"))
    }

    /// Defaults for a given platform — split out so tests can check
    /// BOTH layouts on any host (a Linux-only chord collision reached
    /// CI once; see `defaults_have_no_collisions_on_either_platform`).
    ///
    /// The layout (keymap pass, 2026-11) follows Omarchy's window keys,
    /// one leader per platform:
    ///
    /// - `leader` — Cmd on macOS; Ctrl+Shift on Linux, where Super
    ///   belongs to the compositor and plain Ctrl must reach the shell.
    /// - `sibling` — the leader's second tier (Cmd+Shift / Ctrl+Alt):
    ///   the same idea on the other axis. Split right → split down,
    ///   close pane → close tab, panes → blocks, copy → copy block.
    ///
    /// Arrows with the leader move between panes; Enter with the
    /// leader splits; W with the leader closes the thing in front of
    /// you (the pane, or the tab when it is the last pane).
    pub(crate) fn defaults_for(mac: bool) -> Self {
        let keys = DefaultChords::of(mac);
        let mut map = Self {
            bindings: HashMap::new(),
            primary: HashMap::new(),
        };
        #[expect(
            clippy::expect_used,
            clippy::panic,
            reason = "every default chord is written out in `DefaultChords`' tables, and the test `defaults_have_no_collisions_on_either_platform` builds both layouts: one that does not parse, or is bound twice, fails that test and is never shipped"
        )]
        let mut bind = |action: Action, chord: String| {
            let chord = Chord::parse(&chord).expect("default chord parses");
            map.primary.entry(action).or_insert_with(|| chord.clone());
            if let Some(prev) = map.bindings.insert(chord, action) {
                panic!("default chord collision: {prev:?} and {action:?}");
            }
        };
        let groups = [
            keys.tabs(),
            keys.panes_and_blocks(),
            keys.edit_and_scroll(),
            keys.view(),
        ];
        for (action, chord) in groups.into_iter().flatten() {
            bind(action, chord);
        }
        map
    }

    /// Apply `[keys]` overrides. Each entry rebinds one action; an
    /// empty string unbinds it. Problems are logged, never fatal.
    pub(crate) fn with_overrides(mut self, overrides: &HashMap<String, String>) -> Self {
        for (name, chord_text) in overrides {
            let Some(action) = Action::from_name(name) else {
                log::warn!("[keys] unknown action {name:?}; ignoring");
                continue;
            };
            let unbind = chord_text.trim().is_empty();
            let parsed = if unbind {
                None
            } else {
                match Chord::parse(chord_text) {
                    Ok(chord) => Some(chord),
                    Err(e) => {
                        log::warn!("[keys] {name}: {e}; keeping default");
                        continue;
                    }
                }
            };
            // Only now drop the action's current binding(s).
            self.bindings.retain(|_, a| *a != action);
            self.primary.remove(&action);
            if let Some(chord) = parsed {
                self.primary.insert(action, chord.clone());
                if let Some(prev) = self.bindings.insert(chord.clone(), action) {
                    log::warn!(
                        "[keys] {name} = {chord_text:?} takes over the chord from {}",
                        prev.name()
                    );
                    // The loser may have other chords left; name one
                    // of those, or nothing.
                    if self.primary.get(&prev) == Some(&chord) {
                        self.primary.remove(&prev);
                        let fallback = self
                            .bindings
                            .iter()
                            .filter(|(_, a)| **a == prev)
                            .map(|(c, _)| c.clone())
                            .min_by_key(Chord::to_config_string);
                        if let Some(fallback) = fallback {
                            self.primary.insert(prev, fallback);
                        }
                    }
                }
            }
        }
        self
    }

    /// The action bound to a key press.
    ///
    /// `logical` is the key as typed (Shift already applied: `!`, `{`);
    /// `unmodified` is the same physical key with no modifiers (`1`,
    /// `[`) — winit's `key_without_modifiers()`.
    ///
    /// The logical key is matched first, exactly as before. Chords are
    /// written against the base key (`ctrl+shift+1`), though, and with
    /// Shift held the logical key is the symbol — so every shifted
    /// digit and punctuation chord was dead (on Linux: tab 1–9 and
    /// prev/next tab). When Shift turned the key into a non-letter,
    /// the unmodified key gets a second try.
    ///
    /// The second try is kept that narrow on purpose:
    /// - letters never need it (they are lowercased), and skipping
    ///   them keeps layouts where modifiers remap letters ("Dvorak –
    ///   QWERTY ⌘") from firing chords on the wrong physical key;
    /// - both keys must be characters — on Linux the unmodified form
    ///   of numpad 9 is `PageUp`, which must not scroll when a 9 is typed.
    pub(crate) fn action_for(
        &self,
        logical: &Key,
        unmodified: &Key,
        mods: ModifiersState,
    ) -> Option<Action> {
        let lookup = |key: &Key| {
            Chord::from_event(key, mods).and_then(|chord| self.bindings.get(&chord).copied())
        };
        lookup(logical).or_else(|| {
            let shifted_symbol = mods.shift_key()
                && matches!(logical, Key::Character(s) if !s.chars().any(char::is_alphabetic))
                && matches!(unmodified, Key::Character(_));
            shifted_symbol.then(|| lookup(unmodified)).flatten()
        })
    }

    /// The chord to show for an action, if it has one: the first
    /// default bound to it, or the user's override.
    pub(crate) fn chord_for(&self, action: Action) -> Option<&Chord> {
        self.primary.get(&action)
    }

    /// The chord as `[keys]` spells it (`cmd+shift+up`). None if unbound.
    #[cfg(test)]
    fn chord_of(&self, action: Action) -> Option<String> {
        self.chord_for(action).map(Chord::to_config_string)
    }

    /// The chord as people read it (`Cmd+Shift+Up`), for the cheat
    /// sheet and the command palette. None if unbound.
    pub(crate) fn chord_label(&self, action: Action) -> Option<String> {
        self.chord_for(action).map(Chord::to_label)
    }

    #[cfg(test)]
    fn all_actions_bound(&self) -> bool {
        Action::ALL.iter().all(|a| self.chord_of(*a).is_some())
    }
}

/// Config spelling and display label of every named key `parse_key`
/// accepts — the one list both directions read.
const NAMED_KEYS: &[(NamedKey, &str, &str)] = &[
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

impl Chord {
    fn modifier_names(&self, cmd: &'static str, rest: [&'static str; 3]) -> Vec<&'static str> {
        [
            (self.cmd, cmd),
            (self.ctrl, rest[0]),
            (self.alt, rest[1]),
            (self.shift, rest[2]),
        ]
        .into_iter()
        .filter_map(|(held, name)| held.then_some(name))
        .collect()
    }

    /// The chord as `[keys]` spells it; `Chord::parse` reads it back.
    pub(crate) fn to_config_string(&self) -> String {
        let mut parts: Vec<String> = self
            .modifier_names("cmd", ["ctrl", "alt", "shift"])
            .into_iter()
            .map(String::from)
            .collect();
        parts.push(match &self.key {
            KeySpec::Char(' ') => "space".into(),
            KeySpec::Char(c) => c.to_string(),
            KeySpec::Named(named) => NAMED_KEYS
                .iter()
                .find(|(key, _, _)| key == named)
                .map_or_else(
                    || format!("{named:?}").to_ascii_lowercase(),
                    |(_, config, _)| (*config).to_string(),
                ),
        });
        parts.join("+")
    }

    /// The chord as short as it can be said, for where room is
    /// tight: `⇧⌘1` on macOS, the same as [`Self::to_label`]
    /// elsewhere (those keyboards do not print these signs).
    pub(crate) fn to_symbols(&self) -> String {
        if !cfg!(target_os = "macos") {
            return self.to_label();
        }
        // Apple's own order: control, option, shift, command.
        let mut out = String::new();
        for (held, sign) in [
            (self.ctrl, '⌃'),
            (self.alt, '⌥'),
            (self.shift, '⇧'),
            (self.cmd, '⌘'),
        ] {
            if held {
                out.push(sign);
            }
        }
        let label = self.to_label();
        out.push_str(label.rsplit('+').next().unwrap_or(&label));
        out
    }

    /// The chord as people read it: `Cmd+Shift+Up`. The super key is
    /// `Cmd` on macOS and `Super` elsewhere.
    pub(crate) fn to_label(&self) -> String {
        let cmd = if cfg!(target_os = "macos") {
            "Cmd"
        } else {
            "Super"
        };
        let mut parts: Vec<String> = self
            .modifier_names(cmd, ["Ctrl", "Alt", "Shift"])
            .into_iter()
            .map(String::from)
            .collect();
        parts.push(match &self.key {
            KeySpec::Char(' ') => "Space".into(),
            KeySpec::Char(c) => c.to_uppercase().collect(),
            KeySpec::Named(named) => NAMED_KEYS
                .iter()
                .find(|(key, _, _)| key == named)
                .map_or_else(
                    || format!("{named:?}"),
                    |(_, _, label)| (*label).to_string(),
                ),
        });
        parts.join("+")
    }
}

/// The default chords for one platform, with the modifiers they
/// are built from. Each table below lists an area's chords; where
/// an action has more than one, the first is the one shown for it.
struct DefaultChords {
    mac: bool,
    /// Cmd on macOS; Ctrl+Shift on Linux.
    leader: &'static str,
    /// The leader's second tier: Cmd+Shift / Ctrl+Alt.
    sibling: &'static str,
}

impl DefaultChords {
    const fn of(mac: bool) -> Self {
        Self {
            mac,
            leader: if mac { "cmd" } else { "ctrl+shift" },
            sibling: if mac { "cmd+shift" } else { "ctrl+alt" },
        }
    }

    fn tabs(&self) -> Vec<(Action, String)> {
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
        let tab_modifier = if mac { "cmd" } else { "alt" };
        for (i, tab) in Action::TABS.into_iter().enumerate() {
            chords.push((tab, format!("{tab_modifier}+{}", i + 1)));
        }
        chords
    }

    fn panes_and_blocks(&self) -> Vec<(Action, String)> {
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
        ]
    }

    fn edit_and_scroll(&self) -> Vec<(Action, String)> {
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

    fn view(&self) -> Vec<(Action, String)> {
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
            // K for colors; `{leader}+k` is kept for clearing the pane.
            (Action::PickTheme, format!("{sibling}+k")),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "one flag for each modifier key, in the order `Chord` holds them"
    )]
    fn mods(cmd: bool, ctrl: bool, alt: bool, shift: bool) -> ModifiersState {
        let mut m = ModifiersState::empty();
        if cmd {
            m |= ModifiersState::SUPER;
        }
        if ctrl {
            m |= ModifiersState::CONTROL;
        }
        if alt {
            m |= ModifiersState::ALT;
        }
        if shift {
            m |= ModifiersState::SHIFT;
        }
        m
    }

    /// A key press where Shift does not change the character.
    fn press(map: &Keymap, key: &str, mods: ModifiersState) -> Option<Action> {
        let key = Key::Character(key.into());
        map.action_for(&key, &key, mods)
    }

    /// A key press as winit reports it with Shift held: `typed` is the
    /// logical key, `base` is `key_without_modifiers()`.
    fn press_shifted(
        map: &Keymap,
        typed: &str,
        base: &str,
        mods: ModifiersState,
    ) -> Option<Action> {
        map.action_for(
            &Key::Character(typed.into()),
            &Key::Character(base.into()),
            mods,
        )
    }

    /// Regression: Linux's primary tier is ctrl+shift, and winit hands
    /// over the shifted symbol as the logical key. Every digit and
    /// bracket default must still resolve.
    #[test]
    fn shifted_digit_and_punctuation_chords_resolve() {
        let linux = Keymap::defaults_for(false);
        let ctrl_shift = mods(false, true, false, true);
        // Shifted punctuation in the shipped Linux layout.
        assert_eq!(
            press_shifted(&linux, "?", "/", ctrl_shift),
            Some(Action::ShowShortcuts)
        );
        // And any the user binds: digits and brackets under Ctrl+Shift.
        let mut overrides = HashMap::new();
        for n in 1..=9 {
            overrides.insert(format!("tab_{n}"), format!("ctrl+shift+{n}"));
        }
        overrides.insert("prev_tab".to_string(), "ctrl+shift+[".to_string());
        overrides.insert("next_tab".to_string(), "ctrl+shift+]".to_string());
        let linux = linux.with_overrides(&overrides);
        let symbols = ["!", "@", "#", "$", "%", "^", "&", "*", "("];
        for (i, typed) in symbols.iter().enumerate() {
            let n = i + 1;
            assert_eq!(
                press_shifted(&linux, typed, &n.to_string(), ctrl_shift),
                Some(Action::TABS[i]),
                "ctrl+shift+{n}"
            );
        }
        assert_eq!(
            press_shifted(&linux, "{", "[", ctrl_shift),
            Some(Action::PrevTab)
        );
        assert_eq!(
            press_shifted(&linux, "}", "]", ctrl_shift),
            Some(Action::NextTab)
        );
        // Shifted letters arrive uppercase and already worked.
        assert_eq!(
            press_shifted(&linux, "T", "t", ctrl_shift),
            Some(Action::NewTab)
        );
    }

    /// A config that names the shifted symbol itself keeps working.
    #[test]
    fn chord_written_with_the_shifted_symbol_still_matches() {
        let mut o = HashMap::new();
        o.insert("find".to_string(), "cmd+shift+!".to_string());
        let map = Keymap::defaults_for(true).with_overrides(&o);
        assert_eq!(
            press_shifted(&map, "!", "1", mods(true, false, false, true)),
            Some(Action::Find)
        );
    }

    /// The keymap pass, pinned: both layouts, every action. A change
    /// here is a change to muscle memory — make it on purpose, and
    /// update `resources/default-config.toml` and the README with it.
    #[test]
    fn default_layout_on_a_mac_is_the_agreed_one() {
        assert_eq!(
            layout(true),
            agreed(&[
                ("new_tab", "cmd+t"),
                ("close_tab", "cmd+shift+w"),
                ("next_tab", "cmd+]"),
                ("prev_tab", "cmd+["),
                ("tab_1", "cmd+1"),
                ("tab_2", "cmd+2"),
                ("tab_3", "cmd+3"),
                ("tab_4", "cmd+4"),
                ("tab_5", "cmd+5"),
                ("tab_6", "cmd+6"),
                ("tab_7", "cmd+7"),
                ("tab_8", "cmd+8"),
                ("tab_9", "cmd+9"),
                ("split_right", "cmd+enter"),
                ("split_down", "cmd+shift+enter"),
                ("close_pane", "cmd+w"),
                ("zoom_pane", "cmd+shift+m"),
                ("focus_pane_left", "cmd+left"),
                ("focus_pane_right", "cmd+right"),
                ("focus_pane_up", "cmd+up"),
                ("focus_pane_down", "cmd+down"),
                ("prev_block", "cmd+shift+up"),
                ("next_block", "cmd+shift+down"),
                ("copy_block_output", "cmd+shift+c"),
                ("copy", "cmd+c"),
                ("paste", "cmd+v"),
                ("undo", "cmd+z"),
                ("redo", "cmd+shift+z"),
                ("find", "cmd+f"),
                ("scroll_line_up", "alt+up"),
                ("scroll_line_down", "alt+down"),
                ("scroll_page_up", "pageup"),
                ("scroll_page_down", "pagedown"),
                ("toggle_sidebar", "cmd+b"),
                ("sidebar_rail", "cmd+shift+b"),
                ("command_palette", "cmd+shift+p"),
                ("show_shortcuts", "cmd+/"),
                ("font_bigger", "cmd+="),
                ("font_smaller", "cmd+-"),
                ("font_reset", "cmd+0"),
                ("open_settings", "cmd+,"),
                ("open_config", "cmd+shift+,"),
                ("pick_theme", "cmd+shift+k"),
            ])
        );
    }

    /// As above, for Linux.
    #[test]
    fn default_layout_on_linux_is_the_agreed_one() {
        assert_eq!(
            layout(false),
            agreed(&[
                ("new_tab", "ctrl+shift+t"),
                ("close_tab", "ctrl+alt+w"),
                ("next_tab", "ctrl+pagedown"),
                ("prev_tab", "ctrl+pageup"),
                ("tab_1", "alt+1"),
                ("tab_2", "alt+2"),
                ("tab_3", "alt+3"),
                ("tab_4", "alt+4"),
                ("tab_5", "alt+5"),
                ("tab_6", "alt+6"),
                ("tab_7", "alt+7"),
                ("tab_8", "alt+8"),
                ("tab_9", "alt+9"),
                ("split_right", "ctrl+shift+enter"),
                ("split_down", "ctrl+alt+enter"),
                ("close_pane", "ctrl+shift+w"),
                ("zoom_pane", "ctrl+alt+m"),
                ("focus_pane_left", "ctrl+shift+left"),
                ("focus_pane_right", "ctrl+shift+right"),
                ("focus_pane_up", "ctrl+shift+up"),
                ("focus_pane_down", "ctrl+shift+down"),
                ("prev_block", "ctrl+alt+up"),
                ("next_block", "ctrl+alt+down"),
                ("copy_block_output", "ctrl+alt+c"),
                ("copy", "ctrl+shift+c"),
                ("paste", "ctrl+shift+v"),
                ("undo", "ctrl+z"),
                ("redo", "ctrl+shift+z"),
                ("find", "ctrl+shift+f"),
                ("scroll_line_up", "alt+up"),
                ("scroll_line_down", "alt+down"),
                ("scroll_page_up", "pageup"),
                ("scroll_page_down", "pagedown"),
                ("toggle_sidebar", "ctrl+shift+b"),
                ("sidebar_rail", "ctrl+alt+b"),
                ("command_palette", "ctrl+alt+p"),
                ("show_shortcuts", "ctrl+shift+/"),
                ("font_bigger", "ctrl+="),
                ("font_smaller", "ctrl+-"),
                ("font_reset", "ctrl+0"),
                ("open_settings", "ctrl+,"),
                ("open_config", "ctrl+alt+,"),
                ("pick_theme", "ctrl+alt+k"),
            ])
        );
    }

    /// Every action's name and the chord shown for it, in one layout.
    fn layout(mac: bool) -> Vec<(String, String)> {
        let map = Keymap::defaults_for(mac);
        Action::ALL
            .iter()
            .map(|a| (a.info().name.to_string(), map.chord_of(*a).expect("bound")))
            .collect()
    }

    fn agreed(rows: &[(&str, &str)]) -> Vec<(String, String)> {
        rows.iter()
            .map(|(n, c)| (n.to_string(), c.to_string()))
            .collect()
    }

    /// The generated config promises ten lines that restore the
    /// pre-0.5 macOS layout. Read them out of the file itself and hold
    /// it to that.
    #[test]
    fn restore_lines_in_the_default_config_bring_back_the_old_mac_layout() {
        let config = include_str!("../../../resources/default-config.toml");
        let (_, tail) = config
            .split_once("# Liked the pre-0.5 layout?")
            .expect("restore block is in the default config");
        let overrides: HashMap<String, String> = tail
            .lines()
            .filter_map(|line| line.strip_prefix("# ")?.split_once(" = "))
            .map(|(name, chord)| (name.to_string(), chord.trim_matches('"').to_string()))
            .collect();
        assert_eq!(overrides.len(), 10, "{overrides:?}");

        let restored = Keymap::defaults_for(true).with_overrides(&overrides);
        let old = [
            ("split_right", "cmd+d"),
            ("split_down", "cmd+shift+d"),
            ("close_tab", "cmd+w"),
            ("close_pane", "cmd+shift+w"),
            ("focus_pane_left", "cmd+alt+left"),
            ("focus_pane_right", "cmd+alt+right"),
            ("focus_pane_up", "cmd+alt+up"),
            ("focus_pane_down", "cmd+alt+down"),
            ("prev_block", "cmd+up"),
            ("next_block", "cmd+down"),
        ];
        for (name, chord) in old {
            let action = Action::from_name(name).unwrap();
            assert_eq!(restored.chord_of(action).as_deref(), Some(chord), "{name}");
        }
        // Nothing was left unbound by a swapped pair, and everything
        // the lines do not mention kept its default.
        let now = Keymap::defaults_for(true);
        for action in Action::ALL {
            let name = action.info().name;
            assert!(
                restored.chord_of(*action).is_some(),
                "{name} lost its chord"
            );
            if !old.iter().any(|(n, _)| *n == name) {
                assert_eq!(restored.chord_of(*action), now.chord_of(*action), "{name}");
            }
        }
    }

    /// "Cmd+=" and "Cmd++" (Shift held) both grow the text; rebinding
    /// the action drops both.
    #[test]
    fn bigger_text_answers_to_both_spellings_of_plus() {
        for (mac, zoom) in [
            (true, mods(true, false, false, false)),
            (false, mods(false, true, false, false)),
        ] {
            let map = Keymap::defaults_for(mac);
            let mut shifted = zoom;
            shifted |= ModifiersState::SHIFT;
            assert_eq!(press(&map, "=", zoom), Some(Action::FontBigger));
            assert_eq!(
                press_shifted(&map, "+", "=", shifted),
                Some(Action::FontBigger)
            );
            assert_eq!(press(&map, "-", zoom), Some(Action::FontSmaller));
            assert_eq!(press(&map, "0", zoom), Some(Action::FontReset));

            // `+` as its own key: German and Nordic layouts, the numpad.
            assert_eq!(press(&map, "+", zoom), Some(Action::FontBigger));
            // The sheet names the first one.
            let named = map.chord_of(Action::FontBigger).unwrap();
            assert!(named.ends_with("+="), "{named}");

            let overrides = HashMap::from([("font_bigger".to_string(), "f5".to_string())]);
            let map = map.with_overrides(&overrides);
            assert_eq!(press(&map, "=", zoom), None);
            assert_eq!(press(&map, "+", zoom), None);
            assert_eq!(press_shifted(&map, "+", "=", shifted), None);
            assert_eq!(map.chord_of(Action::FontBigger).as_deref(), Some("f5"));
        }
    }

    /// The chord named for an action always fires that action, through
    /// every kind of override: rebind, unbind, and taking another
    /// action's chord (its only one, or one of several).
    #[test]
    fn the_named_chord_is_always_a_live_binding() {
        let check = |map: &Keymap| {
            for action in Action::ALL {
                if let Some(chord) = map.chord_for(*action) {
                    assert_eq!(map.bindings.get(chord), Some(action), "{action:?}");
                }
                let bound = map.bindings.values().any(|a| a == action);
                assert_eq!(map.chord_for(*action).is_some(), bound, "{action:?}");
            }
        };
        let base = Keymap::defaults_for(true);
        check(&base);
        for overrides in [
            vec![("find", "ctrl+alt+f")],
            vec![("undo", "")],
            // Takes paste's only chord: paste is left unbound.
            vec![("find", "cmd+v")],
            // Takes the chord that names font_bigger: it has two left.
            vec![("find", "cmd+=")],
            vec![("font_bigger", "cmd+shift+up")],
        ] {
            let overrides: HashMap<String, String> = overrides
                .into_iter()
                .map(|(n, c)| (n.to_string(), c.to_string()))
                .collect();
            check(&base.clone().with_overrides(&overrides));
        }
        let stolen =
            base.with_overrides(&HashMap::from([("find".to_string(), "cmd+=".to_string())]));
        assert_eq!(
            stolen.chord_of(Action::FontBigger).as_deref(),
            Some("cmd++")
        );
        assert_eq!(
            press(&stolen, "+", mods(true, false, false, false)),
            Some(Action::FontBigger)
        );
    }

    fn press_named(map: &Keymap, key: NamedKey, mods: ModifiersState) -> Option<Action> {
        map.action_for(&Key::Named(key), &Key::Named(key), mods)
    }

    /// Named-key defaults on a Mac, pressed as winit reports them.
    #[test]
    fn named_key_defaults_resolve_when_pressed_on_a_mac() {
        let named = press_named;
        let mac = Keymap::defaults_for(true);
        let cmd = mods(true, false, false, false);
        let cmd_shift = mods(true, false, false, true);
        assert_eq!(named(&mac, NamedKey::Enter, cmd), Some(Action::SplitRight));
        assert_eq!(
            named(&mac, NamedKey::Enter, cmd_shift),
            Some(Action::SplitDown)
        );
        assert_eq!(
            named(&mac, NamedKey::ArrowLeft, cmd),
            Some(Action::FocusPaneLeft)
        );
        assert_eq!(
            named(&mac, NamedKey::ArrowUp, cmd_shift),
            Some(Action::PrevBlock)
        );
        // Plain and Shift+Enter stay with the editor.
        assert_eq!(named(&mac, NamedKey::Enter, ModifiersState::empty()), None);
        assert_eq!(named(&mac, NamedKey::Enter, ModifiersState::SHIFT), None);
        assert_eq!(press(&mac, "w", cmd), Some(Action::ClosePane));
        assert_eq!(
            press_shifted(&mac, "W", "w", cmd_shift),
            Some(Action::CloseTab)
        );
    }

    /// Named-key and Alt+digit defaults on Linux, pressed as winit
    /// reports them.
    #[test]
    fn named_key_and_digit_defaults_resolve_when_pressed_on_linux() {
        let named = press_named;
        let linux = Keymap::defaults_for(false);
        let ctrl = mods(false, true, false, false);
        let ctrl_shift = mods(false, true, false, true);
        let ctrl_alt = mods(false, true, true, false);
        let alt = mods(false, false, true, false);
        assert_eq!(
            named(&linux, NamedKey::Enter, ctrl_shift),
            Some(Action::SplitRight)
        );
        assert_eq!(
            named(&linux, NamedKey::Enter, ctrl_alt),
            Some(Action::SplitDown)
        );
        assert_eq!(
            named(&linux, NamedKey::ArrowDown, ctrl_shift),
            Some(Action::FocusPaneDown)
        );
        assert_eq!(
            named(&linux, NamedKey::ArrowDown, ctrl_alt),
            Some(Action::NextBlock)
        );
        assert_eq!(
            named(&linux, NamedKey::PageDown, ctrl),
            Some(Action::NextTab)
        );
        assert_eq!(named(&linux, NamedKey::PageUp, ctrl), Some(Action::PrevTab));
        assert_eq!(press(&linux, "3", alt), Some(Action::Tab3));
        assert_eq!(press(&linux, "z", ctrl), Some(Action::Undo));
        // Plain Ctrl+C is the shell's.
        assert_eq!(press(&linux, "c", ctrl), None);
    }

    /// The table is the only declaration, so its rows must be sane:
    /// unique config names in the documented shape, non-empty labels.
    #[test]
    fn registry_rows_are_unique_and_well_formed() {
        let mut names = std::collections::HashSet::new();
        let mut labels = std::collections::HashSet::new();
        for action in Action::ALL {
            let info = action.info();
            assert!(names.insert(info.name), "duplicate name {}", info.name);
            assert!(labels.insert(info.label), "duplicate label {}", info.label);
            assert!(
                info.name
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'),
                "{} is not snake_case",
                info.name
            );
            assert!(!info.label.is_empty() && !info.category.label().is_empty());
            assert_eq!(Action::from_name(info.name), Some(*action), "round trip");
        }
        for rejected in [
            "tab_0", "tab_10", "Tab_1", "tab_", "tab_-1", " tab_1", "tab_1 ", "tab_ 1", "nope", "",
        ] {
            assert_eq!(Action::from_name(rejected), None, "{rejected:?}");
        }
        // Number-parsed spellings the pre-registry code accepted.
        for (lenient, tab) in [("tab_01", Action::Tab1), ("tab_009", Action::Tab9)] {
            assert_eq!(Action::from_name(lenient), Some(tab), "{lenient:?}");
        }
    }

    /// `TABS` is a second hand-kept list; pin it to the table.
    #[test]
    fn tabs_list_matches_the_registry_names() {
        for (i, tab) in Action::TABS.into_iter().enumerate() {
            assert_eq!(tab.info().name, format!("tab_{}", i + 1));
        }
        let tab_rows = Action::ALL
            .iter()
            .filter(|a| a.info().name.starts_with("tab_"))
            .count();
        assert_eq!(tab_rows, Action::TABS.len());
    }

    /// The names users already have in `[keys]` must keep working.
    #[test]
    fn config_names_are_stable() {
        let expected = [
            "new_tab",
            "close_tab",
            "next_tab",
            "prev_tab",
            "tab_1",
            "tab_2",
            "tab_3",
            "tab_4",
            "tab_5",
            "tab_6",
            "tab_7",
            "tab_8",
            "tab_9",
            "find",
            "copy",
            "copy_block_output",
            "paste",
            "undo",
            "redo",
            "scroll_line_up",
            "scroll_line_down",
            "scroll_page_up",
            "scroll_page_down",
            "prev_block",
            "next_block",
            "split_right",
            "split_down",
            "close_pane",
            "zoom_pane",
            "focus_pane_left",
            "focus_pane_right",
            "focus_pane_up",
            "focus_pane_down",
            "toggle_sidebar",
            "sidebar_rail",
            "command_palette",
            "show_shortcuts",
            "font_bigger",
            "font_smaller",
            "font_reset",
            "open_settings",
            "open_config",
            "pick_theme",
        ];
        for name in expected {
            assert!(Action::from_name(name).is_some(), "{name} vanished");
        }
        assert_eq!(Action::ALL.len(), expected.len(), "new action? add it here");
    }

    /// Routing must match what shipped before the registry: which
    /// actions fire ahead of popups and which survive raw mode.
    #[test]
    fn scopes_match_the_shipped_routing() {
        use Action::*;
        let prompt_only = [
            Undo,
            Redo,
            ScrollLineUp,
            ScrollLineDown,
            ScrollPageUp,
            ScrollPageDown,
            PrevBlock,
            NextBlock,
        ];
        let anywhere = [Copy, CopyBlockOutput, Paste];
        for action in Action::ALL {
            let (global, raw) = (action.is_global(), action.allowed_in_raw());
            if prompt_only.contains(action) {
                assert!(!global && !raw, "{action:?}");
            } else if anywhere.contains(action) {
                assert!(!global && raw, "{action:?}");
            } else {
                assert!(global && raw, "{action:?}");
            }
        }
    }

    #[test]
    fn tab_actions_map_to_their_index() {
        assert_eq!(Action::Tab1.tab_index(), Some(0));
        assert_eq!(Action::Tab9.tab_index(), Some(8));
        assert_eq!(Action::NewTab.tab_index(), None);
    }

    /// What the cheat sheet prints must be what the config accepts.
    #[test]
    fn every_default_chord_round_trips_through_its_config_spelling() {
        for mac in [true, false] {
            let map = Keymap::defaults_for(mac);
            for action in Action::ALL {
                let chord = map.chord_for(*action).expect("bound");
                let text = chord.to_config_string();
                assert_eq!(&Chord::parse(&text).unwrap(), chord, "{text}");
            }
        }
        for (_, config, _) in NAMED_KEYS {
            let chord = Chord::parse(&format!("ctrl+{config}")).unwrap();
            assert_eq!(chord.to_config_string(), format!("ctrl+{config}"));
        }
        for (alias, canonical) in [("return", "enter"), ("esc", "escape"), ("del", "delete")] {
            assert_eq!(
                Chord::parse(alias).unwrap(),
                Chord::parse(canonical).unwrap()
            );
        }
    }

    #[test]
    fn chord_labels_read_like_key_caps() {
        let cmd = if cfg!(target_os = "macos") {
            "Cmd"
        } else {
            "Super"
        };
        let label = |text: &str| Chord::parse(text).unwrap().to_label();
        assert_eq!(label("cmd+shift+up"), format!("{cmd}+Shift+Up"));
        assert_eq!(label("ctrl+alt+p"), "Ctrl+Alt+P");
        assert_eq!(label("pageup"), "PageUp");
        assert_eq!(label("cmd+/"), format!("{cmd}+/"));
        assert_eq!(label("alt+space"), "Alt+Space");
        assert_eq!(label("escape"), "Esc");
    }

    /// Linux reaches `ctrl+shift+/` as a typed `?`.
    #[test]
    fn shortcut_sheet_chord_resolves_on_both_layouts() {
        assert_eq!(
            press(
                &Keymap::defaults_for(true),
                "/",
                mods(true, false, false, false)
            ),
            Some(Action::ShowShortcuts)
        );
        assert_eq!(
            press_shifted(
                &Keymap::defaults_for(false),
                "?",
                "/",
                mods(false, true, false, true)
            ),
            Some(Action::ShowShortcuts)
        );
    }

    /// The spelling that matched before this fix keeps priority.
    #[test]
    fn typed_symbol_takes_priority_over_the_base_key() {
        let mut o = HashMap::new();
        o.insert("find".to_string(), "cmd+shift+!".to_string());
        o.insert("new_tab".to_string(), "cmd+shift+1".to_string());
        let map = Keymap::defaults_for(true).with_overrides(&o);
        assert_eq!(
            press_shifted(&map, "!", "1", mods(true, false, false, true)),
            Some(Action::Find)
        );
    }

    /// Linux reports numpad 9 (`NumLock` on) as logical "9" with
    /// `PageUp` as the unmodified key. Typing a 9 must not scroll.
    #[test]
    fn numpad_digits_do_not_trigger_navigation_chords() {
        for mac in [true, false] {
            let map = Keymap::defaults_for(mac);
            for mods in [ModifiersState::empty(), ModifiersState::SHIFT] {
                assert_eq!(
                    map.action_for(
                        &Key::Character("9".into()),
                        &Key::Named(NamedKey::PageUp),
                        mods
                    ),
                    None
                );
            }
        }
    }

    /// Layouts that remap letters under a modifier (Dvorak – QWERTY ⌘)
    /// report a different unmodified letter. Only the typed one counts.
    #[test]
    fn letters_never_fall_back_to_the_unmodified_key() {
        let map = Keymap::defaults_for(true);
        // Physical K: QWERTY "k" with Cmd, Dvorak "t" without.
        assert_eq!(
            map.action_for(
                &Key::Character("k".into()),
                &Key::Character("t".into()),
                mods(true, false, false, false)
            ),
            None
        );
        // Same with Shift held: "I" typed, Dvorak "c" underneath.
        assert_eq!(
            press_shifted(&map, "I", "c", mods(true, false, false, true)),
            None
        );
    }

    /// Without Shift the unmodified key is never consulted.
    #[test]
    fn unshifted_symbols_do_not_fall_back() {
        let map = Keymap::defaults_for(true);
        assert_eq!(
            map.action_for(
                &Key::Character("ç".into()),
                &Key::Character("c".into()),
                mods(true, false, true, false)
            ),
            None
        );
    }

    #[test]
    fn parses_chords_in_any_order_and_case() {
        let a = Chord::parse("Cmd+Shift+Z").unwrap();
        let b = Chord::parse("shift+cmd+z").unwrap();
        assert_eq!(a, b);
        assert!(a.cmd && a.shift && !a.ctrl);
        assert_eq!(a.key, KeySpec::Char('z'));
        assert_eq!(
            Chord::parse("pageup").unwrap().key,
            KeySpec::Named(NamedKey::PageUp)
        );
        assert_eq!(Chord::parse("cmd++").unwrap().key, KeySpec::Char('+'));
        assert!(Chord::parse("cmd+").is_err());
        assert!(Chord::parse("cmd+bogus").is_err());
        assert!(Chord::parse("cmd+a+b").is_err());
    }

    /// Both platform layouts, checked on any host: every action bound,
    /// and `bind` panics on a collision (which is what Linux CI hit —
    /// ctrl+shift+c doubled as copy AND `copy_block_output`).
    #[test]
    fn defaults_have_no_collisions_on_either_platform() {
        assert!(Keymap::defaults_for(true).all_actions_bound(), "macOS");
        assert!(Keymap::defaults_for(false).all_actions_bound(), "Linux");
    }

    #[test]
    fn defaults_bind_every_action_and_resolve_events() {
        let map = Keymap::defaults();
        assert!(map.all_actions_bound());
        let primary = mods(
            cfg!(target_os = "macos"),
            !cfg!(target_os = "macos"),
            false,
            !cfg!(target_os = "macos"),
        );
        assert_eq!(press(&map, "t", primary), Some(Action::NewTab));
        // Shift+Cmd+T is NOT new_tab — modifiers match exactly.
        let mut plus_shift = primary;
        plus_shift |= ModifiersState::SHIFT;
        if cfg!(target_os = "macos") {
            assert_eq!(press(&map, "t", plus_shift), None);
        }
        assert_eq!(
            map.action_for(
                &Key::Named(NamedKey::PageUp),
                &Key::Named(NamedKey::PageUp),
                ModifiersState::empty()
            ),
            Some(Action::ScrollPageUp)
        );
    }

    #[test]
    fn overrides_rebind_unbind_and_ignore_garbage() {
        let mut o = HashMap::new();
        o.insert("find".to_string(), "ctrl+alt+f".to_string());
        o.insert("scroll_page_up".to_string(), String::new());
        o.insert("not_an_action".to_string(), "cmd+q".to_string());
        o.insert("undo".to_string(), "cmd+".to_string()); // unparsable
        let map = Keymap::defaults().with_overrides(&o);
        assert_eq!(
            press(&map, "f", mods(false, true, true, false)),
            Some(Action::Find)
        );
        assert_eq!(map.chord_of(Action::ScrollPageUp), None, "unbound");
        assert!(
            map.chord_of(Action::Undo).is_some(),
            "bad chord keeps default"
        );
        // The old find chord is gone.
        let primary = mods(
            cfg!(target_os = "macos"),
            !cfg!(target_os = "macos"),
            false,
            !cfg!(target_os = "macos"),
        );
        assert_eq!(press(&map, "f", primary), None);
    }
}

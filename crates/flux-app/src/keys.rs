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
pub enum Category {
    Tabs,
    Panes,
    Blocks,
    Edit,
    Scroll,
    View,
}

impl Category {
    /// Heading shown above the group.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "read by the cheat sheet and palette, not built yet"
        )
    )]
    pub fn label(self) -> &'static str {
        match self {
            Category::Tabs => "Tabs",
            Category::Panes => "Panes",
            Category::Blocks => "Blocks",
            Category::Edit => "Edit",
            Category::Scroll => "Scroll",
            Category::View => "View",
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
    /// editor-side and would steal keys vim wants (PageUp!).
    Prompt,
}

/// Everything there is to know about an action besides its chord.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActionInfo {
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
        pub enum Action {
            $( $(#[$doc])* $variant, )*
        }

        impl Action {
            /// Every action, in registry order (the order lists show).
            pub const ALL: &'static [Action] = &[ $( Action::$variant, )* ];

            pub fn info(self) -> ActionInfo {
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
}

impl Action {
    /// The nine go-to-tab actions, in order: `TABS[0]` is tab 1.
    pub const TABS: [Action; 9] = [
        Action::Tab1,
        Action::Tab2,
        Action::Tab3,
        Action::Tab4,
        Action::Tab5,
        Action::Tab6,
        Action::Tab7,
        Action::Tab8,
        Action::Tab9,
    ];

    /// For a go-to-tab action, the zero-based tab index.
    pub fn tab_index(self) -> Option<usize> {
        Self::TABS.iter().position(|a| *a == self)
    }

    /// Runs before any popup gets the key.
    pub fn is_global(self) -> bool {
        self.info().scope == Scope::Global
    }

    /// May fire while the PTY owns the keyboard (alt screen / running
    /// command).
    pub fn allowed_in_raw(self) -> bool {
        self.info().scope != Scope::Prompt
    }

    fn name(self) -> &'static str {
        self.info().name
    }

    fn from_name(name: &str) -> Option<Action> {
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
pub enum KeySpec {
    /// A character key, lowercased.
    Char(char),
    Named(NamedKey),
}

/// A modifier set + key. Modifiers must match exactly (Cmd+Shift+Z is
/// not Cmd+Z), so a binding never fires on a superset chord.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Chord {
    pub cmd: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub key: KeySpec,
}

impl Chord {
    /// Parse `"cmd+shift+z"`. Order-insensitive; case-insensitive.
    pub fn parse(text: &str) -> Result<Chord, String> {
        let mut chord = Chord {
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
    pub fn from_event(key: &Key, mods: ModifiersState) -> Option<Chord> {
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
        Some(Chord {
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
    let named = match part {
        "up" => NamedKey::ArrowUp,
        "down" => NamedKey::ArrowDown,
        "left" => NamedKey::ArrowLeft,
        "right" => NamedKey::ArrowRight,
        "enter" | "return" => NamedKey::Enter,
        "tab" => NamedKey::Tab,
        "escape" | "esc" => NamedKey::Escape,
        "backspace" => NamedKey::Backspace,
        "delete" | "del" => NamedKey::Delete,
        "home" => NamedKey::Home,
        "end" => NamedKey::End,
        "pageup" => NamedKey::PageUp,
        "pagedown" => NamedKey::PageDown,
        "space" => return Some(KeySpec::Char(' ')),
        "f1" => NamedKey::F1,
        "f2" => NamedKey::F2,
        "f3" => NamedKey::F3,
        "f4" => NamedKey::F4,
        "f5" => NamedKey::F5,
        "f6" => NamedKey::F6,
        "f7" => NamedKey::F7,
        "f8" => NamedKey::F8,
        "f9" => NamedKey::F9,
        "f10" => NamedKey::F10,
        "f11" => NamedKey::F11,
        "f12" => NamedKey::F12,
        _ => return None,
    };
    Some(KeySpec::Named(named))
}

/// Chord → action lookup, built from defaults + `[keys]` overrides.
#[derive(Debug, Clone)]
pub struct Keymap {
    bindings: HashMap<Chord, Action>,
}

impl Keymap {
    /// Platform defaults: Cmd-based on macOS, Ctrl(+Shift) elsewhere.
    pub fn defaults() -> Self {
        Self::defaults_for(cfg!(target_os = "macos"))
    }

    /// Defaults for a given platform — split out so tests can check
    /// BOTH layouts on any host (a Linux-only chord collision reached
    /// CI once; see `defaults_have_no_collisions_on_either_platform`).
    ///
    /// Three modifier tiers: `primary` for the window-level actions,
    /// `edit` for editor-ish ones, `secondary` for the "shifted
    /// sibling" of a primary action (copy → copy block, split right →
    /// split down, close tab → close pane). On Linux `primary` already
    /// carries Shift, so the sibling tier uses Alt instead. These are
    /// placeholders until the Omarchy-style keymap pass.
    pub fn defaults_for(mac: bool) -> Self {
        let primary = if mac { "cmd" } else { "ctrl+shift" };
        let edit = if mac { "cmd" } else { "ctrl" };
        let secondary = if mac { "cmd+shift" } else { "ctrl+alt" };
        let mut map = Keymap {
            bindings: HashMap::new(),
        };
        let mut bind = |action: Action, chord: String| {
            let chord = Chord::parse(&chord).expect("default chord parses");
            if let Some(prev) = map.bindings.insert(chord, action) {
                panic!("default chord collision: {prev:?} and {action:?}");
            }
        };
        bind(Action::NewTab, format!("{primary}+t"));
        bind(Action::CloseTab, format!("{primary}+w"));
        bind(Action::NextTab, format!("{primary}+]"));
        bind(Action::PrevTab, format!("{primary}+["));
        for (i, tab) in Action::TABS.into_iter().enumerate() {
            bind(tab, format!("{primary}+{}", i + 1));
        }
        bind(Action::Find, format!("{primary}+f"));
        bind(Action::Copy, format!("{primary}+c"));
        bind(Action::CopyBlockOutput, format!("{secondary}+c"));
        bind(Action::Paste, format!("{primary}+v"));
        bind(Action::Undo, format!("{edit}+z"));
        bind(Action::Redo, format!("{edit}+shift+z"));
        bind(Action::ScrollLineUp, "alt+up".into());
        bind(Action::ScrollLineDown, "alt+down".into());
        bind(Action::ScrollPageUp, "pageup".into());
        bind(Action::ScrollPageDown, "pagedown".into());
        bind(Action::PrevBlock, format!("{edit}+up"));
        bind(Action::NextBlock, format!("{edit}+down"));
        bind(Action::SplitRight, format!("{primary}+d"));
        bind(Action::SplitDown, format!("{secondary}+d"));
        bind(Action::ClosePane, format!("{secondary}+w"));
        bind(Action::FocusPaneLeft, format!("{primary}+alt+left"));
        bind(Action::FocusPaneRight, format!("{primary}+alt+right"));
        bind(Action::FocusPaneUp, format!("{primary}+alt+up"));
        bind(Action::FocusPaneDown, format!("{primary}+alt+down"));
        bind(Action::ToggleSidebar, format!("{edit}+b"));
        map
    }

    /// Apply `[keys]` overrides. Each entry rebinds one action; an
    /// empty string unbinds it. Problems are logged, never fatal.
    pub fn with_overrides(mut self, overrides: &HashMap<String, String>) -> Self {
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
            if let Some(chord) = parsed
                && let Some(prev) = self.bindings.insert(chord, action)
            {
                log::warn!(
                    "[keys] {name} = {chord_text:?} takes over the chord from {}",
                    prev.name()
                );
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
    ///   of numpad 9 is PageUp, which must not scroll when a 9 is typed.
    pub fn action_for(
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

    /// Chord text for an action, for help/UI. None if unbound.
    #[allow(dead_code)] // help overlay / docs generation later
    pub fn chord_of(&self, action: Action) -> Option<String> {
        self.bindings
            .iter()
            .find(|(_, a)| **a == action)
            .map(|(c, _)| chord_to_string(c))
    }

    #[cfg(test)]
    fn all_actions_bound(&self) -> bool {
        Action::ALL.iter().all(|a| self.chord_of(*a).is_some())
    }
}

#[allow(dead_code)]
fn chord_to_string(chord: &Chord) -> String {
    let mut parts: Vec<String> = Vec::new();
    if chord.cmd {
        parts.push("cmd".into());
    }
    if chord.ctrl {
        parts.push("ctrl".into());
    }
    if chord.alt {
        parts.push("alt".into());
    }
    if chord.shift {
        parts.push("shift".into());
    }
    parts.push(match &chord.key {
        KeySpec::Char(' ') => "space".into(),
        KeySpec::Char(c) => c.to_string(),
        KeySpec::Named(n) => format!("{n:?}").to_ascii_lowercase(),
    });
    parts.join("+")
}

#[cfg(test)]
mod tests {
    use super::*;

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
            "focus_pane_left",
            "focus_pane_right",
            "focus_pane_up",
            "focus_pane_down",
            "toggle_sidebar",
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

    /// Linux reports numpad 9 (NumLock on) as logical "9" with
    /// PageUp as the unmodified key. Typing a 9 must not scroll.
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
    /// ctrl+shift+c doubled as copy AND copy_block_output).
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
        o.insert("scroll_page_up".to_string(), "".to_string());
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

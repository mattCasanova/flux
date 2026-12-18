//! A chord: the modifiers and key of one shortcut, how it is read from
//! the config and how it is shown.

use flux_types::{Key, Modifiers, NamedKey};

/// The key half of a chord.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[expect(
    variant_size_differences,
    reason = "a character is four bytes and a named key is one; both are the key itself"
)]
pub enum KeySpec {
    /// A character key, lowercased.
    Char(char),
    /// A key with a name: an arrow, Enter, a function key.
    Named(NamedKey),
}

/// A modifier set + key. Modifiers must match exactly (Cmd+Shift+Z is
/// not Cmd+Z), so a binding never fires on a superset chord.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "the four modifier keys are held or not, each on its own"
)]
#[expect(
    missing_copy_implementations,
    reason = "`to_config_string`, `to_label` and `to_symbols` are passed as `fn(&Chord)` to `map` and `min_by_key`; `Copy` would make those methods take `self`"
)]
pub struct Chord {
    /// Command or Super is held.
    pub cmd: bool,
    /// Control is held.
    pub ctrl: bool,
    /// Alt or Option is held.
    pub alt: bool,
    /// Shift is held.
    pub shift: bool,
    /// The key, apart from the modifiers.
    pub key: KeySpec,
}

impl Chord {
    /// The chord's modifiers, as they are held.
    #[must_use]
    pub fn modifiers(&self) -> Modifiers {
        let mut mods = Modifiers::empty();
        mods.set(Modifiers::SUPER, self.cmd);
        mods.set(Modifiers::CONTROL, self.ctrl);
        mods.set(Modifiers::ALT, self.alt);
        mods.set(Modifiers::SHIFT, self.shift);
        mods
    }

    /// Parse `"cmd+shift+z"`. Order-insensitive; case-insensitive.
    ///
    /// # Errors
    ///
    /// `text` is not a chord: an empty token, two keys, a key with
    /// no name, or no key at all.
    pub fn parse(text: &str) -> Result<Self, String> {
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
    #[must_use]
    pub fn from_event(key: &Key, mods: Modifiers) -> Option<Self> {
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
            // A dead key and a key with no name are not chords.
            Key::Dead(_) | Key::Unidentified => return None,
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

/// Config spelling and display label of every named key `parse_key`
/// accepts — the one list both directions read.
pub(super) const NAMED_KEYS: &[(NamedKey, &str, &str)] = &[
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
    #[must_use]
    pub fn to_config_string(&self) -> String {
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
    #[must_use]
    pub fn to_symbols(&self) -> String {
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
    #[must_use]
    pub fn to_label(&self) -> String {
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

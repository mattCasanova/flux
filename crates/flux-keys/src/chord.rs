use flux_input::{Key, Modifiers, NamedKey};

use crate::constants::{
    ALT_NAMES, CONFIG_SPELLING, CONTROL_NAMES, KEY_ALIASES, LINUX_LABELS, MAC_LABELS, MAC_SIGNS,
    NAMED_KEYS, SHIFT_NAMES, SPACE, SPACE_LABEL, SUPER_NAMES,
};
use crate::error::ChordError;

#[expect(
    variant_size_differences,
    reason = "a character is four bytes and a named key one: both are the key itself"
)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum KeySpec {
    // Lowercased, so a chord names the key and Shift apart.
    Char(char),
    Named(NamedKey),
}

// Modifiers match exactly: Cmd+Shift+Z is not Cmd+Z, so a binding
// never fires on more keys than it names.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Chord {
    pub modifiers: Modifiers,
    pub key: KeySpec,
}

pub(crate) struct Spelling {
    pub(crate) super_key: &'static str,
    pub(crate) control: &'static str,
    pub(crate) alt: &'static str,
    pub(crate) shift: &'static str,
}

impl Chord {
    #[must_use]
    pub const fn new(modifiers: Modifiers, key: KeySpec) -> Self {
        Self { modifiers, key }
    }

    // "cmd+shift+z", in any order and case. A plus key is written last,
    // after its own plus: "cmd++".
    pub fn parse(text: &str) -> Result<Self, ChordError> {
        let mut modifiers = Modifiers::default();
        let mut key = None;
        for raw in parts(text) {
            let part = raw.trim().to_ascii_lowercase();
            let name = part.as_str();
            if name.is_empty() {
                return Err(ChordError::EmptyPart(text.to_owned()));
            } else if SUPER_NAMES.contains(&name) {
                modifiers.super_key = true;
            } else if CONTROL_NAMES.contains(&name) {
                modifiers.control = true;
            } else if ALT_NAMES.contains(&name) {
                modifiers.alt = true;
            } else if SHIFT_NAMES.contains(&name) {
                modifiers.shift = true;
            } else if key.is_some() {
                return Err(ChordError::TwoKeys(text.to_owned()));
            } else {
                key = Some(parse_key(name).ok_or_else(|| ChordError::UnknownKey {
                    key: part.clone(),
                    chord: text.to_owned(),
                })?);
            }
        }
        key.map(|key| Self::new(modifiers, key))
            .ok_or_else(|| ChordError::NoKey(text.to_owned()))
    }

    // None for a key that cannot be bound: a dead key, one with no name,
    // or a press that types more than one character.
    #[must_use]
    pub fn from_key(key: &Key, modifiers: Modifiers) -> Option<Self> {
        let spec = match key {
            Key::Character(text) => {
                let mut chars = text.chars();
                let first = chars.next()?;
                if chars.next().is_some() {
                    return None;
                }
                KeySpec::Char(first.to_ascii_lowercase())
            }
            Key::Named(NamedKey::Space) => KeySpec::Char(' '),
            Key::Named(named) => KeySpec::Named(*named),
            Key::Dead(_) | Key::Unidentified => return None,
        };
        Some(Self::new(modifiers, spec))
    }

    // As the settings file spells it: `parse` reads it back.
    #[must_use]
    pub fn to_config_string(self) -> String {
        self.spelled(&CONFIG_SPELLING, &key_config(self.key))
    }

    // As people read it: Cmd+Shift+Up. The super key is Cmd on a Mac
    // and Super elsewhere.
    #[must_use]
    pub fn to_label(self) -> String {
        self.label(cfg!(target_os = "macos"))
    }

    // As short as it can be said, where room is tight: ⇧⌘B on a Mac. Other
    // keyboards do not print these signs, so elsewhere it is the label.
    #[must_use]
    pub fn to_symbols(self) -> String {
        self.symbols(cfg!(target_os = "macos"))
    }

    fn label(self, mac: bool) -> String {
        let names = if mac { &MAC_LABELS } else { &LINUX_LABELS };
        self.spelled(names, &key_label(self.key))
    }

    fn symbols(self, mac: bool) -> String {
        if !mac {
            return self.label(mac);
        }
        let Modifiers {
            shift,
            control,
            alt,
            super_key,
        } = self.modifiers;
        // Apple's own order: control, option, shift, command.
        let signs = [
            (control, MAC_SIGNS.control),
            (alt, MAC_SIGNS.alt),
            (shift, MAC_SIGNS.shift),
            (super_key, MAC_SIGNS.super_key),
        ];
        let mut out: String = signs
            .into_iter()
            .filter_map(|(held, sign)| held.then_some(sign))
            .collect();
        out.push_str(&key_label(self.key));
        out
    }

    fn spelled(self, names: &Spelling, key: &str) -> String {
        let Modifiers {
            shift,
            control,
            alt,
            super_key,
        } = self.modifiers;
        let held = [
            (super_key, names.super_key),
            (control, names.control),
            (alt, names.alt),
            (shift, names.shift),
        ];
        let mut parts: Vec<&str> = held
            .into_iter()
            .filter_map(|(held, name)| held.then_some(name))
            .collect();
        parts.push(key);
        parts.join("+")
    }
}

fn parts(text: &str) -> Vec<&str> {
    text.strip_suffix("++").map_or_else(
        || text.split('+').collect(),
        |before| before.split('+').chain(["+"]).collect(),
    )
}

fn parse_key(name: &str) -> Option<KeySpec> {
    let mut chars = name.chars();
    if let (Some(only), None) = (chars.next(), chars.next()) {
        return Some(KeySpec::Char(only));
    }
    if name == SPACE {
        return Some(KeySpec::Char(' '));
    }
    let canonical = KEY_ALIASES
        .iter()
        .find(|(alias, _)| *alias == name)
        .map_or(name, |(_, canonical)| canonical);
    NAMED_KEYS
        .iter()
        .find(|(_, config, _)| *config == canonical)
        .map(|(listed, _, _)| KeySpec::Named(*listed))
}

// A named key missing from `NAMED_KEYS` (Insert, Caps Lock) can still
// be pressed with a modifier; it is called by its own name.
fn key_config(key: KeySpec) -> String {
    match key {
        KeySpec::Char(' ') => SPACE.to_owned(),
        KeySpec::Char(c) => c.to_string(),
        KeySpec::Named(named) => NAMED_KEYS
            .iter()
            .find(|(listed, _, _)| *listed == named)
            .map_or_else(
                || format!("{named:?}").to_ascii_lowercase(),
                |(_, config, _)| (*config).to_owned(),
            ),
    }
}

fn key_label(key: KeySpec) -> String {
    match key {
        KeySpec::Char(' ') => SPACE_LABEL.to_owned(),
        KeySpec::Char(c) => c.to_uppercase().collect(),
        KeySpec::Named(named) => NAMED_KEYS
            .iter()
            .find(|(listed, _, _)| *listed == named)
            .map_or_else(|| format!("{named:?}"), |(_, _, label)| (*label).to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use flux_input::{Key, Modifiers, NamedKey};

    use super::{Chord, KeySpec};
    use crate::constants::NAMED_KEYS;
    use crate::error::ChordError;

    const CMD_SHIFT: Modifiers = Modifiers {
        shift: true,
        control: false,
        alt: false,
        super_key: true,
    };

    fn parsed(text: &str) -> Chord {
        Chord::parse(text).unwrap_or_else(|error| panic!("{error}"))
    }

    #[test]
    fn a_chord_is_read_in_any_order_and_case() {
        assert_eq!(parsed("Cmd+Shift+Z"), parsed("shift+cmd+z"));
        assert_eq!(
            parsed("cmd+shift+z"),
            Chord::new(CMD_SHIFT, KeySpec::Char('z'))
        );
        assert_eq!(parsed("pageup").key, KeySpec::Named(NamedKey::PageUp));
    }

    #[test]
    fn a_plus_key_is_written_after_its_own_plus() {
        assert_eq!(parsed("cmd++").key, KeySpec::Char('+'));
    }

    #[test]
    fn what_is_not_a_chord_says_why() {
        assert_eq!(
            Chord::parse("cmd+"),
            Err(ChordError::EmptyPart("cmd+".to_owned()))
        );
        assert_eq!(
            Chord::parse("cmd+a+b"),
            Err(ChordError::TwoKeys("cmd+a+b".to_owned()))
        );
        assert_eq!(
            Chord::parse("cmd+bogus"),
            Err(ChordError::UnknownKey {
                key: "bogus".to_owned(),
                chord: "cmd+bogus".to_owned()
            })
        );
        assert_eq!(
            Chord::parse("cmd+shift"),
            Err(ChordError::NoKey("cmd+shift".to_owned()))
        );
        assert_eq!(
            ChordError::TwoKeys("cmd+a+b".to_owned()).to_string(),
            "chord \"cmd+a+b\" has two keys"
        );
    }

    #[test]
    fn the_short_names_mean_the_long_ones() {
        for (alias, canonical) in [("return", "enter"), ("esc", "escape"), ("del", "delete")] {
            assert_eq!(parsed(alias), parsed(canonical));
        }
        assert_eq!(parsed("opt+command+x"), parsed("alt+cmd+x"));
        assert_eq!(parsed("control+space").key, KeySpec::Char(' '));
    }

    #[test]
    fn every_named_key_reads_back_as_it_is_written() {
        for (_, config, _) in NAMED_KEYS {
            let text = format!("ctrl+{config}");
            assert_eq!(parsed(&text).to_config_string(), text);
        }
        for text in ["cmd+shift+z", "ctrl+alt+space", "cmd++", "alt+/"] {
            assert_eq!(parsed(text).to_config_string(), text);
        }
    }

    #[test]
    fn a_label_reads_like_the_keys_printed_on_the_keyboard() {
        let label = |text: &str, mac: bool| parsed(text).label(mac);
        assert_eq!(label("cmd+shift+up", true), "Cmd+Shift+Up");
        assert_eq!(label("cmd+shift+up", false), "Super+Shift+Up");
        assert_eq!(label("ctrl+alt+p", false), "Ctrl+Alt+P");
        assert_eq!(label("pageup", true), "PageUp");
        assert_eq!(label("alt+space", true), "Alt+Space");
        assert_eq!(label("escape", true), "Esc");
    }

    #[test]
    fn symbols_are_in_apples_order_on_a_mac_and_the_label_elsewhere() {
        assert_eq!(parsed("cmd+shift+b").symbols(true), "⇧⌘B");
        assert_eq!(parsed("cmd+ctrl+alt+up").symbols(true), "⌃⌥⌘Up");
        assert_eq!(parsed("ctrl+shift+b").symbols(false), "Ctrl+Shift+B");
    }

    #[test]
    fn a_key_press_makes_the_chord_it_spells() {
        let press = |key: Key| Chord::from_key(&key, CMD_SHIFT);
        assert_eq!(
            press(Key::Character("B".to_owned())),
            Some(parsed("cmd+shift+b"))
        );
        assert_eq!(
            press(Key::Named(NamedKey::Space)),
            Some(parsed("cmd+shift+space"))
        );
        assert_eq!(
            press(Key::Named(NamedKey::Enter)),
            Some(parsed("cmd+shift+enter"))
        );
    }

    #[test]
    fn a_dead_key_or_more_than_one_character_is_no_chord() {
        let press = |key: Key| Chord::from_key(&key, Modifiers::default());
        assert_eq!(press(Key::Dead(Some('´'))), None);
        assert_eq!(press(Key::Unidentified), None);
        assert_eq!(press(Key::Character("ab".to_owned())), None);
        assert_eq!(press(Key::Character(String::new())), None);
    }
}

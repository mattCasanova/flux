use std::error::Error as _;

use flux_input::{Key, Modifiers, NamedKey};
use flux_keys::{Chord, ChordError, KeySpec};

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

// Each chord is shown as it was written, in quotes, with whatever in
// it could not be seen escaped.
#[test]
fn each_chord_refused_says_why_and_has_no_cause() {
    for (error, said) in [
        (
            ChordError::EmptyPart("cmd++a".to_owned()),
            "chord \"cmd++a\" has an empty part",
        ),
        (
            ChordError::TwoKeys("cmd+a+b".to_owned()),
            "chord \"cmd+a+b\" has two keys",
        ),
        (
            ChordError::UnknownKey {
                key: "bo\"gus".to_owned(),
                chord: "cmd+bo\"gus".to_owned(),
            },
            "unknown key \"bo\\\"gus\" in chord \"cmd+bo\\\"gus\"",
        ),
        (
            ChordError::NoKey("cmd+\t".to_owned()),
            "chord \"cmd+\\t\" has no key",
        ),
    ] {
        assert_eq!(error.to_string(), said);
        assert!(error.source().is_none(), "{said}");
    }
}

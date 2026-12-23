// Clippy counts only what is under `#[cfg(test)]` as test code:
// without it, it refuses these tests and the panics they use.
#![cfg(test)]

use flux_input::{Input, Key, KeyInput, Modifiers, NamedKey, Press};

const SECRET: &str = "s3cret";

fn typing(logical: Key, unmodified: Key, text: &str) -> KeyInput {
    KeyInput {
        logical,
        unmodified,
        text: Some(text.to_owned()),
        press: Press::Pressed,
        repeat: false,
    }
}

fn typed(text: &str) -> KeyInput {
    typing(
        Key::Character(text.to_owned()),
        Key::Character(text.to_owned()),
        text,
    )
}

// Every way a log line prints an input: on one line, and spread over
// several.
fn printed(key: &KeyInput) -> [String; 4] {
    let input = Input::Key(key.clone());
    [
        format!("{key:?}"),
        format!("{key:#?}"),
        format!("{input:?}"),
        format!("{input:#?}"),
    ]
}

#[test]
fn a_typed_key_prints_none_of_what_it_typed() {
    for text in printed(&typed(SECRET)) {
        assert!(!text.contains(SECRET), "what was typed is printed");
    }
    assert_eq!(
        format!("{:?}", typed(SECRET)),
        "KeyInput { logical: Character(hidden, length 6), unmodified: Character(hidden, length 6), \
         text: Some(hidden, length 6), press: Pressed, repeat: false }"
    );
}

#[test]
fn every_character_typed_prints_as_every_other() {
    let of_a = printed(&typed("a"));
    for letter in SECRET.chars().map(String::from) {
        assert!(
            printed(&typed(&letter)) == of_a,
            "a key prints which character it typed"
        );
    }
}

#[test]
fn a_key_alone_prints_none_of_its_character() {
    assert_eq!(
        format!("{:?}", Key::Character("3".to_owned())),
        "Character(hidden, length 1)"
    );
    assert_eq!(format!("{:?}", Key::Dead(Some('´'))), "Dead(hidden)");
    assert_eq!(format!("{:?}", Key::Dead(None)), "Dead(hidden)");
}

// The system names Space, and it types a character all the same.
#[test]
fn space_prints_as_any_character_typed() {
    let space = Key::Named(NamedKey::Space);
    assert!(
        printed(&typing(space.clone(), space, " ")) == printed(&typed("a")),
        "a key prints that it typed a space"
    );
}

#[test]
fn what_is_typed_is_counted_in_characters() {
    assert_eq!(
        format!("{:?}", Key::Character("é´".to_owned())),
        "Character(hidden, length 2)"
    );
}

#[test]
fn a_key_that_types_nothing_a_person_reads_is_printed_by_name() {
    let enter = KeyInput {
        logical: Key::Named(NamedKey::Enter),
        unmodified: Key::Named(NamedKey::Enter),
        text: None,
        press: Press::Released,
        repeat: true,
    };
    assert_eq!(
        format!("{:?}", Input::Key(enter)),
        "Key(KeyInput { logical: Named(Enter), unmodified: Named(Enter), text: None, \
         press: Released, repeat: true })"
    );
    assert_eq!(format!("{:?}", Key::Unidentified), "Unidentified");
    let shift = Modifiers {
        shift: true,
        ..Modifiers::default()
    };
    assert_eq!(
        format!("{:?}", Input::Modifiers(shift)),
        "Modifiers(Modifiers { shift: true, control: false, alt: false, super_key: false })"
    );
}

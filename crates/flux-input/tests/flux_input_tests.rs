// Clippy counts only what is under `#[cfg(test)]` as test code:
// without it, it refuses these tests and the panics they use.
#![cfg(test)]

use std::path::PathBuf;

use flux_input::{Composed, Composing, Dropped, Input, Key, KeyInput, Modifiers, NamedKey, Press};
use flux_math::Point;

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

fn composing(text: &str) -> Composing {
    Composing {
        text: text.to_owned(),
        marked: Some(text.len()..text.len()),
    }
}

// Every way a log line prints what an input method sent.
fn printed_composing(text: &str) -> [String; 4] {
    let being_made = Input::Composing(composing(text));
    let made = Input::Composed(Composed {
        text: text.to_owned(),
    });
    [
        format!("{being_made:?}"),
        format!("{being_made:#?}"),
        format!("{made:?}"),
        format!("{made:#?}"),
    ]
}

#[test]
fn text_from_an_input_method_prints_none_of_itself() {
    for text in printed_composing(SECRET) {
        assert!(!text.contains(SECRET), "what was composed is printed");
    }
    assert_eq!(
        format!("{:?}", Input::Composing(composing(SECRET))),
        "Composing(Composing { text: hidden, length 6, marked: Some(hidden) })"
    );
    assert_eq!(
        format!(
            "{:?}",
            Input::Composed(Composed {
                text: SECRET.to_owned()
            })
        ),
        "Composed(Composed { text: hidden, length 6 })"
    );
}

// The marked part is counted in bytes, which would tell "é" from
// "e": it is not printed either.
#[test]
fn every_character_composed_prints_as_every_other() {
    let of_a = printed_composing("a");
    for letter in ["3", "é", "´", "日", " "] {
        assert!(
            printed_composing(letter) == of_a,
            "text from an input method prints which character it is"
        );
    }
}

#[test]
fn composing_that_has_ended_has_no_text_and_says_so() {
    assert_eq!(Composing::ended().text, "");
    assert_eq!(
        format!("{:?}", Composing::ended()),
        "Composing { text: hidden, length 0, marked: None }"
    );
}

// Where a person keeps a file is theirs: a path prints nothing of itself,
// nor how long it is.
#[test]
fn a_dropped_file_prints_none_of_its_path() {
    let dropped = |path: &str, at: Option<Point>| {
        Input::Dropped(Dropped {
            file: PathBuf::from(path),
            at,
        })
    };
    let long = &format!("/Users/someone/{SECRET}/plans.txt");
    let placed = Some(Point::new(40.0, 12.5));
    for at in [None, placed] {
        let input = dropped(long, at);
        for printed in [format!("{input:?}"), format!("{input:#?}")] {
            assert!(!printed.contains(SECRET), "{printed}");
            assert!(!printed.contains("someone"), "{printed}");
        }
        assert_eq!(format!("{input:?}"), format!("{:?}", dropped("/a", at)));
    }
    assert_eq!(
        format!("{:?}", dropped(long, None)),
        "Dropped(Dropped(hidden))"
    );
    // Where it was let go is no more a person's than where the pointer is.
    assert_eq!(
        format!("{:?}", dropped(long, placed)),
        "Dropped(Dropped(hidden, at Point { x: 40.0, y: 12.5 }))"
    );
}

use flux_drawlist::Icon;
use flux_input::{KeyInput, Modifiers, NamedKey, Press};
use flux_testscene::{named, typed};
use flux_views::{Answer, Hit, SidebarHit, TextField};

// With the keys, as a field must be to take one.
fn field() -> TextField {
    let mut field = TextField::new(
        Icon::Search,
        "Search tabs...",
        Hit::Sidebar(SidebarHit::Search),
    );
    assert!(field.focus());
    field
}

const NONE: Modifiers = Modifiers {
    shift: false,
    control: false,
    alt: false,
    super_key: false,
};
const SHIFT: Modifiers = Modifiers {
    shift: true,
    ..NONE
};

#[test]
fn a_capital_typed_with_shift_goes_in_as_a_capital() {
    let mut edit = field();
    assert_eq!(edit.key(&typed("F"), SHIFT), Answer::Edited);
    assert_eq!(edit.text(), "F");
}

#[test]
fn a_held_key_types_again() {
    let mut edit = field();
    let held = KeyInput {
        repeat: true,
        ..typed("a")
    };
    assert_eq!(edit.key(&typed("a"), NONE), Answer::Edited);
    assert_eq!(edit.key(&held, NONE), Answer::Edited);
    assert_eq!(edit.text(), "aa");
}

#[test]
fn letting_a_key_go_does_nothing() {
    let mut edit = field();
    let released = KeyInput {
        press: Press::Released,
        ..typed("a")
    };
    assert_eq!(edit.key(&released, NONE), Answer::Nothing);
    assert_eq!(edit.text(), "");
}

#[test]
fn a_new_field_is_empty_and_without_the_keys_and_takes_none() {
    let mut field = TextField::new(Icon::Plus, "", Hit::Sidebar(SidebarHit::Search));
    assert_eq!((field.text(), field.focused()), ("", false));
    assert!(field.insert("ab"));
    for key in [
        typed("c"),
        named(NamedKey::Backspace),
        named(NamedKey::Escape),
    ] {
        assert_eq!(field.key(&key, NONE), Answer::Nothing, "{key:?}");
    }
    assert_eq!(field.text(), "ab");
}

#[test]
fn focus_and_blur_say_whether_they_changed_anything_and_keep_what_was_typed() {
    let mut edit = field();
    assert!(edit.insert("ab"));
    assert!(!edit.focus(), "it had the keys");
    assert!(edit.blur());
    assert!(!edit.blur(), "they had gone");
    assert!(!edit.focused());
    assert!(edit.focus());
    assert_eq!(edit.text(), "ab");
}

#[test]
fn a_field_prints_nothing_of_what_was_typed_in_it() {
    let mut edit = field();
    assert!(edit.insert("secret"));
    let printed = format!("{edit:?}");
    assert!(!printed.contains("secret"), "{printed}");
}

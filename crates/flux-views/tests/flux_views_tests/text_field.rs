use flux_drawlist::Icon;
use flux_input::{Key, KeyInput, Modifiers, Press};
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

fn typed(text: &str) -> KeyInput {
    KeyInput {
        logical: Key::Character(text.to_owned()),
        unmodified: Key::Character(text.to_lowercase()),
        text: Some(text.to_owned()),
        press: Press::Pressed,
        repeat: false,
    }
}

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

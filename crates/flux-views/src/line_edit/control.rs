use flux_input::{Key, KeyInput, Modifiers};

// The letter of a key pressed with Ctrl alone, by what it types, which is
// that letter's control character on a layout with other letters too.
#[must_use]
pub fn control_letter(key: &KeyInput, held: Modifiers) -> Option<char> {
    let ctrl_alone = held.control && !held.super_key && !held.alt && !held.shift;
    if !ctrl_alone {
        return None;
    }
    let typed = key.text.as_deref().and_then(only_character);
    let letter = typed.and_then(|typed| match typed {
        '\u{1}'..='\u{1a}' => char::from_u32(u32::from(typed) + u32::from('a') - 1),
        _ => None,
    });
    letter.or_else(|| match &key.unmodified {
        Key::Character(character) => only_character(character),
        Key::Named(_) | Key::Dead(_) | Key::Unidentified => None,
    })
}

fn only_character(text: &str) -> Option<char> {
    let mut characters = text.chars();
    characters.next().filter(|_| characters.next().is_none())
}

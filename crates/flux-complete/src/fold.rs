use crate::constants::ACCENTED;

// A name as names are compared: a capital as its small letter, and a letter
// with an accent as two characters, in whichever of its two forms it came.
pub(crate) fn fold(name: &str) -> String {
    if name.is_ascii() {
        return name.to_ascii_lowercase();
    }
    let mut folded = String::with_capacity(name.len());
    for character in name.chars().flat_map(char::to_lowercase) {
        match apart(character) {
            Some((letter, accent)) => {
                folded.push(letter);
                folded.push(accent);
            }
            None => folded.push(character),
        }
    }
    folded
}

// Those of a folded name with no accents.
pub(crate) fn letters(folded: &str) -> String {
    if folded.is_ascii() {
        return folded.to_owned();
    }
    let is_an_accent = |character: char| ACCENTED.iter().any(|(accent, ..)| *accent == character);
    folded.replace(is_an_accent, "")
}

// How many of a name's first characters fold to so many bytes. One that two are
// typed for is one.
pub(crate) fn folded_from(name: &str, length: usize) -> usize {
    let mut left = length;
    let typed = name.chars().take_while(|character| {
        let is_typed = left > 0;
        left = left.saturating_sub(fold(character.encode_utf8(&mut [0; 4])).len());
        is_typed
    });
    typed.count()
}

fn apart(character: char) -> Option<(char, char)> {
    if character.is_ascii() {
        return None;
    }
    ACCENTED.iter().find_map(|&(accent, with, without)| {
        let at = with.chars().position(|accented| accented == character)?;
        without.chars().nth(at).map(|letter| (letter, accent))
    })
}

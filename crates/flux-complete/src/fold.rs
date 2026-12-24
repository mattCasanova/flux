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

fn apart(character: char) -> Option<(char, char)> {
    if character.is_ascii() {
        return None;
    }
    ACCENTED.iter().find_map(|&(accent, with, without)| {
        let at = with.chars().position(|accented| accented == character)?;
        without.chars().nth(at).map(|letter| (letter, accent))
    })
}

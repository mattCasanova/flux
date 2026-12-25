use crate::constants::BETWEEN_WORDS;

// Whether a character is of a word, as a double press takes one: a path or
// an option whole, and neither a quote nor a bracket round it.
#[must_use]
pub fn is_of_a_word(character: char) -> bool {
    !character.is_whitespace() && !BETWEEN_WORDS.contains(character)
}

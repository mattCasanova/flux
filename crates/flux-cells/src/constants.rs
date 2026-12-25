// What a cell holds where a program wrote nothing, as a terminal
// has it: a space.
pub(crate) const BLANK: char = ' ';
// What stands between two words besides blanks, for a double press: the old
// Flux's, which are its terminal library's.
pub(crate) const BETWEEN_WORDS: &str = ",\u{2502}`|:\"'()[]{}<>";

use std::ops::Range;

use flux_cells::is_of_a_word;
use flux_paneframe::By;

// All of what a byte of a text is in: nothing by characters, a word, or
// blanks, or one other character, and a line without its end.
pub(super) fn unit_at(text: &str, at: usize, by: By) -> Range<usize> {
    let (before, after) = text.split_at_checked(at).unwrap_or((text, ""));
    let here = before.len();
    let (back, ahead) = match by {
        By::Character => (0, 0),
        By::Word => word_around(before, after),
        By::Line => (
            before.len() - before.rfind('\n').map_or(0, |end| end + 1),
            after.find('\n').unwrap_or(after.len()),
        ),
    };
    here - back..here + ahead
}

fn word_around(before: &str, after: &str) -> (usize, usize) {
    let Some(first) = after.chars().next() else {
        return (0, 0);
    };
    let kind = |character: char| (is_of_a_word(character), character.is_whitespace());
    if kind(first) == (false, false) {
        return (0, first.len_utf8());
    }
    let is_beside = |character: char| character != '\n' && kind(character) == kind(first);
    (
        before.len() - before.trim_end_matches(is_beside).len(),
        after.len() - after.trim_start_matches(is_beside).len(),
    )
}

// Where the word before a caret begins, back over what is between the two; and
// how far on the one after it ends.
pub(super) fn word_before(before: &str) -> usize {
    let word = before.trim_end_matches(|one: char| !one.is_alphanumeric());
    word.trim_end_matches(char::is_alphanumeric).len()
}

pub(super) fn word_after(after: &str) -> usize {
    let word = after.trim_start_matches(|one: char| !one.is_alphanumeric());
    after.len() - word.trim_start_matches(char::is_alphanumeric).len()
}

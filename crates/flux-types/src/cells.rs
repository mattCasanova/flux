//! How many cells of the terminal's grid a character takes, and
//! where each character of a line of text stands when the line is
//! laid out a cell at a time.
//!
//! This is the one place that answers "how wide is this character".
//! The grid is filled by `alacritty_terminal`, which asks the same
//! package (`unicode-width`) the same question, so text Flux lays
//! out itself (the input box, the sticky header, a row of a list)
//! lines up with what a program prints.

use unicode_width::UnicodeWidthChar;

/// How many cells wide `character` is: 2 for a wide one (CJK, most
/// emoji), 0 for one that joins the character before it (a
/// combining accent, a joiner), 1 for any other.
///
/// A control character is 1: the package gives it no width, since a
/// terminal acts on it and does not print it, but in a line of text
/// being edited it is a character the cursor has to step over.
#[must_use]
pub fn char_cells(character: char) -> usize {
    let Some(cells) = character.width() else {
        // A control character, and nothing else: see above.
        return 1;
    };
    cells
}

/// How many cells wide `text` is, laid out a cell at a time.
#[must_use]
pub fn str_cells(text: &str) -> usize {
    text.chars().map(char_cells).sum()
}

/// How many cells the first `chars` characters of `text` take: the
/// column the character after them starts in. All of `text` when it
/// has no more than `chars` characters.
#[must_use]
pub fn cells_before(text: &str, chars: usize) -> usize {
    text.chars().take(chars).map(char_cells).sum()
}

/// One character of a line laid out a cell at a time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Placed {
    /// Which character of the text it is, from 0.
    pub index: usize,
    /// The character.
    pub character: char,
    /// The column of its first cell. A character of no width has the
    /// column of the character it joins.
    pub col: usize,
    /// How many cells wide it is: see [`char_cells`].
    pub cells: usize,
}

/// Each character of `text` with the column it stands in, from
/// column 0: a wide character takes two columns, and one of no width
/// stands on the character before it.
pub fn placed(text: &str) -> impl Iterator<Item = Placed> + '_ {
    // The column the next character starts in, and the column the
    // last one started in.
    let (mut next, mut last) = (0, 0);
    text.chars().enumerate().map(move |(index, character)| {
        let cells = char_cells(character);
        let col = if cells == 0 { last } else { next };
        last = col;
        next += cells;
        Placed {
            index,
            character,
            col,
            cells,
        }
    })
}

/// How many characters from the start of `text` fit in `cells`
/// cells: a wide character that would end past them is left out,
/// and so is everything after it.
#[must_use]
pub fn chars_that_fit(text: &str, cells: usize) -> usize {
    placed(text)
        .take_while(|placed| placed.col + placed.cells <= cells)
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One cell for Latin text and symbols, two for CJK and emoji,
    /// none for a combining accent or a joiner, one for a control
    /// character.
    #[test]
    fn a_character_is_two_cells_one_or_none() {
        let cases = [
            ('a', 1),
            (' ', 1),
            ('\u{e9}', 1),
            ('\u{276f}', 1),
            ('\u{2026}', 1),
            ('\u{65e5}', 2),
            ('\u{ff21}', 2),
            ('\u{1f642}', 2),
            ('\u{2705}', 2),
            ('\u{301}', 0),
            ('\u{200d}', 0),
            ('\t', 1),
            ('\u{1b}', 1),
            ('\0', 1),
        ];
        for (character, cells) in cases {
            assert_eq!(char_cells(character), cells, "{character:?}");
        }
    }

    /// A text is as wide as its characters together, and the cells
    /// before a character are those of the characters before it.
    #[test]
    fn a_text_is_as_wide_as_its_characters_together() {
        let text = "echo \u{65e5}\u{672c}\u{8a9e} && ls";
        assert_eq!(str_cells(text), 5 + 6 + 6);
        assert_eq!(str_cells(""), 0);
        assert_eq!(str_cells("e\u{301}"), 1);
        let before: Vec<usize> = (0..=7).map(|chars| cells_before(text, chars)).collect();
        assert_eq!(before, [0, 1, 2, 3, 4, 5, 7, 9]);
        assert_eq!(cells_before(text, 500), 17, "no more than there is");
    }

    /// Each character stands after the cells of those before it; a
    /// character of no width stands on the one before it, and takes
    /// no column from the one after.
    #[test]
    fn each_character_stands_after_the_cells_before_it() {
        let seen: Vec<(usize, char, usize, usize)> = placed("a\u{65e5}e\u{301}\u{672c}b")
            .map(|at| (at.index, at.character, at.col, at.cells))
            .collect();
        let expected = [
            (0, 'a', 0, 1),
            (1, '\u{65e5}', 1, 2),
            (2, 'e', 3, 1),
            (3, '\u{301}', 3, 0),
            (4, '\u{672c}', 4, 2),
            (5, 'b', 6, 1),
        ];
        assert_eq!(seen, expected);
        // With nothing before it, a character of no width is at 0.
        let first = placed("\u{301}a").map(|at| at.col).collect::<Vec<_>>();
        assert_eq!(first, [0, 0]);
    }

    /// As many characters fit as end within the cells given: half a
    /// wide character does not fit, and nothing after it is tried.
    #[test]
    fn a_wide_character_fits_only_whole() {
        let text = "a\u{65e5}bc";
        let fit: Vec<usize> = (0..=6).map(|cells| chars_that_fit(text, cells)).collect();
        assert_eq!(fit, [0, 1, 1, 2, 3, 4, 4]);
        // A character of no width after the last that fits goes with it.
        assert_eq!(chars_that_fit("e\u{301}x", 1), 2);
    }
}

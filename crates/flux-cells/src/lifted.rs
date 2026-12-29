use crate::row::Row;
use crate::style::Style;

// A row a screen gave up to be kept as a line: what its `lift` gives.
// Most are the row itself. One is given as its text where that says
// all of it: its cells were to be read once, for the line, and then
// dropped, and to make them and read them was a thirtieth of what a
// flood of long lines cost.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Lifted {
    Row(Row),
    Text(RowText),
}

// A row whose line goes on in the row after it, and whose every cell
// holds a character of its own: no wide character, and no half of
// one. It is that row whole, from its first column to its last, a
// character for each cell, with how each looks as runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RowText {
    text: String,
    runs: Vec<Run>,
}

// Characters side by side that look alike.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Run {
    characters: usize,
    style: Style,
}

impl RowText {
    // None of it yet, with room for a row of so many cells.
    #[must_use]
    pub fn with_room(cells: usize) -> Self {
        Self {
            text: String::with_capacity(cells),
            runs: Vec::new(),
        }
    }

    // Its next characters, which all look one way. They go on with
    // the run before them where that one looks the same, so a row is
    // said one way whatever pieces it was given in.
    pub fn push<C>(&mut self, characters: C, style: Style)
    where
        C: ExactSizeIterator<Item = char>,
    {
        let count = characters.len();
        if count == 0 {
            return;
        }
        self.text.extend(characters);
        match self.runs.last_mut() {
            Some(last) if last.style == style => last.characters += count,
            _ => self.runs.push(Run {
                characters: count,
                style,
            }),
        }
    }

    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    #[must_use]
    pub fn runs(&self) -> &[Run] {
        &self.runs
    }
}

impl Run {
    #[must_use]
    pub const fn characters(self) -> usize {
        self.characters
    }

    #[must_use]
    pub const fn style(self) -> Style {
        self.style
    }
}

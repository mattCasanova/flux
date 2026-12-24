use std::fmt::{self, Debug, Formatter};
use std::ops::Range;

// A part of a line, whole: a word with its quotes, or a sign. Blanks, and a
// backslash that joins two lines, are in none.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Token {
    // In bytes of the line.
    pub at: Range<usize>,
    pub kind: TokenKind,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TokenKind {
    Word(Word),
    // `;`, `&`, `|` and their kin: another command follows.
    Joins,
    LineEnd,
    // `(` and `)` that are no part of a word.
    Opens,
    Closes,
    // `>`, `2>&`, `<<` and their kin.
    Redirects,
    Comment,
    // The lines a `<<` takes, and the one that ends them.
    HereText,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Word {
    pub role: Role,
    pub pieces: Vec<Piece>,
    // The quote never closed, which only the line's last word can have.
    pub open: Quote,
}

// What a word is by where it stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    // `NAME=value`, before a command.
    Assignment,
    // `if`, `then` and the like.
    Keyword,
    // `sudo` and the like, which run the command after them.
    Runner,
    // An option of a runner's own, or that option's value.
    OfARunner,
    Command,
    Argument,
    // What a redirection names.
    Target,
    // What ends the text a `<<` takes.
    EndsHereText,
    // In the brackets of `name=( )`.
    Value,
}

// The least of a word there is, less its quoting.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Piece {
    // A backslash before it is in it, and a quote's own marks are in none.
    pub at: Range<usize>,
    pub quote: Quote,
    // By a backslash, where no quote is open.
    pub is_escaped: bool,
    pub part: Part,
}

impl Piece {
    // This character, as the shell's own sign and not as text.
    #[must_use]
    pub fn is_bare(&self, character: char) -> bool {
        self.quote == Quote::None && !self.is_escaped && self.part == Part::Char(character)
    }
}

#[derive(Clone, PartialEq, Eq)]
#[expect(
    variant_size_differences,
    reason = "a line's pieces are let go as soon as it is read, and it is 64 KiB at most"
)]
pub enum Part {
    Char(char),
    // What only the shell can say: a variable, a sum, an escape in `$'…'`.
    Expansion,
    // `$(…)`, a pair of backticks, `<(…)`: where the line inside it is, for
    // `tokens` to read in its turn.
    Command(Range<usize>),
}

// A line is what a person typed, so none of its characters are printed.
impl Debug for Part {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Char(_) => "Char",
            Self::Expansion => "Expansion",
            Self::Command(_) => "Command",
        })
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Quote {
    #[default]
    None,
    Single,
    Double,
    // `$'…'`, which zsh and bash have and fish has not.
    Dollar,
}

// What the pieces say. None where only the shell can say it.
#[must_use]
pub fn literal(pieces: &[Piece]) -> Option<String> {
    let said = pieces.iter().map(|piece| match piece.part {
        Part::Char(character) => Some(character),
        Part::Expansion | Part::Command(_) => None,
    });
    said.collect()
}

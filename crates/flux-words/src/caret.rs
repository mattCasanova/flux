use std::mem;

use crate::constants::{ENDS_A_COMMAND, ENDS_A_WORD, NOT_BESIDE_A_NAME};
use crate::reader::{Reader, Unfinished};
use crate::token::{Piece, Quote, Role, Token, Word};

// What is typed where the caret is, in the innermost `$(…)` it is in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AtCaret {
    // All before the word there, the commands before its own too.
    pub before: Vec<Token>,
    // Up to the caret, of no pieces where none of it is typed yet.
    pub word: Word,
    pub starts: usize,
    // What is left of the word past the caret, read on from the quote open
    // there: so what is put in its place is to leave that quote open.
    pub rest: Vec<Piece>,
}

// None wherever it is not sure that a name put there would be read as that
// name, and all after it as it was: a name read otherwise may run.
#[must_use]
pub fn at_caret(line: &str, caret: usize) -> Option<AtCaret> {
    if !line.is_char_boundary(caret) {
        log::error!(
            "a line of {} bytes was to be read at byte {caret}, which is not the start of a character",
            line.len()
        );
        return None;
    }
    let mut reader = Reader::over(line);
    while reader.cursor.at < caret {
        reader.step();
    }
    // Past it, the caret is inside of something: a sign, a variable, what a
    // backslash escapes, a comment, a pair of backticks.
    if reader.cursor.at > caret || !reader.cursor.is_sure {
        return None;
    }
    let ahead = line.get(caret..).unwrap_or_default();
    let is_new = reader.level.word.is_none();
    let typed = reader.level.word.take().unwrap_or(Unfinished {
        starts: caret,
        pieces: Vec::new(),
    });
    let role = reader.level.roles.of_word(&typed.pieces);
    let is_put_before_another = is_new && takes_the_place_of_a_word(role, ahead);
    let word = Word {
        role,
        pieces: typed.pieces,
        open: reader.level.quote,
    };
    let before = mem::take(&mut reader.level.tokens);
    let rest = rest_of_word(reader, line)?;
    (!is_put_before_another).then_some(AtCaret {
        before,
        word,
        starts: typed.starts,
        rest,
    })
}

// Whether what is now a comment, or a redirection's file, would be a word of
// the command, once one is typed before it.
fn takes_the_place_of_a_word(role: Role, ahead: &str) -> bool {
    let joined = ahead.trim_start_matches("\\\n");
    let mut next = ahead;
    while let Some(after) = [" ", "\t", "\\\n"]
        .iter()
        .find_map(|blank| next.strip_prefix(blank))
    {
        next = after;
    }
    let is_before_a_word =
        next.len() < joined.len() && !next.is_empty() && !next.starts_with(ENDS_A_COMMAND);
    joined.starts_with('#') || (role == Role::Target && is_before_a_word)
}

// Once all before the caret is read: on from there, along the same word.
// None where a quote is open that nothing after it closes, so that the rest
// of the line is all in it; and where a sign is joined on to the word that
// may be read with it: `2>`, or `(`, which in zsh can run a command.
fn rest_of_word(mut reader: Reader<'_>, line: &str) -> Option<Vec<Piece>> {
    let caret = reader.cursor.at;
    let depth = reader.outer.len();
    reader.begin(caret);
    loop {
        let is_in_the_word = reader.outer.len() > depth || reader.level.quote != Quote::None;
        let next = reader.cursor.peek();
        let ends = next.is_none_or(|next| ENDS_A_WORD.contains(&next));
        if (ends && !is_in_the_word) || !reader.step() {
            break;
        }
    }
    let is_open = reader.level.quote != Quote::None && caret < line.len();
    if is_open || reader.cursor.ahead().starts_with(NOT_BESIDE_A_NAME) {
        return None;
    }
    // A `$(…)` in it that never closes leaves it unfinished as it is.
    while reader.outer.len() > depth
        && let Some(outer) = reader.outer.pop()
    {
        reader.back_to(outer, line.len());
    }
    reader.level.word.take().map(|word| word.pieces)
}

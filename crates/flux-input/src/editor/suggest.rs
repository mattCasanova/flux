//! What the box offers as a command is typed: the rest of the newest
//! past command that starts with the line, shown after the cursor
//! (as fish and zsh-autosuggestions do), and taking it into the line.
//!
//! The suggestion is never part of the line. It is asked for when it
//! is drawn or taken, so it follows every edit and the history as it
//! is, and nothing is kept that could go stale.

use super::{EditKind, InputEditor};

impl InputEditor {
    /// The rest of the newest command in the history that starts with
    /// the whole line and goes on from a whole character after it, to
    /// show after the cursor.
    ///
    /// `None` with nothing typed, with the cursor anywhere but at the
    /// end of the line, and while the history is walked or searched:
    /// the line is then a command from it, not one being typed.
    #[must_use]
    pub fn suggestion(&self) -> Option<String> {
        if self.cursor != self.buffer.len()
            || self.history_cursor.is_some()
            || self.search.is_some()
        {
            return None;
        }
        self.history.suggestion_for(&self.buffer)
    }

    /// Take the whole of [`Self::suggestion`] into the line: one undo
    /// step, however short. False, and nothing changed, when none is
    /// offered.
    pub fn take_suggestion(&mut self) -> bool {
        let Some(rest) = self.suggestion() else {
            return false;
        };
        self.insert_as(EditKind::Other, &rest);
        true
    }

    /// Take the next word of [`Self::suggestion`] into the line: the
    /// blanks before it and the word, up to the blank after it. A word
    /// never runs on past a newline; a newline that comes first is
    /// taken by itself. One undo step. False, and nothing changed,
    /// when none is offered.
    pub fn take_suggested_word(&mut self) -> bool {
        let Some(rest) = self.suggestion() else {
            return false;
        };
        self.insert_as(EditKind::Other, &next_word(&rest));
        true
    }
}

/// The next word of `rest`, with the blanks before it: up to the
/// blank after the word, or to a newline. A newline at the start is
/// the word.
fn next_word(rest: &str) -> String {
    let mut word = String::new();
    let mut in_word = false;
    for character in rest.chars() {
        let ends = if character == '\n' {
            !word.is_empty()
        } else {
            in_word && character.is_whitespace()
        };
        if ends {
            break;
        }
        word.push(character);
        if character == '\n' {
            break;
        }
        in_word |= !character.is_whitespace();
    }
    word
}

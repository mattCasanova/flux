use std::fmt::{self, Debug, Formatter};
use std::path::Path;

use crate::constants::{
    AFTER_A_PATH, BEFORE_A_SIGN, LINE_ENDS_AS_ENTER, NOT_IN_A_MARKED_PASTE, PASTE_END, PASTE_START,
    PLAIN_SIGNS,
};

// The bytes a paste sends the program in a terminal. Where the
// program asked for pastes marked (`bracketed`, mode 2004) the text
// goes between the two marks, so vim and a shell's line editor tell
// it from typing, and its line ends go as they were copied.
//
// Marked text first has every escape taken out of it, in one pass,
// and with it the one character that means `ESC [` and every
// Ctrl+C. With no escape left there is no end mark in the text,
// whole or in halves that taking another out would join, and
// nothing for the closing mark to join with: left in, an end mark
// would end the paste early, and the rest of the text would reach
// the program as keys typed, where a line ending in a return would
// be run. What is pasted is not always the person's own words: a
// web page can put text on the clipboard. Ctrl+C goes as some
// shells end a marked paste when one comes. This is Alacritty's
// rule (`alacritty/src/event.rs`, `paste`), with the one-character
// `ESC [` added. The old Flux took out the end mark alone, again
// and again until none was left, which read the whole text once
// for each layer of marks a page had nested in it.
//
// Where the program asked for no marks, each line's end, a line
// feed alone or after a return, is sent as one return: the key
// that ends a line. A program that reads keys raw takes a line
// feed as Ctrl+J and not as Enter, and for one that reads lines
// the PTY turns the return into the line feed it waits for.
// Alacritty's rule too. The old Flux sent the line feed as it was.
//
// No text sends nothing, and nor does marked text with nothing
// left in it: not a pair of marks with nothing between.
#[must_use]
pub fn paste_bytes(text: &str, bracketed: bool) -> Vec<u8> {
    if !bracketed {
        // A return and a line feed first, so the pair is one key.
        let mut sent = text.to_owned();
        for (line_end, enter) in LINE_ENDS_AS_ENTER {
            sent = sent.replace(line_end, enter);
        }
        return sent.into_bytes();
    }
    let kept: String = text
        .chars()
        .filter(|character| !NOT_IN_A_MARKED_PASTE.contains(character))
        .collect();
    if kept.is_empty() {
        return Vec::new();
    }
    [PASTE_START, &kept, PASTE_END].concat().into_bytes()
}

// Files' paths as they are typed to a program: the text, and how
// many of the paths could not be typed and are left out of it.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct TypedPaths {
    pub text: String,
    pub left_out: usize,
}

// A path is what a person copied, so it is printed no more than
// what they typed is: only how many were left out.
impl Debug for TypedPaths {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.debug_struct("TypedPaths")
            .field("left_out", &self.left_out)
            .finish_non_exhaustive()
    }
}

// Each path as one word a shell reads back as that path and nothing
// else, a space after it, one after another: the old Flux's way for
// a program or a plain shell, whose own line cannot be seen, so the
// path is spelled for a shell with no quote open, as other
// terminals send it.
//
// A path that is not text, or holds a line break, a tab, an escape
// or another control character, is left out: each is a key to a
// shell or a program, and would act where it was meant to be read.
// So is a path of no characters, which names no file.
#[must_use]
pub fn paths_as_typed<P: AsRef<Path>>(paths: &[P]) -> TypedPaths {
    let mut typed = TypedPaths::default();
    for path in paths {
        match typeable(path.as_ref()) {
            Some(name) => {
                for character in name.chars() {
                    // What a shell does with the rest (blanks,
                    // quotes, `$`, `;`, `*`, `~`, `!`, `#`) differs,
                    // and a backslash before any of them means the
                    // character itself in all of them. Letters and
                    // digits never have one: `\n` and the like are
                    // escapes in fish.
                    if !is_plain(character) {
                        typed.text.push(BEFORE_A_SIGN);
                    }
                    typed.text.push(character);
                }
                typed.text.push(AFTER_A_PATH);
            }
            None => typed.left_out += 1,
        }
    }
    typed
}

fn typeable(path: &Path) -> Option<&str> {
    path.to_str()
        .filter(|name| !name.is_empty() && !name.chars().any(char::is_control))
}

fn is_plain(character: char) -> bool {
    character.is_ascii_alphanumeric()
        || PLAIN_SIGNS.contains(&character)
        || (!character.is_ascii() && character.is_alphabetic())
}

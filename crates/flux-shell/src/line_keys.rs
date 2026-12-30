use std::path::Path;

use crate::constants::{
    ENDS_A_PART, ENDS_WHAT_IS_SENT, ESCAPED_IN_A_LINE, FISH_HAND_BACK, FISH_SUBMIT, HAND_BACK,
    SUBMIT,
};
use crate::kind::Kind;

// The two keys a shell's script binds for Flux alone to send: one sets the
// shell's line and runs it, one has the shell hand its own line back. No one
// pair can be bound in every shell, so each script has its own, and whoever
// sends asks for these by the program it started and knows no shell by name.
//
// What goes with a key is the same for every shell, and so is what ends it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LineKeys {
    submit: &'static [u8],
    hand_back: &'static [u8],
}

impl LineKeys {
    // What a program Flux has no script for is given, and what stands in for
    // a shell has: such a one sends no mark, is never known to be at a
    // prompt, and so is sent neither key.
    pub const PLAIN: Self = Self {
        submit: SUBMIT,
        hand_back: HAND_BACK,
    };

    #[must_use]
    pub fn of(program: &Path) -> Self {
        Self::of_kind(Kind::of(program))
    }

    pub(crate) const fn of_kind(kind: Kind) -> Self {
        match kind {
            Kind::Plain => Self::PLAIN,
            // bash binds any run of bytes as a key, so zsh's two do for it.
            Kind::Zsh | Kind::Bash => Self {
                submit: SUBMIT,
                hand_back: HAND_BACK,
            },
            Kind::Fish => Self {
                submit: FISH_SUBMIT,
                hand_back: FISH_HAND_BACK,
            },
        }
    }

    // What a shell that sends marks is sent at an open prompt for its line to
    // be exactly this one, whatever lay there, and to run. No byte of the
    // line is a key to it: all that is not printable goes as `%` and two hex
    // digits.
    //
    // Submits and asks are numbered in one run, and the shell replies to each
    // by its number, and with that of the submit it took last. `awaited` is
    // the first ask whose text has not come yet: what the shell handed back
    // to it and to those after it goes in front, as it was typed before.
    #[must_use]
    pub fn submit(self, number: u32, line: &[u8], awaited: Option<u32>) -> Vec<u8> {
        let mut escaped = Vec::with_capacity(line.len());
        for &byte in line {
            if matches!(byte, b' '..=b'~') && !ESCAPED_IN_A_LINE.contains(&byte) {
                escaped.push(byte);
            } else {
                escaped.extend_from_slice(format!("%{byte:02X}").as_bytes());
            }
        }
        sent(
            self.submit,
            &[
                number.to_string().as_bytes(),
                named(awaited).as_bytes(),
                &escaped,
            ],
        )
    }

    // What it is sent to empty its line and say what lay there, after all it
    // handed back from the ask `awaited` on. The shell keeps that until an
    // ask or a submit names a later one, or none, or a submit has run it.
    #[must_use]
    pub fn hand_back(self, number: u32, awaited: Option<u32>) -> Vec<u8> {
        sent(
            self.hand_back,
            &[number.to_string().as_bytes(), named(awaited).as_bytes()],
        )
    }
}

fn named(ask: Option<u32>) -> String {
    ask.map_or_default(|number| number.to_string())
}

// How many bytes the parts are comes after them, so the shell knows one that
// was cut short on the way.
fn sent(key: &[u8], parts: &[&[u8]]) -> Vec<u8> {
    let mut parted = Vec::new();
    for part in parts {
        parted.extend_from_slice(part);
        parted.push(ENDS_A_PART);
    }
    let count = parted.len().to_string();
    [key, &parted, count.as_bytes(), ENDS_WHAT_IS_SENT].concat()
}

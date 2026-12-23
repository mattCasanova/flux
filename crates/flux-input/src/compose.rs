use std::fmt::{self, Debug, Formatter};
use std::ops::Range;

use crate::hidden::{Hidden, HiddenPlace};

// Text an input method is still putting together: a dead key's
// accent waiting for its letter, or the sounds a Chinese word is
// picked from. It is shown where it will go and is not yet typed.
// With no text, nothing is being composed any more.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Composing {
    pub text: String,
    // What the input method marks in it, in bytes from its start:
    // its caret where the range is empty, else the part it is at
    // work on. None where it shows no caret.
    pub marked: Option<Range<usize>>,
}

impl Composing {
    #[must_use]
    pub const fn ended() -> Self {
        Self {
            text: String::new(),
            marked: None,
        }
    }
}

// As a key's: what was typed is never printed, so no line of the log
// can hold it. Each field is named here, so a new one does not
// compile until it is said whether it may be printed.
impl Debug for Composing {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let Self { text, marked } = self;
        f.debug_struct("Composing")
            .field("text", &Hidden(text))
            .field("marked", &marked.as_ref().map(|_| HiddenPlace))
            .finish()
    }
}

// Text an input method has made: typed, as a key's text is.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Composed {
    pub text: String,
}

impl Debug for Composed {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let Self { text } = self;
        f.debug_struct("Composed")
            .field("text", &Hidden(text))
            .finish()
    }
}

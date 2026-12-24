use std::fmt::{self, Debug, Formatter};
use std::path::PathBuf;

// What the system's clipboard holds, as the one thing a paste is
// made of, the old Flux's cases in its order. Files come before
// text: the text of a file copied in the Finder is only its name.
// A picture is said only where there is neither: Flux pastes no
// picture, and whoever asks is to say so.
#[derive(Clone, PartialEq, Eq)]
pub enum Held {
    // Their paths, in the clipboard's order, one at least.
    Files(Vec<PathBuf>),
    // Never empty.
    Text(String),
    // A picture, and neither files nor text.
    Picture,
    Nothing,
}

// What is on the clipboard is the person's, as what they type is:
// it is printed by its kind and no more, not its length, so no line
// of a log can hold it.
impl Debug for Held {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Files(_) => "Files(hidden)",
            Self::Text(_) => "Text(hidden)",
            Self::Picture => "Picture",
            Self::Nothing => "Nothing",
        })
    }
}

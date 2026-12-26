use std::fmt;

// What a program asked of the system's clipboard (OSC 52): how one copies
// from the far side of `ssh`, or from inside `tmux`. It is what was asked
// and no more: whether a program may write is for whoever holds the shell
// to say, and none may read.
#[derive(Clone, PartialEq, Eq)]
pub enum ClipboardAsk {
    // Put this text on the clipboard.
    Write(String),
    // A write that a later one took the place of before either was taken:
    // it would have been replaced at once, and its text is not kept.
    Replaced,
    // Say what the clipboard holds.
    Read,
    // More text than one ask may carry. It was not taken out of its base64.
    TooLong,
    // Not an ask that could be carried out.
    Unreadable(NotRead),
}

// Why an ask could not be carried out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotRead {
    // It has this many parts, and not the three of `52;c;text`.
    Parts(usize),
    // It names only places Flux has not: the one clipboard is `c`, `p`, `s`
    // or no letter.
    NoClipboard,
    NotBase64,
    NotText,
}

impl fmt::Display for NotRead {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Parts(parts) => write!(f, "it has {parts} parts, not the three of `52;c;text`"),
            Self::NoClipboard => f.write_str("it names no clipboard Flux has (c, p or s)"),
            Self::NotBase64 => f.write_str("its text is not base64"),
            Self::NotText => f.write_str("its text is not UTF-8"),
        }
    }
}

// Without the text, or how much of it there is: what a program copies may
// be private, and is kept out of the log.
impl fmt::Debug for ClipboardAsk {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Write(_) => f.write_str("Write"),
            Self::Replaced => f.write_str("Replaced"),
            Self::Read => f.write_str("Read"),
            Self::TooLong => f.write_str("TooLong"),
            Self::Unreadable(why) => write!(f, "Unreadable({why:?})"),
        }
    }
}

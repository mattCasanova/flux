use std::fmt;

use flux_clipboard::{Clipboard, ClipboardError, Held};

// What the engine asks of the system's clipboard, and no more: a
// trait, as a shell's is, so a paste is tested with a stand-in that
// holds what the test says and the system's own is never read.
//
// It is held as who makes a shell is, by the state, and is no part
// of what is handed with each call: it is something to ask
// and to write to, not something to read a value from.
pub trait EngineClipboard: fmt::Debug {
    // What it holds now, as the one thing a paste is made of.
    fn read(&mut self) -> Result<Held, ClipboardError>;
    // Text a person copied, in place of what it holds.
    fn write(&mut self, text: String) -> Result<(), ClipboardError>;
}

impl EngineClipboard for Clipboard {
    fn read(&mut self) -> Result<Held, ClipboardError> {
        Self::read(self)
    }

    fn write(&mut self, text: String) -> Result<(), ClipboardError> {
        Self::write(self, text)
    }
}

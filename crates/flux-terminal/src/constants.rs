// The OSCs that name a color, by their first part: one of the 256
// by its number, and the three a terminal has besides, which xterm
// numbers one after another.
pub(crate) const NUMBERED: &str = "4";
pub(crate) const FOREGROUND: &str = "10";
pub(crate) const BACKGROUND: &str = "11";
pub(crate) const CURSOR: &str = "12";

// In the place of a color, what asks which color it is.
pub(crate) const QUESTION: &[u8] = b"?";

// What begins an answer, and the two ways one ends: as a question
// ended by a bell, and as one ended by ST.
pub(crate) const OSC: &str = "\x1b]";
pub(crate) const BELL: &str = "\x07";
pub(crate) const ST: &str = "\x1b\\";

// How many lines a terminal keeps of what has left its screen's top
// where nobody says: what the settings have where their file says
// nothing, which a test of the engine holds this to.
pub(crate) const SCROLLBACK_LINES: usize = 10_000;

//! How a notice reads. The renderer draws the pill. The app decides
//! which tone a message has.

/// How a notice reads: something to act on, or something to know.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoticeTone {
    /// Asks for care: a close that needs a second press, a failure.
    Warning,
    /// States a fact: the pane is zoomed, a file is opening.
    Info,
}

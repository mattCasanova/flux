//! What the engine asks the window to do.
//!
//! The engine decides. The window is the only place that tells the
//! operating system. Tests have no window, so they read the asks back.

use flux_types::PointerShape;

/// One thing the engine asks the window to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Effect {
    /// Set the window's title to this text.
    Title(String),
    /// Draw the pointer in this shape.
    Cursor(PointerShape),
    /// Bring the window to the front, out of the Dock if it is there.
    Raise,
    /// The least width the window may be, in pixels.
    LeastWidth(u32),
}

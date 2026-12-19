//! What the engine asks the window to do.
//!
//! The engine decides the title and the pointer. The window is the
//! only place that tells the operating system. Tests have no window,
//! so they read the asks back.

use flux_types::PointerShape;

/// One thing the engine asks the window to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Effect {
    /// Set the window's title to this text.
    Title(String),
    /// Draw the pointer in this shape.
    Cursor(PointerShape),
}

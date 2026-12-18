//! What the window shows. The engine builds it. The renderer draws it.
//!
//! One region so far: the footer strip. The panes and the other chrome
//! still arrive by their own calls.

use crate::{FooterLook, FooterView, Rect};

/// What the window shows.
///
/// The renderer draws the regions here. Today that is the footer.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Scene {
    /// The strip along the foot, when the window shows one.
    pub footer: Option<FooterStrip>,
}

/// The footer strip: its words, where it sits, and its colors.
#[derive(Debug, Clone, PartialEq)]
pub struct FooterStrip {
    /// What the chips say.
    pub view: FooterView,
    /// Where the strip sits, in window pixels.
    pub at: Rect,
    /// The chips' colors.
    pub look: FooterLook,
}

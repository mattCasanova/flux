//! What the window shows. The engine builds it. The renderer draws it.
//!
//! Two regions so far: the footer strip and the sidebar. The panes
//! and the other chrome still arrive by their own calls.

use crate::sidebar::{SidebarList, SidebarLook};
use crate::{FooterLook, FooterView, Rect};

/// What the window shows.
///
/// The renderer draws the regions here. Today that is the footer
/// and the sidebar.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Scene {
    /// The strip along the foot, when the window shows one.
    pub footer: Option<FooterStrip>,
    /// The tab panel on the left, when the window shows one.
    pub sidebar: Option<SidebarStrip>,
}

/// The sidebar: its rows, which are marked, and how the panel looks.
#[derive(Debug, Clone, PartialEq)]
pub struct SidebarStrip {
    /// The rows, top to bottom.
    pub list: SidebarList,
    /// The row in front. An index past the list marks no row.
    pub focused: usize,
    /// The row under the pointer, if one is.
    pub hovered: Option<usize>,
    /// The panel's width, where it starts, and how far its words show.
    pub look: SidebarLook,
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

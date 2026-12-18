//! What the window shows. The engine builds it. The renderer draws it.
//!
//! Three regions so far: the footer strip, the sidebar and the
//! settings page. The panes and the other chrome still arrive by
//! their own calls.

use crate::page::{PageHit, PageView};
use crate::sidebar::{SidebarList, SidebarLook};
use crate::{FooterLook, FooterView, Rect};

/// What the window shows.
///
/// The renderer draws the regions here. Today that is the footer,
/// the sidebar and the settings page.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Scene {
    /// The strip along the foot, when the window shows one.
    pub footer: Option<FooterStrip>,
    /// The tab panel on the left, when the window shows one.
    pub sidebar: Option<SidebarStrip>,
    /// The settings page, when the window shows one.
    pub page: Option<PageStrip>,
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

/// The settings page: what it shows, where it sits, and what is marked.
#[derive(Debug, Clone, PartialEq)]
pub struct PageStrip {
    /// The sections, the rows, and which row the keyboard is on.
    pub view: PageView,
    /// Where the page sits, in window pixels.
    pub area: Rect,
    /// What the pointer is over, so the page can mark it. Nothing
    /// when the pointer is over the page itself, or off the page.
    pub hover: Option<PageHit>,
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

//! One pane's grid: where it is drawn, and the colors of its headings.

use crate::{Color, FooterLook};

/// The colors of the headings, resolved by the app from the theme.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HeadingLook {
    /// The folder, the branch and the changes: as the bottom row's.
    pub chips: FooterLook,
    /// How long the command took.
    pub time: Color,
    /// The code a failed command ended with, and the line over its
    /// block.
    pub failed: Color,
    /// The line over a block that did not fail.
    pub line: Color,
    /// The hovered block's dots, its menu's handle.
    pub dots: Color,
}

/// Where and how one pane's grid is painted.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PaneView {
    /// Top-left pixel of the pane's cell (0,0).
    pub origin: [f32; 2],
    /// The shell's main screen shows, not a full-screen program's
    /// (whose background the window's padding can take).
    pub main_screen: bool,
    /// Draw the shell's cursor block.
    pub show_cursor: bool,
    /// This pane decides the window padding color (alt-screen sync).
    /// Exactly one pane per frame should.
    pub drives_clear_color: bool,
    /// The colors of its blocks' headings.
    pub headings: HeadingLook,
    /// The right edge of the pane's share of the window, padding and
    /// all: the window's edge, or the divider on its right. Its scroll
    /// bar runs down it.
    pub edge: f32,
}

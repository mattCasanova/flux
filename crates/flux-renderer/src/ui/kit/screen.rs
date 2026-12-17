//! What of the screen a drawing is made from, beside what it is asked
//! to show: when one of these changes, so may every pixel of it. A
//! screen that keeps what it drew keeps this with it, to tell whether
//! it is asked for the same again.

use crate::atlas::GlyphStyle;
use crate::renderer::Renderer;
use flux_types::{Color, UiColors};

/// The theme's chrome colors, the scale, the ground, the terminal's
/// font and the UI font, as a drawing was made on them.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Screen {
    pub(crate) ui: UiColors,
    pub(crate) scale: f32,
    /// What it is drawn on: the window's background.
    pub(crate) ground: Color,
    /// The style the terminal's font is set in, and its cell.
    pub(crate) style: GlyphStyle,
    pub(crate) cell: (f32, f32),
    pub(crate) ui_family: Option<String>,
}

impl Renderer {
    /// The screen as it is now.
    pub(crate) fn screen(&self) -> Screen {
        Screen {
            ui: self.ui.clone(),
            scale: self.ui_scale,
            ground: self.clear_color,
            style: self.default_style,
            cell: (self.atlas.cell_width, self.atlas.cell_height),
            ui_family: self.atlas.ui_family.clone(),
        }
    }
}

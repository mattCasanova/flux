//! What of the screen a drawing is made from, beside what it is asked
//! to show: when one of these changes, so may every pixel of it. A
//! screen that keeps what it drew keeps this with it, to tell whether
//! it is asked for the same again, and counts the times it was not.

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

/// How many times a screen that keeps what it drew has sent the
/// lists to the GPU again. For tests: one set as it was sends nothing.
#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct Sends(u64);

impl Sends {
    /// Note one more.
    pub(crate) const fn count(&mut self) {
        self.0 = self.0.wrapping_add(1);
    }

    pub(crate) const fn total(self) -> u64 {
        self.0
    }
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

#[cfg(test)]
impl Screen {
    /// A plain screen, for tests: the default theme at 1x on black,
    /// cells 10 by 20 pixels, the system's UI font.
    pub(crate) fn plain() -> Self {
        Self {
            ui: flux_types::ResolvedTheme::default().ui,
            scale: 1.0,
            ground: Color::new(0.0, 0.0, 0.0, 1.0),
            style: GlyphStyle::Regular,
            cell: (10.0, 20.0),
            ui_family: None,
        }
    }
}

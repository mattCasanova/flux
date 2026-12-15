//! UI text on the renderer: shape a string in the UI font and turn
//! it into instances. See `atlas::ui_text`.

use crate::atlas::{Icon, UiLine, UiWeight};
use crate::core::CellInstance;
use crate::renderer::Renderer;
use flux_types::Color;

impl Renderer {
    /// Shape `text` at `size` pixels, cut with `…` to `max_width`.
    pub(crate) fn fit_ui(
        &mut self,
        text: &str,
        size: f32,
        weight: UiWeight,
        max_width: f32,
    ) -> UiLine {
        self.atlas
            .fit_ui(&self.gpu.queue, text, size, weight, max_width)
    }

    /// Shape `text` at `size` pixels, dropping letters from its
    /// start until what is left fits `max_width`.
    pub(crate) fn fit_ui_tail(
        &mut self,
        text: &str,
        size: f32,
        weight: UiWeight,
        max_width: f32,
    ) -> UiLine {
        self.atlas
            .fit_ui_tail(&self.gpu.queue, text, size, weight, max_width)
    }

    /// Draw `icon` in the square `size` pixels on a side whose
    /// top-left corner is (`x`, `y`).
    pub(crate) fn push_icon(
        &mut self,
        icon: Icon,
        x: f32,
        y: f32,
        size: f32,
        color: Color,
        instances: &mut Vec<CellInstance>,
    ) {
        let line = self.atlas.shape_icon(&self.gpu.queue, icon, size.round());
        self.push_ui_line(&line, x, y, color, instances);
    }

    /// The icons the icon font has no glyph for: none, unless the
    /// font and the icon list have come apart.
    #[doc(hidden)]
    pub fn missing_icons(&mut self) -> Vec<Icon> {
        Icon::ALL
            .into_iter()
            .filter(|icon| {
                self.atlas
                    .shape_icon(&self.gpu.queue, *icon, 32.0)
                    .glyphs
                    .is_empty()
            })
            .collect()
    }

    /// Draw a shaped line with its left edge at `x` and the top of
    /// its line box at `y`, over whatever is already there.
    pub(crate) fn push_ui_line(
        &self,
        line: &UiLine,
        x: f32,
        y: f32,
        color: Color,
        instances: &mut Vec<CellInstance>,
    ) {
        // Whole pixels, or every glyph is smeared across two.
        let (x, y) = (x.round(), y.round());
        for glyph in &line.glyphs {
            instances.push(CellInstance {
                position: [x + glyph.x, y + glyph.y],
                size: [glyph.region.pixel_width, glyph.region.pixel_height],
                glyph_uv: glyph.region.uv,
                fg_color: [color.r, color.g, color.b, color.a],
                // The same color with no alpha: the glyph's edge fades
                // out instead of toward some other color.
                bg_color: [color.r, color.g, color.b, 0.0],
                shape: [0.0; 4],
            });
        }
    }
}

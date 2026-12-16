//! Per-glyph rendering helper shared by everything that draws text.
//!
//! Lives in its own module so the pane grid, the input bars and the
//! chrome can all call into it without knowing about each other.
//! Mutates `self.atlas` (lazy-loads Unicode glyphs on first use) and
//! appends to the caller's `&mut Vec<CellInstance>`.

use crate::atlas::GlyphStyle;
use crate::core::CellInstance;
use crate::renderer::Renderer;
use flux_types::Color;

impl Renderer {
    /// Render a single glyph character at a grid position.
    ///
    /// `cell_x`, `cell_y` = top-left corner of the cell in screen pixels.
    /// `baseline_offset` = distance from cell top to the glyph baseline.
    /// The glyph's `placement_top` is the distance from baseline to top of the bitmap,
    /// `placement_left` is the horizontal offset from the cell's origin.
    //
    // The one function allowed more than five arguments (clippy.toml):
    // the grid and input-bar loops call it for every cell, and a
    // struct of these would be built and taken apart at each call.
    #[expect(
        clippy::too_many_arguments,
        reason = "called once per cell: a struct of these would be built and taken apart at every call"
    )]
    pub(crate) fn render_glyph(
        &mut self,
        character: char,
        style: GlyphStyle,
        cell_x: f32,
        cell_y: f32,
        baseline_offset: f32,
        fg: Color,
        bg: Color,
        instances: &mut Vec<CellInstance>,
    ) {
        let region = self.atlas.lookup_char(&self.gpu.queue, character, style);
        if region.is_null() {
            return;
        }

        instances.push(CellInstance {
            position: [
                cell_x + region.placement_left,
                cell_y + baseline_offset - region.placement_top,
            ],
            size: [region.pixel_width, region.pixel_height],
            glyph_uv: region.uv,
            fg_color: [fg.r, fg.g, fg.b, fg.a],
            bg_color: [bg.r, bg.g, bg.b, bg.a],
            shape: region.shape(),
        });
    }

    /// The glyphs of a cell that holds several code points (`text`:
    /// a letter and its accent, a sign and its emoji selector), the
    /// cell's top-left corner at `at`. Each glyph lies on what is
    /// already drawn there and paints nothing round itself, so one
    /// does not cut another.
    pub(crate) fn joined_glyphs(
        &mut self,
        text: &str,
        style: GlyphStyle,
        at: [f32; 2],
        fg: Color,
    ) -> Vec<CellInstance> {
        let line = self.atlas.shape_joined(&self.gpu.queue, text, style);
        let [x, y] = at;
        let inked = |glyph: &crate::atlas::PlacedGlyph| {
            crate::ui::kit::inked([x + glyph.x, y + glyph.y], &glyph.region, fg)
        };
        line.glyphs.iter().map(inked).collect()
    }
}

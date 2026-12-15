//! What the renderer itself still asks of UI text.

use crate::atlas::Icon;
use crate::renderer::Renderer;

impl Renderer {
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
}

//! A cell of the grid that holds more than one code point: a letter
//! and its combining accent, a sign and the selector that asks for
//! its emoji. The whole text is shaped at once, so the font can
//! answer with one glyph (the emoji) or place one on another (the
//! accent on the letter).

use cosmic_text::{Attrs, Family, Metrics, Style, Weight};

use super::GlyphAtlas;
use super::style::GlyphStyle;
use super::ui_text::{Face, UiLine};

/// The code point that asks for the sign before it as an emoji
/// (variation selector 16).
const EMOJI_SELECTOR: char = '\u{fe0f}';

impl GlyphAtlas {
    /// The family of an installed emoji font, if there is one: the
    /// first by name among the faces that call themselves "Emoji".
    fn emoji_family(&self) -> Option<String> {
        self.font_system
            .db()
            .faces()
            .filter(|face| face.post_script_name.contains("Emoji"))
            .filter_map(|face| face.families.first().map(|(name, _)| name.clone()))
            .min()
    }

    /// The glyphs of `text`, the code points of one cell, in the
    /// terminal's font and `style`: each placed from the cell's
    /// top-left corner. Shaped once and kept until the font changes.
    pub(crate) fn shape_joined(
        &mut self,
        queue: &wgpu::Queue,
        text: &str,
        style: GlyphStyle,
    ) -> UiLine {
        if let Some(line) = style.slot(&self.joined_lines).get(text) {
            return line.clone();
        }
        // A sign followed by the emoji selector is asked for as an
        // emoji: the shaper would take it from the terminal's font
        // if that has the plain sign, so the emoji font is named.
        let emoji = text.contains(EMOJI_SELECTOR).then(|| self.emoji_family());
        // Cloned: the name must outlive the borrow of the atlas below.
        let family = emoji.flatten().unwrap_or_else(|| self.font_family.clone());
        let mut attrs = Attrs::new().family(Family::Name(&family));
        if style.is_bold() {
            attrs = attrs.weight(Weight::BOLD);
        }
        if style.is_italic() {
            attrs = attrs.style(Style::Italic);
        }
        let face = Face { attrs, only: None };
        // A line as high as a cell: the baseline is then where the
        // cell's is.
        let metrics = Metrics::new(self.font_size, self.cell_height);
        let line = self.shape_line(queue, text, metrics, &face);
        style
            .slot_mut(&mut self.joined_lines)
            .insert(text.to_string(), line.clone());
        line
    }
}

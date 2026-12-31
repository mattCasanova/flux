use std::collections::HashMap;
use std::sync::Arc;

use cosmic_text::{
    Attrs, Buffer, CacheKey, Family, FontSystem, Metrics, Shaping, Style, SwashCache, SwashContent,
};

use flux_drawlist::CellText;
use flux_font::{Face, Families, Font, LINE_SPACING, Slant, TerminalFace, Weight};
use flux_math::Scale;
use flux_math::num::f32_from_u32;

use crate::atlas::{Atlas, Uv};
use crate::cell_glyphs::{CellGlyphs, Look};
use crate::constants::{CELLS_KEPT, MEASURED_LETTER, PROBE_SIZE};
use crate::{cell, families, interface, mono, pixels};

// A glyph of a shaped line, in pixels from the line's top left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Glyph {
    pub(crate) x: i32,
    pub(crate) y: i32,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) uv: Uv,
    pub(crate) own_colors: bool,
}

// What to shape: one line's words, the font they are in and the
// scale of the screen they are for.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Line<'a> {
    pub(crate) content: &'a str,
    pub(crate) font: Font,
    pub(crate) scale: Scale,
}

// Where a rasterized glyph sits in the atlas, and how it sits on the
// pen: `left` from the pen, `top` above the baseline.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Region {
    uv: Uv,
    left: i32,
    top: i32,
    width: u32,
    height: u32,
    own_colors: bool,
}

pub(crate) struct Glyphs {
    fonts: FontSystem,
    rasterizer: SwashCache,
    family: Option<String>,
    // The name the settings gave, or none: the system's own.
    family_asked: String,
    mono_family: String,
    // The name the settings gave: another may stand in for it.
    mono_asked: String,
    mono_line_spacing: f32,
    // How heavy the plain words of Flux's own screens are, as the settings
    // say. A cell is as heavy as its own look says.
    words_weight: Weight,
    // Whether each family has a semibold of its own, once it has been
    // asked.
    ui_semibold: Option<bool>,
    mono_semibold: Option<bool>,
    // The last few asked for, each with the text's size in pixels as
    // its bits: a frame asks of more than one size, as it does of a
    // cell's (`cell.rs`).
    mono_baseline: [Option<(u32, f32)>; CELLS_KEPT],
    // None: nothing to draw (a space), or no room in the atlas.
    regions: HashMap<CacheKey, Option<Region>>,
    // Both hold places in the atlas, so the two are one owner's, and
    // are emptied together (`clear`).
    cells: CellGlyphs,
    no_font_said: bool,
}

impl std::fmt::Debug for Glyphs {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Glyphs")
            .field("family", &self.family)
            .field("mono_family", &self.mono_family)
            .field("regions", &self.regions.len())
            .finish_non_exhaustive()
    }
}

impl Glyphs {
    // The terminal's family is the one the settings name; another
    // stands in where it is not installed (`mono.rs`).
    pub(crate) fn new(terminal: TerminalFace<'_>) -> Self {
        let fonts = FontSystem::new();
        let family = interface::family(fonts.db(), "");
        let mono_family = mono::family(fonts.db(), terminal.family);
        Self {
            fonts,
            rasterizer: SwashCache::new(),
            family,
            family_asked: String::new(),
            mono_family,
            mono_asked: terminal.family.to_owned(),
            mono_line_spacing: terminal.line_spacing,
            words_weight: Weight::Regular,
            ui_semibold: None,
            mono_semibold: None,
            mono_baseline: [None; CELLS_KEPT],
            regions: HashMap::new(),
            cells: CellGlyphs::default(),
            no_font_said: false,
        }
    }

    // A line of Flux's own words, in either face: as heavy as the settings
    // say those are.
    pub(crate) fn line(
        &mut self,
        atlas: &mut Atlas,
        queue: &wgpu::Queue,
        line: Line<'_>,
    ) -> Vec<Glyph> {
        let font = self.words_font(line.font);
        self.drawn(atlas, queue, Line { font, ..line })
    }

    fn drawn(&mut self, atlas: &mut Atlas, queue: &wgpu::Queue, line: Line<'_>) -> Vec<Glyph> {
        let positions = self.shape(&one_line(line.content), line.font, line.scale);
        let mut glyphs = Vec::with_capacity(positions.len());
        for (key, pen_x, baseline) in positions {
            let region = if let Some(region) = self.regions.get(&key) {
                *region
            } else {
                let region = rasterize(&mut self.fonts, &mut self.rasterizer, atlas, queue, key);
                self.regions.insert(key, region);
                region
            };
            if let Some(region) = region {
                glyphs.push(Glyph {
                    x: pen_x + region.left,
                    y: baseline - region.top,
                    width: region.width,
                    height: region.height,
                    uv: region.uv,
                    own_colors: region.own_colors,
                });
            }
        }
        glyphs
    }

    // A cell's glyphs, placed from its cell's top left: its text
    // shaped alone, in a line as tall as the cell, the first time it
    // is met in a look, and kept.
    pub(crate) fn cell(
        &mut self,
        atlas: &mut Atlas,
        queue: &wgpu::Queue,
        text: &CellText,
        look: Look,
    ) -> Arc<[Glyph]> {
        if let Some(kept) = self.cells.get(look, text) {
            return kept;
        }
        let mut one = [0; 4];
        let content: &str = match text {
            CellText::Char(character) => character.encode_utf8(&mut one),
            CellText::Cluster(cluster) => cluster,
        };
        let line = Line {
            content,
            font: look.font,
            scale: look.scale,
        };
        let glyphs = self.drawn(atlas, queue, line);
        self.cells.keep(look, text, glyphs)
    }

    // The settings name another family or another height of a line, while
    // Flux runs. True where either is not what it was. A cell's glyphs are
    // kept by its text and its size, so those of the font before go; a
    // glyph's place in the atlas is kept by its own font, and stays.
    pub(crate) fn set_terminal(&mut self, terminal: TerminalFace<'_>) -> bool {
        let same_spacing = self.mono_line_spacing.to_bits() == terminal.line_spacing.to_bits();
        if self.mono_asked == terminal.family && same_spacing {
            return false;
        }
        self.mono_family = mono::family(self.fonts.db(), terminal.family);
        self.mono_semibold = None;
        terminal.family.clone_into(&mut self.mono_asked);
        self.mono_line_spacing = terminal.line_spacing;
        self.cells.clear();
        self.mono_baseline = [None; CELLS_KEPT];
        true
    }

    // The settings name another family for Flux's own screens, or none.
    // True where their text is drawn in another font from now on. A
    // glyph's place in the atlas is kept by its own font, and stays.
    pub(crate) fn set_interface(&mut self, asked: &str) -> bool {
        if self.family_asked == asked {
            return false;
        }
        asked.clone_into(&mut self.family_asked);
        let family = interface::family(self.fonts.db(), asked);
        let changed = family != self.family;
        self.family = family;
        self.ui_semibold = None;
        changed
    }

    // The settings say how heavy the plain words of Flux's own screens
    // are. True where they are drawn another way from now on.
    pub(crate) fn set_words_weight(&mut self, weight: Weight) -> bool {
        let changed = weight != self.words_weight;
        self.words_weight = weight;
        changed
    }

    const fn words_font(&self, font: Font) -> Font {
        Font {
            weight: font.weight.among(self.words_weight),
            ..font
        }
    }

    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "nothing empties the atlas yet: the step that does empties what is kept of it here with it"
        )
    )]
    pub(crate) fn clear(&mut self) {
        self.regions.clear();
        self.cells.clear();
        self.mono_baseline = [None; CELLS_KEPT];
    }

    // In pixels, as wide as `line` draws it.
    pub(crate) fn width(&mut self, content: &str, font: Font, scale: Scale) -> f32 {
        if content.is_empty() || !has_size(font, scale) {
            return 0.0;
        }
        let font = self.words_font(font);
        self.shaped(&one_line(content), font, scale)
            .layout_runs()
            .next()
            .map_or(0.0, |run| run.line_w)
    }

    pub(crate) fn families(&self) -> Families {
        families::installed(self.fonts.db())
    }

    pub(crate) fn mono_family(&self) -> &str {
        &self.mono_family
    }

    pub(crate) const fn mono_line_spacing(&self) -> f32 {
        self.mono_line_spacing
    }

    // In pixels and not rounded: how far the pen moves for one letter
    // of the terminal's family. None where no font shaped the letter.
    pub(crate) fn mono_advance(&mut self, size: f32, scale: Scale) -> Option<f32> {
        let shaped = self.measured_letter(size, scale)?;
        let letter = shaped.layout_runs().next()?.glyphs.first()?;
        Some(letter.w)
    }

    // How far below its cell's top the terminal's text stands: one
    // letter's baseline, for every character of any font, as the old
    // Flux had it. The shaper puts each font in the middle of the
    // line by that font's own height, so a cell shaped alone in
    // another font (Menlo has no Chinese) would stand a pixel or two
    // off the letters beside it. None where no font shaped the
    // letter, which the cell's measuring says.
    pub(crate) fn mono_baseline(&mut self, size: f32, scale: Scale) -> Option<f32> {
        let asked = scale.pixels(size).to_bits();
        let kept = self.mono_baseline;
        if let Some((_, baseline)) = kept.iter().flatten().find(|(was, _)| *was == asked) {
            return Some(*baseline);
        }
        let shaped = self.measured_letter(size, scale)?;
        let baseline = shaped.layout_runs().next()?.line_y;
        // The newest first, and the oldest let go.
        let newest = std::iter::once(Some((asked, baseline))).chain(kept);
        for (slot, held) in self.mono_baseline.iter_mut().zip(newest) {
            *slot = held;
        }
        Some(baseline)
    }

    fn measured_letter(&mut self, size: f32, scale: Scale) -> Option<Buffer> {
        let font = Font {
            face: Face::Mono,
            size,
            weight: Weight::Regular,
            slant: Slant::Upright,
        };
        has_size(font, scale).then(|| self.shaped(MEASURED_LETTER, font, scale))
    }

    fn shaped(&mut self, content: &str, font: Font, scale: Scale) -> Buffer {
        let weight = match font.weight {
            Weight::Regular => cosmic_text::Weight::NORMAL,
            Weight::Semibold if self.has_own_semibold(font.face) => cosmic_text::Weight::SEMIBOLD,
            Weight::Semibold | Weight::Bold => cosmic_text::Weight::BOLD,
        };
        self.shaped_at(content, font, weight, scale)
    }

    // The shaper draws a weight a family has no face of in some other
    // font, of other widths: Menlo has no semibold, and its semibold words
    // came out in the system's sans-serif. So one letter is shaped to see
    // whose font it comes in, once for a family, and bold stands in where
    // it is another's. Asked of the shaper, which knows a font with one
    // face that can be drawn at any weight.
    fn has_own_semibold(&mut self, face: Face) -> bool {
        let known = match face {
            Face::Ui => self.ui_semibold,
            Face::Mono => self.mono_semibold,
        };
        if let Some(known) = known {
            return known;
        }
        let probe = Font {
            face,
            size: PROBE_SIZE,
            weight: Weight::Semibold,
            slant: Slant::Upright,
        };
        let shaped = self.shaped_at(
            MEASURED_LETTER,
            probe,
            cosmic_text::Weight::SEMIBOLD,
            Scale(1.0),
        );
        let came_in = shaped
            .layout_runs()
            .next()
            .and_then(|run| run.glyphs.first().map(|glyph| glyph.font_id));
        let family = match face {
            Face::Ui => self.family.as_deref(),
            Face::Mono => Some(self.mono_family.as_str()),
        };
        // No family named: whatever the shaper takes is the family.
        let own = family.is_none_or(|family| {
            came_in
                .and_then(|id| self.fonts.db().face(id))
                .is_some_and(|font| {
                    font.families
                        .iter()
                        .any(|(name, _)| name.eq_ignore_ascii_case(family))
                })
        });
        match face {
            Face::Ui => self.ui_semibold = Some(own),
            Face::Mono => self.mono_semibold = Some(own),
        }
        own
    }

    fn shaped_at(
        &mut self,
        content: &str,
        font: Font,
        weight: cosmic_text::Weight,
        scale: Scale,
    ) -> Buffer {
        let pixel_size = scale.pixels(font.size);
        // The names are borrowed from these fields alone, so shaping
        // can still borrow the font system beside them.
        let family = match font.face {
            Face::Ui => self
                .family
                .as_deref()
                .map_or(Family::SansSerif, Family::Name),
            Face::Mono => Family::Name(&self.mono_family),
        };
        let attrs = Attrs::new()
            .family(family)
            .style(match font.slant {
                Slant::Upright => Style::Normal,
                Slant::Italic => Style::Italic,
            })
            .weight(weight);
        // A line in the terminal's face is exactly as tall as the
        // cell, so a glyph sits in its cell as the settings' line
        // height puts it, whatever that is.
        let line_height = match font.face {
            Face::Ui => (pixel_size * LINE_SPACING).round(),
            Face::Mono => f32_from_u32(cell::height(pixel_size, self.mono_line_spacing)),
        };
        let mut buffer = Buffer::new(&mut self.fonts, Metrics::new(pixel_size, line_height));
        buffer.set_size(None, None);
        buffer.set_text(content, &attrs, Shaping::Advanced, None);
        buffer.shape_until_scroll(&mut self.fonts, false);
        buffer
    }

    // Each glyph's key, with the pen's place and the baseline, in whole
    // pixels from the line's top left. The line box is whole pixels too,
    // as the old Flux had it.
    fn shape(&mut self, content: &str, font: Font, scale: Scale) -> Vec<(CacheKey, i32, i32)> {
        if content.is_empty() || !has_size(font, scale) {
            return Vec::new();
        }
        let baseline = match font.face {
            Face::Ui => None,
            Face::Mono => self.mono_baseline(font.size, scale),
        };
        let buffer = self.shaped(content, font, scale);
        let positions: Vec<(CacheKey, i32, i32)> =
            buffer.layout_runs().next().map_or_else(Vec::new, |run| {
                let baseline = baseline.unwrap_or(run.line_y);
                run.glyphs
                    .iter()
                    .map(|glyph| {
                        let placed = glyph.physical((0.0, baseline), 1.0);
                        (placed.cache_key, placed.x, placed.y)
                    })
                    .collect()
            });
        if positions.is_empty() {
            self.no_font_drew(content);
        }
        positions
    }

    // Said once, and nothing of the text: it may be what a person typed.
    fn no_font_drew(&mut self, content: &str) {
        if !content.trim().is_empty() && !std::mem::replace(&mut self.no_font_said, true) {
            log::error!("no font could draw a line of text: Flux's text will be blank");
        }
    }
}

fn has_size(font: Font, scale: Scale) -> bool {
    let pixel_size = scale.pixels(font.size);
    pixel_size.is_finite() && pixel_size > 0.0
}

// One line only: a line break or a tab in a name is drawn as a space.
fn one_line(content: &str) -> String {
    content.replace(char::is_control, " ")
}

fn rasterize(
    fonts: &mut FontSystem,
    rasterizer: &mut SwashCache,
    atlas: &mut Atlas,
    queue: &wgpu::Queue,
    key: CacheKey,
) -> Option<Region> {
    let image = rasterizer.get_image(fonts, key).as_ref()?;
    let (width, height) = (image.placement.width, image.placement.height);
    if width == 0 || height == 0 {
        return None;
    }
    let Some(pixels) = pixels::for_atlas(image) else {
        log::error!(
            "glyph {} came back as {:?}, {} bytes for {width}x{height} pixels: it will be blank",
            key.glyph_id,
            image.content,
            image.data.len(),
        );
        return None;
    };
    let uv = atlas.add(queue, width, height, &pixels)?;
    Some(Region {
        uv,
        left: image.placement.left,
        top: image.placement.top,
        width,
        height,
        own_colors: image.content == SwashContent::Color,
    })
}

#[cfg(test)]
mod tests {
    use flux_font::{Face, Font, Slant, TerminalFace, Weight};
    use flux_math::Scale;

    use flux_drawlist::CellText;
    use flux_testlog::{logged, logged_by};
    use log::Level;

    use super::{Glyphs, one_line};
    use crate::cell_glyphs::Look;

    const ONE: Scale = Scale(1.0);
    const MENLO: TerminalFace<'static> = TerminalFace {
        family: "Menlo",
        line_spacing: 1.2,
    };

    const fn ui(size: f32) -> Font {
        Font::ui(size, Weight::Regular)
    }

    const fn mono(size: f32, weight: Weight, slant: Slant) -> Font {
        Font {
            face: Face::Mono,
            size,
            weight,
            slant,
        }
    }

    fn in_family(glyphs: &Glyphs, key: cosmic_text::CacheKey, family: &str) -> bool {
        glyphs.fonts.db().face(key.font_id).is_some_and(|font| {
            font.families
                .iter()
                .any(|(name, _)| name.eq_ignore_ascii_case(family))
        })
    }

    #[test]
    fn a_line_break_or_tab_is_drawn_as_a_space() {
        assert_eq!(one_line("a\nb\tc"), "a b c");
    }

    // Reads the system's fonts: whichever is installed, a word comes
    // out as one glyph a letter, left to right, on one baseline.
    #[test]
    fn a_word_shapes_to_its_letters_left_to_right() {
        let mut glyphs = Glyphs::new(MENLO);
        let shaped = glyphs.shape("Flux", ui(20.0), ONE);
        assert_eq!(shaped.len(), 4);
        assert!(shaped.windows(2).all(|pair| pair[0].1 < pair[1].1));
        assert!(
            shaped
                .iter()
                .all(|&(_, _, baseline)| baseline == shaped[0].2)
        );
        let baseline = shaped[0].2;
        assert!(
            (1_i32..26_i32).contains(&baseline),
            "baseline {baseline} in a 26-pixel line"
        );
    }

    // Whichever font is installed: a word is wider than its first
    // letter and no wider than its letters are tall, all told.
    #[test]
    fn a_word_is_as_wide_as_its_letters_together() {
        let mut glyphs = Glyphs::new(MENLO);
        let word = glyphs.width("Flux", ui(20.0), ONE);
        let letter = glyphs.width("F", ui(20.0), ONE);
        assert!(letter > 0.0);
        assert!(
            word > 2.0 * letter && word < 80.0,
            "{word} against {letter}"
        );
        let twice = glyphs.width("FluxFlux", ui(20.0), ONE);
        assert!((twice - 2.0 * word).abs() < 2.0, "{twice} against {word}");
    }

    #[test]
    fn a_larger_font_or_a_larger_scale_is_wider() {
        let mut glyphs = Glyphs::new(MENLO);
        let small = glyphs.width("Flux", ui(20.0), ONE);
        let large = glyphs.width("Flux", ui(40.0), ONE);
        assert!((large - 2.0 * small).abs() < 2.0, "{large} against {small}");
        let retina = glyphs.width("Flux", ui(20.0), Scale(2.0));
        assert!(
            (retina - large).abs() < f32::EPSILON,
            "{retina} against {large}"
        );
    }

    #[test]
    fn nothing_to_draw_is_no_width() {
        let mut glyphs = Glyphs::new(MENLO);
        assert!(glyphs.width("", ui(20.0), ONE).abs() < f32::EPSILON);
        assert!(glyphs.width("Flux", ui(0.0), ONE).abs() < f32::EPSILON);
    }

    // Whichever monospace font stands in where Menlo is not
    // installed: every letter moves the pen as far as every other,
    // upright or slanted, regular or bold. The old Flux measured one
    // letter, regular, on the strength of this.
    #[test]
    fn every_letter_of_the_terminal_s_family_is_one_advance_wide_in_all_four_looks() {
        let mut glyphs = Glyphs::new(MENLO);
        let family = glyphs.mono_family().to_owned();
        let monospaced =
            glyphs.fonts.db().faces().any(|face| {
                face.monospaced && face.families.iter().any(|(name, _)| *name == family)
            });
        if !monospaced {
            eprintln!("skipped: no monospace font is installed, {family:?} stands in");
            return;
        }
        let advance = glyphs.mono_advance(20.0, ONE).expect("a font to measure");
        assert!(advance > 4.0 && advance < 20.0, "{advance}");
        for slant in [Slant::Upright, Slant::Italic] {
            for weight in [Weight::Regular, Weight::Bold] {
                for letter in ["i", "W", "0"] {
                    let width = glyphs.width(letter, mono(20.0, weight, slant), ONE);
                    assert!(
                        (width - advance).abs() < 1e-3,
                        "{letter} in {slant:?} {weight:?}: {width} against {advance}"
                    );
                }
            }
        }
    }

    // At 14 pixels a cell is 17 pixels tall with lines 1.2 apart and
    // 28 with lines 2 apart: the letter's baseline goes down by half
    // of the 11 between them, as the letter stays in the cell's
    // middle. In a line box of its own, the same whatever the
    // settings say, it would not move.
    #[test]
    fn a_letter_in_the_terminal_s_face_sits_in_the_middle_of_a_cell_of_any_height() {
        let letter = mono(14.0, Weight::Regular, Slant::Upright);
        let baseline = |line_spacing: f32| {
            let mut glyphs = Glyphs::new(TerminalFace {
                line_spacing,
                ..MENLO
            });
            let shaped = glyphs.shape("M", letter, ONE);
            shaped.first().expect("a letter").2
        };
        let lower_by = baseline(2.0) - baseline(1.2);
        assert!(
            (5_i32..=6_i32).contains(&lower_by),
            "lower by {lower_by} pixels"
        );
    }

    // On Retina, 14 points is 28 pixels: a cell 34 pixels tall with
    // lines 1.2 apart, where a line box of 1.3 would be 36 and the
    // letter a pixel low in its cell.
    #[test]
    fn a_line_in_the_terminal_s_face_is_exactly_as_tall_as_its_cell() {
        let letter = mono(14.0, Weight::Regular, Slant::Upright);
        for (line_spacing, tall) in [(1.2, 34.0), (2.0, 56.0)] {
            let mut glyphs = Glyphs::new(TerminalFace {
                line_spacing,
                ..MENLO
            });
            let line = glyphs.shaped("M", letter, Scale(2.0)).metrics().line_height;
            assert!(
                (line - tall).abs() < f32::EPSILON,
                "{line} at {line_spacing}"
            );
        }
        let mut glyphs = Glyphs::new(MENLO);
        let ui_line = glyphs
            .shaped("M", ui(14.0), Scale(2.0))
            .metrics()
            .line_height;
        assert!((ui_line - 36.0).abs() < f32::EPSILON, "{ui_line}");
    }

    // Whatever font each comes from: on a Mac these are in four, and
    // each has its own height. `世` alone in its line stood a pixel
    // below the letters, and `한` one above them. The baseline they
    // are held to is read from the shaper by glyphs that have kept
    // none, as one kept from another scale would be wrong for all.
    #[test]
    fn a_character_of_any_font_stands_on_the_letters_baseline() {
        for line_spacing in [1.2, 3.0] {
            let mut glyphs = Glyphs::new(TerminalFace {
                line_spacing,
                ..MENLO
            });
            for scale in [ONE, Scale(1.5), Scale(2.0), ONE] {
                let mut fresh = Glyphs::new(TerminalFace {
                    line_spacing,
                    ..MENLO
                });
                let letter = fresh.shaped("M", mono(14.0, Weight::Regular, Slant::Upright), scale);
                let run = letter.layout_runs().next().expect("a line");
                let letters = run.glyphs[0].physical((0.0, run.line_y), 1.0).y;
                for (weight, slant) in [
                    (Weight::Regular, Slant::Upright),
                    (Weight::Bold, Slant::Italic),
                ] {
                    let font = mono(14.0, weight, slant);
                    let mut baseline = |text: &str| {
                        let shaped = glyphs.shape(text, font, scale);
                        shaped.first().expect("a glyph, if only the empty box").2
                    };
                    for other in ["M", "世", "に", "한", "。"] {
                        assert_eq!(
                            baseline(other),
                            letters,
                            "{other} at {scale:?}, {weight:?} {slant:?}, lines {line_spacing}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn nothing_measures_a_letter_at_no_size() {
        let mut glyphs = Glyphs::new(MENLO);
        assert_eq!(glyphs.mono_advance(0.0, ONE), None);
        assert_eq!(glyphs.mono_advance(f32::NAN, ONE), None);
        assert_eq!(glyphs.mono_advance(14.0, Scale(0.0)), None);
    }

    // A glyph rasterized and a cell's glyphs shaped both hold places
    // in the atlas: what empties one empties the other.
    #[test]
    fn cleared_it_keeps_no_glyph_and_no_cell_s_glyphs() {
        let mut glyphs = Glyphs::new(MENLO);
        let font = mono(14.0, Weight::Regular, Slant::Upright);
        let (key, ..) = *glyphs.shape("M", font, ONE).first().expect("a letter");
        glyphs.regions.insert(key, None);
        let look = Look { font, scale: ONE };
        let _kept = glyphs.cells.keep(look, &CellText::from('M'), Vec::new());
        glyphs.clear();
        assert!(glyphs.regions.is_empty());
        assert!(glyphs.cells.is_empty());
    }

    // A frame sets words in the terminal's face at two sizes, the
    // typed line's and the headers', turn about: a build that kept the
    // last baseline alone shaped a letter for each of them every frame.
    #[test]
    fn the_baselines_of_two_sizes_asked_turn_about_are_both_kept() {
        let mut glyphs = Glyphs::new(MENLO);
        let typed = glyphs.mono_baseline(14.0, ONE).expect("a baseline");
        let header = glyphs.mono_baseline(13.0, ONE).expect("a baseline");
        let kept = glyphs.mono_baseline;
        assert_eq!(kept.iter().flatten().count(), 2);
        assert_eq!(glyphs.mono_baseline(14.0, ONE), Some(typed));
        assert_eq!(glyphs.mono_baseline(13.0, ONE), Some(header));
        assert_eq!(
            glyphs.mono_baseline, kept,
            "asked again, neither is measured again"
        );
    }

    #[test]
    fn another_family_or_line_height_is_taken_and_the_same_again_is_no_change() {
        let mut glyphs = Glyphs::new(MENLO);
        let font = mono(14.0, Weight::Regular, Slant::Upright);
        let look = Look { font, scale: ONE };
        let _kept = glyphs.cells.keep(look, &CellText::from('M'), Vec::new());
        assert!(!glyphs.set_terminal(MENLO), "what it has already");
        assert!(!glyphs.cells.is_empty());

        let taller = TerminalFace {
            line_spacing: MENLO.line_spacing + 1.0,
            ..MENLO
        };
        assert!(glyphs.set_terminal(taller));
        assert!(glyphs.cells.is_empty(), "shaped in the font before");
        assert!((glyphs.mono_line_spacing() - taller.line_spacing).abs() < f32::EPSILON);

        let courier = TerminalFace {
            family: "Courier",
            ..taller
        };
        assert!(glyphs.set_terminal(courier));
        assert!(!glyphs.set_terminal(courier));
    }

    // A family with no semibold of its own is drawn in another font if
    // the shaper is left to it: Menlo has none. The family that stands
    // in where Menlo is not installed may have one.
    #[test]
    fn a_semibold_word_stays_in_its_family_and_is_bold_where_that_family_has_no_semibold() {
        let mut glyphs = Glyphs::new(MENLO);
        let family = glyphs.mono_family().to_owned();
        let letter = |from: &mut Glyphs, weight| {
            let (key, ..) = *from
                .shape("M", mono(14.0, weight, Slant::Upright), ONE)
                .first()
                .expect("a letter");
            key
        };
        let regular = letter(&mut glyphs, Weight::Regular);
        let semibold = letter(&mut glyphs, Weight::Semibold);
        let bold = letter(&mut glyphs, Weight::Bold);
        assert!(
            in_family(&glyphs, semibold, &family),
            "semibold left {family:?}"
        );
        assert_ne!(semibold, regular);
        if semibold.font_weight == bold.font_weight {
            assert_eq!(semibold, bold);
        } else {
            assert_ne!(semibold.font_weight, regular.font_weight);
        }
        let plain = glyphs.width("M", mono(14.0, Weight::Regular, Slant::Upright), ONE);
        let heavier = glyphs.width("M", mono(14.0, Weight::Semibold, Slant::Upright), ONE);
        assert!(
            (plain - heavier).abs() < f32::EPSILON,
            "one cell wide still"
        );
    }

    #[test]
    fn fluxs_own_words_are_as_heavy_as_the_settings_say_and_a_cell_is_as_its_look_says() {
        let mut glyphs = Glyphs::new(MENLO);
        let plain = glyphs.width("Wide words", ui(13.0), ONE);
        let bold = glyphs.width("Wide words", Font::ui(13.0, Weight::Bold), ONE);
        assert!(bold > plain, "{bold} and {plain}");
        let cell = mono(14.0, Weight::Regular, Slant::Upright);
        let cell_before = glyphs.shape("M", cell, ONE);

        assert!(!glyphs.set_words_weight(Weight::Regular), "what it has");
        assert!(glyphs.set_words_weight(Weight::Bold));
        assert!(!glyphs.set_words_weight(Weight::Bold));
        let now = glyphs.width("Wide words", ui(13.0), ONE);
        assert!((now - bold).abs() < f32::EPSILON, "{now} and {bold}");
        assert_eq!(glyphs.words_font(cell).weight, Weight::Bold);
        assert_eq!(glyphs.shape("M", cell, ONE), cell_before);

        assert!(glyphs.set_words_weight(Weight::Semibold));
        let title = glyphs.words_font(Font::ui(13.0, Weight::Semibold));
        assert_eq!(title.weight, Weight::Bold, "it stands out still");
    }

    #[test]
    fn a_family_named_for_fluxs_own_text_is_taken_and_one_not_installed_is_the_systems() {
        let mut glyphs = Glyphs::new(MENLO);
        let systems = glyphs.width("Wide words", ui(13.0), ONE);
        assert!(!glyphs.set_interface(""), "what it has already");
        // Menlo where it is installed; else a family that is, and wider
        // than the system's, so the named font is seen in the width.
        let named_family = std::iter::once(glyphs.mono_family().to_owned())
            .chain(glyphs.families().every.iter().cloned())
            .find(|family| {
                let mut trial = Glyphs::new(MENLO);
                trial.set_interface(family) && trial.width("Wide words", ui(13.0), ONE) > systems
            })
            .expect("an installed family wider than the system's");
        assert!(glyphs.set_interface(&named_family));
        assert!(!glyphs.set_interface(&named_family));
        let named = glyphs.width("Wide words", ui(13.0), ONE);
        assert!(
            named > systems,
            "{named} and {systems}: {named_family} is wider"
        );

        let (changed, lines) = logged(|| glyphs.set_interface("No Such Font Flux"));
        assert!(changed, "back to the system's");
        assert_eq!(
            flux_testlog::at(&lines, Level::Warn),
            [
                "no font named \"No Such Font Flux\" is installed: Flux's own text is in the system's font"
            ]
        );
        assert!((glyphs.width("Wide words", ui(13.0), ONE) - systems).abs() < f32::EPSILON);
        assert!(
            !glyphs.set_interface(""),
            "the system's, asked for by no name"
        );
    }

    #[test]
    fn a_line_no_font_draws_is_said_once_with_nothing_of_what_it_holds() {
        let mut glyphs = Glyphs::new(MENLO);
        let ((), lines) = logged(|| {
            glyphs.no_font_drew(" ");
            glyphs.no_font_drew("SECRET");
            glyphs.no_font_drew("SECRET");
        });
        let said = "no font could draw a line of text: Flux's text will be blank";
        assert_eq!(lines, [(Level::Error, said.to_owned())]);
    }

    // The library logs each run it shapes, whole. The engine's
    // `LOG_WARNINGS_ONLY` keeps its lines out of the log below a warning, by
    // the name this holds them to.
    #[test]
    fn what_is_shaped_is_logged_by_the_library_alone_and_under_a_warning() {
        let mut glyphs = Glyphs::new(MENLO);
        let (drew, lines) = logged_by(|| {
            let width = glyphs.width("SECRET", ui(20.0), ONE);
            let bold = mono(14.0, Weight::Bold, Slant::Italic);
            width > 0.0 && !glyphs.shape("SECRET 世 \u{10ffff}", bold, ONE).is_empty()
        });
        assert!(drew);
        let telling: Vec<_> = lines
            .iter()
            .filter(|line| line.text.contains("SECRET") || line.text.contains('世'))
            .collect();
        assert!(!telling.is_empty(), "the library has stopped logging it");
        for line in telling {
            assert!(line.target.starts_with("cosmic_text"), "{}", line.target);
            assert!(line.level >= Level::Debug, "{:?}", line.level);
        }
    }

    #[test]
    fn nothing_to_draw_shapes_to_nothing() {
        let mut glyphs = Glyphs::new(MENLO);
        assert_eq!(glyphs.shape("", ui(20.0), ONE), Vec::new());
        assert_eq!(glyphs.shape("Flux", ui(0.0), ONE), Vec::new());
    }
}

use std::collections::HashMap;

use cosmic_text::{
    Attrs, Buffer, CacheKey, Family, FontSystem, Metrics, Shaping, SwashCache, SwashContent,
};

use flux_drawlist::Text;
use flux_font::{Face, Font, LINE_SPACING, Weight};
use flux_math::Scale;

use crate::atlas::{Atlas, Uv};
use crate::constants::MAC_UI_FAMILY;
use crate::pixels;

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
    // None: nothing to draw (a space), or no room in the atlas.
    regions: HashMap<CacheKey, Option<Region>>,
    no_font_said: bool,
}

impl std::fmt::Debug for Glyphs {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Glyphs")
            .field("family", &self.family)
            .field("regions", &self.regions.len())
            .finish_non_exhaustive()
    }
}

impl Glyphs {
    pub(crate) fn new() -> Self {
        let fonts = FontSystem::new();
        let family = interface_family(&fonts);
        Self {
            fonts,
            rasterizer: SwashCache::new(),
            family,
            regions: HashMap::new(),
            no_font_said: false,
        }
    }

    pub(crate) fn line(
        &mut self,
        atlas: &mut Atlas,
        queue: &wgpu::Queue,
        text: &Text,
        scale: Scale,
    ) -> Vec<Glyph> {
        let Font { face, size, weight } = text.font;
        let positions = self.shape(&one_line(&text.content), face, weight, scale.pixels(size));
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

    // In pixels, as wide as `line` draws it.
    pub(crate) fn width(
        &mut self,
        content: &str,
        face: Face,
        weight: Weight,
        pixel_size: f32,
    ) -> f32 {
        if content.is_empty() || !(pixel_size.is_finite() && pixel_size > 0.0) {
            return 0.0;
        }
        self.shaped(&one_line(content), face, weight, pixel_size)
            .layout_runs()
            .next()
            .map_or(0.0, |run| run.line_w)
    }

    fn shaped(&mut self, content: &str, face: Face, weight: Weight, pixel_size: f32) -> Buffer {
        // The name is borrowed from this field alone, so shaping can
        // still borrow the font system beside it.
        let family = match face {
            Face::Ui => self
                .family
                .as_deref()
                .map_or(Family::SansSerif, Family::Name),
        };
        let attrs = Attrs::new().family(family).weight(match weight {
            Weight::Regular => cosmic_text::Weight::NORMAL,
            Weight::Semibold => cosmic_text::Weight::SEMIBOLD,
        });
        let line_height = (pixel_size * LINE_SPACING).round();
        let mut buffer = Buffer::new(&mut self.fonts, Metrics::new(pixel_size, line_height));
        buffer.set_size(None, None);
        buffer.set_text(content, &attrs, Shaping::Advanced, None);
        buffer.shape_until_scroll(&mut self.fonts, false);
        buffer
    }

    // Each glyph's key, with the pen's place and the baseline, in whole
    // pixels from the line's top left. The line box is whole pixels too,
    // as the old Flux had it.
    fn shape(
        &mut self,
        content: &str,
        face: Face,
        weight: Weight,
        pixel_size: f32,
    ) -> Vec<(CacheKey, i32, i32)> {
        if content.is_empty() || !(pixel_size.is_finite() && pixel_size > 0.0) {
            return Vec::new();
        }
        let buffer = self.shaped(content, face, weight, pixel_size);
        let positions: Vec<(CacheKey, i32, i32)> =
            buffer.layout_runs().next().map_or_else(Vec::new, |run| {
                run.glyphs
                    .iter()
                    .map(|glyph| {
                        let placed = glyph.physical((0.0, run.line_y), 1.0);
                        (placed.cache_key, placed.x, placed.y)
                    })
                    .collect()
            });
        if positions.is_empty()
            && !content.trim().is_empty()
            && !std::mem::replace(&mut self.no_font_said, true)
        {
            log::error!("no font could draw {content:?}: Flux's text will be blank");
        }
        positions
    }
}

// One line only: a line break or a tab in a name is drawn as a space.
fn one_line(content: &str) -> String {
    content.replace(char::is_control, " ")
}

fn interface_family(fonts: &FontSystem) -> Option<String> {
    let installed = fonts
        .db()
        .faces()
        .any(|face| face.families.iter().any(|(name, _)| name == MAC_UI_FAMILY));
    if installed {
        log::info!("interface font: {MAC_UI_FAMILY}");
        Some(MAC_UI_FAMILY.to_owned())
    } else {
        log::info!("interface font: {MAC_UI_FAMILY} is not installed; the system's sans-serif");
        None
    }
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
    use flux_font::{Face, Weight};

    use super::{Glyphs, one_line};

    const REGULAR: Weight = Weight::Regular;

    #[test]
    fn a_line_break_or_tab_is_drawn_as_a_space() {
        assert_eq!(one_line("a\nb\tc"), "a b c");
    }

    // Reads the system's fonts: whichever is installed, a word comes
    // out as one glyph a letter, left to right, on one baseline.
    #[test]
    fn a_word_shapes_to_its_letters_left_to_right() {
        let mut glyphs = Glyphs::new();
        let shaped = glyphs.shape("Flux", Face::Ui, REGULAR, 20.0);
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
        let mut glyphs = Glyphs::new();
        let word = glyphs.width("Flux", Face::Ui, REGULAR, 20.0);
        let letter = glyphs.width("F", Face::Ui, REGULAR, 20.0);
        assert!(letter > 0.0);
        assert!(
            word > 2.0 * letter && word < 80.0,
            "{word} against {letter}"
        );
        let twice = glyphs.width("FluxFlux", Face::Ui, REGULAR, 20.0);
        assert!((twice - 2.0 * word).abs() < 2.0, "{twice} against {word}");
    }

    #[test]
    fn a_larger_font_is_wider() {
        let mut glyphs = Glyphs::new();
        let small = glyphs.width("Flux", Face::Ui, REGULAR, 20.0);
        let large = glyphs.width("Flux", Face::Ui, REGULAR, 40.0);
        assert!((large - 2.0 * small).abs() < 2.0, "{large} against {small}");
    }

    #[test]
    fn nothing_to_draw_is_no_width() {
        let mut glyphs = Glyphs::new();
        assert!(glyphs.width("", Face::Ui, REGULAR, 20.0).abs() < f32::EPSILON);
        assert!(glyphs.width("Flux", Face::Ui, REGULAR, 0.0).abs() < f32::EPSILON);
    }

    #[test]
    fn nothing_to_draw_shapes_to_nothing() {
        let mut glyphs = Glyphs::new();
        assert_eq!(glyphs.shape("", Face::Ui, REGULAR, 20.0), Vec::new());
        assert_eq!(glyphs.shape("Flux", Face::Ui, REGULAR, 0.0), Vec::new());
    }
}

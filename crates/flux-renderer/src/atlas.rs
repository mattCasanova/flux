//! Glyph atlas — rasterizes glyphs with cosmic-text and packs them
//! into a GPU texture with etagere.
//!
//! Pattern: same as a 2D game engine's sprite atlas.
//! - One GPU texture holds all glyphs, packed by etagere
//! - char → `GlyphRegion` lookup returns the texture UV rect for that character
//! - ASCII uses a direct array lookup (fast path)
//! - Unicode uses a `HashMap` fallback (CJK, emoji, box drawing, etc.)
//! - Common ASCII is pre-rasterized at startup
//!
//! The only reason font size lives in the atlas is that fonts are vector data
//! (TrueType/OpenType). We have to rasterize each glyph at a specific pixel
//! size to get bitmap data the GPU can sample. A sprite atlas doesn't need
//! this because sprites are already pixels.

mod font;
mod icons;
mod joined;
mod measure;
mod pixels;
mod raster;
mod region;
mod style;
mod texture;
mod ui_text;

pub use flux_types::Icon;
pub use font::TerminalFont;
pub(crate) use font::{has_family as has_font_family, installed_fonts};
pub use style::GlyphStyle;
pub(crate) use ui_text::{
    PlacedGlyph, Room, UiFace, UiFont, UiLine, UiWeight, line_height as ui_line_height,
    pick_ui_family as system_ui_family,
};

pub(crate) use measure::TextLines;
pub(crate) use region::{GlyphRegion, NULL_REGION};
pub(crate) use style::STYLE_COUNT;

use flux_types::num;
use std::collections::HashMap;

use anyhow::Result;
use cosmic_text::{FontSystem, Metrics, SwashCache};
use etagere::{BucketedAtlasAllocator, size2};

pub(crate) const ASCII_COUNT: usize = 128;
pub(crate) const ASCII_RANGE: std::ops::Range<u32> = 32..127;

/// Manages the glyph texture atlas.
///
/// Caches each glyph independently under four styles (Regular, Bold,
/// Italic, `BoldItalic`). Cells coming out of `alacritty_terminal` carry
/// `CellFlags::BOLD` / `CellFlags::ITALIC`, which the renderer converts into
/// a `GlyphStyle` and uses to pick the right per-style slot. Without this,
/// vim/nano colorschemes look flat because all the weight distinctions are
/// missing — see issue #18.
pub(crate) struct GlyphAtlas {
    // GPU state
    pub(crate) texture: wgpu::Texture,
    pub texture_view: wgpu::TextureView,
    pub(crate) allocator: BucketedAtlasAllocator,

    // Rasterization backend (cosmic-text)
    pub(crate) font_system: FontSystem,
    pub(crate) swash_cache: SwashCache,
    /// The family the terminal's text is drawn in, and the one that
    /// was asked for: they differ when that one is not installed.
    pub(crate) font_family: String,
    pub(crate) font_asked: String,
    pub(crate) font_size: f32,
    /// The height of a line, as a multiple of `font_size`.
    pub(crate) line_height: f32,

    // Per-style glyph caches — four flat ASCII arrays and four HashMaps.
    // Indexed by `GlyphStyle as usize`. The arrays are on the heap:
    // the four together are too large to be built on the stack.
    pub(crate) ascii_regions: [Box<[GlyphRegion; ASCII_COUNT]>; STYLE_COUNT],
    pub(crate) unicode_regions: [HashMap<char, GlyphRegion>; STYLE_COUNT],
    /// The glyphs of each cell text of more than one code point,
    /// by style: see `joined.rs`.
    pub(crate) joined_lines: [HashMap<String, UiLine>; STYLE_COUNT],

    /// The "atlas is full" error has been logged since the atlas was
    /// last emptied.
    pub(crate) full_said: bool,
    /// The faces of the icon font compiled in: an icon is drawn from
    /// these and no other font.
    pub(crate) icon_faces: Vec<cosmic_text::fontdb::ID>,
    /// The family UI text is drawn in; None is the system sans-serif.
    pub(crate) ui_family: Option<String>,
    /// UI glyphs by cosmic-text's key. None: nothing to draw.
    pub(crate) ui_regions: HashMap<cosmic_text::CacheKey, Option<GlyphRegion>>,

    // Cell dimensions (for the renderer's layout calculations)
    pub cell_width: f32,
    pub cell_height: f32,
    /// Baseline offset from the top of a cell, in pixels.
    /// Glyph baseline = `cell_top` + `baseline_offset`.
    pub baseline_offset: f32,
    /// Where the lines under and through text go, from the baseline.
    pub(crate) text_lines: TextLines,
}

/// The ASCII glyphs of each style before any is rasterized: every
/// one draws nothing.
fn blank_ascii() -> [Box<[GlyphRegion; ASCII_COUNT]>; STYLE_COUNT] {
    std::array::from_fn(|_| Box::new([NULL_REGION; ASCII_COUNT]))
}

impl GlyphAtlas {
    /// Create a new glyph atlas and pre-rasterize common ASCII characters
    /// in all four styles.
    pub(crate) fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        font: TerminalFont<'_>,
    ) -> Result<Self> {
        let TerminalFont {
            family: font_family,
            size: font_size,
            line_height,
        } = font;
        let (mut font_system, icon_faces) = installed_fonts()?;
        let swash_cache = SwashCache::new();
        let ui_family = ui_text::pick_ui_family(&font_system);

        let font_asked = font_family.to_string();
        let font_family = font::family_to_use(font_system.db(), font_family, true);
        let line_height_px = font_size * line_height;
        let metrics = Metrics::new(font_size, line_height_px);
        let ((cell_width, cell_height, baseline_offset), text_lines) =
            measure::measure_cell(&mut font_system, &font_family, metrics);

        let texture = texture::create_atlas_texture(device);
        texture::clear_atlas_texture(queue, &texture);
        let texture_view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let allocator = BucketedAtlasAllocator::new(size2(
            num::i32_from_u32(texture::ATLAS_SIZE),
            num::i32_from_u32(texture::ATLAS_SIZE),
        ));

        let mut atlas = Self {
            texture,
            texture_view,
            allocator,
            font_system,
            swash_cache,
            font_family,
            font_asked,
            font_size,
            line_height,
            ascii_regions: blank_ascii(),
            unicode_regions: std::array::from_fn(|_| HashMap::new()),
            joined_lines: std::array::from_fn(|_| HashMap::new()),
            full_said: false,
            icon_faces,
            ui_family,
            ui_regions: HashMap::new(),
            cell_width,
            cell_height,
            baseline_offset,
            text_lines,
        };

        raster::preload_ascii(&mut atlas, queue);
        Ok(atlas)
    }

    /// Re-rasterize for a new font or size, in place.
    ///
    /// Keeps the `FontSystem` — building one scans every installed
    /// font, far too slow to repeat on each press of a text-size key —
    /// and the GPU texture, which is wiped and refilled. Every region
    /// handed out before this call is stale afterwards.
    pub(crate) fn reset(&mut self, queue: &wgpu::Queue, font: TerminalFont<'_>) {
        let TerminalFont {
            family: font_family,
            size: font_size,
            line_height,
        } = font;
        // A font that is still not installed was said when it was
        // first asked for: not again at every change of size.
        let newly_asked = !font_family.eq_ignore_ascii_case(&self.font_asked);
        self.font_asked = font_family.to_string();
        self.line_height = line_height;
        let font_family = font::family_to_use(self.font_system.db(), font_family, newly_asked);
        let metrics = Metrics::new(font_size, font_size * line_height);
        let ((cell_width, cell_height, baseline_offset), text_lines) =
            measure::measure_cell(&mut self.font_system, &font_family, metrics);

        texture::clear_atlas_texture(queue, &self.texture);
        self.allocator = BucketedAtlasAllocator::new(size2(
            num::i32_from_u32(texture::ATLAS_SIZE),
            num::i32_from_u32(texture::ATLAS_SIZE),
        ));
        self.swash_cache = SwashCache::new();
        self.font_family = font_family;
        self.font_size = font_size;
        self.ascii_regions = blank_ascii();
        self.unicode_regions = std::array::from_fn(|_| HashMap::new());
        self.joined_lines = std::array::from_fn(|_| HashMap::new());
        self.ui_regions.clear();
        self.full_said = false;
        self.cell_width = cell_width;
        self.cell_height = cell_height;
        self.baseline_offset = baseline_offset;
        self.text_lines = text_lines;

        raster::preload_ascii(self, queue);
    }

    /// Whether a font of `family` is installed, looking at the
    /// system's fonts again if it was not there when they were last
    /// read (a font installed while Flux runs). When that finds it,
    /// the new list of fonts is the one in use from then on, and
    /// everything is rasterized again in the font last asked for:
    /// every region handed out before is stale.
    ///
    /// Reading the system's fonts takes up to a second. It is done
    /// only for a family that is missing, when a config that names
    /// it is read.
    pub(crate) fn find_family(&mut self, queue: &wgpu::Queue, family: &str) -> bool {
        if font::has_family(self.font_system.db(), family) {
            return true;
        }
        let (font_system, icon_faces) = match installed_fonts() {
            Ok(read) => read,
            Err(e) => {
                log::error!("the system's fonts could not be read again: {e:#}");
                return false;
            }
        };
        if !font::has_family(font_system.db(), family) {
            return false;
        }
        log::info!(
            "a font named \"{family}\" is installed now: the system's fonts were read again"
        );
        self.use_fonts(queue, font_system, icon_faces);
        true
    }

    /// Draw from `font_system` from now on, whose icon faces are
    /// `icon_faces`, in the font last asked for.
    pub(crate) fn use_fonts(
        &mut self,
        queue: &wgpu::Queue,
        font_system: FontSystem,
        icon_faces: Vec<cosmic_text::fontdb::ID>,
    ) {
        self.font_system = font_system;
        self.icon_faces = icon_faces;
        // The UI's family by name, if it is still there.
        let ui_kept = self
            .ui_family
            .as_deref()
            .is_some_and(|name| font::has_family(self.font_system.db(), name));
        if !ui_kept {
            self.ui_family = ui_text::pick_ui_family(&self.font_system);
        }
        let asked = std::mem::take(&mut self.font_asked);
        let font = TerminalFont {
            family: &asked,
            size: self.font_size,
            line_height: self.line_height,
        };
        self.reset(queue, font);
    }

    /// Direct `(char, style)` → `GlyphRegion` lookup. Returns `NULL_REGION`
    /// for anything that doesn't render (control chars, spaces, missing
    /// glyphs). Fast path (ASCII): one branch + one array access, no
    /// hashing. Slow path (Unicode): `HashMap` lookup with lazy rasterization.
    pub(crate) fn lookup_char(
        &mut self,
        queue: &wgpu::Queue,
        ch: char,
        style: GlyphStyle,
    ) -> GlyphRegion {
        // The list holds the first `ASCII_COUNT` characters: one past
        // them is not in it, and goes the slow way.
        if let Ok(byte) = u8::try_from(ch)
            && let Some(&region) = style.slot(&self.ascii_regions).get(usize::from(byte))
        {
            return region;
        }

        if let Some(&region) = style.slot(&self.unicode_regions).get(&ch) {
            return region;
        }
        let region = raster::rasterize(self, queue, ch, style).unwrap_or(NULL_REGION);
        style.slot_mut(&mut self.unicode_regions).insert(ch, region);
        region
    }
}

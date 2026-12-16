//! Text for Flux's own screens: a proportional font, shaped a whole
//! string at a time so letters sit where the font wants them.
//!
//! The terminal grid draws one character per cell from a monospace
//! font. Panels, settings and the sidebar read better in the kind of
//! font the rest of the system uses, at whatever size the design
//! calls for. Glyphs share the terminal's atlas texture and are cached
//! by cosmic-text's key (font, glyph, size).

use flux_types::num;
use std::sync::atomic::{AtomicBool, Ordering};

use cosmic_text::{Attrs, Buffer, Family, FontSystem, Metrics, Shaping, Weight};

use super::GlyphAtlas;
use super::icons::{ICON_FAMILY, Icon};
use super::raster;
use super::region::GlyphRegion;

/// macOS's own UI font, as cosmic-text's font list names it.
const MAC_UI_FAMILY: &str = ".SF NS";

/// Set once the "no font" error has been logged.
static NO_FONT_SAID: AtomicBool = AtomicBool::new(false);

/// Set once a missing icon has been logged.
static NO_ICON_SAID: AtomicBool = AtomicBool::new(false);

/// How heavy UI text is drawn.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash)]
pub(crate) enum UiWeight {
    Regular,
    Semibold,
}

impl UiWeight {
    const fn weight(self) -> Weight {
        match self {
            Self::Regular => Weight::NORMAL,
            Self::Semibold => Weight::SEMIBOLD,
        }
    }
}

/// How a line of UI text is set: its size in pixels and its weight.
#[derive(Debug, Copy, Clone, PartialEq)]
pub(crate) struct UiFont {
    pub size: f32,
    pub weight: UiWeight,
}

/// The font a line is shaped in: the family and weight asked for
/// and, with `only`, the faces a glyph must come from to be kept.
struct Face<'a> {
    attrs: Attrs<'a>,
    only: Option<&'a [cosmic_text::fontdb::ID]>,
}

/// One glyph of a shaped line: where its bitmap goes, measured from
/// the line's left edge and its top.
#[derive(Debug, Copy, Clone)]
pub(crate) struct PlacedGlyph {
    pub x: f32,
    pub y: f32,
    pub region: GlyphRegion,
}

/// A shaped line of UI text.
#[derive(Debug, Clone, Default)]
pub(crate) struct UiLine {
    pub glyphs: Vec<PlacedGlyph>,
    /// How far the pen moved: the width to lay the next thing out by.
    pub width: f32,
}

/// The family UI text is drawn in: the system's UI font where there
/// is one, else whatever the system calls sans-serif. Looked up once.
pub(crate) fn pick_ui_family(font_system: &FontSystem) -> Option<String> {
    let has = font_system
        .db()
        .faces()
        .any(|face| face.families.iter().any(|(name, _)| name == MAC_UI_FAMILY));
    if has {
        log::info!("UI font: {MAC_UI_FAMILY}");
        Some(MAC_UI_FAMILY.to_string())
    } else {
        log::info!("UI font: {MAC_UI_FAMILY} is not installed; using a generic sans-serif");
        None
    }
}

/// The line height UI text of `size` pixels is laid out in.
pub(crate) fn line_height(size: f32) -> f32 {
    (size * 1.3).round()
}

impl GlyphAtlas {
    /// Shape `text` as one line of UI text set in `font`. Text that
    /// does not fit is the caller's to cut: see `fit_ui`.
    pub(crate) fn shape_ui(&mut self, queue: &wgpu::Queue, text: &str, font: UiFont) -> UiLine {
        let UiFont { size, weight } = font;
        if text.is_empty() || !(size.is_finite() && size > 0.0) {
            return UiLine::default();
        }
        // One line only: a line break or tab in a name is drawn as a
        // space, not as the end of the text.
        let flat;
        let text = if text.contains(|c: char| c.is_control()) {
            flat = text.replace(|c: char| c.is_control(), " ");
            flat.as_str()
        } else {
            text
        };
        // Cloned: the name must outlive the borrow of the atlas below.
        let ui_family = self.ui_family.clone();
        let family = match &ui_family {
            Some(name) => Family::Name(name),
            None => Family::SansSerif,
        };
        let attrs = Attrs::new().family(family).weight(weight.weight());
        let face = Face { attrs, only: None };
        self.shape_line(queue, text, Metrics::new(size, line_height(size)), &face)
    }

    /// Shape `icon` to fill a square `size` pixels on a side: its
    /// glyph, placed from the square's top-left corner.
    pub(crate) fn shape_icon(&mut self, queue: &wgpu::Queue, icon: Icon, size: f32) -> UiLine {
        if !(size.is_finite() && size > 0.0) {
            return UiLine::default();
        }
        let attrs = Attrs::new().family(Family::Name(ICON_FAMILY));
        let mut text = [0u8; 4];
        let text: &str = icon.glyph().encode_utf8(&mut text);
        // Only the bundled font's own glyph will do. A letter from
        // some fallback font, or its "missing" box, is not the icon.
        let faces = self.icon_faces.clone();
        let face = Face {
            attrs,
            only: Some(&faces),
        };
        let line = self.shape_line(queue, text, Metrics::new(size, size), &face);
        if line.glyphs.is_empty() && !NO_ICON_SAID.swap(true, Ordering::Relaxed) {
            log::error!("the icon font has no glyph for {icon:?}: it will not be drawn");
        }
        line
    }

    /// Shape one line of `text` in `face`, at the font size and in
    /// the line box of `metrics`. Glyphs that are not real glyphs of
    /// one of the faces `face` keeps to are left out.
    fn shape_line(
        &mut self,
        queue: &wgpu::Queue,
        text: &str,
        metrics: Metrics,
        face: &Face<'_>,
    ) -> UiLine {
        let only = face.only;
        let mut buffer = Buffer::new(&mut self.font_system, metrics);
        buffer.set_size(&mut self.font_system, None, None);
        buffer.set_text(
            &mut self.font_system,
            text,
            &face.attrs,
            Shaping::Advanced,
            None,
        );
        buffer.shape_until_scroll(&mut self.font_system, false);

        // (cache key, pen position) for each glyph, read out before
        // the atlas is borrowed again to rasterize.
        let mut keys = Vec::new();
        let mut width = 0.0f32;
        if let Some(run) = buffer.layout_runs().next() {
            width = run.line_w;
            for glyph in run.glyphs {
                if only.is_some_and(|faces| glyph.glyph_id == 0 || !faces.contains(&glyph.font_id))
                {
                    continue;
                }
                let physical = glyph.physical((0.0, run.line_y), 1.0);
                keys.push((
                    physical.cache_key,
                    num::f32_from_i32(physical.x),
                    num::f32_from_i32(physical.y),
                ));
            }
        }

        if only.is_none()
            && keys.is_empty()
            && !text.trim().is_empty()
            && !NO_FONT_SAID.swap(true, Ordering::Relaxed)
        {
            log::error!("no font could draw UI text ({text:?}): Flux's panels will be blank");
        }

        let mut glyphs = Vec::with_capacity(keys.len());
        for (key, pen_x, baseline) in keys {
            let region = if let Some(region) = self.ui_regions.get(&key) {
                *region
            } else {
                let region = raster::rasterize_key(self, queue, key);
                self.ui_regions.insert(key, region);
                region
            };
            // None: a space, or a glyph the atlas cannot hold.
            if let Some(region) = region {
                glyphs.push(PlacedGlyph {
                    x: pen_x + region.placement_left,
                    y: baseline - region.placement_top,
                    region,
                });
            }
        }
        UiLine { glyphs, width }
    }

    /// Shape `text`, dropping letters from its start until what is
    /// left is no wider than `max_width` pixels: for text being typed,
    /// whose end must stay in view.
    pub(crate) fn fit_ui_tail(
        &mut self,
        queue: &wgpu::Queue,
        text: &str,
        font: UiFont,
        max_width: f32,
    ) -> UiLine {
        let whole = self.shape_ui(queue, text, font);
        if whole.width <= max_width {
            return whole;
        }
        let chars: Vec<char> = text.chars().collect();
        // The fewest letters to drop: `low` never fits, `high` does.
        let (mut low, mut high) = (0usize, chars.len());
        let mut best = UiLine::default();
        while high - low > 1 {
            let mid = usize::midpoint(low, high);
            let tail: String = chars.iter().skip(mid).collect();
            let line = self.shape_ui(queue, &tail, font);
            if line.width <= max_width {
                best = line;
                high = mid;
            } else {
                low = mid;
            }
        }
        best
    }

    /// Shape `text`, cutting it with an ellipsis if it is wider than
    /// `max_width` pixels.
    pub(crate) fn fit_ui(
        &mut self,
        queue: &wgpu::Queue,
        text: &str,
        font: UiFont,
        max_width: f32,
    ) -> UiLine {
        let whole = self.shape_ui(queue, text, font);
        if whole.width <= max_width {
            return whole;
        }
        // Drop characters from the end until it fits with the mark.
        let chars: Vec<char> = text.chars().collect();
        let (mut low, mut high) = (0usize, chars.len());
        let mut best = UiLine::default();
        while low < high {
            let mid = (low + high).div_ceil(2);
            let mut cut: String = chars.iter().take(mid).collect();
            cut.truncate(cut.trim_end().len());
            cut.push('…');
            let line = self.shape_ui(queue, &cut, font);
            if line.width <= max_width {
                best = line;
                low = mid;
            } else {
                high = mid - 1;
            }
        }
        best
    }
}

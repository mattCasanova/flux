//! Per-glyph rasterization and ASCII preload.
//!
//! Free functions that take `&mut GlyphAtlas` — same effect as methods,
//! but keeping them out of the main `impl GlyphAtlas` block reduces the
//! surface area of `mod.rs` and makes it clearer that these are the
//! "slow path" functions hit only on cache miss or initial load.

use std::borrow::Cow;

use cosmic_text::{Attrs, Buffer, CacheKey, Family, Metrics, Style, SwashContent, Weight};
use etagere::size2;
use flux_types::num;

use super::region::GlyphRegion;
use super::style::GlyphStyle;
use super::texture::{ATLAS_SIZE, BYTES_PER_PIXEL};
use super::{ASCII_COUNT, ASCII_RANGE, GlyphAtlas};

/// Rasterize a single character in the given style and pack it into the atlas.
/// Returns None for whitespace and for a glyph with no pixels.
pub(crate) fn rasterize(
    atlas: &mut GlyphAtlas,
    queue: &wgpu::Queue,
    ch: char,
    style: GlyphStyle,
) -> Option<GlyphRegion> {
    let cache_key = cache_key_for_char(atlas, ch, style)?;
    rasterize_key(atlas, queue, cache_key)
}

/// Rasterize the glyph cosmic-text knows by `cache_key` (a font, a
/// glyph in it, a size) and pack it into the atlas. A color glyph (an
/// emoji) is kept in its own colors. None for a glyph with no pixels,
/// or a full atlas.
pub(crate) fn rasterize_key(
    atlas: &mut GlyphAtlas,
    queue: &wgpu::Queue,
    cache_key: CacheKey,
) -> Option<GlyphRegion> {
    let image = atlas
        .swash_cache
        .get_image(&mut atlas.font_system, cache_key)
        .as_ref()?;

    if image.placement.width == 0 || image.placement.height == 0 {
        return None;
    }

    let color = image.content == SwashContent::Color;
    let Some(pixels) = atlas_pixels(image) else {
        log::error!(
            "glyph {} came back as {:?}, {} bytes for {}x{} pixels: the atlas cannot hold it, \
             and it will be drawn blank",
            cache_key.glyph_id,
            image.content,
            image.data.len(),
            image.placement.width,
            image.placement.height
        );
        return None;
    };

    let gw = num::i32_from_u32(image.placement.width);
    let gh = num::i32_from_u32(image.placement.height);
    let (atlas_x, atlas_y) = pack(&mut atlas.allocator, &mut atlas.full_said, (gw, gh))?;
    upload(queue, &atlas.texture, (atlas_x, atlas_y), (gw, gh), &pixels);

    Some(GlyphRegion {
        uv: [
            num::f32_from_u32(atlas_x) / num::f32_from_u32(ATLAS_SIZE),
            num::f32_from_u32(atlas_y) / num::f32_from_u32(ATLAS_SIZE),
            num::f32_from_i32(gw) / num::f32_from_u32(ATLAS_SIZE),
            num::f32_from_i32(gh) / num::f32_from_u32(ATLAS_SIZE),
        ],
        placement_left: num::f32_from_i32(image.placement.left),
        placement_top: num::f32_from_i32(image.placement.top),
        pixel_width: num::f32_from_i32(gw),
        pixel_height: num::f32_from_i32(gh),
        color,
    })
}

/// A rasterized glyph as the atlas keeps it, four bytes a pixel: a
/// mask as white with its coverage as alpha, a color glyph as it is.
/// None for a kind Flux never asks for (a subpixel mask), or for
/// pixels that are not as many as the glyph's size says.
fn atlas_pixels(image: &cosmic_text::SwashImage) -> Option<Cow<'_, [u8]>> {
    let area = num::usize_from_u32(image.placement.width * image.placement.height);
    let bytes = num::usize_from_u32(BYTES_PER_PIXEL);
    match image.content {
        SwashContent::Mask if image.data.len() == area => Some(Cow::Owned(
            image
                .data
                .iter()
                .flat_map(|&coverage| [u8::MAX, u8::MAX, u8::MAX, coverage])
                .collect(),
        )),
        SwashContent::Color if image.data.len() == area * bytes => Some(Cow::Borrowed(&image.data)),
        SwashContent::Mask | SwashContent::Color | SwashContent::SubpixelMask => None,
    }
}

/// Find room in the atlas for a glyph of `size` pixels, with a pixel
/// of space all round it. Says where the glyph's own top-left pixel
/// goes; `None` when the atlas is full, which is said in the log once
/// per fill (`full_said`): a full atlas fails for every new glyph.
fn pack(
    allocator: &mut etagere::BucketedAtlasAllocator,
    full_said: &mut bool,
    size: (i32, i32),
) -> Option<(u32, u32)> {
    let Some(alloc) = allocator.allocate(size2(size.0 + 2, size.1 + 2)) else {
        if !std::mem::replace(full_said, true) {
            log::error!(
                "the glyph atlas ({ATLAS_SIZE}px) is full: glyphs not yet drawn will be missing \
                 until the text size next changes"
            );
        }
        return None;
    };
    Some((
        num::u32_from_i32(alloc.rectangle.min.x) + 1,
        num::u32_from_i32(alloc.rectangle.min.y) + 1,
    ))
}

/// Copy a glyph's pixels (`data`, four bytes each, `size` wide and
/// tall) into the atlas texture with its top-left corner at `at`.
fn upload(
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    at: (u32, u32),
    size: (i32, i32),
    data: &[u8],
) {
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d {
                x: at.0,
                y: at.1,
                z: 0,
            },
            aspect: wgpu::TextureAspect::All,
        },
        data,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(num::u32_from_i32(size.0) * BYTES_PER_PIXEL),
            rows_per_image: None,
        },
        wgpu::Extent3d {
            width: num::u32_from_i32(size.0),
            height: num::u32_from_i32(size.1),
            depth_or_array_layers: 1,
        },
    );
}

/// Shape a single character in the given style to get its cosmic-text
/// cache key. Called at most once per (char, style) pair.
fn cache_key_for_char(atlas: &mut GlyphAtlas, ch: char, style: GlyphStyle) -> Option<CacheKey> {
    let metrics = Metrics::new(atlas.font_size, atlas.font_size);
    let mut buffer = Buffer::new(&mut atlas.font_system, metrics);
    let mut attrs = Attrs::new().family(Family::Name(&atlas.font_family));
    if style.is_bold() {
        attrs = attrs.weight(Weight::BOLD);
    }
    if style.is_italic() {
        attrs = attrs.style(Style::Italic);
    }
    buffer.set_text(
        &mut atlas.font_system,
        &ch.to_string(),
        &attrs,
        cosmic_text::Shaping::Advanced,
        None,
    );
    buffer.shape_until_scroll(&mut atlas.font_system, false);

    buffer
        .layout_runs()
        .next()?
        .glyphs
        .first()
        .map(|g| g.physical((0.0, 0.0), 1.0).cache_key)
}

/// Pre-rasterize printable ASCII (32-126) in all four styles to avoid
/// first-frame hitches. Missing glyphs stay as `NULL_REGION`.
pub(crate) fn preload_ascii(atlas: &mut GlyphAtlas, queue: &wgpu::Queue) {
    for style in GlyphStyle::ALL {
        for code in ASCII_RANGE {
            if let Some(ch) = char::from_u32(code)
                && let Some(region) = rasterize(atlas, queue, ch, style)
            {
                let slot = usize::try_from(code)
                    .ok()
                    .and_then(|at| style.slot_mut(&mut atlas.ascii_regions).get_mut(at));
                if let Some(slot) = slot {
                    *slot = region;
                } else {
                    log::error!(
                        "character {code} is outside the list of {ASCII_COUNT} ASCII glyphs: \
                         it is not kept, and will be drawn blank"
                    );
                }
            }
        }
    }
    log::info!("Pre-rasterized ASCII glyphs (regular/bold/italic/bold-italic)");
}

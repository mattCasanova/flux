//! A rasterized glyph as the atlas keeps it, four bytes a pixel.
//!
//! A mask (any glyph drawn in the text's color) is white with its
//! coverage as alpha; the shader reads only the alpha.
//!
//! A color glyph (an emoji) is kept with its color already
//! multiplied by its alpha. The rasterizer gives the two kinds of
//! color glyph differently: one built of colored outlines (a COLR
//! font, such as Noto Color Emoji) comes multiplied, its layers
//! laid over an empty picture; one kept as a bitmap (Apple Color
//! Emoji) comes as the font's PNG has it, not multiplied. The atlas
//! holds one form, and the multiplied one is the form the sampler
//! can mix: half way between a yellow pixel and the empty one beside
//! the glyph is yellow at half strength, not half the yellow at half
//! the alpha.

use std::borrow::Cow;

use cosmic_text::{SwashContent, SwashImage};
use flux_types::num;

use super::texture::BYTES_PER_PIXEL;

/// `image` as the atlas keeps it. None for a kind Flux never asks
/// for (a subpixel mask), or for pixels that are not as many as the
/// glyph's size says.
pub(super) fn for_atlas(image: &SwashImage) -> Option<Cow<'_, [u8]>> {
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
        SwashContent::Color if image.data.len() == area * bytes => {
            Some(multiplied(&image.data, comes_multiplied(image)))
        }
        SwashContent::Mask | SwashContent::Color | SwashContent::SubpixelMask => None,
    }
}

/// Whether the rasterizer gave this color glyph with its color
/// already multiplied by its alpha: see the top of this file.
///
/// The rasterizer says which kind the glyph is in `image.source`,
/// whose type Flux cannot name (it belongs to a package Flux uses
/// only through `cosmic-text`), so the kind is read from how the
/// value prints. A kind this does not know is taken as a bitmap and
/// said in the log.
fn comes_multiplied(image: &SwashImage) -> bool {
    let source = format!("{:?}", image.source);
    multiplied_by_source(&source).unwrap_or_else(|| {
        log::error!(
            "a color glyph came from {source}, which is neither colored outlines nor a color \
             bitmap: its color is taken as not multiplied by its alpha, and its edges may be dark"
        );
        false
    })
}

/// Whether a color glyph from the source that prints as `source`
/// comes multiplied; None for a source no color glyph comes from.
fn multiplied_by_source(source: &str) -> Option<bool> {
    if source.starts_with("ColorOutline") {
        Some(true)
    } else if source.starts_with("ColorBitmap") {
        Some(false)
    } else {
        None
    }
}

/// `pixels` (red, green, blue, alpha, a byte each) with each color
/// multiplied by its alpha: as they are if they `already` are.
fn multiplied(pixels: &[u8], already: bool) -> Cow<'_, [u8]> {
    if already {
        return Cow::Borrowed(pixels);
    }
    let scaled = |color: u8, alpha: u8| {
        let product = u16::from(color) * u16::from(alpha);
        // To the nearest of 255 steps; never more than `alpha`.
        u8::try_from((product + 127) / 255).unwrap_or_else(|_| {
            log::error!("{color} times {alpha} over 255 is more than a byte: 255 is used");
            u8::MAX
        })
    };
    Cow::Owned(
        pixels
            .chunks_exact(4)
            .flat_map(|pixel| match *pixel {
                [red, green, blue, alpha] => [
                    scaled(red, alpha),
                    scaled(green, alpha),
                    scaled(blue, alpha),
                    alpha,
                ],
                // `chunks_exact(4)` gives nothing else.
                _ => [0; 4],
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Pixels that are not multiplied are: opaque ones stay as they
    /// are, clear ones lose their color, and one in between has each
    /// color at its alpha's share, to the nearest step.
    #[test]
    fn a_bitmaps_color_is_multiplied_by_its_alpha() {
        let straight = [
            [255, 200, 0, 255],
            [255, 200, 0, 128],
            [255, 200, 10, 0],
            [10, 20, 30, 51],
            [255, 255, 255, 1],
        ];
        let want = [
            [255, 200, 0, 255],
            [128, 100, 0, 128],
            [0, 0, 0, 0],
            [2, 4, 6, 51],
            [1, 1, 1, 1],
        ];
        let got = multiplied(straight.as_flattened(), false);
        assert_eq!(&*got, want.as_flattened());
        // No color is ever more than its alpha.
        let every: Vec<u8> = (0..=255u8)
            .flat_map(|alpha| [255, 255, 255, alpha])
            .collect();
        let got = multiplied(&every, false);
        assert!(got.chunks_exact(4).all(|pixel| pixel[0] == pixel[3]));
    }

    /// Pixels that come multiplied (a glyph of colored outlines: a
    /// half-covered yellow edge is half the yellow at half alpha)
    /// are kept as they are, not multiplied a second time.
    #[test]
    fn colored_outlines_are_kept_as_they_come() {
        let outlines = [[127, 100, 0, 127], [254, 200, 0, 254], [0, 0, 0, 0]];
        let got = multiplied(outlines.as_flattened(), true);
        assert_eq!(&*got, outlines.as_flattened());
        assert!(matches!(got, Cow::Borrowed(_)), "not copied");
    }

    /// The two sources a color glyph comes from, as the rasterizer
    /// prints them, and one it does not come from.
    #[test]
    fn the_source_says_whether_the_color_comes_multiplied() {
        assert_eq!(multiplied_by_source("ColorOutline(0)"), Some(true));
        assert_eq!(multiplied_by_source("ColorBitmap(BestFit)"), Some(false));
        assert_eq!(multiplied_by_source("Outline"), None);
        assert_eq!(multiplied_by_source("Bitmap(BestFit)"), None);
    }
}

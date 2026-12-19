use std::borrow::Cow;

use cosmic_text::{SwashContent, SwashImage};

use crate::constants::BYTES_PER_PIXEL;
use flux_math::num::usize_from_u32;

// A color glyph is kept with each color already multiplied by its alpha:
// the form the GPU can blend and sample between. The rasterizer gives
// it that way for a glyph built of colored outlines (a COLR font, such
// as Noto Color Emoji), but as the font's own PNG has it, not
// multiplied, for one kept as a bitmap (Apple Color Emoji).
//
// None for a kind Flux never asks for (a subpixel mask), or pixels that
// are not as many as the glyph's size says.
pub(crate) fn for_atlas(image: &SwashImage) -> Option<Cow<'_, [u8]>> {
    let area = usize_from_u32(image.placement.width) * usize_from_u32(image.placement.height);
    let bytes = usize_from_u32(BYTES_PER_PIXEL);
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

// The rasterizer names its source in a type Flux cannot name (it is
// swash's, reached only through cosmic-text), so the kind is read from
// how the value prints.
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

fn multiplied_by_source(source: &str) -> Option<bool> {
    if source.starts_with("ColorOutline") {
        Some(true)
    } else if source.starts_with("ColorBitmap") {
        Some(false)
    } else {
        None
    }
}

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
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|&[red, green, blue, alpha]| {
                [
                    scaled(red, alpha),
                    scaled(green, alpha),
                    scaled(blue, alpha),
                    alpha,
                ]
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use std::borrow::Cow;

    use super::{multiplied, multiplied_by_source};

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
        assert_eq!(
            &*multiplied(straight.as_flattened(), false),
            want.as_flattened()
        );
    }

    #[test]
    fn no_color_is_ever_more_than_its_alpha() {
        let every: Vec<u8> = (0..=255_u8)
            .flat_map(|alpha| [255, 255, 255, alpha])
            .collect();
        let got = multiplied(&every, false);
        assert!(
            got.as_chunks::<4>()
                .0
                .iter()
                .all(|pixel| pixel[0] == pixel[3])
        );
    }

    #[test]
    fn colored_outlines_are_kept_as_they_come() {
        let outlines = [[127, 100, 0, 127], [254, 200, 0, 254], [0, 0, 0, 0]];
        let got = multiplied(outlines.as_flattened(), true);
        assert_eq!(&*got, outlines.as_flattened());
        assert!(matches!(got, Cow::Borrowed(_)), "not copied");
    }

    #[test]
    fn the_source_says_whether_the_color_comes_multiplied() {
        assert_eq!(multiplied_by_source("ColorOutline(0)"), Some(true));
        assert_eq!(multiplied_by_source("ColorBitmap(BestFit)"), Some(false));
        assert_eq!(multiplied_by_source("Outline"), None);
        assert_eq!(multiplied_by_source("Bitmap(BestFit)"), None);
    }
}

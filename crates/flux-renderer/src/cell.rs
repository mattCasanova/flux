use std::cell::Cell;

use flux_font::CellSize;
use flux_math::num::{f32_from_u32, whole_pixels};
use flux_math::{PixelSize, Scale};

use crate::constants::{CELLS_KEPT, FALLBACK_ADVANCE};
use crate::glyphs::Glyphs;

// The terminal's cell, a whole number of pixels each way: the old
// Flux's was the font's own advance, a fraction of a pixel wide, and
// its columns were of unequal widths and its lines and boxes had
// seams for it.
#[derive(Debug, Default)]
pub(crate) struct Cells {
    // Views ask at every layout, and the answer changes only with the
    // size asked for or the scale. One frame asks of more than one
    // size (the terminal's, and that of words set in its face around
    // it), so the last few are kept and not the last alone: with one,
    // every frame measured twice and wrote two lines to the log.
    kept: Cell<[Option<(Asked, PixelSize)>; CELLS_KEPT]>,
}

// Each as its bits, so two are the same only when nothing differs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Asked {
    size: u32,
    scale: u32,
}

impl Cells {
    pub(crate) fn of(&self, glyphs: &mut Glyphs, size: f32, scale: Scale) -> CellSize {
        in_points(self.pixels(glyphs, size, scale), scale)
    }

    pub(crate) fn pixels(&self, glyphs: &mut Glyphs, size: f32, scale: Scale) -> PixelSize {
        let asked = Asked {
            size: size.to_bits(),
            scale: scale.0.to_bits(),
        };
        let kept = self.kept.get();
        if let Some((_, pixels)) = kept.iter().flatten().find(|(was, _)| *was == asked) {
            return *pixels;
        }
        let pixels = measure(glyphs, size, scale);
        // The newest first, and the oldest let go.
        let mut next = [None; CELLS_KEPT];
        let newest = std::iter::once(Some((asked, pixels))).chain(kept);
        for (slot, held) in next.iter_mut().zip(newest) {
            *slot = held;
        }
        self.kept.set(next);
        pixels
    }
}

fn measure(glyphs: &mut Glyphs, size: f32, scale: Scale) -> PixelSize {
    let line_spacing = glyphs.mono_line_spacing();
    let pixels = whole(
        glyphs.mono_advance(size, scale),
        scale.pixels(size),
        line_spacing,
    );
    let points = in_points(pixels, scale);
    log::info!(
        "the terminal's cell is {} by {} pixels, {} by {} points: {:?} at {size} points, lines \
         {line_spacing} times that apart, scale {}",
        pixels.width,
        pixels.height,
        points.width,
        points.height,
        glyphs.mono_family(),
        scale.0,
    );
    pixels
}

// A cell's rows of pixels, and so the line box of text in the
// terminal's face (`glyphs.rs`): one rule for both, so a glyph's line
// is its cell.
pub(crate) fn height(pixel_size: f32, line_spacing: f32) -> u32 {
    whole_pixels(pixel_size * line_spacing).max(1)
}

// The width to the nearest pixel, not up or down: the nearest keeps
// the letters as far apart as the font means them, as near as can be.
// Never less than a pixel either way, so nothing that counts cells
// divides by nothing.
fn whole(advance: Option<f32>, pixel_size: f32, line_spacing: f32) -> PixelSize {
    let advance = advance.unwrap_or_else(|| {
        log::error!(
            "no font gave a letter's width at {pixel_size} pixels: the terminal's cell is \
             {FALLBACK_ADVANCE} of that wide"
        );
        pixel_size * FALLBACK_ADVANCE
    });
    PixelSize {
        width: whole_pixels(advance).max(1),
        height: height(pixel_size, line_spacing),
    }
}

const fn in_points(pixels: PixelSize, scale: Scale) -> CellSize {
    CellSize {
        width: scale.points(f32_from_u32(pixels.width)),
        height: scale.points(f32_from_u32(pixels.height)),
    }
}

#[cfg(test)]
mod tests {
    use flux_font::TerminalFace;
    use flux_math::{PixelSize, Scale};
    use flux_testlog::{at, logged};
    use log::Level;

    use super::{Cells, height, whole};
    use crate::glyphs::Glyphs;

    // Menlo's: 1233 of its 2048 units.
    const ADVANCE: f32 = 1233.0 / 2048.0;
    const MENLO: TerminalFace<'static> = TerminalFace {
        family: "Menlo",
        line_spacing: 1.2,
    };

    const fn pixels(width: u32, height: u32) -> PixelSize {
        PixelSize { width, height }
    }

    fn whole_at(scale: f32) -> PixelSize {
        let pixel_size = 14.0 * scale;
        whole(Some(ADVANCE * pixel_size), pixel_size, 1.2)
    }

    // 8.43 goes down and 12.64 up: a build that always went one way
    // fails one of them.
    #[test]
    fn a_cell_is_the_font_s_advance_and_its_line_each_to_the_nearest_pixel() {
        assert_eq!(whole_at(1.0), pixels(8, 17));
        assert_eq!(whole_at(1.5), pixels(13, 25));
        assert_eq!(whole_at(2.0), pixels(17, 34));
    }

    #[test]
    fn a_cell_is_never_less_than_a_pixel_either_way() {
        assert_eq!(whole(Some(0.2), 0.4, 0.5), pixels(1, 1));
        assert_eq!(whole(Some(f32::NAN), f32::NAN, 1.2), pixels(1, 1));
    }

    #[test]
    fn with_no_advance_a_cell_is_six_tenths_of_its_text_wide_and_the_log_says_so() {
        let (cell, lines) = logged(|| whole(None, 20.0, 1.2));
        assert_eq!(cell, pixels(12, 24));
        assert_eq!(
            lines,
            [(
                Level::Error,
                "no font gave a letter's width at 20 pixels: the terminal's cell is 0.6 of that \
                 wide"
                    .to_owned()
            )]
        );
    }

    #[test]
    fn a_cell_s_rows_are_its_text_s_size_times_the_line_spacing_to_the_nearest_pixel() {
        assert_eq!(height(14.0, 1.2), 17);
        assert_eq!(height(21.0, 1.2), 25);
        assert_eq!(height(28.0, 2.0), 56);
        assert_eq!(height(0.4, 0.5), 1);
    }

    fn is_whole(value: f32) -> bool {
        (value - value.round()).abs() < 1e-3
    }

    // Reads the system's fonts: in whichever monospace font stands in
    // where Menlo is not installed, a cell is whole pixels.
    #[test]
    fn a_cell_is_whole_pixels_at_every_scale_and_a_new_scale_gives_a_new_cell() {
        let mut glyphs = Glyphs::new(MENLO);
        let cells = Cells::default();
        let mut heights = Vec::new();
        for scale in [1.0, 1.5, 2.0] {
            let cell = cells.of(&mut glyphs, 14.0, Scale(scale));
            assert!(is_whole(cell.width * scale), "{cell:?} at {scale}");
            assert!(is_whole(cell.height * scale), "{cell:?} at {scale}");
            assert!(cell.width * scale >= 1.0, "{cell:?} at {scale}");
            heights.push((cell.height * scale).round());
        }
        assert_eq!(heights, [17.0, 25.0, 34.0]);
    }

    // A frame asks of the terminal's size and of the words' around it,
    // turn about: a build that kept the last alone measures every time.
    #[test]
    fn two_sizes_asked_turn_about_are_each_measured_once() {
        let mut glyphs = Glyphs::new(MENLO);
        let cells = Cells::default();
        let ((), lines) = logged(|| {
            for _ in 0_u8..3 {
                let terminal = cells.of(&mut glyphs, 14.0, Scale(1.0));
                let words = cells.of(&mut glyphs, 13.0, Scale(1.0));
                assert_ne!(terminal, words);
            }
        });
        assert_eq!(at(&lines, Level::Info).len(), 2, "{lines:?}");
    }

    // More sizes than are kept, and then the first again: it was let
    // go, and is measured anew to the same answer.
    #[test]
    fn the_size_asked_longest_ago_is_let_go_and_measured_again() {
        let mut glyphs = Glyphs::new(MENLO);
        let cells = Cells::default();
        let first = cells.of(&mut glyphs, 10.0, Scale(1.0));
        let ((), lines) = logged(|| {
            for size in [11.0, 12.0, 13.0, 14.0] {
                let _other = cells.of(&mut glyphs, size, Scale(1.0));
            }
            assert_eq!(
                cells.of(&mut glyphs, 14.0, Scale(1.0)),
                cells.of(&mut glyphs, 14.0, Scale(1.0))
            );
            assert_eq!(cells.of(&mut glyphs, 10.0, Scale(1.0)), first);
        });
        assert_eq!(at(&lines, Level::Info).len(), 5, "{lines:?}");
    }

    #[test]
    fn a_cell_is_measured_once_until_the_size_or_the_scale_changes() {
        let mut glyphs = Glyphs::new(MENLO);
        let cells = Cells::default();
        let ((), lines) = logged(|| {
            let first = cells.of(&mut glyphs, 14.0, Scale(2.0));
            assert_eq!(cells.of(&mut glyphs, 14.0, Scale(2.0)), first);
            let _at_another_scale = cells.of(&mut glyphs, 14.0, Scale(1.0));
            let _at_another_size = cells.of(&mut glyphs, 15.0, Scale(1.0));
        });
        let measured: Vec<&str> = at(&lines, Level::Info)
            .into_iter()
            .filter(|line| line.starts_with("the terminal's cell is "))
            .collect();
        assert_eq!(measured.len(), 3, "{lines:?}");
        let family = glyphs.mono_family();
        let first = measured[0];
        assert!(first.contains(" by 34 pixels, "), "{first}");
        assert!(first.contains(" by 17 points: "), "{first}");
        assert!(
            first.ends_with(&format!(
                ": {family:?} at 14 points, lines 1.2 times that apart, scale 2"
            )),
            "{first}"
        );
    }
}

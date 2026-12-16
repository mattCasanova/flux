//! Color emoji in a pane: drawn, in their own colors, two cells wide.

use super::cells::{CURSOR, INK, PAPER, cell, cells_box, paper_grid, renderer_with_cursor, view};
use super::pixels::{close, ink_in, rgba};
use flux_renderer::{CursorStyle, Frame, Renderer};
use flux_types::{CellFlags, Color, TerminalGrid, num};

/// A grid with the smiling face U+1F642 at row 1, columns 2 and 3.
fn face_grid(flags: CellFlags) -> TerminalGrid {
    let mut grid = paper_grid();
    grid.set(1, 2, cell('\u{1F642}', flags | CellFlags::WIDE_CHAR));
    grid.set(1, 3, cell(' ', flags | CellFlags::WIDE_SPACER));
    grid
}

/// How many pixels of the cell (`col`, row 1) are the yellow of the
/// face: much red, much green, little blue. Neither the text's
/// color (green), the background's (red) nor the cursor's (blue)
/// counts.
fn yellow_in(renderer: &Renderer, frame: &Frame, col: usize) -> usize {
    let ([x, y], [w, h]) = cells_box(renderer, col, 1, 1);
    let across = num::u32_from_f32(x.ceil())..num::u32_from_f32((x + w).floor());
    let down = num::u32_from_f32(y.ceil())..num::u32_from_f32((y + h).floor());
    down.flat_map(|py| across.clone().map(move |px| (px, py)))
        .filter(|&(px, py)| {
            let [red, green, blue, _] = frame.pixel(px, py);
            red > 200 && green > 150 && blue < 120
        })
        .count()
}

/// Whether any pixel of the frame is `color`.
fn anywhere(frame: &Frame, color: Color) -> bool {
    (0..frame.height).any(|y| (0..frame.width).any(|x| close(frame.pixel(x, y), rgba(color))))
}

/// A color emoji is drawn, in its own colors and not the text's, in
/// both its cells. (It used to draw nothing: the atlas held one
/// channel and a color glyph was left out.)
#[test]
fn a_color_emoji_is_drawn_in_its_own_colors_two_cells_wide() {
    let Some(mut renderer) = renderer_with_cursor() else {
        return;
    };
    renderer.set_pane_grid(1, &face_grid(CellFlags::empty()), view(false));
    let frame = renderer.capture().unwrap();
    let (left, one) = cells_box(&renderer, 2, 1, 1);
    let (right, _) = cells_box(&renderer, 3, 1, 1);
    assert!(ink_in(&frame, left, one, PAPER), "the left half");
    assert!(ink_in(&frame, right, one, PAPER), "the right half");
    // The face is as wide as the text is high, like any wide
    // character: most of its first cell and part of its second.
    let area = num::usize_from_f32(one[0] * one[1]);
    let (first, second) = (
        yellow_in(&renderer, &frame, 2),
        yellow_in(&renderer, &frame, 3),
    );
    assert!(first * 4 > area, "the first cell: {first} of {area}");
    assert!(second * 8 > area, "the second cell: {second} of {area}");
    assert!(!anywhere(&frame, INK), "not in the text's color");
    // The cells beside it hold nothing of it.
    let (before, _) = cells_box(&renderer, 1, 1, 1);
    let (after, _) = cells_box(&renderer, 4, 1, 1);
    assert!(!ink_in(&frame, before, one, PAPER), "the cell before");
    assert!(!ink_in(&frame, after, one, PAPER), "the cell after");
}

/// Under the block cursor, and bold, italic or dim, the emoji keeps
/// its own colors: it has no text color to invert or weaken.
#[test]
fn a_color_emoji_keeps_its_colors_under_the_cursor_and_in_every_style() {
    let Some(mut renderer) = renderer_with_cursor() else {
        return;
    };
    let plain = {
        renderer.set_pane_grid(1, &face_grid(CellFlags::empty()), view(false));
        let frame = renderer.capture().unwrap();
        yellow_in(&renderer, &frame, 2)
    };
    assert!(plain > 0, "the plain face is yellow");
    for flags in [CellFlags::BOLD, CellFlags::ITALIC, CellFlags::DIM] {
        renderer.set_pane_grid(1, &face_grid(flags), view(false));
        let frame = renderer.capture().unwrap();
        assert_eq!(yellow_in(&renderer, &frame, 2), plain, "{flags:?}");
    }
    let mut grid = face_grid(CellFlags::empty());
    grid.cursor = Some((2, 1));
    renderer.set_cursor(CursorStyle::Block, true);
    renderer.set_pane_grid(1, &grid, view(true));
    let frame = renderer.capture().unwrap();
    assert_eq!(yellow_in(&renderer, &frame, 2), plain, "under the cursor");
    let (corner, _) = cells_box(&renderer, 2, 1, 1);
    let at = [corner[0] + 1.0, corner[1] + 1.0].map(num::u32_from_f32);
    assert!(
        close(frame.pixel(at[0], at[1]), rgba(CURSOR)),
        "on the block"
    );
}

/// A picture of a glyph as the font gives it: where its top-left
/// corner goes from the cell's (right, and up from the baseline),
/// its size, and its pixels, four bytes each.
#[cfg(test)]
struct Picture {
    left: f32,
    top: f32,
    wide: u32,
    high: u32,
    data: Vec<u8>,
}

#[cfg(test)]
impl Picture {
    /// The smiling face at the tests' size. Apple Color Emoji keeps
    /// a bitmap, whose color is not multiplied by its alpha.
    fn of_the_face() -> Self {
        use cosmic_text::{Attrs, Buffer, Family, FontSystem, Metrics, Shaping, SwashCache};
        let mut fonts = FontSystem::new();
        let mut buffer = Buffer::new(&mut fonts, Metrics::new(20.0, 20.0));
        let attrs = Attrs::new().family(Family::Name("Menlo"));
        buffer.set_text(&mut fonts, "\u{1F642}", &attrs, Shaping::Advanced, None);
        buffer.shape_until_scroll(&mut fonts, false);
        let run = buffer.layout_runs().next().expect("a line");
        let key = run.glyphs[0].physical((0.0, 0.0), 1.0).cache_key;
        let image = SwashCache::new()
            .get_image_uncached(&mut fonts, key)
            .expect("a picture of the face");
        Self {
            left: num::f32_from_i32(image.placement.left),
            top: num::f32_from_i32(image.placement.top),
            wide: image.placement.width,
            high: image.placement.height,
            data: image.data,
        }
    }

    /// The pixel at (`x`, `y`): its color times its alpha, and its
    /// alpha. Nothing at all outside the picture.
    fn texel(&self, x: f32, y: f32) -> [f32; 4] {
        let inside = x >= 0.0
            && y >= 0.0
            && x < num::f32_from_u32(self.wide)
            && y < num::f32_from_u32(self.high);
        if !inside {
            return [0.0; 4];
        }
        let at =
            (num::usize_from_f32(y) * num::usize_from_u32(self.wide) + num::usize_from_f32(x)) * 4;
        let alpha = f32::from(self.data[at + 3]) / 255.0;
        let part = |byte: u8| f32::from(byte) / 255.0 * alpha;
        [
            part(self.data[at]),
            part(self.data[at + 1]),
            part(self.data[at + 2]),
            alpha,
        ]
    }

    /// What a screen pixel shows of the picture when the picture's
    /// corner is (`u`, `v`) pixels up and left of the pixel's: the
    /// four pixels of the picture round that place, each by how near
    /// it is, as the GPU's sampler mixes them.
    fn sampled(&self, u: f32, v: f32) -> [f32; 4] {
        let (x, y) = (u.floor(), v.floor());
        let (fx, fy) = (u - x, v - y);
        let mut mixed = [0.0; 4];
        for (dx, dy, weight) in [
            (0.0, 0.0, (1.0 - fx) * (1.0 - fy)),
            (1.0, 0.0, fx * (1.0 - fy)),
            (0.0, 1.0, (1.0 - fx) * fy),
            (1.0, 1.0, fx * fy),
        ] {
            for (sum, part) in mixed.iter_mut().zip(self.texel(x + dx, y + dy)) {
                *sum += part * weight;
            }
        }
        mixed
    }
}

/// A color glyph is mixed with what is behind it by its alpha: on
/// the cell's own color and on the block cursor, and drawn half a
/// pixel across as well as on whole pixels. Every pixel of the face
/// is what the font's picture gives, within 2 in 255. (Between two
/// pixels an edge was darker than that: the atlas kept color and
/// alpha apart, so a pixel half way to the empty one beside the
/// glyph had half the color at half the alpha, which is the color
/// at a quarter strength.)
#[test]
fn a_color_emoji_mixes_with_what_is_behind_it_by_its_alpha() {
    let Some(mut renderer) = renderer_with_cursor() else {
        return;
    };
    let metrics = renderer.cell_metrics();
    let face = Picture::of_the_face();
    let not_multiplied = |pixel: &[u8]| pixel[0] > pixel[3];
    assert!(
        face.data.chunks_exact(4).any(not_multiplied),
        "this font's picture comes with its color not multiplied by its alpha"
    );
    let mut grid = face_grid(CellFlags::empty());
    grid.cursor = Some((2, 1));
    renderer.set_cursor(CursorStyle::Block, true);
    let mut soft = 0;
    for (behind, cursor, shift) in [
        (PAPER, false, 0.0),
        (PAPER, false, 0.5),
        (CURSOR, true, 0.0),
        (CURSOR, true, 0.5),
    ] {
        let mut view = view(cursor);
        view.origin = [shift, 0.0];
        renderer.set_pane_grid(1, &grid, view);
        let frame = renderer.capture().unwrap();
        // The picture's corner on screen, as the renderer places it.
        let corner_x = shift + 2.0 * metrics.width + face.left;
        let corner_y = metrics.height + metrics.baseline_offset - face.top;
        let across = num::u32_from_f32(corner_x.ceil())
            ..num::u32_from_f32(corner_x + num::f32_from_u32(face.wide));
        let rows = num::u32_from_f32(corner_y.ceil())
            ..num::u32_from_f32(corner_y + num::f32_from_u32(face.high));
        for (px, py) in rows.flat_map(|py| across.clone().map(move |px| (px, py))) {
            let [red, green, blue, alpha] = face.sampled(
                num::f32_from_u32(px) - corner_x,
                num::f32_from_u32(py) - corner_y,
            );
            let want = [(red, behind.r), (green, behind.g), (blue, behind.b)]
                .map(|(ink, behind)| ((ink + behind * (1.0 - alpha)) * 255.0).round());
            let [r, g, b, _] = frame.pixel(px, py);
            let off = [r, g, b]
                .iter()
                .zip(want)
                .map(|(got, want)| (f32::from(*got) - want).abs())
                .fold(0.0, f32::max);
            assert!(
                off <= 2.0,
                "pixel ({px}, {py}), alpha {alpha}, shifted {shift}, cursor {cursor}: \
                 {:?}, not {want:?}",
                [r, g, b]
            );
            soft += usize::from(alpha > 0.2 && alpha < 0.8);
        }
    }
    assert!(soft > 40, "the face has soft edges to test: {soft}");
}

/// A cell whose character has more code points after it is drawn as
/// the whole of them: a red heart with the selector that asks for
/// the emoji is the color one, where the heart alone is drawn in
/// the text's color; an `e` with a combining accent has the accent
/// above it. (The code points after the first were not drawn.)
#[test]
fn a_cell_of_several_code_points_is_drawn_whole() {
    let Some(mut renderer) = renderer_with_cursor() else {
        return;
    };
    let mut draw = |character: char, more: &[char]| {
        let mut grid = paper_grid();
        grid.set(1, 2, cell(character, CellFlags::empty()));
        grid.join(1, 2, more);
        renderer.set_pane_grid(1, &grid, view(false));
        renderer.capture().unwrap()
    };
    // Pixels of the two cells from column 2 that `is` holds for.
    let count = |frame: &Frame, is: fn([u8; 4]) -> bool| {
        (24..48)
            .flat_map(|y| (24..48).map(move |x| (x, y)))
            .filter(|&(x, y)| is(frame.pixel(x, y)))
            .count()
    };
    let heart_red: fn([u8; 4]) -> bool = |[r, g, _, _]| r > 230 && g < 100;
    let ink: fn([u8; 4]) -> bool = |pixel| close(pixel, rgba(INK));
    let plain = draw('\u{2764}', &[]);
    let emoji = draw('\u{2764}', &['\u{fe0f}']);
    assert!(
        count(&plain, ink) > 20,
        "the plain heart is in the text's color"
    );
    assert_eq!(count(&plain, heart_red), 0, "and not red");
    assert!(count(&emoji, heart_red) > 40, "the emoji heart is red");
    assert_eq!(count(&emoji, ink), 0, "and not in the text's color");

    let bare = draw('e', &[]);
    let accented = draw('e', &['\u{301}']);
    assert!(
        count(&accented, ink) > count(&bare, ink) + 5,
        "the accent is more ink: {} and {}",
        count(&accented, ink),
        count(&bare, ink)
    );
    let (_, bare_top, _, _) = super::pixels::bounds_of(&bare, INK).expect("an e");
    let (_, top, _, _) = super::pixels::bounds_of(&accented, INK).expect("an accented e");
    assert!(
        top + 2 < bare_top,
        "the accent is above the letter: {top}, {bare_top}"
    );
}

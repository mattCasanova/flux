//! Block and box characters drawn by rule: each is a few rectangles
//! of whole pixels inside its cell's span, so neighbours meet with no
//! seam at any font, size, line height, origin or screen scale. The
//! font's own pictures of them are the size of its ink, not of the
//! cell: they leave a gap between rows and a soft column between
//! cells.
//!
//! Drawn here: every block element (U+2580 to U+259F) and the box
//! drawing lines (U+2500 to U+257F) but the three diagonals.
//!
//! - Eighths, halves and quadrants are cut from the span by the one
//!   truncating [`cut`], so `▀` meets `▄` and `▌` meets `▐` at every
//!   span. A piece never vanishes: one the cut leaves no pixel keeps
//!   the pixel it starts on ([`piece`]). That bites only below a span
//!   of 8 pixels, and from 4 to 7 only for the first eighth (`▏`,
//!   `▔`), which then meets the next one.
//! - A line is one band across the span, `light` pixels thick (a
//!   heavy one twice that), placed by [`band`], and it runs to the
//!   span's edge, so the line of the next cell meets it. A double
//!   line is two light strokes with a light gap between. A dashed line
//!   is cut into its dashes by the same `piece`, counted from the far
//!   end, so no dash starts on the cell's near edge and the gap
//!   between two cells' dashes holds at a near tie.
//! - The shades (`░▒▓`) are one rectangle over the span at a share of
//!   the text color: a quarter, a half, three quarters.
//! - The rounded corners (`╭╮╯╰`) are drawn square. They meet the
//!   lines drawn here, which the font's arcs do not; a true arc needs
//!   a shape the shader does not have.
//!
//! A selected cell, or a search match, lays its tint over the text
//! color of these shapes as it does over the background (`output`'s
//! `ruled_ink`): a selected `█`, which covers its whole cell, shows
//! the selection, and a selected shade is its share of the tinted
//! text color over the tinted background. Under a block cursor the
//! cursor's colors win, as they do for any glyph.
//!
//! Left to the font: the diagonals (U+2571 to U+2573), Powerline,
//! braille, sextants and octants; a cell of more than one code point
//! (a block with a variation selector); and these characters in the
//! chrome's own text (the input bar, the find bar, the sticky header),
//! which has no cell to snap to.
//!
//! Accepted:
//! - the lines under and through text stay on the cell's own
//!   rectangle, not the snapped one;
//! - a heavy and a light stroke are a pixel off center from each other
//!   at some sizes, and a dash is a pixel longer or shorter as the
//!   span is;
//! - below a span of 8 the first eighth is as wide as the second, and
//!   in a cell of a few pixels a double line's stroke may find no room
//!   and is left out;
//! - in a cell under 8 pixels wide whose far edge is a near tie, `▕`
//!   can cover no pixel: Menlo at 11 px, a pane at x = 8, column 101,
//!   where the span counts 7 pixels and the GPU gives the cell 6, the
//!   seventh, `▕`'s, to the next cell;
//! - a block cursor on a lone `█` paints the cell whole in the
//!   cursor's text color, which the default theme makes the
//!   background's, so the cursor shows as no block at all;
//! - bold and italic do not change a character drawn here;
//! - a shade is opaque: in a window that let the desktop show through
//!   (Flux has none), it would cover what its background lets through.
//!
//! Nothing here knows the GPU: a character, a span and a thickness in,
//! rectangles out. The span of whole pixels is for measuring only: the
//! cuts, the bands and the thickness are counted on it. Where a shape
//! reaches the span's edge, `snap` draws that side on the cell's own
//! edge, the very number its background is drawn with. The GPU rounds
//! a corner to its own grid of fractions of a pixel before it decides
//! which pixels a rectangle covers, so only the same number is sure to
//! get the same pixels.

mod blocks;
mod lines;
mod table;
#[cfg(test)]
mod tests;

/// A rectangle of whole pixels inside a span, counted from the span's
/// top-left pixel (`right` and `bottom` are not in it), and how much
/// of the text color it is drawn in: 1, or a shade's share.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Shape {
    pub(super) left: u32,
    pub(super) right: u32,
    pub(super) top: u32,
    pub(super) bottom: u32,
    pub(super) share: f32,
}

/// The most rectangles a character is drawn with: `╬`, two strokes on
/// each of its four arms.
const MOST_SHAPES: usize = 8;

/// The rectangles of one character; the slots it does not use are
/// empty.
pub(super) type Shapes = [Option<Shape>; MOST_SHAPES];

/// A run of whole pixels along one side of a span: from the first,
/// up to and not including the second.
type Run = [u32; 2];

/// Whether the rules may draw `character`: a box drawing or block
/// character. One compare, made before anything is measured, so a
/// letter costs no more than that; [`shapes`] has the last word.
pub(super) const fn may_draw(character: char) -> bool {
    matches!(character, '\u{2500}'..='\u{259f}')
}

/// The shapes of `character` in a span of `span` (width, height)
/// pixels, its light lines `light` pixels thick. `None` when the rules
/// do not draw it: the font does.
pub(super) fn shapes(character: char, span: [u32; 2], light: u32) -> Option<Shapes> {
    let code = u32::from(character);
    let shapes = match code.checked_sub(blocks::FIRST) {
        Some(index) => blocks::block(index, span)?,
        None => lines::line(code.checked_sub(table::FIRST)?, span, light)?,
    };
    // In a span of a few pixels a stroke can find no room (a double
    // line's stroke, cut short where the other stroke begins): it has
    // no pixels to draw, and is left out.
    Some(shapes.map(|shape| shape.filter(Shape::has_pixels)))
}

impl Shape {
    /// Whether the rectangle covers a pixel at all.
    const fn has_pixels(&self) -> bool {
        self.left < self.right && self.top < self.bottom
    }
}

/// Where piece `i` of `parts` equal pieces of `span` begins (and piece
/// `i - 1` ends), the fraction dropped. Every split of a span (eighths,
/// halves, quadrants, dashes) is made here, so `cut(4, 8, span)` and
/// `cut(1, 2, span)` are the same pixel and the pieces add up to the
/// span with no gap and no overlap.
const fn cut(i: u32, parts: u32, span: u32) -> u32 {
    i * span / parts
}

/// Pieces `from` up to `to` of `parts` equal pieces of `span`, cut by
/// [`cut`], but never empty: a piece the cut leaves no pixel (the
/// first eighth of a span under 8 pixels) keeps the pixel it starts
/// on. Never past the span.
const fn piece(from: u32, to: u32, parts: u32, span: u32) -> Run {
    let start = cut(from, parts, span);
    let end = cut(to, parts, span);
    let end = if end > start { end } else { start + 1 };
    [start, if end < span { end } else { span }]
}

/// A band `thick` pixels wide across the middle of `span`, the spare
/// pixel (if any) after it. Every line across a span of the same width
/// and thickness lies on the same pixels, whatever character it is in,
/// so the line of one cell meets the next one's. Never wider than the
/// span.
const fn band(span: u32, thick: u32) -> Run {
    let start = span.saturating_sub(thick) / 2;
    let end = start + thick;
    [start, if end < span { end } else { span }]
}

/// A rectangle drawn in the full text color: `across` its columns and
/// `down` its rows.
const fn solid(across: Run, down: Run) -> Shape {
    let [left, right] = across;
    let [top, bottom] = down;
    Shape {
        left,
        right,
        top,
        bottom,
        share: 1.0,
    }
}

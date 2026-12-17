//! Shapes: boxes with round corners, borders and soft shadows.
//!
//! Each function returns one instance for the cell shader, which
//! draws it as a shape when `shape` is not all zero (see
//! `resources/shaders/cell.wgsl`). Screens do not call these: they
//! draw through [`super::Canvas`].

use crate::core::CellInstance;
use flux_types::{Color, Rect};

const fn rgba(c: Color) -> [f32; 4] {
    [c.r, c.g, c.b, c.a]
}

/// The line just inside a box's edge: how wide, in pixels, and what
/// color.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Outline {
    pub width: f32,
    pub color: Color,
}

/// The soft shadow a box casts: how far it fades out (`blur`), how
/// far right and down of the box it falls, in pixels, and its color.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Shadow {
    pub blur: f32,
    pub right: f32,
    pub down: f32,
    pub color: Color,
}

/// A plain filled box.
pub(crate) const fn fill(rect: Rect, color: Color) -> CellInstance {
    CellInstance::solid([rect.x, rect.y], [rect.width, rect.height], color)
}

/// A filled box with round corners.
pub(crate) const fn rounded(rect: Rect, radius: f32, color: Color) -> CellInstance {
    CellInstance {
        shape: [radius.max(0.0), 0.0, 0.0, 0.0],
        ..fill(rect, color)
    }
}

/// A box with round corners and `outline` drawn just inside its
/// edge.
pub(crate) fn outlined(
    rect: Rect,
    radius: f32,
    fill_color: Color,
    outline: Outline,
) -> CellInstance {
    let Outline {
        width: border,
        color: line,
    } = outline;
    if border <= 0.0 {
        // No border: the line color must not reach the shader, which
        // would take a square, borderless box for a glyph cell.
        return rounded(rect, radius, fill_color);
    }
    CellInstance {
        fg_color: rgba(line),
        shape: [radius.max(0.0), border, 0.0, 0.0],
        ..fill(rect, fill_color)
    }
}

/// The soft shadow of a box: `rect` is the box that casts it. Draw
/// it before the box. No blur, no shadow.
pub(crate) fn shadow(rect: Rect, radius: f32, shadow: Shadow) -> Option<CellInstance> {
    let Shadow {
        blur,
        right,
        down,
        color,
    } = shadow;
    if blur <= 0.0 {
        return None;
    }
    let grown = Rect::new(
        rect.x + right - blur,
        rect.y + down - blur,
        rect.width + blur * 2.0,
        rect.height + blur * 2.0,
    );
    Some(CellInstance {
        shape: [radius.max(0.0), 0.0, blur, 0.0],
        ..fill(grown, color)
    })
}

/// Halfway between two colors: a fainter mark than either.
pub(crate) fn between(a: Color, b: Color) -> Color {
    Color::new((a.r + b.r) * 0.5, (a.g + b.g) * 0.5, (a.b + b.b) * 0.5, 1.0)
}

/// Whether something can be drawn in `rect`: it is somewhere, and
/// has some width and some height.
pub(crate) fn has_room(rect: Rect) -> bool {
    [rect.x, rect.y, rect.width, rect.height]
        .iter()
        .all(|edge| edge.is_finite())
        && rect.width > 0.0
        && rect.height > 0.0
}

/// Whether the point (`x`, `y`) is inside `rect`.
pub(crate) fn contains(rect: &Rect, x: f32, y: f32) -> bool {
    x >= rect.x && x < rect.x + rect.width && y >= rect.y && y < rect.y + rect.height
}

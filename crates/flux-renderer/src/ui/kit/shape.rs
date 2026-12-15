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

/// A plain filled box.
pub(crate) const fn fill(rect: Rect, color: Color) -> CellInstance {
    CellInstance {
        position: [rect.x, rect.y],
        size: [rect.width, rect.height],
        glyph_uv: [0.0; 4],
        fg_color: rgba(color),
        bg_color: rgba(color),
        shape: [0.0; 4],
    }
}

/// A filled box with round corners.
pub(crate) const fn rounded(rect: Rect, radius: f32, color: Color) -> CellInstance {
    CellInstance {
        shape: [radius.max(0.0), 0.0, 0.0, 0.0],
        ..fill(rect, color)
    }
}

/// A box with round corners and a border `border` pixels wide drawn
/// just inside its edge.
pub(crate) fn outlined(
    rect: Rect,
    radius: f32,
    border: f32,
    fill_color: Color,
    line: Color,
) -> CellInstance {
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

/// The soft shadow of a box: `rect` is the box that casts it, moved
/// by `offset` and faded out over `blur` pixels. Draw it before the
/// box. No blur, no shadow.
pub(crate) fn shadow(
    rect: Rect,
    radius: f32,
    blur: f32,
    offset: (f32, f32),
    color: Color,
) -> Option<CellInstance> {
    if blur <= 0.0 {
        return None;
    }
    let grown = Rect::new(
        rect.x + offset.0 - blur,
        rect.y + offset.1 - blur,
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

/// Whether the point (`x`, `y`) is inside `rect`.
pub(crate) fn contains(rect: &Rect, x: f32, y: f32) -> bool {
    x >= rect.x && x < rect.x + rect.width && y >= rect.y && y < rect.y + rect.height
}

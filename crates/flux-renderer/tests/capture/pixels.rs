//! What the pixel tests of `capture.rs` share: a headless renderer,
//! and ways to ask what is in a frame.

use flux_renderer::{Frame, GlyphStyle, Renderer, TerminalFont};
use flux_types::{Color, Rect, ResolvedTheme, num};

pub(super) const WIDTH: u32 = 800;

pub(super) const HEIGHT: u32 = 600;

/// Menlo at `size` pixels, its lines 1.2 times that.
pub(super) const fn menlo(size: f32) -> TerminalFont<'static> {
    TerminalFont {
        family: "Menlo",
        size,
        line_height: 1.2,
    }
}

#[cfg(test)]
pub(super) fn renderer() -> Option<Renderer> {
    renderer_at(menlo(20.0), 1.0)
}

/// A window of the usual size with `font` for the terminal, on a
/// screen of `scale` pixels to the point.
#[cfg(test)]
pub(super) fn renderer_at(font: TerminalFont<'_>, scale: f32) -> Option<Renderer> {
    match Renderer::new_headless(WIDTH, HEIGHT, font, GlyphStyle::Regular) {
        Ok(mut renderer) => {
            let theme = ResolvedTheme::default();
            renderer.set_clear_color(theme.background);
            renderer.set_ui_theme(theme.ui);
            renderer.set_ui_scale(scale);
            Some(renderer)
        }
        Err(e) => {
            assert!(
                std::env::var("FLUX_REQUIRE_GPU").as_deref() != Ok("1"),
                "FLUX_REQUIRE_GPU is set but no headless renderer could be built: {e:#}"
            );
            eprintln!("SKIPPED: no headless renderer ({e:#})");
            None
        }
    }
}

pub(super) fn rgba(color: Color) -> [u8; 4] {
    let channel = |v: f32| num::u8_from_f32((v.clamp(0.0, 1.0) * 255.0).round());
    [
        channel(color.r),
        channel(color.g),
        channel(color.b),
        channel(color.a),
    ]
}

/// Equal within one step per channel (float → u8 rounding on the GPU).
pub(super) fn close(a: [u8; 4], b: [u8; 4]) -> bool {
    a.iter().zip(b).all(|(x, y)| x.abs_diff(y) <= 1)
}

/// Whether any pixel of the rectangle differs from `bg`: something
/// was drawn there.
pub(super) fn ink_in(frame: &Frame, origin: [f32; 2], size: [f32; 2], bg: Color) -> bool {
    any_pixel(frame, origin, size, |pixel| !close(pixel, rgba(bg)))
}

/// Whether `is` holds for any pixel wholly inside the box.
fn any_pixel(
    frame: &Frame,
    origin: [f32; 2],
    size: [f32; 2],
    is: impl Fn([u8; 4]) -> bool,
) -> bool {
    let (x0, y0) = (
        num::u32_from_f32(origin[0].ceil()),
        num::u32_from_f32(origin[1].ceil()),
    );
    let (x1, y1) = (
        num::u32_from_f32((origin[0] + size[0]).floor()),
        num::u32_from_f32((origin[1] + size[1]).floor()),
    );
    (y0..y1).any(|y| (x0..x1).any(|x| is(frame.pixel(x, y))))
}

#[track_caller]
/// True if any pixel of the box is `color`.
pub(super) fn has_color(frame: &Frame, origin: [f32; 2], size: [f32; 2], color: Color) -> bool {
    any_pixel(frame, origin, size, |pixel| close(pixel, rgba(color)))
}

pub(super) fn assert_pixel(frame: &Frame, x: f32, y: f32, expected: Color, what: &str) {
    let got = frame.pixel(num::u32_from_f32(x), num::u32_from_f32(y));
    assert!(
        close(got, rgba(expected)),
        "{what}: pixel ({x}, {y}) is {got:?}, expected {:?}",
        rgba(expected)
    );
}

/// True if any pixel in the rect differs from `background`.
pub(super) fn has_ink(frame: &Frame, rect: Rect, background: Color) -> bool {
    let bg = rgba(background);
    let across = num::u32_from_f32(rect.x)..num::u32_from_f32(rect.x + rect.width);
    let mut down = num::u32_from_f32(rect.y)..num::u32_from_f32(rect.y + rect.height);
    down.any(|py| across.clone().any(|px| !close(frame.pixel(px, py), bg)))
}

/// The leftmost and rightmost pixel of `color` anywhere in `frame`.
pub(super) fn span_of(frame: &Frame, color: Color) -> Option<(u32, u32)> {
    let want = rgba(color);
    let mut span: Option<(u32, u32)> = None;
    for y in 0..frame.height {
        for x in 0..frame.width {
            if close(frame.pixel(x, y), want) {
                span = Some(span.map_or((x, x), |(lo, hi)| (lo.min(x), hi.max(x))));
            }
        }
    }
    span
}

/// The box around every pixel of `color` in the frame.
pub(super) fn bounds_of(frame: &Frame, color: Color) -> Option<(u32, u32, u32, u32)> {
    let mut found: Option<(u32, u32, u32, u32)> = None;
    for y in 0..frame.height {
        for x in 0..frame.width {
            if close(frame.pixel(x, y), rgba(color)) {
                let (x0, y0, x1, y1) = found.unwrap_or((x, y, x, y));
                found = Some((x0.min(x), y0.min(y), x1.max(x), y1.max(y)));
            }
        }
    }
    found
}

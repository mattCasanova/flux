//! The frame read back: its size, its clear color, and that a
//! rectangle lands where it is asked to.

use super::pixels::{HEIGHT, WIDTH, assert_pixel, renderer};
use flux_types::{Rect, ResolvedTheme, num};

#[test]
fn an_empty_frame_is_the_clear_color() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let theme = ResolvedTheme::default();
    let frame = renderer.capture().unwrap();
    assert_eq!((frame.width, frame.height), (WIDTH, HEIGHT));
    assert_eq!(frame.rgba.len(), num::usize_from_u32(WIDTH * HEIGHT * 4));
    for (x, y) in [(0.0, 0.0), (400.0, 300.0), (799.0, 599.0)] {
        assert_pixel(&frame, x, y, theme.background, "empty frame");
    }
}

#[test]
fn capture_follows_a_resize() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    // A width that is not a multiple of wgpu's 256-byte row alignment.
    renderer.resize(333, 211);
    let frame = renderer.capture().unwrap();
    assert_eq!((frame.width, frame.height), (333, 211));
    assert_eq!(frame.rgba.len(), 333 * 211 * 4);
    assert_pixel(
        &frame,
        332.0,
        210.0,
        ResolvedTheme::default().background,
        "last pixel",
    );
}

#[test]
fn an_oversize_frame_is_an_error_not_a_panic() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    renderer.resize(100_000, 1);
    let error = renderer.capture().unwrap_err().to_string();
    assert!(error.contains("100000x1"), "{error}");
}

#[test]
fn rects_land_where_they_are_asked_to() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let theme = ResolvedTheme::default();
    // A vertical split divider: 1px line centered in a 17px gutter,
    // so it covers pixel column 400 exactly (an even gutter would put
    // the line on a pixel boundary and leave the pick to the driver).
    let gutter = Rect::new(392.0, 0.0, 17.0, num::f32_from_u32(HEIGHT));
    renderer.set_pane_frames(
        &[gutter],
        None,
        Rect::new(
            0.0,
            0.0,
            num::f32_from_u32(WIDTH),
            num::f32_from_u32(HEIGHT),
        ),
        Rect::new(
            0.0,
            0.0,
            num::f32_from_u32(WIDTH),
            num::f32_from_u32(HEIGHT),
        ),
    );
    let frame = renderer.capture().unwrap();
    assert_pixel(&frame, 400.0, 300.0, theme.ui.divider, "divider line");
    assert_pixel(&frame, 402.0, 300.0, theme.background, "just right of it");
    assert_pixel(&frame, 394.0, 300.0, theme.background, "gutter beside it");
    assert_pixel(&frame, 100.0, 300.0, theme.background, "far from it");
}

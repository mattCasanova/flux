//! Notices: where they sit, their tones and their shape.

use super::pixels::{WIDTH, bounds_of, close, renderer, rgba, span_of};
use flux_renderer::NoticeTone;
use flux_types::{ResolvedTheme, num};

/// A notice sits in the middle of the strip it is given (the window
/// less the sidebar), not the middle of the window, and each tone
/// has its own colors. Seen by eye first: a warning ran over the
/// sidebar, and "zoomed" was drawn in the warning's red.
#[test]
fn a_notice_is_centered_in_its_area_in_its_tone() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let ui = ResolvedTheme::default().ui;
    let (left, width) = (300.0, num::f32_from_u32(WIDTH) - 300.0);
    renderer.set_notice_area(left, width);

    renderer.set_notice("hi", NoticeTone::Warning);
    let frame = renderer.capture().unwrap();
    let (lo, hi) = span_of(&frame, ui.notice_bg).expect("a warning-colored box");
    assert!(
        num::f32_from_u32(lo) >= left,
        "starts at {lo}, left of its area"
    );
    let middle = num::f32_from_u32(lo + hi) / 2.0;
    assert!(
        (middle - (left + width / 2.0)).abs() < 2.0,
        "centered at {middle}, not in the middle of its area"
    );

    renderer.set_notice("hi", NoticeTone::Info);
    let frame = renderer.capture().unwrap();
    assert_eq!(span_of(&frame, ui.notice_bg), None, "no warning color");
    let info = span_of(&frame, ui.popup_selected_bg).expect("an info-colored box");
    assert_eq!(info, (lo, hi), "same place, other color");

    // Too wide for its strip: it starts at the strip's edge.
    renderer.set_notice_area(left, 10.0);
    renderer.set_notice("hi", NoticeTone::Warning);
    let frame = renderer.capture().unwrap();
    let (lo, _) = span_of(&frame, ui.notice_bg).unwrap();
    assert!((num::f32_from_u32(lo) - left).abs() < 1.5, "starts at {lo}");
}

/// A notice is a pill with round corners, and one too long for its
/// strip is cut to fit inside it.
#[test]
fn a_notice_is_a_pill_that_stays_in_its_strip() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let ui = ResolvedTheme::default().ui;
    renderer.set_ui_scale(2.0);
    let (left, width) = (200.0, 300.0);
    renderer.set_notice_area(left, width);
    renderer.set_notice(&"a very long notice ".repeat(12), NoticeTone::Warning);
    let frame = renderer.capture().unwrap();
    let (x0, y0, x1, y1) = bounds_of(&frame, ui.notice_bg).expect("a warning-colored box");
    assert!(
        num::f32_from_u32(x0) >= left && num::f32_from_u32(x1) <= left + width,
        "the notice spans {x0}..{x1}, outside its strip {left}..{}",
        left + width
    );
    assert!(x1 - x0 > 200, "the notice is only {}px wide", x1 - x0);
    for (x, y) in [(x0, y0), (x1, y0), (x0, y1), (x1, y1)] {
        assert!(
            !close(frame.pixel(x, y), rgba(ui.notice_bg)),
            "the corner at ({x}, {y}) is filled: the box is square"
        );
    }
}

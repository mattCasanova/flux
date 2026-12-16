//! The titlebar's button, and the icons Flux draws.

use super::pixels::{bounds_of, renderer};
use flux_renderer::Renderer;
use flux_types::{ResolvedTheme, num};

/// The sidebar button in the titlebar is sized in points: on a 2x
/// screen it is drawn twice as large, not left at 1x size.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "doubling the scale doubles each size exactly; that is the claim under test"
)]
fn the_titlebar_button_grows_with_the_screen_scale() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let theme = ResolvedTheme::default();
    let ink_width = |renderer: &mut Renderer, scale: f32| {
        renderer.set_ui_scale(scale);
        renderer.set_titlebar(34.0 * scale, 78.0 * scale);
        let frame = renderer.capture().unwrap();
        let (x0, y0, x1, y1) = bounds_of(&frame, theme.ui.tab_text)
            .expect("the button is drawn in the tab text color");
        let (_, _, hit_w, _) = renderer.titlebar_toggle_rect();
        (x1 - x0 + 1, y1 - y0 + 1, hit_w)
    };
    let (w1, h1, hit1) = ink_width(&mut renderer, 1.0);
    let (w2, h2, hit2) = ink_width(&mut renderer, 2.0);
    // Thin strokes are mostly soft-edged pixels at 1x, so only the
    // 2x size is held to a number; 1x must be smaller and there.
    assert!(
        (20..=32).contains(&w2) && (20..=32).contains(&h2),
        "at 2x the icon is {w2}x{h2}, expected most of a 32px square"
    );
    assert!(
        w1 >= 6 && h1 >= 6 && w1 * 3 < w2 * 2 && h1 * 3 < h2 * 2,
        "at 1x the icon is {w1}x{h1}, against {w2}x{h2} at 2x"
    );
    assert_eq!(hit2, hit1 * 2.0, "the clickable area scales too");
}

/// An icon sits in the middle of its square, not against its left
/// edge: the sidebar button's ink is centered in its clickable area.
#[test]
fn an_icon_is_centered_in_its_square() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let theme = ResolvedTheme::default();
    renderer.set_ui_scale(2.0);
    renderer.set_titlebar(68.0, 156.0);
    let frame = renderer.capture().unwrap();
    let (x0, y0, x1, y1) = bounds_of(&frame, theme.ui.tab_text).expect("the button is drawn");
    let (hit_x, hit_y, hit_w, hit_h) = renderer.titlebar_toggle_rect();
    let ink = (
        num::f32_from_u32(x0 + x1) / 2.0,
        num::f32_from_u32(y0 + y1) / 2.0,
    );
    let middle = (hit_x + hit_w / 2.0, hit_y + hit_h / 2.0);
    assert!(
        (ink.0 - middle.0).abs() <= 1.5 && (ink.1 - middle.1).abs() <= 1.5,
        "the icon's ink is centered at {ink:?}, its button at {middle:?}"
    );
}

/// Every icon Flux names has a glyph in the icon font it ships.
#[test]
fn every_icon_is_in_the_icon_font() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    assert_eq!(renderer.missing_icons(), vec![]);
}

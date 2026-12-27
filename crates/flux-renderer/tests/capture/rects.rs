use flux_color::Color;
use flux_drawlist::{DrawList, Outline, Shadow};
use flux_math::{PixelSize, Rect, Scale};

use crate::helpers::{BLUE, BLUE_INK, RED, RED_INK, WHITE, capture, capture_at};

#[test]
fn with_nothing_drawn_the_background_fills_the_frame() {
    let Some(frame) = capture(64, 48, &DrawList::new()) else {
        return;
    };
    assert_eq!((frame.width(), frame.height()), (64, 48));
    assert_eq!(frame.pixel(0, 0), Some(WHITE));
    assert_eq!(frame.pixel(63, 47), Some(WHITE));
}

#[test]
fn a_rect_covers_its_pixels_and_no_others() {
    let mut list = DrawList::new();
    list.rect(
        Rect::new(10.0, 10.0, 20.0, 20.0),
        Color::new(1.0, 0.0, 0.0, 1.0),
    );
    let Some(frame) = capture(64, 48, &list) else {
        return;
    };
    assert_eq!(frame.pixel(10, 10), Some(RED));
    assert_eq!(frame.pixel(29, 29), Some(RED));
    assert_eq!(frame.pixel(9, 10), Some(WHITE));
    assert_eq!(frame.pixel(10, 9), Some(WHITE));
    assert_eq!(frame.pixel(30, 29), Some(WHITE));
    assert_eq!(frame.pixel(29, 30), Some(WHITE));
}

#[test]
fn a_later_rect_covers_an_earlier_one() {
    let mut list = DrawList::new();
    list.rect(
        Rect::new(0.0, 0.0, 32.0, 32.0),
        Color::new(1.0, 0.0, 0.0, 1.0),
    );
    list.rect(
        Rect::new(16.0, 16.0, 32.0, 32.0),
        Color::new(0.0, 0.0, 1.0, 1.0),
    );
    let Some(frame) = capture(64, 48, &list) else {
        return;
    };
    assert_eq!(frame.pixel(8, 8), Some(RED));
    assert_eq!(frame.pixel(20, 20), Some(BLUE));
}

#[test]
fn a_half_clear_rect_shows_what_is_under_it() {
    let mut list = DrawList::new();
    list.rect(
        Rect::new(0.0, 0.0, 64.0, 48.0),
        Color::new(0.0, 0.0, 0.0, 0.5),
    );
    let Some(frame) = capture(64, 48, &list) else {
        return;
    };
    let [red, green, blue, alpha] = frame.pixel(32, 24).expect("inside the frame");
    for channel in [red, green, blue] {
        assert!((127..=128).contains(&channel), "{channel} is not half way");
    }
    assert_eq!(alpha, 255);
}

const BOX: Rect = Rect::new(10.0, 10.0, 20.0, 20.0);

// Red over white: all of the red, and some of the white's green.
fn is_part_red(pixel: Option<[u8; 4]>) -> bool {
    pixel.is_some_and(|[r, g, _, _]| r == 255 && g > 0 && g < 255)
}

#[test]
fn a_rounded_rect_leaves_its_corners_and_fills_the_rest() {
    let mut list = DrawList::new();
    list.rounded(BOX, 8.0, RED_INK);
    let Some(frame) = capture(64, 48, &list) else {
        return;
    };
    for (x, y) in [(10, 10), (29, 10), (10, 29), (29, 29)] {
        assert_eq!(frame.pixel(x, y), Some(WHITE), "the corner at {x}, {y}");
    }
    for (x, y) in [(20, 20), (10, 20), (29, 20), (20, 10), (20, 29)] {
        assert_eq!(frame.pixel(x, y), Some(RED), "inside at {x}, {y}");
    }
    assert_eq!(frame.pixel(9, 20), Some(WHITE), "left of it");
    assert_eq!(frame.pixel(20, 30), Some(WHITE), "under it");
    assert!(
        is_part_red(frame.pixel(12, 12)),
        "the curve's edge is smooth: {:?}",
        frame.pixel(12, 12)
    );
}

#[test]
fn a_radius_past_half_the_side_makes_a_disc() {
    let mut list = DrawList::new();
    list.rounded(BOX, 100.0, RED_INK);
    let Some(frame) = capture(64, 48, &list) else {
        return;
    };
    assert_eq!(frame.pixel(20, 20), Some(RED));
    assert_eq!(frame.pixel(12, 12), Some(WHITE), "outside the disc");
    assert_eq!(frame.pixel(17, 13), Some(RED), "inside the disc");
}

#[test]
fn an_outline_runs_just_inside_the_edge_and_follows_the_corners() {
    let mut list = DrawList::new();
    let outline = Outline {
        width: 2.0,
        color: BLUE_INK,
    };
    list.outlined(BOX, 4.0, RED_INK, Some(outline));
    let Some(frame) = capture(64, 48, &list) else {
        return;
    };
    assert_eq!(frame.pixel(10, 10), Some(WHITE), "the corner is cut");
    for (x, y) in [(10, 20), (11, 20), (20, 10), (29, 20), (20, 28)] {
        assert_eq!(frame.pixel(x, y), Some(BLUE), "the outline at {x}, {y}");
    }
    for (x, y) in [(12, 20), (20, 12), (27, 20), (20, 20)] {
        assert_eq!(frame.pixel(x, y), Some(RED), "the fill at {x}, {y}");
    }
}

#[test]
fn an_outline_on_square_corners_reaches_them() {
    let mut list = DrawList::new();
    let outline = Outline {
        width: 1.0,
        color: BLUE_INK,
    };
    list.outlined(BOX, 0.0, RED_INK, Some(outline));
    let Some(frame) = capture(64, 48, &list) else {
        return;
    };
    for (x, y) in [(10, 10), (29, 29), (10, 20), (20, 29)] {
        assert_eq!(frame.pixel(x, y), Some(BLUE), "the outline at {x}, {y}");
    }
    assert_eq!(frame.pixel(11, 11), Some(RED));
    assert_eq!(frame.pixel(28, 28), Some(RED));
    assert_eq!(frame.pixel(9, 9), Some(WHITE));
}

#[test]
fn on_retina_a_corner_is_twice_as_round() {
    let mut list = DrawList::new();
    list.rounded(Rect::new(5.0, 5.0, 10.0, 10.0), 4.0, RED_INK);
    let size = PixelSize {
        width: 40,
        height: 40,
    };
    let Some(frame) = capture_at(Scale(2.0), size, &list) else {
        return;
    };
    assert_eq!(frame.pixel(10, 10), Some(WHITE), "the corner");
    assert!(
        is_part_red(frame.pixel(12, 12)),
        "{:?}",
        frame.pixel(12, 12)
    );
    assert_eq!(frame.pixel(10, 20), Some(RED), "the left edge");
    assert_eq!(frame.pixel(20, 20), Some(RED));
}

// The draw list is in points: on a Retina screen each one is two
// pixels, and a rect's edges land on whole pixels.
#[test]
fn on_retina_a_rect_covers_twice_the_pixels() {
    let mut list = DrawList::new();
    list.rect(
        Rect::new(5.0, 5.0, 10.0, 10.0),
        Color::new(1.0, 0.0, 0.0, 1.0),
    );
    let size = PixelSize {
        width: 40,
        height: 40,
    };
    let Some(frame) = capture_at(Scale(2.0), size, &list) else {
        return;
    };
    assert_eq!(frame.pixel(10, 10), Some(RED), "top left corner");
    assert_eq!(frame.pixel(29, 29), Some(RED), "bottom right corner");
    assert_eq!(frame.pixel(9, 10), Some(WHITE), "left of it");
    assert_eq!(frame.pixel(30, 29), Some(WHITE), "right of it");
}

const SHADE: Shadow = Shadow {
    blur: 8.0,
    right: 0.0,
    down: 0.0,
    color: Color::new(0.0, 0.0, 0.0, 1.0),
};

fn gray(frame: &flux_renderer::Frame, x: u32, y: u32) -> u8 {
    let [red, green, blue, _] = frame.pixel(x, y).expect("inside the frame");
    assert_eq!(
        (red, green),
        (green, blue),
        "a black shadow on white is gray"
    );
    red
}

// Black on white: the darker, the more of the shadow.
#[test]
fn a_shadow_is_darkest_under_its_box_and_fades_to_nothing_past_its_blur() {
    let mut list = DrawList::new();
    list.shadow(Rect::new(24.0, 16.0, 16.0, 16.0), 0.0, SHADE);
    let Some(frame) = capture(64, 48, &list) else {
        return;
    };
    let across: Vec<u8> = [32, 39, 42, 46].map(|x| gray(&frame, x, 24)).into();
    assert!(across.is_sorted(), "{across:?} lightens going out");
    assert!(across[0] < 80, "{} is dark under the box", across[0]);
    assert!(across[3] > 200, "{} is nearly gone", across[3]);
    assert_eq!(frame.pixel(49, 24), Some(WHITE));
    assert_eq!(frame.pixel(32, 41), Some(WHITE));
    assert_eq!(frame.pixel(14, 24), Some(WHITE));
}

#[test]
fn a_shadow_falls_as_far_down_as_it_is_told() {
    let mut list = DrawList::new();
    let fallen = Shadow { down: 6.0, ..SHADE };
    list.shadow(Rect::new(24.0, 10.0, 16.0, 16.0), 0.0, fallen);
    let Some(frame) = capture(64, 48, &list) else {
        return;
    };
    assert!(gray(&frame, 32, 36) < gray(&frame, 32, 4));
    assert_eq!(frame.pixel(32, 41), Some(WHITE));
}

#[test]
fn a_box_lies_on_its_shadow() {
    let mut list = DrawList::new();
    list.shadow(BOX, 0.0, SHADE);
    list.rect(BOX, RED_INK);
    let Some(frame) = capture(64, 48, &list) else {
        return;
    };
    assert_eq!(frame.pixel(20, 20), Some(RED));
    assert!(gray(&frame, 32, 20) < 255);
}

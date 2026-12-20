// Clippy counts only a `#[cfg(test)]` module as test code: outside
// one, it refuses the `expect`s and prints these tests use.
#[cfg(test)]
mod tests {
    use flux_color::Color;
    use flux_drawlist::{DrawList, Icon, Outline, Text};
    use flux_font::{Face, Font, Weight};
    use flux_math::{PixelSize, Point, Rect, Scale};
    use flux_renderer::{Frame, Renderer};

    const WHITE: [u8; 4] = [255, 255, 255, 255];
    const RED: [u8; 4] = [255, 0, 0, 255];
    const BLUE: [u8; 4] = [0, 0, 255, 255];

    fn capture(width: u32, height: u32, list: &DrawList) -> Option<Frame> {
        capture_at(Scale(1.0), PixelSize { width, height }, list)
    }

    fn capture_at(scale: Scale, size: PixelSize, list: &DrawList) -> Option<Frame> {
        let mut renderer = flux_testgpu::or_skip(Renderer::headless(size, scale))?;
        Some(renderer.capture(Color::WHITE, list).expect("a capture"))
    }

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

    const BLACK: Color = Color::new(0.0, 0.0, 0.0, 1.0);

    fn word(content: &str) -> Text {
        Text {
            content: content.to_owned(),
            origin: Point::new(10.0, 10.0),
            font: Font {
                face: Face::Ui,
                size: 24.0,
                weight: Weight::Regular,
            },
            color: BLACK,
        }
    }

    fn dark_pixels(frame: &Frame, xs: std::ops::Range<u32>, ys: std::ops::Range<u32>) -> usize {
        ys.flat_map(|y| xs.clone().map(move |x| (x, y)))
            .filter(|&(x, y)| frame.pixel(x, y).is_some_and(|[red, ..]| red < 128))
            .count()
    }

    #[test]
    fn text_is_drawn_inside_its_line_and_nowhere_else() {
        let mut list = DrawList::new();
        list.text(word("Flux"));
        let Some(frame) = capture(200, 60, &list) else {
            return;
        };
        let line = 10 + 31;
        assert!(
            dark_pixels(&frame, 10..120, 10..line) > 20,
            "no letters drawn"
        );
        assert_eq!(dark_pixels(&frame, 0..200, 0..10), 0, "above the line");
        assert_eq!(dark_pixels(&frame, 0..200, line..60), 0, "below the line");
        assert_eq!(dark_pixels(&frame, 0..9, 0..60), 0, "left of the text");
    }

    #[test]
    fn a_rect_added_after_text_covers_it() {
        let mut list = DrawList::new();
        list.text(word("Flux"));
        list.rect(Rect::new(0.0, 0.0, 200.0, 60.0), Color::WHITE);
        let Some(frame) = capture(200, 60, &list) else {
            return;
        };
        assert_eq!(dark_pixels(&frame, 0..200, 0..60), 0);
    }

    #[test]
    fn text_added_after_a_rect_is_drawn_over_it() {
        let mut list = DrawList::new();
        list.rect(
            Rect::new(0.0, 0.0, 200.0, 60.0),
            Color::new(1.0, 0.0, 0.0, 1.0),
        );
        list.text(Text {
            color: Color::new(0.0, 0.0, 1.0, 1.0),
            ..word("Flux")
        });
        let Some(frame) = capture(200, 60, &list) else {
            return;
        };
        let blue = (10..120)
            .flat_map(|x| (10..41).map(move |y| (x, y)))
            .filter(|&(x, y)| frame.pixel(x, y) == Some([0, 0, 255, 255]))
            .count();
        assert!(blue > 10, "the letters' insides are pure blue");
        assert_eq!(frame.pixel(150, 55), Some(RED));
    }

    // Every Mac has a color emoji font; another system may have none.
    #[cfg(target_os = "macos")]
    #[test]
    fn an_emoji_keeps_its_own_colors_whatever_the_texts_color() {
        let mut list = DrawList::new();
        list.text(Text {
            font: Font {
                face: Face::Ui,
                size: 32.0,
                weight: Weight::Regular,
            },
            ..word("🍎")
        });
        let Some(frame) = capture(200, 60, &list) else {
            return;
        };
        let red = (0..60)
            .flat_map(|y| (0..200).map(move |x| (x, y)))
            .filter(|&(x, y)| {
                frame
                    .pixel(x, y)
                    .is_some_and(|[red, green, blue, _]| red > 180 && green < 120 && blue < 120)
            })
            .count();
        assert!(
            red > 100,
            "only {red} red pixels in a red apple drawn in black"
        );
    }

    // Lucide's panel-left at 24 pixels, one pixel a unit: a box from 3
    // to 21 with a line down it at 9, here from (20, 10).
    #[test]
    fn an_icon_is_drawn_in_its_color_inside_its_square() {
        let mut list = DrawList::new();
        list.icon(
            Icon::PanelLeft,
            Rect::new(20.0, 10.0, 24.0, 24.0),
            Color::new(1.0, 0.0, 0.0, 1.0),
        );
        let Some(frame) = capture(64, 44, &list) else {
            return;
        };
        assert_eq!(frame.pixel(20 + 9, 10 + 12), Some(RED), "the line down");
        assert_eq!(frame.pixel(20 + 15, 10 + 12), Some(WHITE), "inside the box");
        let outside = (0..44)
            .flat_map(|y| (0..64).map(move |x| (x, y)))
            .filter(|&(x, y)| !(20..44).contains(&x) || !(10..34).contains(&y))
            .filter(|&(x, y)| frame.pixel(x, y) != Some(WHITE))
            .count();
        assert_eq!(outside, 0, "pixels drawn outside the icon's square");
    }

    const RED_INK: Color = Color::new(1.0, 0.0, 0.0, 1.0);
    const BLUE_INK: Color = Color::new(0.0, 0.0, 1.0, 1.0);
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

    #[test]
    fn on_retina_text_is_drawn_twice_as_tall() {
        let mut list = DrawList::new();
        list.text(word("Flux"));
        let size = PixelSize {
            width: 400,
            height: 120,
        };
        let Some(frame) = capture_at(Scale(2.0), size, &list) else {
            return;
        };
        let rows: Vec<u32> = (0..120)
            .filter(|&y| dark_pixels(&frame, 0..400, y..y + 1) > 0)
            .collect();
        let (Some(&top), Some(&bottom)) = (rows.first(), rows.last()) else {
            panic!("no text drawn");
        };
        assert!(top >= 20, "the text starts at 10 points, 20 pixels: {top}");
        assert!(
            bottom - top > 24,
            "24-point letters are over 24 pixels tall: {top}..{bottom}"
        );
    }
}

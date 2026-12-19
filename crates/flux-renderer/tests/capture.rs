#[cfg(test)]
mod tests {
    use flux_renderer::{Color, DrawList, Frame, Rect, Renderer};

    const WHITE: [u8; 4] = [255, 255, 255, 255];
    const RED: [u8; 4] = [255, 0, 0, 255];
    const BLUE: [u8; 4] = [0, 0, 255, 255];

    // These need a GPU. Where none can be opened (Claude Code's sandbox,
    // a machine with no driver) each test says SKIPPED and passes, unless
    // FLUX_REQUIRE_GPU=1, which `scripts/check.sh` sets.
    fn capture(width: u32, height: u32, list: &DrawList) -> Option<Frame> {
        let mut renderer = match Renderer::headless(width, height) {
            Ok(renderer) => renderer,
            Err(error) => {
                assert_ne!(
                    std::env::var("FLUX_REQUIRE_GPU").as_deref(),
                    Ok("1"),
                    "FLUX_REQUIRE_GPU is set, but no GPU could be opened: {error}"
                );
                eprintln!("SKIPPED: no GPU ({error})");
                return None;
            }
        };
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
}

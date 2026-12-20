// Clippy counts only a `#[cfg(test)]` module as test code: outside
// one, it refuses the `expect`s and prints these tests use.
#[cfg(test)]
mod tests {
    use flux_math::{PixelSize, Point, Rect, Scale};
    use flux_renderer::{DrawList, Frame, Renderer};
    use flux_theme::{DEFAULT_THEME, Themes};
    use flux_views::{Context, Root, View};

    const BACKGROUND: [u8; 4] = [0x24, 0x28, 0x3b, 0xff];
    // The default theme's title bar is its background's color.
    const TITLE_BAR: [u8; 4] = BACKGROUND;
    const SIDEBAR: [u8; 4] = [0x1a, 0x1c, 0x2b, 0xff];
    const LINE: [u8; 4] = [0x4d, 0x54, 0x73, 0xff];
    // At scale 1, so a pixel of the frame is a point of the layout.
    const SIZE: PixelSize = PixelSize {
        width: 400,
        height: 300,
    };

    fn capture(root: Root<'_>, pointer: Option<Point>) -> Option<Frame> {
        let mut renderer = flux_testgpu::or_skip(Renderer::headless(SIZE, Scale(1.0)))?;
        let theme = Themes::built_in()
            .load(DEFAULT_THEME)
            .expect("the default theme")
            .theme;
        let context = Context {
            theme: &theme,
            pointer,
        };
        let mut list = DrawList::new();
        let bounds = Rect::new(0.0, 0.0, 400.0, 300.0);
        root.draw(bounds, context, &mut list);
        Some(
            renderer
                .capture(theme.background, &list)
                .expect("a capture"),
        )
    }

    fn root(sidebar_shown: bool) -> Root<'static> {
        Root {
            sidebar_shown,
            sidebar_width: 230.0,
            window_buttons_width: 78.0,
            title: "flux",
        }
    }

    #[test]
    fn the_title_bar_is_drawn_over_a_shown_sidebar_and_the_main_area() {
        let Some(frame) = capture(root(true), None) else {
            return;
        };
        assert_eq!(frame.pixel(40, 20), Some(TITLE_BAR));
        assert_eq!(frame.pixel(300, 32), Some(TITLE_BAR));
        assert_eq!(frame.pixel(40, 33), Some(LINE), "under the title bar");
        assert_eq!(frame.pixel(300, 33), Some(LINE));
        assert_eq!(frame.pixel(100, 34), Some(SIDEBAR));
        assert_eq!(frame.pixel(100, 150), Some(SIDEBAR));
        assert_eq!(frame.pixel(228, 150), Some(SIDEBAR));
        assert_eq!(frame.pixel(229, 150), Some(LINE), "down the sidebar");
        assert_eq!(frame.pixel(230, 150), Some(BACKGROUND));
        assert!(icon_drawn(&frame));
    }

    #[test]
    fn a_hidden_sidebar_leaves_the_title_bar_its_button_and_the_main_area() {
        let Some(frame) = capture(root(false), None) else {
            return;
        };
        assert_eq!(frame.pixel(100, 33), Some(LINE));
        assert_eq!(frame.pixel(100, 150), Some(BACKGROUND));
        assert_eq!(frame.pixel(229, 150), Some(BACKGROUND));
        assert!(icon_drawn(&frame));
    }

    #[test]
    fn the_button_has_a_round_wash_behind_it_under_the_pointer_or_while_the_sidebar_shows() {
        let on_the_button = Some(Point::new(90.0, 17.0));
        for (shown, pointer) in [(false, on_the_button), (true, None)] {
            let Some(frame) = capture(root(shown), pointer) else {
                return;
            };
            assert!(washed(&frame, 81, 16), "left of the icon: {shown}");
            assert!(washed(&frame, 92, 5), "above the icon: {shown}");
            assert_eq!(frame.pixel(78, 3), Some(TITLE_BAR), "a round corner");
            assert_eq!(frame.pixel(77, 16), Some(TITLE_BAR), "left of the wash");
            assert_eq!(frame.pixel(106, 16), Some(TITLE_BAR), "right of it");
            assert_eq!(frame.pixel(92, 2), Some(TITLE_BAR), "above it");
            assert!(icon_drawn(&frame));
        }
    }

    #[test]
    fn a_button_left_alone_has_no_wash() {
        let Some(frame) = capture(root(false), Some(Point::new(300.0, 17.0))) else {
            return;
        };
        assert_eq!(frame.pixel(81, 16), Some(TITLE_BAR));
        assert_eq!(frame.pixel(92, 5), Some(TITLE_BAR));
    }

    // The icon's light color at 18 in 100 over the title bar: a little
    // lighter in every channel, and far from the icon's own color.
    fn washed(frame: &Frame, x: u32, y: u32) -> bool {
        frame.pixel(x, y).is_some_and(|pixel| {
            pixel[..3]
                .iter()
                .zip(&TITLE_BAR[..3])
                .all(|(&got, &bare)| got > bare + 10 && got < bare + 60)
        })
    }

    // The line down the sidebar icon, right of where a Mac's window
    // buttons are: at 16 pixels its strokes are a pixel and a third
    // wide, so no pixel takes the icon's color whole, but this one is
    // most of the way there.
    fn icon_drawn(frame: &Frame) -> bool {
        let brightness = |pixel: [u8; 4]| pixel[..3].iter().map(|&c| u32::from(c)).sum::<u32>();
        frame
            .pixel(90, 17)
            .is_some_and(|pixel| brightness(pixel) > brightness(TITLE_BAR) + 200)
    }
}

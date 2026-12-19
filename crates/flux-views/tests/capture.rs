// Clippy counts only a `#[cfg(test)]` module as test code: outside
// one, it refuses the `expect`s and prints these tests use.
#[cfg(test)]
mod tests {
    use flux_math::{PixelSize, Rect, Scale};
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

    fn capture(root: Root<'_>) -> Option<Frame> {
        let mut renderer = flux_testgpu::or_skip(Renderer::headless(SIZE, Scale(1.0)))?;
        let theme = Themes::built_in()
            .load(DEFAULT_THEME)
            .expect("the default theme")
            .theme;
        let context = Context { theme: &theme };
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
        let Some(frame) = capture(root(true)) else {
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
        let Some(frame) = capture(root(false)) else {
            return;
        };
        assert_eq!(frame.pixel(100, 33), Some(LINE));
        assert_eq!(frame.pixel(100, 150), Some(BACKGROUND));
        assert_eq!(frame.pixel(229, 150), Some(BACKGROUND));
        assert!(icon_drawn(&frame));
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

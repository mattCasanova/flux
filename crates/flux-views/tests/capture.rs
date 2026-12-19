// Clippy counts only a `#[cfg(test)]` module as test code: outside
// one, it refuses the `expect`s and prints these tests use.
#[cfg(test)]
mod tests {
    use flux_math::{PixelSize, Rect, Scale};
    use flux_renderer::{Color, DrawList, Frame, Renderer};
    use flux_views::{Context, Root, Theme, View};

    const THEME: Theme = Theme {
        background: Color::hex(0x24_28_3b),
        sidebar: Color::hex(0x1a_1c_2b),
        icon: Color::hex(0x8c_99_bf),
        tab: Color::hex(0x29_2e_47),
        tab_text: Color::hex(0x7a_a2_f7),
    };
    const BACKGROUND: [u8; 4] = [0x24, 0x28, 0x3b, 0xff];
    const SIDEBAR: [u8; 4] = [0x1a, 0x1c, 0x2b, 0xff];
    // At scale 1, so a pixel of the frame is a point of the layout.
    const SIZE: PixelSize = PixelSize {
        width: 400,
        height: 300,
    };

    // Needs a GPU. Where none can be opened (Claude Code's sandbox) it
    // says SKIPPED and passes, unless FLUX_REQUIRE_GPU=1, which
    // `scripts/check.sh` sets.
    fn capture(root: Root<'_>) -> Option<Frame> {
        let mut renderer = match Renderer::headless(SIZE, Scale(1.0)) {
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
        let context = Context { theme: &THEME };
        let mut list = DrawList::new();
        let bounds = Rect::new(0.0, 0.0, 400.0, 300.0);
        root.draw(bounds, context, &mut list);
        Some(
            renderer
                .capture(THEME.background, &list)
                .expect("a capture"),
        )
    }

    #[test]
    fn a_shown_sidebar_is_drawn_left_of_the_main_area() {
        let Some(frame) = capture(Root {
            sidebar_shown: true,
            title: "flux",
        }) else {
            return;
        };
        assert_eq!(frame.pixel(100, 150), Some(SIDEBAR));
        assert_eq!(frame.pixel(229, 150), Some(SIDEBAR));
        assert_eq!(frame.pixel(230, 150), Some(BACKGROUND));
        assert!(icon_drawn(&frame));
    }

    #[test]
    fn a_hidden_sidebar_leaves_the_main_area_and_the_button() {
        let Some(frame) = capture(Root {
            sidebar_shown: false,
            title: "flux",
        }) else {
            return;
        };
        assert_eq!(frame.pixel(100, 150), Some(BACKGROUND));
        assert!(icon_drawn(&frame));
    }

    // The line down the sidebar icon: at 16 pixels its strokes are a
    // pixel and a third wide, so no pixel takes the icon's color
    // whole, but this one is most of the way there.
    fn icon_drawn(frame: &Frame) -> bool {
        let brightness = |pixel: [u8; 4]| pixel[..3].iter().map(|&c| u32::from(c)).sum::<u32>();
        frame
            .pixel(20, 22)
            .is_some_and(|pixel| brightness(pixel) > brightness(SIDEBAR) + 200)
    }
}

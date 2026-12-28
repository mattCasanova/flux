// Clippy counts only a `#[cfg(test)]` module as test code: outside
// one, it refuses the `expect`s and prints these tests use.
#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::ops::Range;
    use std::path::Path;

    use flux_blocks::{CommandLine, End, Scrollback};
    use flux_cells::{Ansi, Cell as Written, Cursor, Row};
    use flux_drawlist::DrawList;
    use flux_font::{CellSize, Measure as _};
    use flux_input::Modifiers;
    use flux_keys::Keymap;
    use flux_math::num::{usize_from_u32, whole_pixels};
    use flux_math::{GridSize, Padding, PixelSize, Point, Rect, RowPart, RowsTall, RowsUp, Scale};
    use flux_mux::{Axis, Mux, PaneId, Tab};
    use flux_notices::Notice;
    use flux_paneframe::PaneFrame;
    use flux_renderer::{Frame, Renderer};
    use flux_testscene::{CELL, HOME, TERMINAL, TERMINAL_FONT, default_theme, typed};
    use flux_views::{
        Context, MainArea, Root, Sidebar, SidebarForm, SidebarHit, TerminalStyle, View,
    };

    const BACKGROUND: [u8; 4] = [0x24, 0x28, 0x3b, 0xff];
    // The default theme's title bar is its background's color.
    const TITLE_BAR: [u8; 4] = BACKGROUND;
    const SIDEBAR: [u8; 4] = [0x1a, 0x1c, 0x2b, 0xff];
    const LINE: [u8; 4] = [0x4d, 0x54, 0x73, 0xff];
    const TOOLTIP: [u8; 4] = [0x1f, 0x23, 0x35, 0xff];
    const RED: [u8; 4] = [0xf7, 0x76, 0x8e, 0xff];
    const CURSOR: [u8; 4] = [0xc0, 0xca, 0xf5, 0xff];
    // The sidebar's head is the background's color too.
    const HEAD: [u8; 4] = BACKGROUND;
    // At scale 1, so a pixel of the frame is a point of the layout.
    const SIZE: PixelSize = PixelSize {
        width: 400,
        height: 300,
    };

    const SHOWN: Sidebar = Sidebar::new(SidebarForm::Full, 230.0);
    const HIDDEN: Sidebar = Sidebar::new(SidebarForm::Hidden { as_rail: false }, 230.0);

    fn capture(sidebar: &Sidebar, pointer: Option<Point>) -> Option<Frame> {
        capture_with(sidebar, 1, pointer)
    }

    // With `tabs` tabs, the first in front.
    fn capture_with(sidebar: &Sidebar, tabs: usize, pointer: Option<Point>) -> Option<Frame> {
        let mut mux = Mux::new(Some(Path::new(HOME).join("flux")));
        for _ in 1..tabs {
            mux.new_tab().expect("room for a tab");
        }
        mux.select_tab(0);
        capture_of(sidebar, &mux, pointer)
    }

    fn capture_of(sidebar: &Sidebar, mux: &Mux, pointer: Option<Point>) -> Option<Frame> {
        capture_saying(sidebar, mux, pointer, None)
    }

    fn capture_saying(
        sidebar: &Sidebar,
        mux: &Mux,
        pointer: Option<Point>,
        notice: Option<&Notice>,
    ) -> Option<Frame> {
        capture_showing(sidebar, mux, pointer, notice, &HashMap::new())
    }

    // With what each pane's shell shows.
    fn capture_showing(
        sidebar: &Sidebar,
        mux: &Mux,
        pointer: Option<Point>,
        notice: Option<&Notice>,
        frames: &HashMap<PaneId, PaneFrame>,
    ) -> Option<Frame> {
        let root = Root {
            sidebar,
            main_area: &MainArea::new(Padding::NONE),
            window_buttons_width: 78.0,
            foot_is: flux_views::FootIs::Off,
            zoom: 1.0,
        };
        capture_root(root, mux, pointer, notice, frames)
    }

    fn capture_root(
        root: Root<'_>,
        mux: &Mux,
        pointer: Option<Point>,
        notice: Option<&Notice>,
        frames: &HashMap<PaneId, PaneFrame>,
    ) -> Option<Frame> {
        let seen = Seen {
            mux,
            pointer,
            notice,
            frames,
        };
        capture_at(root, seen, SIZE, Scale(1.0)).map(|(frame, _)| frame)
    }

    // What a capture shows besides its root.
    #[derive(Clone, Copy)]
    struct Seen<'a> {
        mux: &'a Mux,
        pointer: Option<Point>,
        notice: Option<&'a Notice>,
        frames: &'a HashMap<PaneId, PaneFrame>,
    }

    // The same 400 by 300 points at any scale, with the terminal's
    // cell as the renderer measured it there.
    fn capture_at(
        root: Root<'_>,
        seen: Seen<'_>,
        pixels: PixelSize,
        scale: Scale,
    ) -> Option<(Frame, CellSize)> {
        let mut renderer = flux_testgpu::or_skip(Renderer::headless(pixels, scale, TERMINAL))?;
        let theme = default_theme();
        let keymap = Keymap::defaults();
        let mut list = DrawList::new();
        let bounds = Rect::new(0.0, 0.0, 400.0, 300.0);
        let context = Context {
            theme: &theme,
            now: std::time::Instant::now(),
            pointer: seen.pointer,
            keymap: &keymap,
            text: &renderer,
            tabs: seen.mux,
            home: Some(Path::new(HOME)),
            frames: seen.frames,
            terminal: TerminalStyle::new(TERMINAL_FONT),
            has_keyboard: seen.mux.current_tab().map(Tab::focus),
            cursor_is_on: true,
            notice: seen.notice,
            over: None,
        };
        root.draw(bounds, context, &mut list);
        let cell = renderer.cell(TERMINAL_FONT.size);
        let frame = renderer
            .capture(theme.background, &list)
            .expect("a capture");
        Some((frame, cell))
    }

    // The sidebar after a press on its search field and `text` typed.
    fn searching(text: &str) -> Sidebar {
        let mut sidebar = SHOWN;
        let mut mux = Mux::new(None);
        assert!(sidebar.press(SidebarHit::Search, &mut mux));
        for letter in text.chars() {
            let key = typed(&letter.to_string());
            assert!(sidebar.key(&key, Modifiers::default()));
        }
        sidebar
    }

    // The sidebar hidden, so the main area is the frame below the
    // title bar. The pill starts 8 below it and is 28 high, in the
    // middle of the frame.
    #[test]
    fn a_notice_is_a_pill_near_the_top_of_the_main_area_over_what_is_there() {
        let mux = Mux::new(None);
        let notice = Notice::warning("no room".to_owned());
        let Some(frame) = capture_saying(&HIDDEN, &mux, None, Some(&notice)) else {
            return;
        };
        let pill = frame.pixel(175, 56).expect("a pixel");
        assert_ne!(pill, BACKGROUND, "left of its words, inside it");
        assert_eq!(frame.pixel(225, 44), Some(pill), "and right of them");
        assert_eq!(frame.pixel(200, 38), Some(BACKGROUND), "above it");
        // Its shadow falls under it, 12 points of spread from 4 down, and is
        // gone past that.
        let under = frame.pixel(200, 74).expect("a pixel");
        let darker = under
            .iter()
            .zip(BACKGROUND)
            .take(3)
            .all(|(shade, bare)| *shade < bare);
        assert!(darker, "{under:?} is its shadow");
        assert_eq!(frame.pixel(200, 90), Some(BACKGROUND), "below its shadow");
        assert_eq!(frame.pixel(100, 56), Some(BACKGROUND), "beside it");
        let inked = (180..220).any(|x| frame.pixel(x, 57).is_some_and(|ink| ink != pill));
        assert!(inked, "its words are on it");
        let Some(bare) = capture_of(&HIDDEN, &mux, None) else {
            return;
        };
        assert_eq!(bare.pixel(175, 56), Some(BACKGROUND), "none with no notice");
    }

    // The sidebar hidden, so the main area is the frame below the
    // title bar: 400 wide, from 34 to 300. A on the left; on the
    // right, B over C, and C has the focus.
    #[test]
    fn panes_are_drawn_with_a_line_in_each_gap_and_the_one_in_focus_outlined() {
        let mut mux = Mux::new(None);
        let room = Rect::new(0.0, 34.0, 400.0, 266.0);
        MainArea::split(Axis::Across, room, CELL, &mut mux).expect("room for a pane");
        MainArea::split(Axis::Down, room, CELL, &mut mux).expect("room for a pane");
        let Some(frame) = capture_of(&HIDDEN, &mux, None) else {
            return;
        };
        for (x, y) in [(100, 150), (300, 100), (300, 250)] {
            assert_eq!(frame.pixel(x, y), Some(BACKGROUND), "inside a pane");
        }
        assert_eq!(frame.pixel(199, 100), Some(LINE), "between A and B");
        assert_eq!(frame.pixel(198, 100), Some(BACKGROUND), "one pixel thick");
        assert_eq!(frame.pixel(200, 100), Some(BACKGROUND));
        let outline = frame.pixel(399, 250).expect("a pixel");
        assert_ne!(outline, BACKGROUND);
        assert_ne!(outline, LINE);
        assert_eq!(frame.pixel(300, 299), Some(outline), "along the foot");
        assert_eq!(frame.pixel(398, 250), Some(BACKGROUND), "one pixel thick");
        let over_a_line = frame.pixel(300, 166).expect("a pixel");
        assert_ne!(
            over_a_line, LINE,
            "the outline covers the line between B and C"
        );
        assert_eq!(
            frame.pixel(199, 250),
            Some(over_a_line),
            "and the one beside A"
        );
        assert_eq!(frame.pixel(399, 100), Some(BACKGROUND), "B has no outline");
    }

    fn inked(frame: &Frame, across: Range<u32>, down: Range<u32>) -> bool {
        across.into_iter().any(|x| {
            down.clone()
                .any(|y| frame.pixel(x, y).is_some_and(|pixel| pixel != BACKGROUND))
        })
    }

    // The sidebar hidden, so the main area is 400 wide from 34 down:
    // A from 0 to 193, the gap, and B, in focus, from 207. A's shell
    // shows three rows of 60 letters, 480 pixels of them in Menlo's
    // 8 by 17 cell: more than twice A's width.
    #[test]
    fn a_panes_text_is_drawn_inside_the_pane_and_cut_at_its_edge() {
        let mut mux = Mux::new(None);
        let room = Rect::new(0.0, 34.0, 400.0, 266.0);
        MainArea::split(Axis::Across, room, CELL, &mut mux).expect("room for a pane");
        let left = mux.current_tab().expect("a tab").places(room)[0].0;
        let mut frames = HashMap::new();
        let size = GridSize {
            columns: 60,
            rows: 3,
        };
        let line = "M".repeat(60);
        let rows = vec![Row::from(line.as_str()); 3];
        frames.insert(left, PaneFrame::new(size, rows));
        let Some(frame) = capture_showing(&HIDDEN, &mux, None, None, &frames) else {
            return;
        };
        assert!(inked(&frame, 0..8, 34..51), "its first cell");
        assert!(inked(&frame, 184..192, 68..85), "its last whole cell");
        assert!(!inked(&frame, 0..193, 85..300), "three rows and no more");
        assert!(!inked(&frame, 193..199, 35..299), "none in the gap");
        assert!(
            !inked(&frame, 200..207, 35..299),
            "on either side of its line"
        );
        assert!(
            !inked(&frame, 207..399, 35..299),
            "none in the pane beside it"
        );
    }

    // The sidebar hidden, so the main area is 400 wide from 34 down,
    // and the one pane's room is from 20 to 380 across and from 46
    // down: 45 of Menlo's cells, 8 by 17. Its shell shows three rows
    // of 60 letters, 480 pixels of them.
    #[test]
    fn a_panes_text_starts_inside_the_padding_and_is_cut_where_the_padding_starts_again() {
        let mux = Mux::new(None);
        let padded = MainArea::new(Padding::new(20.0, 12.0));
        let inside = Rect::new(20.0, 46.0, 360.0, 242.0);
        let pane = mux.current_tab().expect("a tab").places(inside)[0].0;
        let mut frames = HashMap::new();
        let size = GridSize {
            columns: 60,
            rows: 3,
        };
        let line = "M".repeat(60);
        let rows = vec![Row::from(line.as_str()); 3];
        frames.insert(pane, PaneFrame::new(size, rows));
        let root = Root {
            sidebar: &HIDDEN,
            main_area: &padded,
            window_buttons_width: 78.0,
            foot_is: flux_views::FootIs::Off,
            zoom: 1.0,
        };
        let Some(frame) = capture_root(root, &mux, None, None, &frames) else {
            return;
        };
        assert!(inked(&frame, 20..28, 46..63), "its first cell");
        assert!(inked(&frame, 372..380, 80..97), "its last whole cell");
        assert!(
            !inked(&frame, 0..20, 34..300),
            "none in the padding beside it"
        );
        assert!(!inked(&frame, 0..400, 34..46), "nor above it");
        assert!(!inked(&frame, 380..400, 34..300), "nor past its room");
        assert!(!inked(&frame, 0..400, 97..300), "three rows and no more");
    }

    // The default theme's red and green, as a program names them.
    const GREEN: [u8; 4] = [0x73, 0xda, 0xca, 0xff];

    // Red as the theme has it is 247, 118, 142: a pixel most of the
    // way to it from the background, and no pixel of the default
    // text's color, which has as much green and more blue.
    fn reddish(pixel: [u8; 4]) -> bool {
        pixel[0] > 150 && pixel[0] > pixel[1].saturating_add(60)
    }

    fn count(
        frame: &Frame,
        across: Range<u32>,
        down: Range<u32>,
        is: fn([u8; 4]) -> bool,
    ) -> usize {
        across
            .flat_map(|x| down.clone().map(move |y| (x, y)))
            .filter(|&(x, y)| frame.pixel(x, y).is_some_and(is))
            .count()
    }

    // The sidebar hidden, so the one pane's grid starts at the
    // frame's left, 34 points down. A red M, a plain M, a blank, a
    // blank on green, and a plain M on the first row.
    fn colored_row() -> (Mux, HashMap<PaneId, PaneFrame>) {
        colored_row_with(RowPart::NONE)
    }

    // The same, with a part of that row scrolled off the pane's top.
    fn colored_row_with(off: RowPart) -> (Mux, HashMap<PaneId, PaneFrame>) {
        let mux = Mux::new(None);
        let below_the_title = Rect::new(0.0, 34.0, 400.0, 266.0);
        let pane = mux.current_tab().expect("a tab").places(below_the_title)[0].0;
        let row = vec![
            Written::new('M').with_foreground(Ansi::Red.color()),
            Written::new('M'),
            Written::BLANK,
            Written::BLANK.with_background(Ansi::Green.color()),
            Written::new('M'),
        ];
        let size = GridSize {
            columns: 40,
            rows: 10,
        };
        let mut frames = HashMap::new();
        let frame = PaneFrame::new(size, vec![Row::new(row)]).with_scrolled_off(off);
        frames.insert(pane, frame);
        (mux, frames)
    }

    #[test]
    fn a_cells_background_fills_its_whole_cell_and_a_red_letter_is_red_at_scales_1_and_2() {
        let twice = PixelSize {
            width: 800,
            height: 600,
        };
        for (scale, pixels) in [(Scale(1.0), SIZE), (Scale(2.0), twice)] {
            let (mux, frames) = colored_row();
            let root = Root {
                sidebar: &HIDDEN,
                main_area: &MainArea::new(Padding::NONE),
                window_buttons_width: 78.0,
                foot_is: flux_views::FootIs::Off,
                zoom: 1.0,
            };
            let seen = Seen {
                mux: &mux,
                pointer: None,
                notice: None,
                frames: &frames,
            };
            let Some((frame, cell)) = capture_at(root, seen, pixels, scale) else {
                return;
            };
            let wide = whole_pixels(scale.pixels(cell.width));
            let tall = whole_pixels(scale.pixels(cell.height));
            let top = whole_pixels(scale.pixels(34.0));
            let rows = top..top + tall;
            let on_green = |pixel| pixel == GREEN;
            assert_eq!(
                count(&frame, 3 * wide..4 * wide, rows.clone(), on_green),
                usize_from_u32(wide * tall),
                "every pixel of the cell at {scale:?}"
            );
            assert_eq!(
                count(&frame, 0..pixels.width, 0..pixels.height, on_green),
                usize_from_u32(wide * tall),
                "and no pixel outside it at {scale:?}"
            );
            let red = count(&frame, 0..wide, rows.clone(), reddish);
            assert!(red > 5, "the red M at {scale:?}: {red} red pixels");
            assert_eq!(
                count(&frame, wide..pixels.width, rows.clone(), reddish),
                0,
                "and no other letter at {scale:?}"
            );
            assert!(inked(&frame, wide..2 * wide, rows.clone()), "the plain M");
            assert!(
                inked(&frame, 4 * wide..5 * wide, rows),
                "the M past the green"
            );
        }
    }

    // The colored row with half of it scrolled off the pane's top:
    // the green cell's lower half is drawn from the pane's first
    // pixel row down, and its upper half, above the pane, is not
    // drawn over the title bar. Half a cell need be no whole number
    // of pixels, so the half drawn is the cell's half to a pixel.
    #[test]
    fn a_grid_half_a_row_scrolled_draws_its_first_rows_lower_half_at_the_panes_top_and_nothing_above()
     {
        let twice = PixelSize {
            width: 800,
            height: 600,
        };
        for (scale, pixels) in [(Scale(1.0), SIZE), (Scale(2.0), twice)] {
            let (mux, frames) = colored_row_with(RowPart::new(0.5));
            let root = Root {
                sidebar: &HIDDEN,
                main_area: &MainArea::new(Padding::NONE),
                window_buttons_width: 78.0,
                foot_is: flux_views::FootIs::Off,
                zoom: 1.0,
            };
            let seen = Seen {
                mux: &mux,
                pointer: None,
                notice: None,
                frames: &frames,
            };
            let Some((frame, cell)) = capture_at(root, seen, pixels, scale) else {
                return;
            };
            let wide = whole_pixels(scale.pixels(cell.width));
            let tall = whole_pixels(scale.pixels(cell.height));
            let top = whole_pixels(scale.pixels(34.0));
            let on_green = |pixel| pixel == GREEN;
            let across = 3 * wide..4 * wide;
            let in_the_pane = count(&frame, across.clone(), top..pixels.height, on_green);
            let half = usize_from_u32(wide * tall) / 2;
            assert!(
                in_the_pane.abs_diff(half) <= usize_from_u32(wide),
                "half of the cell at {scale:?}: {in_the_pane} of {half}"
            );
            assert_eq!(
                count(&frame, across.clone(), top..top + 1, on_green),
                usize_from_u32(wide),
                "from the pane's first row of pixels at {scale:?}"
            );
            assert_eq!(
                count(&frame, across, top + tall / 2 + 1..pixels.height, on_green),
                0,
                "and no further down than half a cell at {scale:?}"
            );
            assert_eq!(
                count(&frame, 0..pixels.width, 0..top, on_green),
                0,
                "nothing above the pane at {scale:?}"
            );
        }
    }

    // One pane with nothing written on it, the sidebar hidden, and
    // the cursor on column 5 of row 2: the block is that cell's
    // pixels, each the theme's cursor color, and no other pixel
    // under the title bar is.
    #[test]
    fn a_pane_s_block_cursor_is_every_pixel_of_its_cell_and_no_pixel_more_at_scales_1_and_2() {
        let twice = PixelSize {
            width: 800,
            height: 600,
        };
        for (scale, pixels) in [(Scale(1.0), SIZE), (Scale(2.0), twice)] {
            let mux = Mux::new(None);
            let below_the_title = Rect::new(0.0, 34.0, 400.0, 266.0);
            let pane = mux.current_tab().expect("a tab").places(below_the_title)[0].0;
            let size = GridSize {
                columns: 40,
                rows: 10,
            };
            let mut frames = HashMap::new();
            frames.insert(
                pane,
                PaneFrame::new(size, Vec::new()).with_cursor(Cursor::at(5, 2)),
            );
            let root = Root {
                sidebar: &HIDDEN,
                main_area: &MainArea::new(Padding::NONE),
                window_buttons_width: 78.0,
                foot_is: flux_views::FootIs::Off,
                zoom: 1.0,
            };
            let seen = Seen {
                mux: &mux,
                pointer: None,
                notice: None,
                frames: &frames,
            };
            let Some((frame, cell)) = capture_at(root, seen, pixels, scale) else {
                return;
            };
            let wide = whole_pixels(scale.pixels(cell.width));
            let tall = whole_pixels(scale.pixels(cell.height));
            let top = whole_pixels(scale.pixels(34.0));
            let is_the_cursor = |pixel| pixel == CURSOR;
            assert_eq!(
                count(
                    &frame,
                    5 * wide..6 * wide,
                    top + 2 * tall..top + 3 * tall,
                    is_the_cursor
                ),
                usize_from_u32(wide * tall),
                "every pixel of the cell at {scale:?}"
            );
            assert_eq!(
                count(&frame, 0..pixels.width, top..pixels.height, is_the_cursor),
                usize_from_u32(wide * tall),
                "and no pixel outside it at {scale:?}"
            );
        }
    }

    // A failed command's header, half off the pane's top but for its
    // last: 11 points of it are in view, and the next, which is whole,
    // has its line across the pane, red to the last pixel of its row.
    #[test]
    fn a_failed_commands_header_is_a_red_line_across_the_pane_with_its_words_under_it() {
        let mux = Mux::new(None);
        let below_the_title = Rect::new(0.0, 34.0, 400.0, 266.0);
        let pane = mux.current_tab().expect("a tab").places(below_the_title)[0].0;
        let mut kept = Scrollback::new(9);
        for _ in 0..2_u8 {
            kept.start_prompt(0, Some(b"/tmp".to_vec().into()));
            kept.start(&[Row::from("no")], CommandLine::NotKnown, None);
            let end = End::Known {
                exit_code: 1_i32,
                ran_for: None,
            };
            kept.end(&[], end);
        }
        // The real cell is 17 points tall at this scale.
        let tall = RowsTall::new(22.0 / 17.0);
        let column = kept.column(&[], 40).with_strips(tall);
        let half_off = column
            .moved(
                column.top_of_last(RowsTall::of_rows(9)),
                RowsUp::new(-11.0 / 17.0),
            )
            .expect("there is more under it");
        let (rows, off, strips) = column.in_view(half_off, RowsTall::of_rows(9)).into_parts();
        let size = GridSize {
            columns: 40,
            rows: 9,
        };
        let shown = PaneFrame::new(size, rows)
            .with_scrolled_off(off)
            .with_strips(strips, tall);
        let frames = HashMap::from([(pane, shown)]);
        let Some(frame) = capture_showing(&HIDDEN, &mux, None, None, &frames) else {
            return;
        };
        // 11 points of the first header, and a row of 17.
        let line = 34 + 11 + 17;
        let red = |pixel| pixel == RED;
        assert_eq!(count(&frame, 0..400, line..line + 1, red), 400);
        assert_eq!(
            count(&frame, 100..400, 34..line, red),
            0,
            "the first's is off, whose code is further left"
        );
        assert_eq!(
            frame.pixel(200, 33),
            Some(LINE),
            "and not over the title bar"
        );
        assert!(inked(&frame, 0..30, line + 1..line + 22), "its folder");
        assert!(inked(&frame, 32..80, line + 1..line + 22), "its code");
        assert!(
            !inked(&frame, 100..400, line + 1..line + 22),
            "nothing after it: the right end is its button's"
        );
    }

    #[test]
    fn the_title_bar_is_drawn_over_a_shown_sidebar_and_the_main_area() {
        let Some(frame) = capture(&SHOWN, None) else {
            return;
        };
        assert_eq!(frame.pixel(40, 20), Some(TITLE_BAR));
        assert_eq!(frame.pixel(300, 32), Some(TITLE_BAR));
        assert_eq!(frame.pixel(40, 33), Some(LINE), "under the title bar");
        assert_eq!(frame.pixel(300, 33), Some(LINE));
        assert_eq!(frame.pixel(100, 68), Some(SIDEBAR));
        assert_eq!(frame.pixel(100, 150), Some(SIDEBAR));
        assert_eq!(frame.pixel(228, 150), Some(SIDEBAR));
        assert_eq!(frame.pixel(229, 150), Some(LINE), "down the sidebar");
        assert_eq!(frame.pixel(230, 150), Some(BACKGROUND));
        assert!(icon_drawn(&frame));
    }

    // The head is the main area's color, so only the line down the
    // sidebar's edge keeps the two apart: it must run beside the head.
    #[test]
    fn the_sidebars_head_is_a_band_with_a_line_under_it_and_the_edge_line_beside_it() {
        let Some(frame) = capture(&SHOWN, None) else {
            return;
        };
        assert_eq!(frame.pixel(4, 34), Some(HEAD));
        assert_eq!(frame.pixel(4, 66), Some(HEAD));
        assert_eq!(frame.pixel(4, 67), Some(LINE), "under the head");
        assert_eq!(frame.pixel(180, 67), Some(LINE));
        assert_eq!(frame.pixel(228, 50), Some(HEAD), "the head's right end");
        assert_eq!(frame.pixel(229, 36), Some(LINE), "the edge, at its top");
        assert_eq!(frame.pixel(229, 50), Some(LINE));
        assert_eq!(frame.pixel(230, 50), Some(BACKGROUND), "the main area");
    }

    #[test]
    fn a_hidden_sidebar_leaves_the_title_bar_its_button_and_the_main_area() {
        let Some(frame) = capture(&HIDDEN, None) else {
            return;
        };
        assert_eq!(frame.pixel(100, 33), Some(LINE));
        assert_eq!(frame.pixel(100, 150), Some(BACKGROUND));
        assert_eq!(frame.pixel(229, 150), Some(BACKGROUND));
        assert!(icon_drawn(&frame));
    }

    #[test]
    fn the_button_has_a_round_wash_behind_it_under_the_pointer_or_while_the_sidebar_shows() {
        let on_the_button = Some(Point::new(336.0, 17.0));
        for (shown, pointer) in [(false, on_the_button), (true, None)] {
            let sidebar = if shown { &SHOWN } else { &HIDDEN };
            let Some(frame) = capture(sidebar, pointer) else {
                return;
            };
            assert!(washed(&frame, 327, 16), "left of the icon: {shown}");
            assert!(washed(&frame, 338, 5), "above the icon: {shown}");
            assert_eq!(frame.pixel(324, 3), Some(TITLE_BAR), "a round corner");
            assert_eq!(frame.pixel(323, 16), Some(TITLE_BAR), "left of the wash");
            assert_eq!(frame.pixel(352, 16), Some(TITLE_BAR), "right of it");
            assert_eq!(frame.pixel(355, 16), Some(TITLE_BAR), "before the foot's");
            assert_eq!(frame.pixel(338, 2), Some(TITLE_BAR), "above it");
            assert!(icon_drawn(&frame));
        }
    }

    // The box hangs from 38 down to 63.6, under the button, whose middle
    // is at 338, around text the real font measured.
    #[test]
    fn under_the_pointer_the_button_has_a_tooltip_hung_below_it_over_the_main_area() {
        let Some(frame) = capture(&SHOWN, Some(Point::new(336.0, 17.0))) else {
            return;
        };
        assert_eq!(frame.pixel(338, 36), Some(BACKGROUND), "under the strip");
        assert_eq!(frame.pixel(338, 38), Some(LINE), "the box's top edge");
        assert_eq!(frame.pixel(338, 40), Some(TOOLTIP));
        assert_eq!(frame.pixel(338, 61), Some(TOOLTIP));
        assert_eq!(frame.pixel(338, 66), Some(BACKGROUND), "below the box");
        let across: Vec<[u8; 4]> = (0..400).filter_map(|x| frame.pixel(x, 50)).collect();
        let lettered = across
            .iter()
            .filter(|&&pixel| brightness(pixel) > brightness(TOOLTIP) + 200)
            .count();
        assert!(lettered > 20, "its words: {lettered} bright pixels");
        let boxed = (0..400)
            .filter(|&x| frame.pixel(x, 40) == Some(TOOLTIP))
            .count();
        assert!(
            (60..200).contains(&boxed),
            "{boxed} pixels wide above its words"
        );
    }

    #[test]
    fn with_the_pointer_elsewhere_there_is_no_tooltip() {
        let Some(frame) = capture(&SHOWN, Some(Point::new(300.0, 17.0))) else {
            return;
        };
        assert_eq!(frame.pixel(92, 38), Some(HEAD));
        assert_eq!(frame.pixel(92, 61), Some(HEAD));
    }

    fn brightness(pixel: [u8; 4]) -> u32 {
        pixel[..3].iter().map(|&c| u32::from(c)).sum()
    }

    #[test]
    fn a_button_left_alone_has_no_wash() {
        let Some(frame) = capture(&HIDDEN, Some(Point::new(300.0, 17.0))) else {
            return;
        };
        assert_eq!(frame.pixel(81, 16), Some(TITLE_BAR));
        assert_eq!(frame.pixel(92, 5), Some(TITLE_BAR));
    }

    const ON_THE_PLUS: Point = Point::new(24.0, 51.0);

    // The middle of the plus, where its two strokes cross. At 16
    // pixels a stroke is a pixel and a third wide and lies across two
    // pixels, so each is most of the way to the icon's color.
    fn plus_drawn(frame: &Frame) -> bool {
        frame
            .pixel(24, 51)
            .is_some_and(|pixel| brightness(pixel) > brightness(HEAD) + 150)
    }

    #[test]
    fn the_plus_is_drawn_at_the_left_of_the_sidebars_head_and_bare_off_the_pointer() {
        let Some(frame) = capture(&SHOWN, None) else {
            return;
        };
        assert!(plus_drawn(&frame), "{:?}", frame.pixel(24, 51));
        assert_eq!(frame.pixel(18, 45), Some(HEAD), "between its arms");
        assert_eq!(frame.pixel(12, 39), Some(HEAD), "no wash behind it");
    }

    #[test]
    fn the_pointer_on_the_plus_washes_it_and_shows_its_tooltip() {
        let Some(frame) = capture(&SHOWN, Some(ON_THE_PLUS)) else {
            return;
        };
        assert!(plus_drawn(&frame));
        let wash = frame.pixel(13, 51).expect("a pixel");
        assert!(
            brightness(wash) > brightness(HEAD) + 30,
            "a wash behind it: {wash:?}"
        );
        assert_eq!(frame.pixel(8, 51), Some(HEAD), "and not past it");
        assert_eq!(frame.pixel(24, 71), Some(TOOLTIP), "under the button");
    }

    #[test]
    fn the_row_under_the_pointer_is_halfway_to_the_mark_of_the_one_in_front() {
        let Some(frame) = capture_with(&SHOWN, 2, Some(Point::new(120.0, 130.0))) else {
            return;
        };
        let in_front = frame.pixel(8, 78).expect("a pixel");
        let hovered = frame.pixel(8, 130).expect("a pixel");
        assert_ne!(in_front, SIDEBAR);
        for channel in 0..3 {
            let halfway = u8::midpoint(in_front[channel], SIDEBAR[channel]);
            let got = hovered[channel];
            assert!(
                got.abs_diff(halfway) <= 1,
                "{hovered:?} against {in_front:?}"
            );
        }
        assert_eq!(frame.pixel(8, 180), Some(SIDEBAR), "no third row");
        let Some(bare) = capture_with(&SHOWN, 2, None) else {
            return;
        };
        assert_eq!(bare.pixel(8, 130), Some(SIDEBAR), "bare off the pointer");
    }

    // How many pixels of the search field's line of words, at the
    // height of their middle, are lit well above the head behind them.
    fn lettered(frame: &Frame, from: u32, to: u32) -> usize {
        (from..to)
            .filter_map(|x| frame.pixel(x, 51))
            .filter(|&pixel| brightness(pixel) > brightness(HEAD) + 60)
            .count()
    }

    // Lucide's magnifier at 16 pixels: a ring whose left side is on
    // the icon's third pixel, around an empty middle.
    #[test]
    fn the_search_field_has_its_magnifier_and_its_placeholder_and_no_caret_at_rest() {
        let Some(frame) = capture(&SHOWN, None) else {
            return;
        };
        let ring = frame.pixel(44, 50).expect("a pixel");
        assert!(
            brightness(ring) > brightness(HEAD) + 60,
            "the ring: {ring:?}"
        );
        assert_eq!(frame.pixel(49, 50), Some(HEAD), "inside the ring");
        assert_eq!(frame.pixel(59, 51), Some(HEAD), "between it and the words");
        let words = lettered(&frame, 62, 222);
        assert!(words > 10, "the placeholder: {words} lit pixels");
        assert_eq!(
            lettered(&frame, 164, 222),
            0,
            "it ends well short of the edge"
        );
        assert_ne!(frame.pixel(63, 45), Some(CURSOR));
    }

    #[test]
    fn while_searching_the_caret_stands_at_the_start_of_an_empty_field() {
        let Some(frame) = capture(&searching(""), None) else {
            return;
        };
        for y in [43, 51, 58] {
            assert_eq!(frame.pixel(63, y), Some(CURSOR), "the caret at {y}");
        }
        assert_ne!(frame.pixel(63, 41), Some(CURSOR), "above it");
        assert_ne!(frame.pixel(63, 60), Some(CURSOR), "below it");
        assert_ne!(frame.pixel(66, 45), Some(CURSOR), "right of it");
    }

    // The words are the text's own color, far brighter than the
    // placeholder's, and the caret stands after them.
    #[test]
    fn what_is_typed_is_drawn_bright_with_the_caret_after_it() {
        let Some(frame) = capture(&searching("flux"), None) else {
            return;
        };
        let bright = (62..222)
            .filter_map(|x| frame.pixel(x, 51))
            .filter(|&pixel| brightness(pixel) > brightness(HEAD) + 300)
            .count();
        assert!(bright > 3, "the words: {bright} bright pixels");
        let caret = (62..222).find(|&x| frame.pixel(x, 44) == Some(CURSOR));
        assert!(
            caret.is_some_and(|x| (74..104).contains(&x)),
            "the caret, after four letters: {caret:?}"
        );
        assert_eq!(lettered(&frame, 114, 222), 0, "no placeholder behind them");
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

    // The line down the sidebar icon, near the title bar's far end, left
    // of the foot's: at 16 pixels its strokes are a pixel and a third
    // wide, so no pixel takes the icon's color whole, but this one is
    // most of the way there.
    fn icon_drawn(frame: &Frame) -> bool {
        frame
            .pixel(336, 17)
            .is_some_and(|pixel| brightness(pixel) > brightness(TITLE_BAR) + 200)
    }
}

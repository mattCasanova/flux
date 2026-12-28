// Which block a point of a pane is on, and the button its header has for
// the rest while the pointer is over it.

use flux_blocks::Scrollback;
use flux_cells::Row;
use flux_drawlist::{DrawList, Icon};
use flux_math::{GridSize, Padding, Point, Rect, RowsTall, RowsUp};
use flux_mux::PaneId;
use flux_paneframe::{BlockId, CommandLine, End, PaneFrame};
use flux_testscene::{CELL, Given, given};
use flux_views::{BlockSpot, MainArea, Root, Sidebar, SidebarForm, View as _};

use crate::helpers::AsContext as _;

const WINDOW: Rect = Rect::new(0.0, 0.0, 1000.0, 600.0);
const SIDEBAR: Sidebar = Sidebar::new(SidebarForm::Full, 230.0);
const ROOT: Root<'static> = Root {
    sidebar: &SIDEBAR,
    main_area: &MainArea::new(Padding::NONE),
    window_buttons_width: 78.0,
    foot_is: flux_views::FootIs::Off,
    zoom: 1.0,
};
// A row and a half: 24 points of the made-up cell's 16 a row.
const STRIP: f32 = 24.0;
const ENDED: End = End::Known {
    exit_code: 0,
    ran_for: None,
};

fn rows(texts: &[&str]) -> Vec<Row> {
    texts.iter().map(|text| Row::from(*text)).collect()
}

// A row of no prompt's; `make`, which printed two rows and may have ended;
// and then `ls`. Eight rows of it, from so far down.
fn frame(down: f32, has_ended: bool) -> PaneFrame {
    let tall = RowsTall::new(STRIP / CELL.height);
    let mut kept = Scrollback::new(99);
    kept.keep(&rows(&["hi"]));
    kept.start_prompt(0, Some(b"/tmp/a".to_vec().into()));
    kept.start(&rows(&["make"]), CommandLine::NotKnown, None);
    if has_ended {
        kept.end(&rows(&["1", "2"]), ENDED);
        kept.start_prompt(0, None);
        kept.start(&rows(&["ls"]), CommandLine::NotKnown, None);
    } else {
        kept.keep(&rows(&["1", "2"]));
    }
    let under = rows(&["3", "4", "5", "6", "7", "8"]);
    let column = kept.column(&under, 80).with_strips(tall);
    let first = column.top_of_last(RowsTall::of_rows(100));
    let top = column.moved(first, RowsUp::new(-down)).unwrap_or(first);
    let view = column.in_view(top, RowsTall::of_rows(8));
    let stuck = view.stuck().cloned();
    let (rows, off, strips) = view.into_parts();
    let size = GridSize {
        columns: 80,
        rows: 8,
    };
    PaneFrame::new(size, rows)
        .with_scrolled_off(off)
        .with_strips(strips, tall)
        .with_stuck(stuck)
}

struct Scene {
    given: Given,
    pane: PaneId,
    place: Rect,
    frame: PaneFrame,
}

impl Scene {
    fn of(frame: PaneFrame) -> Self {
        let mut given = given();
        let places = given.tabs.current_tab().map(|tab| {
            let room = ROOT.panes_room(WINDOW);
            tab.places(room)
        });
        let (pane, place) = places.expect("a tab")[0];
        given.frames.insert(pane, frame.clone());
        Self {
            given,
            pane,
            place,
            frame,
        }
    }

    // So far down the pane, and across it.
    fn point(&self, across: f32, down: f32) -> Point {
        Point::new(self.place.origin.x + across, self.place.origin.y + down)
    }

    fn at(&self, across: f32, down: f32) -> Option<BlockSpot> {
        let on = (self.pane, self.point(across, down));
        ROOT.block_at(WINDOW, on, self.given.context(None))
    }

    fn block_at(&self, down: f32) -> Option<BlockId> {
        self.at(40.0, down).map(|spot| spot.block)
    }

    // The block of each header in view, and how far down the pane it is.
    fn headers(&self) -> Vec<(BlockId, f32)> {
        let strips = self.frame.strips().iter();
        strips
            .map(|strip| (strip.heads.prompt.block, strip.top.get() * CELL.height))
            .collect()
    }

    // Where the button of a header so far down is: 20 a side, in the
    // middle of the 22 by 24 its header keeps at its right end.
    fn button(&self, down: f32) -> Rect {
        let top = self.place.origin.y + down + 2.0;
        Rect::new(self.place.right() - 21.0, top, 20.0, 20.0)
    }

    fn dots(&self, pointer: Option<Point>) -> Vec<Rect> {
        let mut list = DrawList::new();
        ROOT.draw(WINDOW, self.given.context(pointer), &mut list);
        let dots = list
            .icons()
            .filter(|(icon, ..)| *icon == Icon::EllipsisVertical);
        dots.map(|(_, rect, _)| rect).collect()
    }
}

// The row of no prompt's at none, `make`'s header at one row, its line and
// two rows under that, and `ls`'s header at five and a half.
#[test]
fn a_point_on_a_header_or_on_a_row_under_it_is_on_that_header_s_block() {
    let scene = Scene::of(frame(0.0, true));
    let headers = scene.headers();
    let [(make, 16.0), (ls, at)] = headers[..] else {
        panic!("two headers are in view: {headers:?}");
    };
    assert!((at - 88.0).abs() < f32::EPSILON, "{at}");
    assert_ne!(make, ls);
    for (down, block) in [
        (17.0, make),
        (39.0, make),
        (41.0, make),
        (87.0, make),
        (88.0, ls),
        (111.0, ls),
        (113.0, ls),
    ] {
        assert_eq!(scene.block_at(down), Some(block), "{down}");
    }
    assert_eq!(scene.block_at(8.0), None, "a row no header heads");
    let on_a_row = scene.at(40.0, 60.0).expect("on make's rows");
    assert_eq!(on_a_row.button, scene.button(16.0), "its header's own");
    assert!(!on_a_row.is_on_the_button);
}

#[test]
fn the_button_is_at_the_right_end_of_the_block_s_header() {
    let scene = Scene::of(frame(0.0, true));
    let wide = scene.place.size.width;
    let on_it = scene.at(wide - 11.0, 28.0).expect("on make's header");
    assert_eq!(on_it.button, scene.button(16.0));
    assert!(on_it.is_on_the_button);
    for (across, down) in [
        (wide - 23.0, 28.0),
        (wide - 11.0, 17.0),
        (wide - 11.0, 50.0),
    ] {
        let beside = scene.at(across, down).expect("on make's block");
        assert!(!beside.is_on_the_button, "{across} {down}");
    }
    let of_the_next = scene.at(wide - 11.0, 100.0).expect("on ls's header");
    assert_eq!(of_the_next.button, scene.button(88.0));
    assert!(of_the_next.is_on_the_button);
}

// Three rows down, `make`'s header is off the top and stays there, with its
// line under it: 40 points of the pane's top.
#[test]
fn rows_under_a_header_that_stays_at_the_top_are_its_block_s_and_its_button_is_on_it() {
    let scene = Scene::of(frame(4.0, false));
    assert_eq!(scene.headers(), [], "its own strip is off the top");
    let make = scene.frame.stuck().map(|stuck| stuck.heads.prompt.block);
    assert!(make.is_some(), "and it stays there");
    for down in [1.0, 23.0, 39.0, 41.0, 79.0] {
        assert_eq!(scene.block_at(down), make, "{down}");
    }
    let spot = scene.at(40.0, 60.0).expect("on its rows");
    assert_eq!(spot.button, scene.button(0.0));
}

#[test]
fn a_point_off_the_pane_s_rows_is_on_no_block() {
    let scene = Scene::of(frame(0.0, true));
    let Rect { size, .. } = scene.place;
    for (across, down) in [(-1.0, 28.0), (size.width + 1.0, 28.0), (40.0, -1.0)] {
        assert_eq!(scene.at(across, down), None, "{across} {down}");
    }
}

#[test]
fn the_button_is_drawn_on_the_header_of_the_block_the_pointer_is_over_and_on_no_other() {
    let scene = Scene::of(frame(0.0, true));
    let inside = |button: Rect| Rect::new(button.origin.x + 4.0, button.origin.y + 4.0, 12.0, 12.0);
    assert_eq!(scene.dots(None), []);
    assert_eq!(
        scene.dots(Some(Point::new(100.0, 300.0))),
        [],
        "the sidebar"
    );
    assert_eq!(scene.dots(Some(scene.point(40.0, 8.0))), [], "no block");
    for down in [20.0, 60.0] {
        let over_make = scene.dots(Some(scene.point(40.0, down)));
        assert_eq!(over_make, [inside(scene.button(16.0))], "{down}");
    }
    let over_ls = scene.dots(Some(scene.point(40.0, 113.0)));
    assert_eq!(over_ls, [inside(scene.button(88.0))]);
}

#[test]
fn the_button_under_the_pointer_has_a_wash_behind_it() {
    let scene = Scene::of(frame(0.0, true));
    let button = scene.button(16.0);
    let washes = |pointer: Point| {
        let mut list = DrawList::new();
        ROOT.draw(WINDOW, scene.given.context(Some(pointer)), &mut list);
        let wash = scene.given.theme.ui.tab_text.with_alpha(0.18);
        let washed = list
            .rects()
            .filter(|(rect, color)| *color == wash && scene.place.contains(rect.origin));
        washed.map(|(rect, _)| rect).collect::<Vec<Rect>>()
    };
    let on_it = Point::new(button.origin.x + 10.0, button.origin.y + 10.0);
    assert_eq!(washes(on_it), [button]);
    assert_eq!(washes(scene.point(40.0, 28.0)), []);
}

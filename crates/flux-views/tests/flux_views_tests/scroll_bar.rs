// The bar at a pane's right edge while its view is scrolled.

use flux_drawlist::DrawList;
use flux_math::{GridSize, Padding, Rect};
use flux_paneframe::{PaneFrame, Through};
use flux_testscene::{Given, given};
use flux_views::{MainArea, Root, Sidebar, SidebarForm, View as _};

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
// Ten rows are in view.
const SIZE: GridSize = GridSize {
    columns: 80,
    rows: 10,
};

struct Drawn {
    given: Given,
    place: Rect,
    list: DrawList,
}

// A pane whose frame says so of where its view is.
fn drawn(through: Option<Through>) -> Drawn {
    let mut given = given();
    let places = given.tabs.current_tab().map(|tab| {
        let room = ROOT.panes_room(WINDOW);
        tab.places(room)
    });
    let (pane, place) = places.expect("a tab")[0];
    let frame = PaneFrame::new(SIZE, Vec::new()).with_through(through);
    given.frames.insert(pane, frame);
    let mut list = DrawList::new();
    ROOT.draw(WINDOW, given.context(None), &mut list);
    Drawn { given, place, list }
}

impl Drawn {
    fn track(&self) -> Option<Rect> {
        let color = self.given.theme.ui.scrollbar_track;
        let mut rects = self.list.rects().filter(|(_, its)| *its == color);
        rects.next().map(|(rect, _)| rect)
    }

    fn thumb(&self) -> Option<Rect> {
        let color = self.given.theme.ui.scrollbar_thumb;
        let mut rects = self.list.rects().filter(|(_, its)| *its == color);
        rects.next().map(|(rect, _)| rect)
    }
}

// With ninety lines above where it rests.
fn scrolled(above: usize, lines: usize) -> Drawn {
    drawn(Some(Through {
        above,
        at_rest: 90,
        lines,
    }))
}

fn near(one: f32, other: f32) -> bool {
    (one - other).abs() < 0.01
}

// Three points wide and one in from the pane's edge, down all its rows: the
// room a header's button leaves there.
#[test]
fn a_view_scrolled_has_a_track_down_its_pane_s_right_edge() {
    let scene = scrolled(45, 100);
    let Rect { origin, size } = scene.place;
    assert_eq!(
        scene.track(),
        Some(Rect::new(
            scene.place.right() - 4.0,
            origin.y,
            3.0,
            size.height
        ))
    );
    let round = |(_, radius, _): &(Rect, f32, _)| near(*radius, 1.5);
    assert_eq!(scene.list.shaped().filter(round).count(), 2, "both round");
}

// Ten rows of a hundred lines are a tenth of the track, and a view half the
// way to its rest has as much of the track over its thumb as under it.
#[test]
fn the_thumb_is_as_much_of_the_track_as_is_in_view_and_as_far_down_it_as_the_view_is() {
    let scene = scrolled(45, 100);
    let (track, thumb) = (scene.track().expect("one"), scene.thumb().expect("one"));
    assert!(near(thumb.size.height, track.size.height / 10.0));
    assert_eq!((thumb.origin.x, thumb.size.width), (track.origin.x, 3.0));
    let over = thumb.origin.y - track.origin.y;
    let under = track.bottom() - thumb.bottom();
    assert!(near(over, under), "{over} over it and {under} under");
}

#[test]
fn at_the_oldest_line_the_thumb_is_at_the_track_s_top_and_by_its_rest_at_its_foot() {
    let at_the_top = scrolled(0, 100);
    let track = at_the_top.track().expect("one");
    assert!(near(
        at_the_top.thumb().expect("one").origin.y,
        track.origin.y
    ));
    let by_its_rest = scrolled(90, 100);
    assert!(near(
        by_its_rest.thumb().expect("one").bottom(),
        track.bottom()
    ));
}

#[test]
fn a_thumb_is_never_too_short_to_see_nor_longer_than_its_track() {
    let of_many = scrolled(45, 1_000_000);
    assert!(near(of_many.thumb().expect("one").size.height, 16.0));
    let of_few = scrolled(45, 4);
    assert_eq!(of_few.thumb(), of_few.track());
}

#[test]
fn a_view_at_rest_has_no_bar_nor_one_with_nothing_above_its_rest() {
    let at_rest = drawn(None);
    assert_eq!((at_rest.track(), at_rest.thumb()), (None, None));
    let nowhere_to_go = drawn(Some(Through {
        above: 0,
        at_rest: 0,
        lines: 3,
    }));
    assert_eq!(nowhere_to_go.track(), None);
    assert_eq!(nowhere_to_go.thumb(), None);
}

use flux_drawlist::DrawList;
use flux_math::{Point, Rect};
use flux_mux::{Axis, Divider, DividerMove, Gap, Mux, NoSplit, PaneId};

use crate::constants::{LINE, PANE_EDGE_SLACK, PANE_FLOOR};
use crate::hit::Hit;
use crate::view::{Context, View};

// Beside the sidebar: the panes of the tab in front, as the old Flux
// drew them. A line runs down the middle of each gap, and the pane in
// focus is outlined while there is another to tell it from. A pane is
// empty until a shell fills it. A point inside a pane hits that pane,
// and one in a gap hits the gap. A gap can be dragged, as in the old
// Flux: a press on it takes hold, and until it is let go the gap
// follows the pointer, as far as leaves each pane its floor.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MainArea {
    held: Option<Divider>,
}

impl MainArea {
    #[must_use]
    pub const fn new() -> Self {
        Self { held: None }
    }

    // The pane in focus is split, the panes lying in `room`, if
    // that leaves each half a pane's floor.
    pub fn split(axis: Axis, room: Rect, tabs: &mut Mux) -> Result<PaneId, NoSplit> {
        tabs.split(axis, room, PANE_FLOOR)
    }

    pub const fn take_hold(&mut self, gap: Divider) {
        self.held = Some(gap);
    }

    // While it does, no move is anything else's.
    #[must_use]
    pub const fn holds_pointer(&self) -> bool {
        self.held.is_some()
    }

    // Which way the gap held moves.
    #[must_use]
    pub const fn held_axis(&self) -> Option<Axis> {
        match self.held {
            Some(gap) => Some(gap.axis()),
            None => None,
        }
    }

    // The gap held goes to `to`, the panes lying in `room`. True when
    // it moved. A gap that is no longer there (its tab left the
    // front, or a pane beside it closed) is let go.
    pub fn drag(&mut self, to: Point, room: Rect, tabs: &mut Mux) -> bool {
        let Some(held) = self.held else {
            return false;
        };
        match tabs.move_divider(held, to, room, PANE_FLOOR) {
            DividerMove::Moved => true,
            DividerMove::Stayed => false,
            DividerMove::Gone => {
                log::debug!("the gap held is gone: let go");
                self.held = None;
                false
            }
        }
    }

    // True when a gap was held.
    pub const fn let_go(&mut self) -> bool {
        self.held.take().is_some()
    }
}

impl View for MainArea {
    fn draw(&self, bounds: Rect, context: Context<'_>, list: &mut DrawList) {
        list.rect(bounds, context.theme.background);
        let Some(tab) = context.tabs.current_tab() else {
            return;
        };
        let gaps = tab.gaps(bounds);
        for gap in &gaps {
            list.rect(line_in(*gap), context.theme.ui.divider);
        }
        let Some(gap) = gaps.first() else {
            return;
        };
        let Some(pane) = tab.focus_place(bounds) else {
            log::error!(
                "the pane in focus, {:?}, has no place in its tab: no outline is drawn",
                tab.focus()
            );
            return;
        };
        let thick = gap.rect.size.width.min(gap.rect.size.height);
        for side in outline(pane, thick, bounds) {
            list.rect(side, context.theme.ui.pane_accent);
        }
    }

    // A gap, else a pane, anywhere inside it. No point is in both.
    fn hit(&self, bounds: Rect, context: Context<'_>, at: Point) -> Option<Hit> {
        let tab = context.tabs.current_tab()?;
        tab.divider_at(at, bounds).map(Hit::Gap).or_else(|| {
            tab.places(bounds)
                .into_iter()
                .find(|(_, place)| place.contains(at))
                .map(|(id, _)| Hit::Pane(id))
        })
    }
}

// How far into a gap its line starts: the middle, on a whole point.
fn middle(gap: f32) -> f32 {
    ((gap - LINE) / 2.0).floor()
}

fn line_in(gap: Gap) -> Rect {
    let Rect { origin, size } = gap.rect;
    match gap.axis {
        Axis::Across => Rect::new(origin.x + middle(size.width), origin.y, LINE, size.height),
        Axis::Down => Rect::new(origin.x, origin.y + middle(size.height), size.width, LINE),
    }
}

// The four sides of the line round the pane in focus: top, bottom,
// left, right. Where the pane meets another, the side runs down the
// middle of the gap between them, over that gap's line; where it is
// at the edge of the room, the side is on that edge.
fn outline(pane: Rect, gap: f32, room: Rect) -> [Rect; 4] {
    let before = gap - middle(gap);
    let after = middle(gap) + LINE;
    let at_edge = |side: f32, edge: f32| (side - edge).abs() < PANE_EDGE_SLACK;
    let left = if at_edge(pane.origin.x, room.origin.x) {
        room.origin.x
    } else {
        pane.origin.x - before
    };
    let top = if at_edge(pane.origin.y, room.origin.y) {
        room.origin.y
    } else {
        pane.origin.y - before
    };
    let right = if at_edge(pane.right(), room.right()) {
        room.right()
    } else {
        pane.right() + after
    };
    let bottom = if at_edge(pane.bottom(), room.bottom()) {
        room.bottom()
    } else {
        pane.bottom() + after
    };
    let (wide, tall) = (right - left, bottom - top);
    [
        Rect::new(left, top, wide, LINE),
        Rect::new(left, bottom - LINE, wide, LINE),
        Rect::new(left, top, LINE, tall),
        Rect::new(right - LINE, top, LINE, tall),
    ]
}

#[cfg(test)]
mod tests {
    use flux_color::Color;
    use flux_drawlist::DrawList;
    use flux_math::{Point, Rect};
    use flux_mux::{Axis, Divider, NoSplit, PaneId};

    use super::MainArea;
    use crate::hit::Hit;
    use crate::view::View;
    use crate::view::tests::{Given, given, given_tabs};

    // Below the title bar, beside a sidebar 230 points wide.
    const BOUNDS: Rect = Rect::new(230.0, 34.0, 1014.0, 614.0);

    fn split(given: &mut Given, axis: Axis) {
        MainArea::split(axis, BOUNDS, &mut given.tabs).unwrap_or_else(|error| panic!("{error}"));
    }

    fn drawn(given: &Given) -> Vec<(Rect, Color)> {
        let mut list = DrawList::new();
        MainArea::new().draw(BOUNDS, given.context(None), &mut list);
        assert_eq!(
            list.texts().count(),
            0,
            "a pane is empty until a shell fills it"
        );
        list.rects().collect()
    }

    fn of(drawn: &[(Rect, Color)], color: Color) -> Vec<Rect> {
        drawn
            .iter()
            .filter(|(_, its)| *its == color)
            .map(|(rect, _)| *rect)
            .collect()
    }

    #[test]
    fn one_pane_is_the_background_with_no_line_and_no_outline() {
        let given = given();
        assert_eq!(drawn(&given), [(BOUNDS, given.theme.background)]);
    }

    #[test]
    fn with_no_tab_only_the_background_is_drawn() {
        let given = given_tabs(0, 0);
        assert_eq!(drawn(&given), [(BOUNDS, given.theme.background)]);
    }

    #[test]
    fn a_split_across_draws_a_line_down_the_middle_of_its_gap() {
        let mut given = given();
        split(&mut given, Axis::Across);
        // The gap is from 730 to 744: its line is 6 points in.
        assert_eq!(
            of(&drawn(&given), given.theme.ui.divider),
            [Rect::new(736.0, 34.0, 1.0, 614.0)]
        );
    }

    #[test]
    fn a_split_down_draws_a_line_across_the_middle_of_its_gap() {
        let mut given = given();
        split(&mut given, Axis::Down);
        assert_eq!(
            of(&drawn(&given), given.theme.ui.divider),
            [Rect::new(230.0, 340.0, 1014.0, 1.0)]
        );
    }

    // The new pane, on the right, has the focus. Its left side is on
    // the gap's line; the others are on the room's edges.
    #[test]
    fn the_pane_in_focus_is_outlined_over_the_gaps_line_and_along_the_rooms_edges() {
        let mut given = given();
        split(&mut given, Axis::Across);
        assert_eq!(
            of(&drawn(&given), given.theme.ui.pane_accent),
            [
                Rect::new(736.0, 34.0, 508.0, 1.0),
                Rect::new(736.0, 647.0, 508.0, 1.0),
                Rect::new(736.0, 34.0, 1.0, 614.0),
                Rect::new(1243.0, 34.0, 1.0, 614.0),
            ]
        );
    }

    #[test]
    fn the_outline_is_drawn_last_so_it_covers_the_line_it_runs_over() {
        let mut given = given();
        split(&mut given, Axis::Across);
        let drawn = drawn(&given);
        let colors: Vec<Color> = drawn.iter().map(|(_, color)| *color).collect();
        let accent = given.theme.ui.pane_accent;
        assert_eq!(
            colors,
            [
                given.theme.background,
                given.theme.ui.divider,
                accent,
                accent,
                accent,
                accent,
            ]
        );
    }

    // A on the left; on the right, B over C, and C has the focus: its
    // top is on the line between B and C, its left on the line beside A.
    #[test]
    fn a_pane_inside_two_splits_is_outlined_over_both_their_lines() {
        let mut given = given();
        split(&mut given, Axis::Across);
        split(&mut given, Axis::Down);
        let drawn = drawn(&given);
        assert_eq!(
            of(&drawn, given.theme.ui.divider),
            [
                Rect::new(736.0, 34.0, 1.0, 614.0),
                Rect::new(744.0, 340.0, 500.0, 1.0),
            ]
        );
        assert_eq!(
            of(&drawn, given.theme.ui.pane_accent),
            [
                Rect::new(736.0, 340.0, 508.0, 1.0),
                Rect::new(736.0, 647.0, 508.0, 1.0),
                Rect::new(736.0, 340.0, 1.0, 308.0),
                Rect::new(1243.0, 340.0, 1.0, 308.0),
            ]
        );
    }

    #[test]
    fn closing_the_pane_in_focus_outlines_the_one_that_takes_the_focus() {
        let mut given = given();
        split(&mut given, Axis::Across);
        split(&mut given, Axis::Down);
        assert!(!given.tabs.close_pane());
        // B has the whole right side again.
        assert_eq!(
            of(&drawn(&given), given.theme.ui.pane_accent),
            [
                Rect::new(736.0, 34.0, 508.0, 1.0),
                Rect::new(736.0, 647.0, 508.0, 1.0),
                Rect::new(736.0, 34.0, 1.0, 614.0),
                Rect::new(1243.0, 34.0, 1.0, 614.0),
            ]
        );
        assert!(!given.tabs.close_pane());
        assert_eq!(drawn(&given), [(BOUNDS, given.theme.background)]);
    }

    #[test]
    fn it_is_the_tab_in_front_whose_panes_are_drawn() {
        let mut given = given_tabs(2, 0);
        split(&mut given, Axis::Across);
        assert_eq!(drawn(&given).len(), 6);
        given.tabs.select_tab(1);
        assert_eq!(drawn(&given), [(BOUNDS, given.theme.background)]);
    }

    fn hit(given: &Given, at: Point) -> Option<Hit> {
        MainArea::new().hit(BOUNDS, given.context(None), at)
    }

    // The panes of the tab in front, left to right and top to bottom.
    fn panes(given: &Given) -> Vec<PaneId> {
        given
            .tabs
            .current_tab()
            .map_or_default(|tab| tab.places(BOUNDS).iter().map(|(id, _)| *id).collect())
    }

    // A from 230 to 730; the gap; on the right, B over C from 744.
    #[test]
    fn a_point_inside_a_pane_hits_that_pane() {
        let mut given = given();
        split(&mut given, Axis::Across);
        split(&mut given, Axis::Down);
        let panes = panes(&given);
        assert_eq!(
            hit(&given, Point::new(400.0, 300.0)),
            Some(Hit::Pane(panes[0]))
        );
        assert_eq!(
            hit(&given, Point::new(900.0, 100.0)),
            Some(Hit::Pane(panes[1]))
        );
        assert_eq!(
            hit(&given, Point::new(900.0, 500.0)),
            Some(Hit::Pane(panes[2]))
        );
        assert_eq!(
            hit(&given, Point::new(729.0, 300.0)),
            Some(Hit::Pane(panes[0])),
            "the last point of A"
        );
    }

    fn gap_at(given: &Given, at: Point) -> Divider {
        match hit(given, at) {
            Some(Hit::Gap(gap)) => gap,
            other => panic!("{at:?} is on {other:?}, not a gap"),
        }
    }

    // A, then the gap from 730 to 744, then B over C with their gap
    // from 334 to 348.
    #[test]
    fn a_point_in_a_gap_hits_that_gap_and_no_pane() {
        let mut given = given();
        split(&mut given, Axis::Across);
        split(&mut given, Axis::Down);
        for x in [730.0, 736.0, 743.0] {
            let gap = gap_at(&given, Point::new(x, 300.0));
            assert_eq!(gap.axis(), Axis::Across, "{x}");
        }
        assert_eq!(gap_at(&given, Point::new(900.0, 340.0)).axis(), Axis::Down);
        assert_eq!(
            gap_at(&given, Point::new(736.0, 340.0)).axis(),
            Axis::Across,
            "where the two meet, the outer gap has the point"
        );
    }

    // How wide each pane of the tab in front is, in order.
    fn widths(given: &Given) -> Vec<f32> {
        given.tabs.current_tab().map_or_default(|tab| {
            tab.places(BOUNDS)
                .iter()
                .map(|(_, place)| place.size.width)
                .collect()
        })
    }

    // BOUNDS is 1014 by 614, and a pane's floor is 160 by 80:
    // across, halves of 500, 243, then 114.5; down, of 300, 143, 64.5.
    #[test]
    fn a_split_that_would_leave_panes_under_the_floor_is_refused() {
        let mut across = given();
        split(&mut across, Axis::Across);
        split(&mut across, Axis::Across);
        assert_eq!(
            MainArea::split(Axis::Across, BOUNDS, &mut across.tabs),
            Err(NoSplit::TooSmall)
        );
        assert_eq!(widths(&across).len(), 3);
        let mut down = given();
        split(&mut down, Axis::Down);
        split(&mut down, Axis::Down);
        assert_eq!(
            MainArea::split(Axis::Down, BOUNDS, &mut down.tabs),
            Err(NoSplit::TooSmall)
        );
        assert!(
            MainArea::split(Axis::Across, BOUNDS, &mut down.tabs).is_ok(),
            "across, the same pane has the room"
        );
    }

    #[test]
    fn a_gap_taken_hold_of_is_held_until_let_go() {
        let mut given = given();
        split(&mut given, Axis::Down);
        let mut area = MainArea::new();
        assert!(!area.holds_pointer());
        assert_eq!(area.held_axis(), None);
        assert!(!area.let_go(), "nothing was held");
        area.take_hold(gap_at(&given, Point::new(600.0, 340.0)));
        assert!(area.holds_pointer());
        assert_eq!(area.held_axis(), Some(Axis::Down));
        assert!(area.let_go());
        assert!(!area.holds_pointer());
    }

    // Pressed 4 points into the gap and moved 100 to the right: the
    // gap goes 100 to the right, and does not jump to the pointer.
    #[test]
    fn a_held_gap_follows_the_pointer_and_its_two_sides_share_the_room_anew() {
        let mut given = given();
        split(&mut given, Axis::Across);
        assert_eq!(widths(&given), [500.0, 500.0]);
        let mut area = MainArea::new();
        area.take_hold(gap_at(&given, Point::new(734.0, 300.0)));
        assert!(area.drag(Point::new(834.0, 300.0), BOUNDS, &mut given.tabs));
        assert_eq!(widths(&given), [600.0, 400.0]);
        assert!(
            !area.drag(Point::new(834.0, 500.0), BOUNDS, &mut given.tabs),
            "a move along the gap moves nothing"
        );
        assert_eq!(
            of(&drawn(&given), given.theme.ui.divider),
            [Rect::new(836.0, 34.0, 1.0, 614.0)],
            "the line is drawn where the gap went"
        );
    }

    #[test]
    fn a_drag_leaves_each_pane_its_floor() {
        let mut given = given();
        split(&mut given, Axis::Across);
        let mut area = MainArea::new();
        area.take_hold(gap_at(&given, Point::new(734.0, 300.0)));
        assert!(area.drag(Point::new(-5_000.0, 300.0), BOUNDS, &mut given.tabs));
        assert_eq!(widths(&given), [160.0, 840.0]);
        assert!(area.drag(Point::new(5_000.0, 300.0), BOUNDS, &mut given.tabs));
        assert_eq!(widths(&given), [840.0, 160.0]);
        assert!(area.holds_pointer(), "held at the limit, not let go");
    }

    #[test]
    fn a_drag_with_nothing_held_moves_nothing() {
        let mut given = given();
        split(&mut given, Axis::Across);
        let mut area = MainArea::new();
        assert!(!area.drag(Point::new(834.0, 300.0), BOUNDS, &mut given.tabs));
        assert_eq!(widths(&given), [500.0, 500.0]);
    }

    #[test]
    fn a_held_gap_whose_pane_closes_is_let_go() {
        let mut given = given();
        split(&mut given, Axis::Across);
        let mut area = MainArea::new();
        area.take_hold(gap_at(&given, Point::new(734.0, 300.0)));
        assert!(!given.tabs.close_pane());
        assert!(!area.drag(Point::new(834.0, 300.0), BOUNDS, &mut given.tabs));
        assert!(!area.holds_pointer());
    }

    #[test]
    fn a_held_gap_whose_tab_leaves_the_front_is_let_go() {
        let mut given = given_tabs(2, 0);
        split(&mut given, Axis::Across);
        let mut area = MainArea::new();
        area.take_hold(gap_at(&given, Point::new(734.0, 300.0)));
        given.tabs.select_tab(1);
        assert!(!area.drag(Point::new(834.0, 300.0), BOUNDS, &mut given.tabs));
        assert!(!area.holds_pointer());
        given.tabs.select_tab(0);
        assert_eq!(
            widths(&given),
            [500.0, 500.0],
            "the other tab's panes are as they were"
        );
    }

    #[test]
    fn a_tabs_one_pane_is_hit_anywhere_in_the_main_area_and_with_no_tab_nothing_is() {
        let given = given();
        let panes = panes(&given);
        assert_eq!(
            hit(&given, Point::new(231.0, 35.0)),
            Some(Hit::Pane(panes[0]))
        );
        assert_eq!(hit(&given_tabs(0, 0), Point::new(600.0, 300.0)), None);
    }
}

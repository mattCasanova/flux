use flux_drawlist::DrawList;
use flux_math::{Point, Rect};
use flux_mux::{Axis, Gap};

use crate::constants::{LINE, PANE_EDGE_SLACK};
use crate::hit::Hit;
use crate::view::{Context, View};

// Beside the sidebar: the panes of the tab in front, as the old Flux
// drew them. A line runs down the middle of each gap, and the pane in
// focus is outlined while there is another to tell it from. A pane is
// empty until a shell fills it. A point inside a pane hits that pane.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct MainArea;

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
        let focus = tab.focus();
        let Some((_, pane)) = tab.places(bounds).into_iter().find(|(id, _)| *id == focus) else {
            log::error!(
                "the pane in focus, {focus:?}, has no place in its tab: no outline is drawn"
            );
            return;
        };
        let thick = gap.rect.size.width.min(gap.rect.size.height);
        for side in outline(pane, thick, bounds) {
            list.rect(side, context.theme.ui.pane_accent);
        }
    }

    // A pane, anywhere inside it. The gaps between panes are no
    // pane's.
    fn hit(&self, bounds: Rect, context: Context<'_>, at: Point) -> Option<Hit> {
        context
            .tabs
            .current_tab()?
            .places(bounds)
            .into_iter()
            .find(|(_, place)| place.contains(at))
            .map(|(id, _)| Hit::Pane(id))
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
    use flux_mux::{Axis, PaneId};

    use super::MainArea;
    use crate::hit::Hit;
    use crate::view::View;
    use crate::view::tests::{Given, given, given_tabs};

    // Below the title bar, beside a sidebar 230 points wide.
    const BOUNDS: Rect = Rect::new(230.0, 34.0, 1014.0, 614.0);

    fn split(given: &mut Given, axis: Axis) {
        given
            .tabs
            .split(axis)
            .unwrap_or_else(|error| panic!("{error}"));
    }

    fn drawn(given: &Given) -> Vec<(Rect, Color)> {
        let mut list = DrawList::new();
        MainArea.draw(BOUNDS, given.context(None), &mut list);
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
        MainArea.hit(BOUNDS, given.context(None), at)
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

    #[test]
    fn a_point_in_a_gap_hits_no_pane() {
        let mut given = given();
        split(&mut given, Axis::Across);
        split(&mut given, Axis::Down);
        for in_a_gap in [
            Point::new(730.0, 300.0),
            Point::new(736.0, 300.0),
            Point::new(743.0, 300.0),
            Point::new(900.0, 340.0),
        ] {
            assert_eq!(hit(&given, in_a_gap), None, "{in_a_gap:?}");
        }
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

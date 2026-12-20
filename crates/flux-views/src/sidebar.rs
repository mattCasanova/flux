use flux_drawlist::{DrawList, Text};
use flux_font::{Face, Font, Weight};
use flux_math::{Point, Rect};

use crate::constants::{
    LINE, ROW_GAP, ROW_HEIGHT, ROW_INSET, ROW_PADDING, SIDEBAR_HEAD, SIDEBAR_TOP_PADDING, TEXT_SIZE,
};
use crate::view::{Context, View};
use flux_keys::Action;

// A row a tab, in the mux's order, each called by its title; the tab
// in front is marked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Sidebar<'a> {
    pub(crate) titles: &'a [&'a str],
    pub(crate) current: usize,
}

const FONT: Font = Font {
    face: Face::Ui,
    size: TEXT_SIZE,
    weight: Weight::Regular,
};

impl View for Sidebar<'_> {
    fn draw(&self, bounds: Rect, context: Context<'_>, list: &mut DrawList) {
        let ui = &context.theme.ui;
        list.rect(bounds, ui.tab_bg);
        list.rect(edge(bounds), ui.divider);
        let mut row = first_row(bounds);
        for (index, &title) in self.titles.iter().enumerate() {
            let in_front = index == self.current;
            if in_front {
                list.rect(row, ui.tab_focused_bg);
            }
            list.text(Text {
                content: title.to_owned(),
                origin: Point::new(
                    row.origin.x + ROW_PADDING,
                    row.origin.y + (row.size.height - FONT.line_height()) / 2.0,
                ),
                font: FONT,
                color: if in_front {
                    ui.tab_focused_text
                } else {
                    ui.tab_text
                },
            });
            row.origin.y += ROW_HEIGHT + ROW_GAP;
        }
    }

    fn click(&self, _bounds: Rect, _context: Context<'_>, _at: Point) -> Option<Action> {
        None
    }
}

fn first_row(bounds: Rect) -> Rect {
    let Rect { origin, size } = bounds;
    Rect::new(
        origin.x + ROW_INSET,
        origin.y + SIDEBAR_TOP_PADDING + SIDEBAR_HEAD,
        (size.width - 2.0 * ROW_INSET).max(0.0),
        ROW_HEIGHT,
    )
}

// Inside the sidebar's right side, between it and what is beside it.
fn edge(bounds: Rect) -> Rect {
    let width = LINE.min(bounds.size.width);
    Rect::new(
        bounds.right() - width,
        bounds.origin.y,
        width,
        bounds.size.height,
    )
}

#[cfg(test)]
mod tests {
    use flux_color::Color;
    use flux_drawlist::DrawList;
    use flux_font::Weight;
    use flux_math::Rect;

    use super::{Sidebar, edge, first_row};
    use crate::view::View;
    use crate::view::tests::{Given, given};

    const BOUNDS: Rect = Rect::new(0.0, 34.0, 230.0, 566.0);

    fn drawn(titles: &[&str], current: usize, given: &Given) -> DrawList {
        let sidebar = Sidebar { titles, current };
        let mut list = DrawList::new();
        sidebar.draw(BOUNDS, given.context(None), &mut list);
        list
    }

    #[test]
    fn the_first_row_sits_below_the_head_inset_from_both_sides() {
        assert_eq!(first_row(BOUNDS), Rect::new(6.0, 68.0, 218.0, 32.0));
    }

    #[test]
    fn a_sidebar_too_narrow_for_the_inset_has_empty_rows() {
        let narrow = Rect::new(0.0, 0.0, 8.0, 600.0);
        assert_eq!(first_row(narrow).size.width, 0.0);
    }

    #[test]
    fn the_line_runs_down_the_inside_of_the_right_edge() {
        assert_eq!(edge(BOUNDS), Rect::new(229.0, 34.0, 1.0, 566.0));
        let none = Rect::new(0.0, 34.0, 0.0, 566.0);
        assert_eq!(edge(none).size.width, 0.0);
    }

    #[test]
    fn a_title_is_drawn_in_the_middle_of_its_row() {
        let given = given();
        let list = drawn(&["flux"], 0, &given);
        let texts: Vec<_> = list.texts().collect();
        assert_eq!(texts.len(), 1);
        let title = texts[0];
        assert_eq!(title.content, "flux");
        assert_eq!(
            (title.font.size, title.font.weight),
            (13.0, Weight::Regular)
        );
        assert_eq!(title.origin.x, 16.0);
        let middle = title.origin.y + title.font.line_height() / 2.0;
        assert!((middle - (68.0 + 16.0)).abs() < 1e-4, "{middle}");
    }

    #[test]
    fn each_tab_has_a_row_one_under_the_other_in_the_mux_s_order() {
        let given = given();
        let list = drawn(&["flux", "games", "~"], 1, &given);
        let rows: Vec<(&str, f32)> = list
            .texts()
            .map(|text| (text.content.as_str(), text.origin.y))
            .collect();
        let first = rows[0].1;
        assert_eq!(
            rows,
            [
                ("flux", first),
                ("games", first + 33.0),
                ("~", first + 66.0)
            ]
        );
    }

    #[test]
    fn only_the_tab_in_front_is_marked_and_in_the_focused_color() {
        let given = given();
        let ui = &given.theme.ui;
        let list = drawn(&["flux", "games", "~"], 1, &given);
        assert_eq!(
            list.rects().collect::<Vec<_>>(),
            [
                (BOUNDS, ui.tab_bg),
                (Rect::new(229.0, 34.0, 1.0, 566.0), ui.divider),
                (Rect::new(6.0, 101.0, 218.0, 32.0), ui.tab_focused_bg),
            ]
        );
        let colors: Vec<Color> = list.texts().map(|text| text.color).collect();
        assert_eq!(colors, [ui.tab_text, ui.tab_focused_text, ui.tab_text]);
    }

    #[test]
    fn with_no_tab_left_only_the_background_and_its_line_are_drawn() {
        let given = given();
        let list = drawn(&[], 0, &given);
        assert_eq!(list.rects().count(), 2);
        assert_eq!(list.texts().count(), 0);
    }
}

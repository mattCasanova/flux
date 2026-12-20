use flux_math::{Point, Rect};
use flux_renderer::{DrawList, Font, Text, Weight};

use crate::constants::{
    LINE, ROW_HEIGHT, ROW_INSET, ROW_PADDING, SIDEBAR_HEAD, SIDEBAR_TOP_PADDING, TEXT_SIZE,
};
use crate::view::{Context, View};
use flux_keys::Action;

// The one tab's row, until tabs come: its name, shown as the tab in
// focus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Sidebar<'a> {
    pub(crate) title: &'a str,
}

impl View for Sidebar<'_> {
    fn draw(&self, bounds: Rect, context: Context<'_>, list: &mut DrawList) {
        list.rect(bounds, context.theme.ui.tab_bg);
        list.rect(edge(bounds), context.theme.ui.divider);
        let row = row_rect(bounds);
        list.rect(row, context.theme.ui.tab_focused_bg);
        let font = Font {
            size: TEXT_SIZE,
            weight: Weight::Regular,
        };
        list.text(Text {
            content: self.title.to_owned(),
            origin: Point::new(
                row.origin.x + ROW_PADDING,
                row.origin.y + (row.size.height - font.line_height()) / 2.0,
            ),
            font,
            color: context.theme.ui.tab_focused_text,
        });
    }

    fn click(&self, _bounds: Rect, _context: Context<'_>, _at: Point) -> Option<Action> {
        None
    }
}

fn row_rect(bounds: Rect) -> Rect {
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
    use flux_math::Rect;
    use flux_renderer::{DrawList, Weight};

    use super::{Sidebar, edge, row_rect};
    use crate::view::tests::theme;
    use crate::view::{Context, View};

    const BOUNDS: Rect = Rect::new(0.0, 34.0, 230.0, 566.0);
    const SIDEBAR: Sidebar<'static> = Sidebar { title: "flux" };

    #[test]
    fn the_row_sits_below_the_head_inset_from_both_sides() {
        assert_eq!(row_rect(BOUNDS), Rect::new(6.0, 68.0, 218.0, 32.0));
    }

    #[test]
    fn a_sidebar_too_narrow_for_the_inset_has_an_empty_row() {
        let narrow = Rect::new(0.0, 0.0, 8.0, 600.0);
        assert_eq!(row_rect(narrow).size.width, 0.0);
    }

    #[test]
    fn the_line_runs_down_the_inside_of_the_right_edge() {
        assert_eq!(edge(BOUNDS), Rect::new(229.0, 34.0, 1.0, 566.0));
        let none = Rect::new(0.0, 34.0, 0.0, 566.0);
        assert_eq!(edge(none).size.width, 0.0);
    }

    #[test]
    fn the_title_is_drawn_in_the_middle_of_the_row_in_the_tab_color() {
        let theme = theme();
        let mut list = DrawList::new();
        SIDEBAR.draw(
            BOUNDS,
            Context {
                theme: &theme,
                pointer: None,
            },
            &mut list,
        );
        let texts: Vec<_> = list.texts().collect();
        assert_eq!(texts.len(), 1);
        let title = texts[0];
        assert_eq!(title.content, "flux");
        assert_eq!(title.color, theme.ui.tab_focused_text);
        assert_eq!(
            (title.font.size, title.font.weight),
            (13.0, Weight::Regular)
        );
        assert_eq!(title.origin.x, 16.0);
        let middle = title.origin.y + title.font.line_height() / 2.0;
        assert!((middle - (68.0 + 16.0)).abs() < 1e-4, "{middle}");
    }

    #[test]
    fn the_background_then_the_line_then_the_row() {
        let theme = theme();
        let mut list = DrawList::new();
        SIDEBAR.draw(
            BOUNDS,
            Context {
                theme: &theme,
                pointer: None,
            },
            &mut list,
        );
        let colors: Vec<_> = list.rects().map(|(_, color)| color).collect();
        assert_eq!(
            colors,
            [theme.ui.tab_bg, theme.ui.divider, theme.ui.tab_focused_bg]
        );
    }
}

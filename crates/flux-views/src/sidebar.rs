use flux_renderer::{DrawList, Font, Rect, Text, Weight};

use crate::action::Action;
use crate::constants::{ROW_HEIGHT, ROW_INSET, ROW_PADDING, ROW_TOP, TEXT_SIZE};
use crate::geometry::Point;
use crate::units::Scale;
use crate::view::{Context, View};

// The one tab's row, until tabs come: its name, shown as the tab in
// focus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Sidebar<'a> {
    pub(crate) title: &'a str,
}

impl View for Sidebar<'_> {
    fn draw(&self, bounds: Rect, context: Context<'_>, list: &mut DrawList) {
        list.rect(bounds, context.theme.sidebar);
        let row = row_rect(bounds, context.scale);
        list.rect(row, context.theme.tab);
        let font = Font {
            size: TEXT_SIZE.pixels(context.scale),
            weight: Weight::Regular,
        };
        list.text(Text {
            content: self.title.to_owned(),
            x: row.x + ROW_PADDING.pixels(context.scale),
            y: row.y + (row.height - font.line_height()) / 2.0,
            font,
            color: context.theme.tab_text,
        });
    }

    fn click(&self, _bounds: Rect, _context: Context<'_>, _at: Point) -> Option<Action> {
        None
    }
}

fn row_rect(bounds: Rect, scale: Scale) -> Rect {
    let inset = ROW_INSET.pixels(scale);
    Rect::new(
        bounds.x + inset,
        bounds.y + ROW_TOP.pixels(scale),
        (bounds.width - 2.0 * inset).max(0.0),
        ROW_HEIGHT.pixels(scale),
    )
}

#[cfg(test)]
mod tests {
    use flux_renderer::{DrawList, Rect, Weight};

    use super::{Sidebar, row_rect};
    use crate::theme::tests::THEME;
    use crate::units::Scale;
    use crate::view::{Context, View};

    const BOUNDS: Rect = Rect::new(0.0, 0.0, 230.0, 600.0);
    const SIDEBAR: Sidebar<'static> = Sidebar { title: "flux" };

    const fn context(scale: f64) -> Context<'static> {
        Context {
            theme: &THEME,
            scale: Scale(scale),
        }
    }

    #[test]
    fn the_row_sits_below_the_button_inset_from_both_sides() {
        assert_eq!(
            row_rect(BOUNDS, Scale(1.0)),
            Rect::new(6.0, 44.0, 218.0, 32.0)
        );
    }

    #[test]
    fn a_sidebar_too_narrow_for_the_inset_has_an_empty_row() {
        let narrow = Rect::new(0.0, 0.0, 8.0, 600.0);
        assert_eq!(row_rect(narrow, Scale(1.0)).width, 0.0);
    }

    #[test]
    fn the_title_is_drawn_in_the_row_in_the_tab_color() {
        let mut list = DrawList::new();
        SIDEBAR.draw(BOUNDS, context(1.0), &mut list);
        let texts: Vec<_> = list.texts().collect();
        assert_eq!(texts.len(), 1);
        let title = texts[0];
        assert_eq!(title.content, "flux");
        assert_eq!(title.color, THEME.tab_text);
        assert_eq!(title.font.weight, Weight::Regular);
        assert_eq!((title.x, title.y), (16.0, 51.5));
    }

    #[test]
    fn on_a_retina_screen_the_text_is_twice_the_pixels() {
        let mut list = DrawList::new();
        SIDEBAR.draw(BOUNDS, context(2.0), &mut list);
        let size = list.texts().next().map(|text| text.font.size);
        assert_eq!(size, Some(26.0));
    }

    #[test]
    fn the_background_then_the_row_then_the_title() {
        let mut list = DrawList::new();
        SIDEBAR.draw(BOUNDS, context(1.0), &mut list);
        let colors: Vec<_> = list.rects().map(|(_, color)| color).collect();
        assert_eq!(colors, [THEME.sidebar, THEME.tab]);
    }
}

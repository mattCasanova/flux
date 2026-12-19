use flux_renderer::{DrawList, Rect};

use crate::action::Action;
use crate::constants::{ICON_HEIGHT, ICON_PANEL, ICON_STROKE, ICON_WIDTH};
use crate::geometry::{Point, inside};
use crate::shapes::outline;
use crate::units::Scale;
use crate::view::{Context, View};

// Drawn from rects until icons are images: a box with a line down its
// left part, the usual sign for a sidebar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct SidebarButton;

impl View for SidebarButton {
    fn draw(&self, bounds: Rect, context: Context<'_>, list: &mut DrawList) {
        let icon = icon_rect(bounds, context.scale);
        let stroke = ICON_STROKE.pixels(context.scale);
        outline(list, icon, stroke, context.theme.icon);
        let divider = Rect::new(
            icon.x + ICON_PANEL.pixels(context.scale),
            icon.y + stroke,
            stroke,
            icon.height - 2.0 * stroke,
        );
        list.rect(divider, context.theme.icon);
    }

    fn click(&self, bounds: Rect, _context: Context<'_>, at: Point) -> Option<Action> {
        inside(bounds, at).then_some(Action::ToggleSidebar)
    }
}

fn icon_rect(bounds: Rect, scale: Scale) -> Rect {
    let width = ICON_WIDTH.pixels(scale);
    let height = ICON_HEIGHT.pixels(scale);
    Rect::new(
        bounds.x + (bounds.width - width) / 2.0,
        bounds.y + (bounds.height - height) / 2.0,
        width,
        height,
    )
}

#[cfg(test)]
mod tests {
    use flux_renderer::{Color, DrawList, Rect};

    use super::{SidebarButton, icon_rect};
    use crate::action::Action;
    use crate::geometry::Point;
    use crate::theme::Theme;
    use crate::units::Scale;
    use crate::view::{Context, View};

    const THEME: Theme = Theme {
        background: Color::new(0.1, 0.1, 0.1, 1.0),
        sidebar: Color::new(0.2, 0.2, 0.2, 1.0),
        icon: Color::new(0.9, 0.9, 0.9, 1.0),
    };
    const BOUNDS: Rect = Rect::new(8.0, 8.0, 28.0, 28.0);

    const fn context(scale: f64) -> Context<'static> {
        Context {
            theme: &THEME,
            scale: Scale(scale),
        }
    }

    #[test]
    fn the_icon_sits_in_the_middle_of_the_button() {
        assert_eq!(
            icon_rect(BOUNDS, Scale(1.0)),
            Rect::new(14.0, 16.0, 16.0, 12.0)
        );
    }

    #[test]
    fn the_icon_is_an_outline_and_a_divider_all_in_the_icon_color() {
        let retina = Rect::new(16.0, 16.0, 56.0, 56.0);
        let mut list = DrawList::new();
        SidebarButton.draw(retina, context(2.0), &mut list);
        assert_eq!(list.rects().len(), 5);
        assert!(list.rects().all(|(_, color)| color == THEME.icon));
        assert_eq!(
            icon_rect(retina, Scale(2.0)),
            Rect::new(28.0, 32.0, 32.0, 24.0)
        );
        let divider = list.rects().last().map(|(rect, _)| rect);
        assert_eq!(divider, Some(Rect::new(38.0, 35.0, 3.0, 18.0)));
    }

    #[test]
    fn a_click_on_the_button_toggles_the_sidebar() {
        let at = Point::new(9.0, 35.0);
        assert_eq!(
            SidebarButton.click(BOUNDS, context(1.0), at),
            Some(Action::ToggleSidebar)
        );
    }

    #[test]
    fn a_click_beside_the_button_does_nothing() {
        let at = Point::new(36.0, 20.0);
        assert_eq!(SidebarButton.click(BOUNDS, context(1.0), at), None);
    }
}

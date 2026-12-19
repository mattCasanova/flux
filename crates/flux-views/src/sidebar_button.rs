use flux_renderer::{DrawList, Icon, Rect};

use crate::action::Action;
use crate::constants::ICON_SIZE;
use crate::geometry::{Point, inside};
use crate::units::Scale;
use crate::view::{Context, View};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct SidebarButton;

impl View for SidebarButton {
    fn draw(&self, bounds: Rect, context: Context<'_>, list: &mut DrawList) {
        let icon = icon_rect(bounds, context.scale);
        list.icon(Icon::PanelLeft, icon, context.theme.icon);
    }

    fn click(&self, bounds: Rect, _context: Context<'_>, at: Point) -> Option<Action> {
        inside(bounds, at).then_some(Action::ToggleSidebar)
    }
}

fn icon_rect(bounds: Rect, scale: Scale) -> Rect {
    let side = ICON_SIZE.pixels(scale);
    Rect::new(
        bounds.x + (bounds.width - side) / 2.0,
        bounds.y + (bounds.height - side) / 2.0,
        side,
        side,
    )
}

#[cfg(test)]
mod tests {
    use flux_renderer::{DrawList, Icon, Rect};

    use super::{SidebarButton, icon_rect};
    use crate::action::Action;
    use crate::geometry::Point;
    use crate::theme::tests::THEME;
    use crate::units::Scale;
    use crate::view::{Context, View};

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
            Rect::new(14.0, 14.0, 16.0, 16.0)
        );
    }

    #[test]
    fn the_button_is_the_sidebar_icon_in_the_icon_color_and_nothing_else() {
        let retina = Rect::new(16.0, 16.0, 56.0, 56.0);
        let mut list = DrawList::new();
        SidebarButton.draw(retina, context(2.0), &mut list);
        assert_eq!(
            list.icons().collect::<Vec<_>>(),
            [(
                Icon::PanelLeft,
                Rect::new(28.0, 28.0, 32.0, 32.0),
                THEME.icon
            )]
        );
        assert_eq!(list.rects().count(), 0);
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

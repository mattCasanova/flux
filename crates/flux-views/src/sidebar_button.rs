use flux_math::{Point, Rect};
use flux_renderer::{DrawList, Icon};

use crate::action::Action;
use crate::constants::ICON_SIZE;
use crate::view::{Context, View};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct SidebarButton;

impl View for SidebarButton {
    fn draw(&self, bounds: Rect, context: Context<'_>, list: &mut DrawList) {
        list.icon(Icon::PanelLeft, icon_rect(bounds), context.theme.icon);
    }

    fn click(&self, bounds: Rect, _context: Context<'_>, at: Point) -> Option<Action> {
        bounds.contains(at).then_some(Action::ToggleSidebar)
    }
}

fn icon_rect(bounds: Rect) -> Rect {
    let Rect { origin, size } = bounds;
    Rect::new(
        origin.x + (size.width - ICON_SIZE) / 2.0,
        origin.y + (size.height - ICON_SIZE) / 2.0,
        ICON_SIZE,
        ICON_SIZE,
    )
}

#[cfg(test)]
mod tests {
    use flux_math::{Point, Rect};
    use flux_renderer::{DrawList, Icon};

    use super::{SidebarButton, icon_rect};
    use crate::action::Action;
    use crate::theme::tests::THEME;
    use crate::view::{Context, View};

    const BOUNDS: Rect = Rect::new(8.0, 8.0, 28.0, 28.0);
    const CONTEXT: Context<'static> = Context { theme: &THEME };

    #[test]
    fn the_icon_sits_in_the_middle_of_the_button() {
        assert_eq!(icon_rect(BOUNDS), Rect::new(14.0, 14.0, 16.0, 16.0));
    }

    #[test]
    fn the_button_is_the_sidebar_icon_in_the_icon_color_and_nothing_else() {
        let mut list = DrawList::new();
        SidebarButton.draw(BOUNDS, CONTEXT, &mut list);
        assert_eq!(
            list.icons().collect::<Vec<_>>(),
            [(
                Icon::PanelLeft,
                Rect::new(14.0, 14.0, 16.0, 16.0),
                THEME.icon
            )]
        );
        assert_eq!(list.rects().count(), 0);
    }

    #[test]
    fn a_click_on_the_button_toggles_the_sidebar() {
        let at = Point::new(9.0, 35.0);
        assert_eq!(
            SidebarButton.click(BOUNDS, CONTEXT, at),
            Some(Action::ToggleSidebar)
        );
    }

    #[test]
    fn a_click_beside_the_button_does_nothing() {
        let at = Point::new(36.0, 20.0);
        assert_eq!(SidebarButton.click(BOUNDS, CONTEXT, at), None);
    }
}

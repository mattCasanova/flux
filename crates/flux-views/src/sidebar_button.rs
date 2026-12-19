use flux_math::{Point, Rect};
use flux_renderer::{DrawList, Icon};

use crate::constants::ICON_SIZE;
use crate::view::{Context, View};
use flux_keys::Action;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct SidebarButton;

impl View for SidebarButton {
    fn draw(&self, bounds: Rect, context: Context<'_>, list: &mut DrawList) {
        list.icon(
            Icon::PanelLeft,
            icon_rect(bounds),
            context.theme.ui.tab_text,
        );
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
    use crate::view::tests::theme;
    use crate::view::{Context, View};
    use flux_keys::Action;

    const BOUNDS: Rect = Rect::new(78.0, 0.0, 28.0, 34.0);

    #[test]
    fn the_icon_sits_in_the_middle_of_the_button() {
        assert_eq!(icon_rect(BOUNDS), Rect::new(84.0, 9.0, 16.0, 16.0));
    }

    #[test]
    fn the_button_is_the_sidebar_icon_in_the_icon_color_and_nothing_else() {
        let theme = theme();
        let mut list = DrawList::new();
        SidebarButton.draw(BOUNDS, Context { theme: &theme }, &mut list);
        assert_eq!(
            list.icons().collect::<Vec<_>>(),
            [(
                Icon::PanelLeft,
                Rect::new(84.0, 9.0, 16.0, 16.0),
                theme.ui.tab_text
            )]
        );
        assert_eq!(list.rects().count(), 0);
    }

    #[test]
    fn a_click_on_the_button_toggles_the_sidebar() {
        let theme = theme();
        let at = Point::new(79.0, 33.0);
        assert_eq!(
            SidebarButton.click(BOUNDS, Context { theme: &theme }, at),
            Some(Action::ToggleSidebar)
        );
    }

    #[test]
    fn a_click_beside_the_button_does_nothing() {
        let theme = theme();
        let at = Point::new(106.0, 20.0);
        assert_eq!(
            SidebarButton.click(BOUNDS, Context { theme: &theme }, at),
            None
        );
    }
}

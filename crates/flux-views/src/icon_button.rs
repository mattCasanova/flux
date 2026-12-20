use flux_keys::Action;
use flux_math::{Point, Rect};
use flux_renderer::{DrawList, Icon};

use crate::constants::{ICON_PADDING, ICON_SIZE, WASH_ALPHA, WASH_RADIUS};
use crate::view::{Context, View};

// Every button that is an icon is one of these, so each is marked
// the same way: while the pointer is on it, and while what it shows
// is open (`on`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct IconButton {
    pub(crate) icon: Icon,
    pub(crate) action: Action,
    pub(crate) on: bool,
}

impl IconButton {
    fn marked(self, bounds: Rect, context: Context<'_>) -> bool {
        self.on || context.pointer.is_some_and(|at| bounds.contains(at))
    }
}

impl View for IconButton {
    fn draw(&self, bounds: Rect, context: Context<'_>, list: &mut DrawList) {
        let color = context.theme.ui.tab_text;
        if self.marked(bounds, context) {
            list.rounded(wash_rect(bounds), WASH_RADIUS, color.with_alpha(WASH_ALPHA));
        }
        list.icon(self.icon, icon_rect(bounds), color);
    }

    fn click(&self, bounds: Rect, _context: Context<'_>, at: Point) -> Option<Action> {
        bounds.contains(at).then_some(self.action)
    }
}

fn icon_rect(bounds: Rect) -> Rect {
    centered(bounds, ICON_SIZE)
}

fn wash_rect(bounds: Rect) -> Rect {
    centered(bounds, ICON_SIZE + 2.0 * ICON_PADDING)
}

fn centered(bounds: Rect, side: f32) -> Rect {
    let Rect { origin, size } = bounds;
    Rect::new(
        origin.x + (size.width - side) / 2.0,
        origin.y + (size.height - side) / 2.0,
        side,
        side,
    )
}

#[cfg(test)]
mod tests {
    use flux_keys::Action;
    use flux_math::{Point, Rect};
    use flux_renderer::{DrawList, Icon};
    use flux_theme::Theme;

    use super::{IconButton, icon_rect, wash_rect};
    use crate::view::tests::theme;
    use crate::view::{Context, View};

    const BOUNDS: Rect = Rect::new(78.0, 0.0, 28.0, 34.0);
    const ON_IT: Point = Point::new(79.0, 33.0);
    const BESIDE_IT: Point = Point::new(106.0, 20.0);
    const OFF: IconButton = IconButton {
        icon: Icon::PanelLeft,
        action: Action::ToggleSidebar,
        on: false,
    };
    const ON: IconButton = IconButton { on: true, ..OFF };

    fn drawn(button: IconButton, theme: &Theme, pointer: Option<Point>) -> DrawList {
        let mut list = DrawList::new();
        button.draw(BOUNDS, Context { theme, pointer }, &mut list);
        list
    }

    #[test]
    fn the_icon_sits_in_the_middle_of_the_button() {
        assert_eq!(icon_rect(BOUNDS), Rect::new(84.0, 9.0, 16.0, 16.0));
    }

    #[test]
    fn the_wash_is_a_square_around_the_icon() {
        assert_eq!(wash_rect(BOUNDS), Rect::new(78.0, 3.0, 28.0, 28.0));
    }

    #[test]
    fn a_button_left_alone_is_its_icon_in_the_icon_color_and_nothing_else() {
        let theme = theme();
        for pointer in [None, Some(BESIDE_IT)] {
            let list = drawn(OFF, &theme, pointer);
            assert_eq!(
                list.icons().collect::<Vec<_>>(),
                [(
                    Icon::PanelLeft,
                    Rect::new(84.0, 9.0, 16.0, 16.0),
                    theme.ui.tab_text
                )]
            );
            assert_eq!(list.rects().count(), 0, "{pointer:?}");
        }
    }

    #[test]
    fn under_the_pointer_the_icon_has_a_thin_round_wash_of_its_own_color_behind_it() {
        let theme = theme();
        let list = drawn(OFF, &theme, Some(ON_IT));
        assert_eq!(
            list.rects().collect::<Vec<_>>(),
            [(
                Rect::new(78.0, 3.0, 28.0, 28.0),
                theme.ui.tab_text.with_alpha(0.18)
            )]
        );
        assert_eq!(
            list.shaped().collect::<Vec<_>>(),
            [(Rect::new(78.0, 3.0, 28.0, 28.0), 4.0, None)]
        );
        assert_eq!(list.icons().count(), 1);
    }

    #[test]
    fn a_button_that_is_on_has_the_wash_wherever_the_pointer_is() {
        let theme = theme();
        let under_the_pointer = drawn(OFF, &theme, Some(ON_IT));
        for pointer in [None, Some(BESIDE_IT), Some(ON_IT)] {
            assert_eq!(drawn(ON, &theme, pointer), under_the_pointer, "{pointer:?}");
        }
    }

    #[test]
    fn a_click_on_the_button_runs_its_action() {
        let theme = theme();
        let context = Context {
            theme: &theme,
            pointer: None,
        };
        assert_eq!(
            OFF.click(BOUNDS, context, ON_IT),
            Some(Action::ToggleSidebar)
        );
        let closes = IconButton {
            action: Action::ClosePane,
            ..OFF
        };
        assert_eq!(
            closes.click(BOUNDS, context, ON_IT),
            Some(Action::ClosePane)
        );
    }

    #[test]
    fn a_click_beside_the_button_does_nothing() {
        let theme = theme();
        let context = Context {
            theme: &theme,
            pointer: None,
        };
        assert_eq!(OFF.click(BOUNDS, context, BESIDE_IT), None);
    }
}

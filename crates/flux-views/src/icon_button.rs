use flux_drawlist::{DrawList, Icon};
use flux_keys::Action;
use flux_math::{Point, Rect};

use crate::constants::{ICON_SIZE, WASH_ALPHA, WASH_PADDING, WASH_RADIUS};
use crate::hit::Hit;
use crate::tooltip::{Tells, Tooltip};
use crate::view::{Context, View};

// Every button that is an icon is one of these, so each is lit the
// same way, in the theme's color for it: while the pointer is on it,
// and while what it shows is open (`on`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct IconButton {
    pub(crate) icon: Icon,
    pub(crate) action: Action,
    pub(crate) on: bool,
}

impl IconButton {
    fn marked(self, bounds: Rect, context: Context<'_>) -> bool {
        self.on || pointed_at(bounds, context)
    }

    // Named for the action, so it says what a press runs and which
    // keys run it too, with nothing written for each button.
    pub(crate) fn tooltip(self, bounds: Rect, context: Context<'_>) -> Option<Tooltip> {
        pointed_at(bounds, context).then_some(Tooltip {
            tells: Tells::Action(self.action),
            anchor: bounds,
        })
    }
}

impl View for IconButton {
    fn draw(&self, bounds: Rect, context: Context<'_>, list: &mut DrawList) {
        let ui = &context.theme.ui;
        if !self.marked(bounds, context) {
            list.icon(self.icon, icon_rect(bounds), ui.tab_text);
            return;
        }
        let glow = ui.icon_button;
        list.rounded(wash_rect(bounds), WASH_RADIUS, glow.with_alpha(WASH_ALPHA));
        list.icon(self.icon, icon_rect(bounds), glow);
    }

    fn hit(&self, bounds: Rect, _context: Context<'_>, at: Point) -> Option<Hit> {
        bounds.contains(at).then_some(Hit::Button(self.action))
    }
}

fn pointed_at(bounds: Rect, context: Context<'_>) -> bool {
    context.pointer.is_some_and(|at| bounds.contains(at))
}

fn icon_rect(bounds: Rect) -> Rect {
    centered(bounds, ICON_SIZE)
}

fn wash_rect(bounds: Rect) -> Rect {
    centered(bounds, ICON_SIZE + 2.0 * WASH_PADDING)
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
    use flux_drawlist::{DrawList, Icon};
    use flux_keys::Action;
    use flux_math::{Point, Rect};
    use flux_testscene::{Given, given};

    use super::{IconButton, icon_rect, wash_rect};
    use crate::hit::Hit;
    use crate::tooltip::{Tells, Tooltip};
    use crate::view::View;
    use crate::view::tests::AsContext as _;

    const BOUNDS: Rect = Rect::new(78.0, 0.0, 28.0, 34.0);
    const ON_IT: Point = Point::new(79.0, 33.0);
    const BESIDE_IT: Point = Point::new(106.0, 20.0);
    const OFF: IconButton = IconButton {
        icon: Icon::PanelLeft,
        action: Action::ToggleSidebar,
        on: false,
    };
    const ON: IconButton = IconButton { on: true, ..OFF };

    fn drawn(button: IconButton, given: &Given, pointer: Option<Point>) -> DrawList {
        let mut list = DrawList::new();
        button.draw(BOUNDS, given.context(pointer), &mut list);
        list
    }

    #[test]
    fn the_icon_sits_in_the_middle_of_the_button() {
        assert_eq!(icon_rect(BOUNDS), Rect::new(84.0, 9.0, 16.0, 16.0));
    }

    #[test]
    fn the_wash_is_a_square_around_the_icon_smaller_than_the_button() {
        assert_eq!(wash_rect(BOUNDS), Rect::new(80.0, 5.0, 24.0, 24.0));
    }

    #[test]
    fn a_button_left_alone_is_its_icon_in_the_icon_color_and_nothing_else() {
        let given = given();
        for pointer in [None, Some(BESIDE_IT)] {
            let list = drawn(OFF, &given, pointer);
            assert_eq!(
                list.icons().collect::<Vec<_>>(),
                [(
                    Icon::PanelLeft,
                    Rect::new(84.0, 9.0, 16.0, 16.0),
                    given.theme.ui.tab_text
                )]
            );
            assert_eq!(list.rects().count(), 0, "{pointer:?}");
        }
    }

    #[test]
    fn under_the_pointer_the_icon_is_in_the_themes_color_with_a_thin_round_wash_of_it() {
        let given = given();
        let glow = given.theme.ui.icon_button;
        assert_ne!(glow, given.theme.ui.tab_text);
        let list = drawn(OFF, &given, Some(ON_IT));
        let wash = Rect::new(80.0, 5.0, 24.0, 24.0);
        assert_eq!(
            list.rects().collect::<Vec<_>>(),
            [(wash, glow.with_alpha(0.18))]
        );
        assert_eq!(list.shaped().collect::<Vec<_>>(), [(wash, 4.0, None)]);
        assert_eq!(
            list.icons().collect::<Vec<_>>(),
            [(Icon::PanelLeft, Rect::new(84.0, 9.0, 16.0, 16.0), glow)]
        );
    }

    #[test]
    fn a_button_that_is_on_has_the_wash_wherever_the_pointer_is() {
        let given = given();
        let under_the_pointer = drawn(OFF, &given, Some(ON_IT));
        for pointer in [None, Some(BESIDE_IT), Some(ON_IT)] {
            assert_eq!(drawn(ON, &given, pointer), under_the_pointer, "{pointer:?}");
        }
    }

    #[test]
    fn under_the_pointer_a_button_has_a_tooltip_for_its_action_on_or_off() {
        let given = given();
        for button in [OFF, ON] {
            assert_eq!(
                button.tooltip(BOUNDS, given.context(Some(ON_IT))),
                Some(Tooltip {
                    tells: Tells::Action(Action::ToggleSidebar),
                    anchor: BOUNDS,
                })
            );
        }
    }

    #[test]
    fn a_button_the_pointer_is_not_on_has_no_tooltip_even_when_on() {
        let given = given();
        for pointer in [None, Some(BESIDE_IT)] {
            assert_eq!(ON.tooltip(BOUNDS, given.context(pointer)), None);
        }
    }

    #[test]
    fn a_point_on_the_button_hits_it_with_its_action() {
        let given = given();
        let context = given.context(None);
        assert_eq!(
            OFF.hit(BOUNDS, context, ON_IT),
            Some(Hit::Button(Action::ToggleSidebar))
        );
        let closes = IconButton {
            action: Action::ClosePane,
            ..OFF
        };
        assert_eq!(
            closes.hit(BOUNDS, context, ON_IT),
            Some(Hit::Button(Action::ClosePane))
        );
    }

    #[test]
    fn a_point_beside_the_button_hits_nothing() {
        let given = given();
        let context = given.context(None);
        assert_eq!(OFF.hit(BOUNDS, context, BESIDE_IT), None);
    }
}

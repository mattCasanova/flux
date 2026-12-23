use flux_drawlist::{DrawList, Icon};
use flux_keys::Action;
use flux_math::{Point, Rect};

use crate::constants::{ICON_PADDING, ICON_SIZE, LINE};
use crate::hit::Hit;
use crate::icon_button::IconButton;
use crate::tooltip::Tooltip;
use crate::view::{Context, View};

// The strip across the window's top, where the system's title bar
// was. On a Mac the window's own buttons sit over its left end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct TitleBar {
    pub(crate) window_buttons_width: f32,
    pub(crate) sidebar_shown: bool,
}

impl TitleBar {
    const fn sidebar_button(self) -> IconButton {
        IconButton {
            icon: Icon::PanelLeft,
            action: Action::ToggleSidebar,
            on: self.sidebar_shown,
        }
    }

    pub(crate) fn tooltip(self, bounds: Rect, context: Context<'_>) -> Option<Tooltip> {
        self.sidebar_button().tooltip(self.button(bounds), context)
    }

    fn button(self, bounds: Rect) -> Rect {
        Rect::new(
            bounds.origin.x + self.window_buttons_width,
            bounds.origin.y,
            ICON_SIZE + 2.0 * ICON_PADDING,
            bounds.size.height,
        )
    }
}

impl View for TitleBar {
    fn draw(&self, bounds: Rect, context: Context<'_>, list: &mut DrawList) {
        list.rect(bounds, context.theme.ui.titlebar_bg);
        list.rect(line_under(bounds), context.theme.ui.divider);
        self.sidebar_button()
            .draw(self.button(bounds), context, list);
    }

    fn hit(&self, bounds: Rect, context: Context<'_>, at: Point) -> Option<Hit> {
        self.sidebar_button().hit(self.button(bounds), context, at)
    }
}

fn line_under(bounds: Rect) -> Rect {
    Rect::new(
        bounds.origin.x,
        bounds.bottom() - LINE,
        bounds.size.width,
        LINE,
    )
}

#[cfg(test)]
mod tests {
    use flux_drawlist::{DrawList, Icon};
    use flux_keys::Action;
    use flux_math::{Point, Rect};
    use flux_testscene::{Given, given};

    use super::TitleBar;
    use crate::hit::Hit;
    use crate::tooltip::Tooltip;
    use crate::view::View;
    use crate::view::tests::AsContext as _;

    const BOUNDS: Rect = Rect::new(0.0, 0.0, 1000.0, 34.0);
    const ON_A_MAC: TitleBar = TitleBar {
        window_buttons_width: 78.0,
        sidebar_shown: false,
    };
    const ELSEWHERE: TitleBar = TitleBar {
        window_buttons_width: 0.0,
        ..ON_A_MAC
    };
    const WASH: Rect = Rect::new(78.0, 3.0, 28.0, 28.0);

    fn shaped(bar: TitleBar, given: &Given, pointer: Option<Point>) -> Vec<Rect> {
        let mut list = DrawList::new();
        bar.draw(BOUNDS, given.context(pointer), &mut list);
        list.shaped().map(|(rect, _, _)| rect).collect()
    }

    #[test]
    fn the_strip_is_the_title_bar_color_with_a_line_under_it() {
        let given = given();
        let mut list = DrawList::new();
        ON_A_MAC.draw(BOUNDS, given.context(None), &mut list);
        assert_eq!(
            list.rects().collect::<Vec<_>>(),
            [
                (BOUNDS, given.theme.ui.titlebar_bg),
                (Rect::new(0.0, 33.0, 1000.0, 1.0), given.theme.ui.divider),
            ]
        );
    }

    #[test]
    fn the_sidebar_button_sits_right_of_the_windows_own_buttons() {
        let given = given();
        let mut list = DrawList::new();
        ON_A_MAC.draw(BOUNDS, given.context(None), &mut list);
        assert_eq!(
            list.icons().collect::<Vec<_>>(),
            [(
                Icon::PanelLeft,
                Rect::new(84.0, 9.0, 16.0, 16.0),
                given.theme.ui.tab_text
            )]
        );
    }

    #[test]
    fn the_sidebar_button_is_marked_while_the_sidebar_is_shown() {
        let given = given();
        let shown = TitleBar {
            sidebar_shown: true,
            ..ON_A_MAC
        };
        assert_eq!(shaped(shown, &given, None), [WASH]);
        assert_eq!(shaped(ON_A_MAC, &given, None), []);
    }

    #[test]
    fn the_sidebar_button_is_marked_while_the_pointer_is_on_it() {
        let given = given();
        assert_eq!(
            shaped(ON_A_MAC, &given, Some(Point::new(90.0, 17.0))),
            [WASH]
        );
        assert_eq!(shaped(ON_A_MAC, &given, Some(Point::new(600.0, 17.0))), []);
    }

    #[test]
    fn the_button_under_the_pointer_has_a_tooltip_hung_from_it() {
        let given = given();
        assert_eq!(
            ON_A_MAC.tooltip(BOUNDS, given.context(Some(Point::new(90.0, 17.0)))),
            Some(Tooltip {
                action: Action::ToggleSidebar,
                anchor: Rect::new(78.0, 0.0, 28.0, 34.0),
            })
        );
        for elsewhere in [None, Some(Point::new(600.0, 17.0))] {
            assert_eq!(ON_A_MAC.tooltip(BOUNDS, given.context(elsewhere)), None);
        }
    }

    #[test]
    fn where_the_window_has_no_buttons_of_its_own_the_button_starts_the_strip() {
        let given = given();
        let mut list = DrawList::new();
        ELSEWHERE.draw(BOUNDS, given.context(None), &mut list);
        let icons: Vec<Rect> = list.icons().map(|(_, rect, _)| rect).collect();
        assert_eq!(icons, [Rect::new(6.0, 9.0, 16.0, 16.0)]);
    }

    #[test]
    fn a_point_on_the_button_hits_it_at_any_height_of_the_strip() {
        let given = given();
        let context = given.context(None);
        for at in [Point::new(78.0, 0.0), Point::new(105.0, 33.0)] {
            assert_eq!(
                ON_A_MAC.hit(BOUNDS, context, at),
                Some(Hit::Button(Action::ToggleSidebar)),
                "{at:?}"
            );
        }
    }

    // The window's own buttons take a click there before Flux sees it;
    // the rest of the strip is where the window is dragged from.
    #[test]
    fn a_point_on_the_strip_beside_the_button_hits_nothing() {
        let given = given();
        let context = given.context(None);
        for at in [
            Point::new(40.0, 17.0),
            Point::new(77.0, 17.0),
            Point::new(106.0, 17.0),
            Point::new(600.0, 17.0),
        ] {
            assert_eq!(ON_A_MAC.hit(BOUNDS, context, at), None, "{at:?}");
        }
    }
}

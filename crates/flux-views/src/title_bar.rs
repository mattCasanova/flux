use flux_drawlist::{DrawList, Icon};
use flux_keys::Action;
use flux_math::{Point, Rect};

use crate::constants::{ICON_PADDING, ICON_SIZE, LINE, TITLE_BAR_END_GAP};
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
    // Whether the strip at the window's foot is asked for.
    pub(crate) foot_shown: bool,
}

impl TitleBar {
    const fn sidebar_button(self) -> IconButton {
        IconButton {
            icon: Icon::PanelLeft,
            action: Action::ToggleSidebar,
            on: self.sidebar_shown,
        }
    }

    const fn foot_button(self) -> IconButton {
        IconButton {
            icon: Icon::PanelBottom,
            action: Action::ToggleFooter,
            on: self.foot_shown,
        }
    }

    // The sidebar's at the left, over the sidebar, and the foot's at the
    // far end (Matt, 2026-12-27), a little in from the window's corner.
    fn buttons(self, bounds: Rect) -> [(IconButton, Rect); 2] {
        let wide = ICON_SIZE + 2.0 * ICON_PADDING;
        let at = |left: f32| Rect::new(left, bounds.origin.y, wide, bounds.size.height);
        let sidebars = at(bounds.origin.x + self.window_buttons_width);
        [
            (self.sidebar_button(), sidebars),
            (
                self.foot_button(),
                at(bounds.right() - TITLE_BAR_END_GAP - wide),
            ),
        ]
    }

    pub(crate) fn tooltip(self, bounds: Rect, context: Context<'_>) -> Option<Tooltip> {
        let mut buttons = self.buttons(bounds).into_iter();
        buttons.find_map(|(button, at)| button.tooltip(at, context))
    }
}

impl View for TitleBar {
    fn draw(&self, bounds: Rect, context: Context<'_>, list: &mut DrawList) {
        list.rect(bounds, context.theme.ui.titlebar_bg);
        list.rect(line_under(bounds), context.theme.ui.divider);
        for (button, at) in self.buttons(bounds) {
            button.draw(at, context, list);
        }
    }

    fn hit(&self, bounds: Rect, context: Context<'_>, at: Point) -> Option<Hit> {
        let mut buttons = self.buttons(bounds).into_iter();
        buttons.find_map(|(button, place)| button.hit(place, context, at))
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
    use crate::tooltip::{Tells, Tooltip};
    use crate::view::View;
    use crate::view::tests::AsContext as _;

    const BOUNDS: Rect = Rect::new(0.0, 0.0, 1000.0, 34.0);
    const ON_A_MAC: TitleBar = TitleBar {
        window_buttons_width: 78.0,
        sidebar_shown: false,
        foot_shown: false,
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
    fn the_sidebars_button_sits_right_of_the_windows_own_and_the_foots_at_the_far_end() {
        let given = given();
        let mut list = DrawList::new();
        ON_A_MAC.draw(BOUNDS, given.context(None), &mut list);
        let color = given.theme.ui.tab_text;
        assert_eq!(
            list.icons().collect::<Vec<_>>(),
            [
                (Icon::PanelLeft, Rect::new(84.0, 9.0, 16.0, 16.0), color),
                (Icon::PanelBottom, Rect::new(970.0, 9.0, 16.0, 16.0), color),
            ]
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
                tells: Tells::Action(Action::ToggleSidebar),
                anchor: Rect::new(78.0, 0.0, 28.0, 34.0),
            })
        );
        for elsewhere in [None, Some(Point::new(600.0, 17.0))] {
            assert_eq!(ON_A_MAC.tooltip(BOUNDS, given.context(elsewhere)), None);
        }
    }

    #[test]
    fn where_the_window_has_no_buttons_of_its_own_the_buttons_start_the_strip() {
        let given = given();
        let mut list = DrawList::new();
        ELSEWHERE.draw(BOUNDS, given.context(None), &mut list);
        let icons: Vec<Rect> = list.icons().map(|(_, rect, _)| rect).collect();
        let both = [
            Rect::new(6.0, 9.0, 16.0, 16.0),
            Rect::new(970.0, 9.0, 16.0, 16.0),
        ];
        assert_eq!(icons, both);
    }

    // The 28 points that end 8 short of the strip's end: it runs its own action, is marked
    // while the strip is asked for, and says what it does.
    #[test]
    fn the_foots_button_is_at_the_far_end_and_is_marked_while_the_foot_is_asked_for() {
        let given = given();
        let context = given.context(None);
        for at in [Point::new(964.0, 0.0), Point::new(991.0, 33.0)] {
            assert_eq!(
                ON_A_MAC.hit(BOUNDS, context, at),
                Some(Hit::Button(Action::ToggleFooter)),
                "{at:?}"
            );
        }
        let shown = TitleBar {
            foot_shown: true,
            ..ON_A_MAC
        };
        let wash = Rect::new(964.0, 3.0, 28.0, 28.0);
        assert_eq!(shaped(shown, &given, None), [wash]);
        assert_eq!(
            ON_A_MAC.tooltip(BOUNDS, given.context(Some(Point::new(978.0, 17.0)))),
            Some(Tooltip {
                tells: Tells::Action(Action::ToggleFooter),
                anchor: Rect::new(964.0, 0.0, 28.0, 34.0),
            })
        );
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
            Point::new(963.0, 17.0),
            Point::new(992.0, 17.0),
        ] {
            assert_eq!(ON_A_MAC.hit(BOUNDS, context, at), None, "{at:?}");
        }
    }
}

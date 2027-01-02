use flux_drawlist::{DrawList, Icon};
use flux_keys::Action;
use flux_math::{Point, Rect};

use crate::constants::{ICON_PADDING, ICON_SIZE, LINE, TITLE_BAR_BUTTON_GAP, TITLE_BAR_END_GAP};
use crate::hit::Hit;
use crate::icon_button::IconButton;
use crate::tooltip::Tooltip;
use crate::view::{Context, View};

// The strip across the window's top, where the system's title bar
// was. On a Mac the window's own buttons sit over its left end, and
// Flux's are at the other.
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

    // Both at the far end, a little in from the window's corner: the
    // foot's last, and the sidebar's left of it (Matt, 2026-12-28). In a
    // window too narrow for that the sidebar's stays clear of the window's
    // own buttons.
    fn buttons(self, bounds: Rect) -> [(IconButton, Rect); 2] {
        let wide = ICON_SIZE + 2.0 * ICON_PADDING;
        let at = |left: f32| Rect::new(left, bounds.origin.y, wide, bounds.size.height);
        let foots = bounds.right() - TITLE_BAR_END_GAP - wide;
        let after_the_windows_own = bounds.origin.x + self.window_buttons_width;
        let sidebars = (foots - TITLE_BAR_BUTTON_GAP - wide).max(after_the_windows_own);
        [
            (self.sidebar_button(), at(sidebars)),
            (self.foot_button(), at(foots)),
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
    const WASH: Rect = Rect::new(926.0, 5.0, 24.0, 24.0);
    const ON_THE_SIDEBARS: Point = Point::new(938.0, 17.0);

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
    fn the_foots_button_is_at_the_far_end_and_the_sidebars_left_of_it() {
        let given = given();
        let mut list = DrawList::new();
        ON_A_MAC.draw(BOUNDS, given.context(None), &mut list);
        let color = given.theme.ui.tab_text;
        assert_eq!(
            list.icons().collect::<Vec<_>>(),
            [
                (Icon::PanelLeft, Rect::new(930.0, 9.0, 16.0, 16.0), color),
                (Icon::PanelBottom, Rect::new(964.0, 9.0, 16.0, 16.0), color),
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
        assert_eq!(shaped(ON_A_MAC, &given, Some(ON_THE_SIDEBARS)), [WASH]);
        assert_eq!(shaped(ON_A_MAC, &given, Some(Point::new(600.0, 17.0))), []);
    }

    #[test]
    fn the_button_under_the_pointer_has_a_tooltip_hung_from_it() {
        let given = given();
        assert_eq!(
            ON_A_MAC.tooltip(BOUNDS, given.context(Some(ON_THE_SIDEBARS))),
            Some(Tooltip {
                tells: Tells::Action(Action::ToggleSidebar),
                anchor: Rect::new(924.0, 0.0, 28.0, 34.0),
            })
        );
        for elsewhere in [None, Some(Point::new(600.0, 17.0))] {
            assert_eq!(ON_A_MAC.tooltip(BOUNDS, given.context(elsewhere)), None);
        }
    }

    fn icons(bar: TitleBar, bounds: Rect) -> Vec<Rect> {
        let given = given();
        let mut list = DrawList::new();
        bar.draw(bounds, given.context(None), &mut list);
        list.icons().map(|(_, rect, _)| rect).collect()
    }

    #[test]
    fn the_buttons_are_at_the_far_end_whatever_the_window_s_own_take() {
        let both = [
            Rect::new(930.0, 9.0, 16.0, 16.0),
            Rect::new(964.0, 9.0, 16.0, 16.0),
        ];
        assert_eq!(icons(ELSEWHERE, BOUNDS), both);
        assert_eq!(icons(ON_A_MAC, BOUNDS), both);
    }

    // The marks behind the two are 10 points apart.
    #[test]
    fn the_marks_behind_the_two_buttons_do_not_touch() {
        let given = given();
        let both = TitleBar {
            sidebar_shown: true,
            foot_shown: true,
            ..ON_A_MAC
        };
        let washes = shaped(both, &given, None);
        assert_eq!(washes, [WASH, Rect::new(960.0, 5.0, 24.0, 24.0)]);
        assert!(washes[0].right() < washes[1].origin.x);
    }

    #[test]
    fn in_a_window_too_narrow_the_sidebars_button_stays_clear_of_the_window_s_own() {
        let narrow = Rect::new(0.0, 0.0, 130.0, 34.0);
        assert_eq!(icons(ON_A_MAC, narrow)[0].origin.x, 84.0);
    }

    // The 28 points that end 14 short of the strip's end: it runs its own
    // action, is marked while the strip is asked for, and says what it does.
    #[test]
    fn the_foots_button_is_at_the_far_end_and_is_marked_while_the_foot_is_asked_for() {
        let given = given();
        let context = given.context(None);
        for at in [Point::new(958.0, 0.0), Point::new(985.0, 33.0)] {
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
        let wash = Rect::new(960.0, 5.0, 24.0, 24.0);
        assert_eq!(shaped(shown, &given, None), [wash]);
        assert_eq!(
            ON_A_MAC.tooltip(BOUNDS, given.context(Some(Point::new(972.0, 17.0)))),
            Some(Tooltip {
                tells: Tells::Action(Action::ToggleFooter),
                anchor: Rect::new(958.0, 0.0, 28.0, 34.0),
            })
        );
    }

    #[test]
    fn a_point_on_the_button_hits_it_at_any_height_of_the_strip() {
        let given = given();
        let context = given.context(None);
        for at in [Point::new(924.0, 0.0), Point::new(951.0, 33.0)] {
            assert_eq!(
                ON_A_MAC.hit(BOUNDS, context, at),
                Some(Hit::Button(Action::ToggleSidebar)),
                "{at:?}"
            );
        }
    }

    // The window's own buttons take a click there before Flux sees it;
    // the rest of the strip is where the window is dragged from, the gap
    // between the two buttons too.
    #[test]
    fn a_point_on_the_strip_beside_the_buttons_hits_nothing() {
        let given = given();
        let context = given.context(None);
        for at in [
            Point::new(40.0, 17.0),
            Point::new(90.0, 17.0),
            Point::new(600.0, 17.0),
            Point::new(923.0, 17.0),
            Point::new(952.0, 17.0),
            Point::new(957.0, 17.0),
            Point::new(986.0, 17.0),
        ] {
            assert_eq!(ON_A_MAC.hit(BOUNDS, context, at), None, "{at:?}");
        }
    }
}

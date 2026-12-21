use flux_drawlist::DrawList;
use flux_math::{Point, Rect};

use crate::constants::TITLE_BAR_HEIGHT;
use crate::hit::Hit;
use crate::main_area::MainArea;
use crate::notice_pill::NoticePill;
use crate::sidebar::{self, Sidebar};
use crate::title_bar::TitleBar;
use crate::view::{Context, View};

// The whole window, built for a draw or a hit and dropped: it holds
// nothing, and lays out what does (the sidebar) and what does not.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Root<'a> {
    pub sidebar: &'a Sidebar,
    pub main_area: &'a MainArea,
    pub window_buttons_width: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Layout {
    title_bar: Rect,
    sidebar: Option<Rect>,
    main: Rect,
}

impl Root<'_> {
    const fn title_bar(&self) -> TitleBar {
        TitleBar {
            window_buttons_width: self.window_buttons_width,
            sidebar_shown: self.sidebar.shown(),
        }
    }

    // Where the panes of the tab in front lie, as they are drawn:
    // moving the focus by an arrow goes by where each pane is.
    #[must_use]
    pub fn panes_room(self, bounds: Rect) -> Rect {
        self.layout(bounds).main
    }

    fn layout(self, bounds: Rect) -> Layout {
        let Rect { origin, size } = bounds;
        let bar_height = TITLE_BAR_HEIGHT.min(size.height);
        let top = origin.y + bar_height;
        let height = size.height - bar_height;
        let shown = self.sidebar.shown();
        let sidebar_width = if shown {
            self.sidebar.width().min(size.width)
        } else {
            0.0
        };
        Layout {
            // Across the whole window, so its button stays put when
            // the sidebar hides, and a press shows it again.
            title_bar: Rect::new(origin.x, origin.y, size.width, bar_height),
            sidebar: shown.then(|| Rect::new(origin.x, top, sidebar_width, height)),
            main: Rect::new(
                origin.x + sidebar_width,
                top,
                size.width - sidebar_width,
                height,
            ),
        }
    }
}

impl View for Root<'_> {
    fn draw(&self, bounds: Rect, context: Context<'_>, list: &mut DrawList) {
        let layout = self.layout(bounds);
        self.title_bar().draw(layout.title_bar, context, list);
        if let Some(sidebar) = layout.sidebar {
            self.sidebar.draw(sidebar, context, list);
        }
        self.main_area.draw(layout.main, context, list);
        if let Some(notice) = context.notice {
            NoticePill { notice }.draw(layout.main, context, list);
        }
        // Last, so it lies over whatever is under its button. The
        // pointer is on one button at most, so there is one at most.
        let tooltip = self
            .title_bar()
            .tooltip(layout.title_bar, context)
            .or_else(|| {
                layout
                    .sidebar
                    .and_then(|sidebar| sidebar::tooltip(sidebar, context))
            });
        if let Some(tooltip) = tooltip {
            tooltip.draw(bounds, context, list);
        }
    }

    // The sidebar before the main area: its edge can be taken hold of
    // from a little way into what is beside it.
    fn hit(&self, bounds: Rect, context: Context<'_>, at: Point) -> Option<Hit> {
        let layout = self.layout(bounds);
        self.title_bar()
            .hit(layout.title_bar, context, at)
            .or_else(|| {
                layout
                    .sidebar
                    .and_then(|sidebar| self.sidebar.hit(sidebar, context, at))
            })
            .or_else(|| self.main_area.hit(layout.main, context, at))
    }
}

#[cfg(test)]
mod tests {
    use flux_color::Color;
    use flux_drawlist::{DrawList, Icon};
    use flux_math::{Point, Rect};

    use super::{Layout, Root};
    use crate::hit::{Hit, SidebarHit};
    use crate::main_area::MainArea;
    use crate::sidebar::Sidebar;
    use crate::view::View;
    use crate::view::tests::{Given, SIDEBAR_CHORD, given};
    use flux_keys::Action;

    const WINDOW: Rect = Rect::new(0.0, 0.0, 1000.0, 600.0);
    const SHOWN: Root<'static> = Root {
        sidebar: &Sidebar::new(true, 230.0),
        main_area: &MainArea::new(),
        window_buttons_width: 78.0,
    };
    const PLACEHOLDER: &str = "Search tabs...";
    const ON_THE_PLUS: Point = Point::new(209.0, 51.0);
    const HIDDEN: Root<'static> = Root {
        sidebar: &Sidebar::new(false, 230.0),
        ..SHOWN
    };

    #[test]
    fn the_title_bar_is_on_top_and_a_shown_sidebar_takes_its_width_below_it() {
        assert_eq!(
            SHOWN.layout(WINDOW),
            Layout {
                title_bar: Rect::new(0.0, 0.0, 1000.0, 34.0),
                sidebar: Some(Rect::new(0.0, 34.0, 230.0, 566.0)),
                main: Rect::new(230.0, 34.0, 770.0, 566.0),
            }
        );
    }

    #[test]
    fn the_sidebar_is_as_wide_as_the_settings_say() {
        let wide = Root {
            sidebar: &Sidebar::new(true, 269.0),
            ..SHOWN
        };
        let layout = wide.layout(WINDOW);
        assert_eq!(layout.sidebar, Some(Rect::new(0.0, 34.0, 269.0, 566.0)));
        assert_eq!(layout.main, Rect::new(269.0, 34.0, 731.0, 566.0));
    }

    #[test]
    fn a_hidden_sidebar_leaves_the_main_area_all_below_the_title_bar() {
        let layout = HIDDEN.layout(WINDOW);
        assert_eq!(layout.title_bar, Rect::new(0.0, 0.0, 1000.0, 34.0));
        assert_eq!(layout.sidebar, None);
        assert_eq!(layout.main, Rect::new(0.0, 34.0, 1000.0, 566.0));
    }

    #[test]
    fn a_window_narrower_than_the_sidebar_is_all_sidebar_below_the_title_bar() {
        let narrow = Rect::new(0.0, 0.0, 100.0, 600.0);
        let layout = SHOWN.layout(narrow);
        assert_eq!(layout.sidebar, Some(Rect::new(0.0, 34.0, 100.0, 566.0)));
        assert_eq!(layout.main, Rect::new(100.0, 34.0, 0.0, 566.0));
    }

    #[test]
    fn a_window_shorter_than_the_title_bar_is_all_title_bar() {
        let short = Rect::new(0.0, 0.0, 1000.0, 20.0);
        let layout = SHOWN.layout(short);
        assert_eq!(layout.title_bar, short);
        assert_eq!(layout.sidebar, Some(Rect::new(0.0, 20.0, 230.0, 0.0)));
        assert_eq!(layout.main, Rect::new(230.0, 20.0, 770.0, 0.0));
    }

    #[test]
    fn the_title_bar_then_the_sidebar_then_the_main_area_are_drawn() {
        let given = given();
        let mut list = DrawList::new();
        SHOWN.draw(WINDOW, given.context(None), &mut list);
        let rects: Vec<(Rect, Color)> = list.rects().collect();
        assert_eq!(
            rects,
            [
                (
                    Rect::new(0.0, 0.0, 1000.0, 34.0),
                    given.theme.ui.titlebar_bg
                ),
                (Rect::new(0.0, 33.0, 1000.0, 1.0), given.theme.ui.divider),
                (
                    Rect::new(78.0, 3.0, 28.0, 28.0),
                    given.theme.ui.tab_text.with_alpha(0.18)
                ),
                (Rect::new(0.0, 34.0, 230.0, 566.0), given.theme.ui.tab_bg),
                (Rect::new(0.0, 34.0, 230.0, 34.0), given.theme.background),
                (Rect::new(0.0, 67.0, 230.0, 1.0), given.theme.ui.divider),
                (Rect::new(229.0, 34.0, 1.0, 566.0), given.theme.ui.divider),
                (
                    Rect::new(6.0, 74.0, 218.0, 32.0),
                    given.theme.ui.tab_focused_bg
                ),
                (Rect::new(230.0, 34.0, 770.0, 566.0), given.theme.background),
            ]
        );
        let icons: Vec<_> = list.icons().collect();
        assert_eq!(
            icons,
            [
                (
                    Icon::PanelLeft,
                    Rect::new(84.0, 9.0, 16.0, 16.0),
                    given.theme.ui.tab_text
                ),
                (
                    Icon::Plus,
                    Rect::new(201.0, 43.0, 16.0, 16.0),
                    given.theme.ui.tab_text
                ),
                (
                    Icon::Search,
                    Rect::new(8.0, 43.0, 16.0, 16.0),
                    given.theme.ui.input_dim
                ),
            ]
        );
    }

    #[test]
    fn a_hidden_sidebar_draws_nothing_and_the_button_stays() {
        let given = given();
        let mut list = DrawList::new();
        HIDDEN.draw(WINDOW, given.context(None), &mut list);
        assert!(
            list.rects()
                .all(|(_, color)| color != given.theme.ui.tab_bg)
        );
        assert_eq!(list.texts().count(), 0);
        assert_eq!(list.icons().count(), 1);
        assert_eq!(list.shaped().count(), 0, "its button is no longer on");
    }

    #[test]
    fn with_the_pointer_on_the_button_its_tooltip_is_drawn_last_over_the_rest() {
        let given = given();
        let on_button = Some(Point::new(90.0, 17.0));
        let mut list = DrawList::new();
        SHOWN.draw(WINDOW, given.context(on_button), &mut list);
        let rects: Vec<(Rect, Color)> = list.rects().collect();
        let Some(&(frame, color)) = rects.last() else {
            panic!("nothing was drawn");
        };
        assert_eq!(color, given.theme.ui.popup_bg);
        assert_eq!(frame.origin.y, 38.0, "under the title bar");
        assert!(frame.origin.x >= 4.0 && frame.right() <= 996.0);
        let said: Vec<&str> = list.texts().map(|text| text.content.as_str()).collect();
        assert_eq!(
            said,
            [
                PLACEHOLDER,
                "flux",
                "Toggle sidebar",
                &SIDEBAR_CHORD.to_symbols()
            ]
        );
    }

    #[test]
    fn with_the_pointer_anywhere_else_no_tooltip_is_drawn() {
        let given = given();
        for pointer in [None, Some(Point::new(600.0, 17.0))] {
            let mut list = DrawList::new();
            SHOWN.draw(WINDOW, given.context(pointer), &mut list);
            assert!(
                list.rects()
                    .all(|(_, color)| color != given.theme.ui.popup_bg)
            );
            let said: Vec<&str> = list.texts().map(|text| text.content.as_str()).collect();
            assert_eq!(said, [PLACEHOLDER, "flux"], "and no more");
        }
    }

    #[test]
    fn the_button_toggles_the_sidebar_shown_or_hidden() {
        let given = given();
        let on_button = Point::new(90.0, 17.0);
        for root in [SHOWN, HIDDEN] {
            assert_eq!(
                root.hit(WINDOW, given.context(None), on_button),
                Some(Hit::Button(Action::ToggleSidebar))
            );
        }
    }

    // The one pane of the tab in front, as a hit.
    fn the_pane(given: &Given) -> Option<Hit> {
        given.tabs.current_tab().map(|tab| Hit::Pane(tab.focus()))
    }

    #[test]
    fn a_point_on_the_bare_title_bar_or_below_the_sidebars_rows_hits_nothing() {
        let given = given();
        for at in [Point::new(20.0, 20.0), Point::new(100.0, 300.0)] {
            assert_eq!(SHOWN.hit(WINDOW, given.context(None), at), None);
        }
    }

    #[test]
    fn a_point_in_the_main_area_hits_the_pane_there() {
        let given = given();
        let in_the_main_area = Point::new(600.0, 300.0);
        assert!(the_pane(&given).is_some());
        for root in [SHOWN, HIDDEN] {
            assert_eq!(
                root.hit(WINDOW, given.context(None), in_the_main_area),
                the_pane(&given)
            );
        }
    }

    #[test]
    fn the_sidebars_row_search_field_and_plus_are_hit_only_while_it_is_shown() {
        let given = given();
        let on_the_row = Point::new(100.0, 80.0);
        let on_the_search = Point::new(100.0, 51.0);
        assert_eq!(
            SHOWN.hit(WINDOW, given.context(None), on_the_row),
            Some(Hit::Sidebar(SidebarHit::Row(0)))
        );
        assert_eq!(
            SHOWN.hit(WINDOW, given.context(None), on_the_search),
            Some(Hit::Sidebar(SidebarHit::Search))
        );
        assert_eq!(
            SHOWN.hit(WINDOW, given.context(None), ON_THE_PLUS),
            Some(Hit::Button(Action::NewTab))
        );
        for at in [on_the_row, on_the_search, ON_THE_PLUS] {
            assert_eq!(
                HIDDEN.hit(WINDOW, given.context(None), at),
                the_pane(&given),
                "the main area is there instead"
            );
        }
    }

    #[test]
    fn the_sidebars_edge_is_hit_from_a_little_way_into_the_main_area_and_not_when_hidden() {
        let given = given();
        let edge = Some(Hit::Sidebar(SidebarHit::Edge));
        for x in [228.0, 230.0, 232.0] {
            let at = Point::new(x, 300.0);
            assert_eq!(SHOWN.hit(WINDOW, given.context(None), at), edge, "{x}");
            assert_eq!(
                HIDDEN.hit(WINDOW, given.context(None), at),
                the_pane(&given),
                "{x}"
            );
        }
        let in_the_title_bar = Point::new(230.0, 20.0);
        assert_eq!(
            SHOWN.hit(WINDOW, given.context(None), in_the_title_bar),
            None
        );
    }

    #[test]
    fn with_the_pointer_on_the_plus_its_tooltip_is_drawn_last() {
        let given = given();
        let mut list = DrawList::new();
        SHOWN.draw(WINDOW, given.context(Some(ON_THE_PLUS)), &mut list);
        let on_top = list.rects().last().map(|(_, color)| color);
        assert_eq!(on_top, Some(given.theme.ui.popup_bg));
        let said: Vec<&str> = list.texts().map(|text| text.content.as_str()).collect();
        assert_eq!(
            said,
            [PLACEHOLDER, "flux", "New tab"],
            "no key is bound in this keymap"
        );
    }
}

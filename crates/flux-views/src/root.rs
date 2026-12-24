use flux_drawlist::DrawList;
use flux_math::{Point, Rect};

use crate::constants::TITLE_BAR_HEIGHT;
use crate::hit::Hit;
use crate::main_area::MainArea;
use crate::notice_pill::NoticePill;
use crate::sidebar::Sidebar;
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

    // Where the panes of the tab in front lie, as they are drawn,
    // inside the main area's padding: moving the focus by an arrow
    // goes by where each pane is, and each shell is told the cells
    // of its pane's place there.
    #[must_use]
    pub fn panes_room(self, bounds: Rect) -> Rect {
        self.main_area.panes_room(self.layout(bounds).main)
    }

    // Where the caret of whatever has the keys is, for the system's
    // input methods. The sidebar's search field is the one place to
    // type today; a second is asked here, by who has the keys.
    #[must_use]
    pub fn caret_area(self, bounds: Rect, context: Context<'_>) -> Option<Rect> {
        self.layout(bounds)
            .sidebar
            .and_then(|sidebar| self.sidebar.caret_area(sidebar, context))
    }

    fn layout(self, bounds: Rect) -> Layout {
        let Rect { origin, size } = bounds;
        let bar_height = TITLE_BAR_HEIGHT.min(size.height);
        let top = origin.y + bar_height;
        let height = size.height - bar_height;
        let sidebar_width = self.sidebar.room().min(size.width);
        Layout {
            // Across the whole window, so its button stays put when
            // the sidebar hides, and a press shows it again.
            title_bar: Rect::new(origin.x, origin.y, size.width, bar_height),
            sidebar: self
                .sidebar
                .shown()
                .then(|| Rect::new(origin.x, top, sidebar_width, height)),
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
                    .and_then(|sidebar| self.sidebar.tooltip(sidebar, context))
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
    use flux_math::{Padding, Rect};

    use super::{Layout, Root};
    use crate::main_area::MainArea;
    use crate::sidebar::{Sidebar, SidebarForm};

    const WINDOW: Rect = Rect::new(0.0, 0.0, 1000.0, 600.0);
    const SHOWN: Root<'static> = Root {
        sidebar: &Sidebar::new(SidebarForm::Full, 230.0),
        main_area: &MainArea::new(Padding::NONE),
        window_buttons_width: 78.0,
    };
    const HIDDEN: Root<'static> = Root {
        sidebar: &Sidebar::new(SidebarForm::Hidden { as_rail: false }, 230.0),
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
            sidebar: &Sidebar::new(SidebarForm::Full, 269.0),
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

    // The old Flux's rail: 48 points, whatever the full panel's
    // width.
    #[test]
    fn a_rail_leaves_the_main_area_all_but_the_width_of_its_icons() {
        let rail = Root {
            sidebar: &Sidebar::new(SidebarForm::Rail, 230.0),
            ..SHOWN
        };
        let layout = rail.layout(WINDOW);
        assert_eq!(layout.title_bar, Rect::new(0.0, 0.0, 1000.0, 34.0));
        assert_eq!(layout.sidebar, Some(Rect::new(0.0, 34.0, 48.0, 566.0)));
        assert_eq!(layout.main, Rect::new(48.0, 34.0, 952.0, 566.0));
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
}

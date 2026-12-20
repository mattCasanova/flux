use flux_math::{Point, Rect};
use flux_renderer::DrawList;

use crate::constants::TITLE_BAR_HEIGHT;
use crate::main_area::MainArea;
use crate::sidebar::Sidebar;
use crate::title_bar::TitleBar;
use crate::view::{Context, View};
use flux_keys::Action;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Root<'a> {
    pub sidebar_shown: bool,
    pub sidebar_width: f32,
    pub window_buttons_width: f32,
    pub title: &'a str,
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
            sidebar_shown: self.sidebar_shown,
        }
    }

    const fn sidebar(&self) -> Sidebar<'_> {
        Sidebar { title: self.title }
    }

    fn layout(self, bounds: Rect) -> Layout {
        let Rect { origin, size } = bounds;
        let bar_height = TITLE_BAR_HEIGHT.min(size.height);
        let top = origin.y + bar_height;
        let height = size.height - bar_height;
        let sidebar_width = if self.sidebar_shown {
            self.sidebar_width.min(size.width)
        } else {
            0.0
        };
        Layout {
            // Across the whole window, so its button stays put when
            // the sidebar hides, and a click shows it again.
            title_bar: Rect::new(origin.x, origin.y, size.width, bar_height),
            sidebar: self
                .sidebar_shown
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
            self.sidebar().draw(sidebar, context, list);
        }
        MainArea.draw(layout.main, context, list);
    }

    // No two of them share a point, so the order is of no account.
    fn click(&self, bounds: Rect, context: Context<'_>, at: Point) -> Option<Action> {
        let layout = self.layout(bounds);
        self.title_bar()
            .click(layout.title_bar, context, at)
            .or_else(|| MainArea.click(layout.main, context, at))
            .or_else(|| {
                layout
                    .sidebar
                    .and_then(|sidebar| self.sidebar().click(sidebar, context, at))
            })
    }
}

#[cfg(test)]
mod tests {
    use flux_math::{Point, Rect};
    use flux_renderer::{DrawList, Icon};
    use flux_types::Color;

    use super::{Layout, Root};
    use crate::view::tests::theme;
    use crate::view::{Context, View};
    use flux_keys::Action;

    const WINDOW: Rect = Rect::new(0.0, 0.0, 1000.0, 600.0);
    const SHOWN: Root<'static> = Root {
        sidebar_shown: true,
        sidebar_width: 230.0,
        window_buttons_width: 78.0,
        title: "flux",
    };
    const HIDDEN: Root<'static> = Root {
        sidebar_shown: false,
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
            sidebar_width: 269.0,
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
        let theme = theme();
        let mut list = DrawList::new();
        SHOWN.draw(
            WINDOW,
            Context {
                theme: &theme,
                pointer: None,
            },
            &mut list,
        );
        let rects: Vec<(Rect, Color)> = list.rects().collect();
        assert_eq!(
            rects,
            [
                (Rect::new(0.0, 0.0, 1000.0, 34.0), theme.ui.titlebar_bg),
                (Rect::new(0.0, 33.0, 1000.0, 1.0), theme.ui.divider),
                (
                    Rect::new(78.0, 3.0, 28.0, 28.0),
                    theme.ui.tab_text.with_alpha(0.18)
                ),
                (Rect::new(0.0, 34.0, 230.0, 566.0), theme.ui.tab_bg),
                (Rect::new(229.0, 34.0, 1.0, 566.0), theme.ui.divider),
                (Rect::new(6.0, 68.0, 218.0, 32.0), theme.ui.tab_focused_bg),
                (Rect::new(230.0, 34.0, 770.0, 566.0), theme.background),
            ]
        );
        let icons: Vec<_> = list.icons().collect();
        assert_eq!(
            icons,
            [(
                Icon::PanelLeft,
                Rect::new(84.0, 9.0, 16.0, 16.0),
                theme.ui.tab_text
            )]
        );
    }

    #[test]
    fn a_hidden_sidebar_draws_nothing_and_the_button_stays() {
        let theme = theme();
        let mut list = DrawList::new();
        HIDDEN.draw(
            WINDOW,
            Context {
                theme: &theme,
                pointer: None,
            },
            &mut list,
        );
        assert!(list.rects().all(|(_, color)| color != theme.ui.tab_bg));
        assert_eq!(list.texts().count(), 0);
        assert_eq!(list.icons().count(), 1);
        assert_eq!(list.shaped().count(), 0, "its button is no longer on");
    }

    #[test]
    fn the_button_toggles_the_sidebar_shown_or_hidden() {
        let theme = theme();
        let on_button = Point::new(90.0, 17.0);
        for root in [SHOWN, HIDDEN] {
            assert_eq!(
                root.click(
                    WINDOW,
                    Context {
                        theme: &theme,
                        pointer: None,
                    },
                    on_button
                ),
                Some(Action::ToggleSidebar)
            );
        }
    }

    #[test]
    fn a_click_anywhere_else_does_nothing_yet() {
        let theme = theme();
        for at in [
            Point::new(20.0, 20.0),
            Point::new(100.0, 300.0),
            Point::new(600.0, 300.0),
        ] {
            assert_eq!(
                SHOWN.click(
                    WINDOW,
                    Context {
                        theme: &theme,
                        pointer: None,
                    },
                    at
                ),
                None
            );
        }
    }
}

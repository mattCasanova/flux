use flux_math::{Point, Rect};
use flux_renderer::DrawList;

use crate::constants::{BUTTON_INSET, BUTTON_SIZE};
use crate::main_area::MainArea;
use crate::sidebar::Sidebar;
use crate::sidebar_button::SidebarButton;
use crate::view::{Context, View};
use flux_keys::Action;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Root<'a> {
    pub sidebar_shown: bool,
    pub sidebar_width: f32,
    pub title: &'a str,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Layout {
    sidebar: Option<Rect>,
    main: Rect,
    button: Rect,
}

impl Root<'_> {
    const fn sidebar(&self) -> Sidebar<'_> {
        Sidebar { title: self.title }
    }

    fn layout(self, bounds: Rect) -> Layout {
        let Rect { origin, size } = bounds;
        let sidebar_width = if self.sidebar_shown {
            self.sidebar_width.min(size.width)
        } else {
            0.0
        };
        Layout {
            sidebar: self
                .sidebar_shown
                .then(|| Rect::new(origin.x, origin.y, sidebar_width, size.height)),
            main: Rect::new(
                origin.x + sidebar_width,
                origin.y,
                size.width - sidebar_width,
                size.height,
            ),
            // Always in the top left, so a hidden sidebar can be shown
            // again with a click.
            button: Rect::new(
                origin.x + BUTTON_INSET,
                origin.y + BUTTON_INSET,
                BUTTON_SIZE,
                BUTTON_SIZE,
            ),
        }
    }
}

impl View for Root<'_> {
    fn draw(&self, bounds: Rect, context: Context<'_>, list: &mut DrawList) {
        let layout = self.layout(bounds);
        if let Some(sidebar) = layout.sidebar {
            self.sidebar().draw(sidebar, context, list);
        }
        MainArea.draw(layout.main, context, list);
        SidebarButton.draw(layout.button, context, list);
    }

    // The topmost view gets the click first: the reverse of drawing.
    fn click(&self, bounds: Rect, context: Context<'_>, at: Point) -> Option<Action> {
        let layout = self.layout(bounds);
        SidebarButton
            .click(layout.button, context, at)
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
        title: "flux",
    };
    const HIDDEN: Root<'static> = Root {
        sidebar_shown: false,
        ..SHOWN
    };

    #[test]
    fn a_shown_sidebar_takes_its_width_from_the_left() {
        assert_eq!(
            SHOWN.layout(WINDOW),
            Layout {
                sidebar: Some(Rect::new(0.0, 0.0, 230.0, 600.0)),
                main: Rect::new(230.0, 0.0, 770.0, 600.0),
                button: Rect::new(8.0, 8.0, 28.0, 28.0),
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
        assert_eq!(layout.sidebar, Some(Rect::new(0.0, 0.0, 269.0, 600.0)));
        assert_eq!(layout.main, Rect::new(269.0, 0.0, 731.0, 600.0));
    }

    #[test]
    fn a_hidden_sidebar_leaves_the_main_area_the_whole_window() {
        let layout = HIDDEN.layout(WINDOW);
        assert_eq!(layout.sidebar, None);
        assert_eq!(layout.main, WINDOW);
    }

    #[test]
    fn a_window_narrower_than_the_sidebar_is_all_sidebar() {
        let narrow = Rect::new(0.0, 0.0, 100.0, 600.0);
        let layout = SHOWN.layout(narrow);
        assert_eq!(layout.sidebar, Some(narrow));
        assert_eq!(layout.main, Rect::new(100.0, 0.0, 0.0, 600.0));
    }

    #[test]
    fn the_sidebar_is_drawn_first_and_the_button_last() {
        let theme = theme();
        let mut list = DrawList::new();
        SHOWN.draw(WINDOW, Context { theme: &theme }, &mut list);
        let rects: Vec<(Rect, Color)> = list.rects().collect();
        assert_eq!(
            rects.first(),
            Some(&(Rect::new(0.0, 0.0, 230.0, 600.0), theme.ui.tab_bg))
        );
        assert_eq!(
            rects.get(1).map(|&(_, color)| color),
            Some(theme.ui.tab_focused_bg)
        );
        assert_eq!(
            rects.get(2),
            Some(&(Rect::new(230.0, 0.0, 770.0, 600.0), theme.background))
        );
        assert_eq!(rects.len(), 3);
        let icons: Vec<_> = list.icons().map(|(icon, _, color)| (icon, color)).collect();
        assert_eq!(icons, [(Icon::PanelLeft, theme.ui.tab_text)]);
    }

    #[test]
    fn a_hidden_sidebar_draws_nothing() {
        let theme = theme();
        let mut list = DrawList::new();
        HIDDEN.draw(WINDOW, Context { theme: &theme }, &mut list);
        assert!(list.rects().all(|(_, color)| color != theme.ui.tab_bg));
    }

    #[test]
    fn the_button_toggles_the_sidebar_shown_or_hidden() {
        let theme = theme();
        let on_button = Point::new(20.0, 20.0);
        for root in [SHOWN, HIDDEN] {
            assert_eq!(
                root.click(WINDOW, Context { theme: &theme }, on_button),
                Some(Action::ToggleSidebar)
            );
        }
    }

    #[test]
    fn a_click_anywhere_else_does_nothing_yet() {
        let theme = theme();
        for at in [Point::new(100.0, 300.0), Point::new(600.0, 300.0)] {
            assert_eq!(SHOWN.click(WINDOW, Context { theme: &theme }, at), None);
        }
    }
}

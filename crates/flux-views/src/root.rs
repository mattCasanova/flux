use flux_renderer::{DrawList, Rect};

use crate::action::Action;
use crate::constants::{BUTTON_INSET, BUTTON_SIZE, SIDEBAR_WIDTH};
use crate::geometry::Point;
use crate::main_area::MainArea;
use crate::sidebar::Sidebar;
use crate::sidebar_button::SidebarButton;
use crate::units::Scale;
use crate::view::{Context, View};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Root<'a> {
    pub sidebar_shown: bool,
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

    fn layout(self, bounds: Rect, scale: Scale) -> Layout {
        let sidebar_width = if self.sidebar_shown {
            SIDEBAR_WIDTH.pixels(scale).min(bounds.width)
        } else {
            0.0
        };
        let inset = BUTTON_INSET.pixels(scale);
        let size = BUTTON_SIZE.pixels(scale);
        Layout {
            sidebar: self
                .sidebar_shown
                .then(|| Rect::new(bounds.x, bounds.y, sidebar_width, bounds.height)),
            main: Rect::new(
                bounds.x + sidebar_width,
                bounds.y,
                bounds.width - sidebar_width,
                bounds.height,
            ),
            // Always in the top left, so a hidden sidebar can be shown
            // again with a click.
            button: Rect::new(bounds.x + inset, bounds.y + inset, size, size),
        }
    }
}

impl View for Root<'_> {
    fn draw(&self, bounds: Rect, context: Context<'_>, list: &mut DrawList) {
        let layout = self.layout(bounds, context.scale);
        if let Some(sidebar) = layout.sidebar {
            self.sidebar().draw(sidebar, context, list);
        }
        MainArea.draw(layout.main, context, list);
        SidebarButton.draw(layout.button, context, list);
    }

    // The topmost view gets the click first: the reverse of drawing.
    fn click(&self, bounds: Rect, context: Context<'_>, at: Point) -> Option<Action> {
        let layout = self.layout(bounds, context.scale);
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
    use flux_renderer::{Color, DrawList, Icon, Rect};

    use super::{Layout, Root};
    use crate::action::Action;
    use crate::geometry::Point;
    use crate::theme::tests::THEME;
    use crate::units::Scale;
    use crate::view::{Context, View};

    const WINDOW: Rect = Rect::new(0.0, 0.0, 1000.0, 600.0);
    const SHOWN: Root<'static> = Root {
        sidebar_shown: true,
        title: "flux",
    };
    const HIDDEN: Root<'static> = Root {
        sidebar_shown: false,
        title: "flux",
    };

    const fn context(scale: f64) -> Context<'static> {
        Context {
            theme: &THEME,
            scale: Scale(scale),
        }
    }

    #[test]
    fn a_shown_sidebar_takes_its_width_from_the_left() {
        assert_eq!(
            SHOWN.layout(WINDOW, Scale(1.0)),
            Layout {
                sidebar: Some(Rect::new(0.0, 0.0, 230.0, 600.0)),
                main: Rect::new(230.0, 0.0, 770.0, 600.0),
                button: Rect::new(8.0, 8.0, 28.0, 28.0),
            }
        );
    }

    #[test]
    fn a_hidden_sidebar_leaves_the_main_area_the_whole_window() {
        let layout = HIDDEN.layout(WINDOW, Scale(1.0));
        assert_eq!(layout.sidebar, None);
        assert_eq!(layout.main, WINDOW);
    }

    #[test]
    fn on_a_retina_screen_every_size_doubles() {
        let layout = SHOWN.layout(WINDOW, Scale(2.0));
        assert_eq!(layout.sidebar, Some(Rect::new(0.0, 0.0, 460.0, 600.0)));
        assert_eq!(layout.button, Rect::new(16.0, 16.0, 56.0, 56.0));
    }

    #[test]
    fn a_window_narrower_than_the_sidebar_is_all_sidebar() {
        let narrow = Rect::new(0.0, 0.0, 100.0, 600.0);
        let layout = SHOWN.layout(narrow, Scale(1.0));
        assert_eq!(layout.sidebar, Some(narrow));
        assert_eq!(layout.main, Rect::new(100.0, 0.0, 0.0, 600.0));
    }

    #[test]
    fn the_sidebar_is_drawn_first_and_the_button_last() {
        let mut list = DrawList::new();
        SHOWN.draw(WINDOW, context(1.0), &mut list);
        let rects: Vec<(Rect, Color)> = list.rects().collect();
        assert_eq!(
            rects.first(),
            Some(&(Rect::new(0.0, 0.0, 230.0, 600.0), THEME.sidebar))
        );
        assert_eq!(rects.get(1).map(|&(_, color)| color), Some(THEME.tab));
        assert_eq!(
            rects.get(2),
            Some(&(Rect::new(230.0, 0.0, 770.0, 600.0), THEME.background))
        );
        assert_eq!(rects.len(), 3);
        let icons: Vec<_> = list.icons().map(|(icon, _, color)| (icon, color)).collect();
        assert_eq!(icons, [(Icon::PanelLeft, THEME.icon)]);
    }

    #[test]
    fn a_hidden_sidebar_draws_nothing() {
        let mut list = DrawList::new();
        HIDDEN.draw(WINDOW, context(1.0), &mut list);
        assert!(list.rects().all(|(_, color)| color != THEME.sidebar));
    }

    #[test]
    fn the_button_toggles_the_sidebar_shown_or_hidden() {
        let on_button = Point::new(20.0, 20.0);
        for root in [SHOWN, HIDDEN] {
            assert_eq!(
                root.click(WINDOW, context(1.0), on_button),
                Some(Action::ToggleSidebar)
            );
        }
    }

    #[test]
    fn a_click_anywhere_else_does_nothing_yet() {
        for at in [Point::new(100.0, 300.0), Point::new(600.0, 300.0)] {
            assert_eq!(SHOWN.click(WINDOW, context(1.0), at), None);
        }
    }
}

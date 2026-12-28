use std::time::Instant;

use flux_drawlist::DrawList;
use flux_math::{Point, Rect};
use flux_mux::PaneId;

use crate::constants::{FOOT_HEIGHT, FOOT_LEAST_ABOVE, TITLE_BAR_HEIGHT};
use crate::foot::{self, FootIs, FootStrip};
use crate::hit::{Hit, MenuHit};
use crate::main_area::MainArea;
use crate::notice_pill::NoticePill;
use crate::pane::BlockSpot;
use crate::pane_spot::{OutputSpot, PaneSpot};
use crate::sidebar::{self, Sidebar, TabCard};
use crate::title_bar::TitleBar;
use crate::tooltip::Tooltip;
use crate::view::{Context, View};

// The whole window, built for a draw or a hit and dropped: it holds
// nothing, and lays out what does (the sidebar) and what does not.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Root<'a> {
    pub sidebar: &'a Sidebar,
    pub main_area: &'a MainArea,
    pub window_buttons_width: f32,
    pub foot_is: FootIs,
    // How many of the window's points one of Flux's is: all Flux shows is
    // drawn that many times as large as it is laid out. But for the title
    // bar, which holds the window's own buttons: it keeps its size, so it
    // is laid out in the window's points and brought back (`TitleBar`).
    pub zoom: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Layout {
    title_bar: Rect,
    sidebar: Option<Rect>,
    main: Rect,
    foot: Option<Rect>,
}

impl Root<'_> {
    const fn title_bar(&self) -> TitleBar {
        TitleBar {
            window_buttons_width: self.window_buttons_width,
            sidebar_shown: self.sidebar.shown(),
            foot_shown: !matches!(self.foot_is, FootIs::Off),
        }
    }

    // What the title bar is handed, in the window's points.
    fn of_the_window<'c>(&self, context: Context<'c>) -> Context<'c> {
        Context {
            pointer: context.pointer.map(|at| at.scaled(self.zoom)),
            ..context
        }
    }

    fn draw_title_bar(&self, bar: Rect, context: Context<'_>, list: &mut DrawList) {
        let mut own = DrawList::new();
        self.title_bar()
            .draw(bar.scaled(self.zoom), self.of_the_window(context), &mut own);
        list.append(own.zoomed(self.zoom.recip()));
    }

    fn title_bar_tooltip(&self, bar: Rect, context: Context<'_>) -> Option<Tooltip> {
        let tooltip = self
            .title_bar()
            .tooltip(bar.scaled(self.zoom), self.of_the_window(context))?;
        Some(Tooltip {
            anchor: tooltip.anchor.scaled(self.zoom.recip()),
            ..tooltip
        })
    }

    // Where the panes of the tab in front lie, as they are drawn,
    // inside the main area's padding: moving the focus by an arrow
    // goes by where each pane is, and each shell is told the cells
    // of its pane's place there.
    #[must_use]
    pub fn panes_room(self, bounds: Rect) -> Rect {
        self.main_area.panes_room(self.main(bounds))
    }

    // Whether a pointer at `at` counts as on the sidebar, which is
    // what opens a rail and keeps it open.
    #[must_use]
    pub fn sidebar_reaches(self, bounds: Rect, at: Point, now: Instant) -> bool {
        self.reach(bounds, now)
            .is_some_and(|reach| reach.contains(at))
    }

    // Where a point is the sidebar's: as far as it is drawn, and all
    // the way for a rail on its way open.
    fn reach(self, bounds: Rect, now: Instant) -> Option<Rect> {
        self.sidebar
            .shown()
            .then(|| self.at_the_left(bounds, self.sidebar.reach(now)))
    }

    // Where the caret of whatever has the keys is, for the system's
    // input methods: the sidebar's search field, or a pane's box.
    #[must_use]
    pub fn caret_area(self, bounds: Rect, context: Context<'_>) -> Option<Rect> {
        let layout = self.layout(bounds, context.now);
        layout
            .sidebar
            .and_then(|sidebar| self.sidebar.caret_area(sidebar, context))
            .or_else(|| self.main_area.caret_area(layout.main, context))
    }

    // Where the button that opens a tab's menu is, by the tab's number in
    // the mux. None where its row is not drawn with one.
    #[must_use]
    pub fn more_button(self, bounds: Rect, context: Context<'_>, tab: usize) -> Option<Rect> {
        let sidebar = self.reach(bounds, context.now)?;
        self.sidebar.more_button(sidebar, context, tab)
    }

    // Where in a pane of the tab in front a point is, for a press on it; and,
    // for a drag that began in its output or in its box, the nearest place
    // there, wherever the point is. None where there is no such pane, or box.
    #[must_use]
    pub fn spot(self, bounds: Rect, on: (PaneId, Point), context: Context<'_>) -> Option<PaneSpot> {
        self.main_area.spot(self.main(bounds), on, context)
    }

    #[must_use]
    pub fn output_spot(
        self,
        bounds: Rect,
        on: (PaneId, Point),
        context: Context<'_>,
    ) -> Option<OutputSpot> {
        self.main_area.output_spot(self.main(bounds), on, context)
    }

    // The block of a pane of the tab in front that a point is on, and
    // where its header's button for the rest is. None where it is on none.
    #[must_use]
    pub fn block_at(
        self,
        bounds: Rect,
        on: (PaneId, Point),
        context: Context<'_>,
    ) -> Option<BlockSpot> {
        self.main_area.block_at(self.main(bounds), on, context)
    }

    #[must_use]
    pub fn box_byte(
        self,
        bounds: Rect,
        on: (PaneId, Point),
        context: Context<'_>,
    ) -> Option<usize> {
        self.main_area.box_byte(self.main(bounds), on, context)
    }

    // How many rows a settings page shows at once: what a key that moves a
    // screen of them moves by.
    #[must_use]
    pub fn page_rows_that_fit(self, bounds: Rect, context: Context<'_>) -> usize {
        MainArea::page_rows_that_fit(self.main(bounds), context)
    }

    // How many rows of the menu that is open are in view. None where there is
    // no menu, or no room for a row of it: then it is not drawn, and is to
    // close, as it would take keys unseen.
    #[must_use]
    pub fn menu_rows_in_view(self, bounds: Rect, context: Context<'_>) -> Option<usize> {
        let main = self.main(bounds);
        let menu = self.main_area.menu(main, context)?;
        menu.rows_in_view(main).map(|(rows, _)| rows)
    }

    // How many rows of the list that lies over the window are in view. None
    // where none does, or there is no room for a row of it.
    #[must_use]
    pub fn over_rows_in_view(self, bounds: Rect, context: Context<'_>) -> Option<usize> {
        context.over?.rows_in_view(self.below_the_title_bar(bounds))
    }

    // The menu's, where it is at a point. A row that a notice covers there is
    // not to be picked unseen.
    fn on_the_menu(self, main: Rect, context: Context<'_>, at: Point) -> Option<Hit> {
        let menu = self.main_area.menu(main, context)?;
        let hit = menu.hit(main, context, at)?;
        let is_covered = context
            .notice
            .is_some_and(|notice| NoticePill { notice }.covers(main, context.text, at));
        Some(if is_covered {
            Hit::Menu(MenuHit::Ground)
        } else {
            hit
        })
    }

    fn layout(self, bounds: Rect, now: Instant) -> Layout {
        Layout {
            title_bar: self.title_bar_rect(bounds),
            sidebar: self
                .sidebar
                .shown()
                .then(|| self.at_the_left(bounds, self.sidebar.drawn_width(now))),
            main: self.main(bounds),
            foot: self.foot(bounds),
        }
    }

    // By the room the sidebar takes and no moment: an open rail lies
    // over the main area and the strip, which stay where they are.
    fn beside_the_sidebar(self, bounds: Rect) -> Rect {
        let below = self.below_the_title_bar(bounds);
        let taken = self.sidebar.room().min(below.size.width);
        Rect::new(
            below.origin.x + taken,
            below.origin.y,
            below.size.width - taken,
            below.size.height,
        )
    }

    const fn strip(self) -> Option<FootStrip> {
        match self.foot_is {
            FootIs::Shown(look) => Some(FootStrip { look }),
            FootIs::Off | FootIs::Away => None,
        }
    }

    // At the foot of that, where it leaves the panes room enough: a
    // window dragged shorter has none.
    fn foot(self, bounds: Rect) -> Option<Rect> {
        let beside = self.beside_the_sidebar(bounds);
        let above = beside.size.height - FOOT_HEIGHT;
        (self.strip().is_some() && above >= FOOT_LEAST_ABOVE).then(|| {
            Rect::new(
                beside.origin.x,
                beside.origin.y + above,
                beside.size.width,
                FOOT_HEIGHT,
            )
        })
    }

    fn main(self, bounds: Rect) -> Rect {
        let beside = self.beside_the_sidebar(bounds);
        let foot = self.foot(bounds).map_or(0.0, |foot| foot.size.height);
        Rect::new(
            beside.origin.x,
            beside.origin.y,
            beside.size.width,
            beside.size.height - foot,
        )
    }

    // Across the whole window, so its button stays put when the sidebar
    // hides, and a press shows it again. As tall on screen whatever the
    // zoom.
    fn title_bar_rect(self, bounds: Rect) -> Rect {
        let Rect { origin, size } = bounds;
        Rect::new(
            origin.x,
            origin.y,
            size.width,
            (TITLE_BAR_HEIGHT / self.zoom).min(size.height),
        )
    }

    fn below_the_title_bar(self, bounds: Rect) -> Rect {
        let bar = self.title_bar_rect(bounds);
        Rect::new(
            bounds.origin.x,
            bar.bottom(),
            bounds.size.width,
            bounds.size.height - bar.size.height,
        )
    }

    fn at_the_left(self, bounds: Rect, width: f32) -> Rect {
        let below = self.below_the_title_bar(bounds);
        Rect::new(
            below.origin.x,
            below.origin.y,
            width.min(below.size.width),
            below.size.height,
        )
    }
}

impl View for Root<'_> {
    fn draw(&self, bounds: Rect, context: Context<'_>, list: &mut DrawList) {
        let layout = self.layout(bounds, context.now);
        // What marks the thing under the pointer marks what a press there is
        // on, so nothing does under the menu.
        let hit = context
            .pointer
            .and_then(|at| self.on_the_menu(layout.main, context, at));
        let with_pointer = |is_its_own: bool| Context {
            pointer: context.pointer.filter(|_| is_its_own),
            ..context
        };
        // And nothing does under what lies over the whole window.
        let below = with_pointer(hit.is_none() && context.over.is_none());
        self.draw_title_bar(layout.title_bar, below, list);
        // Nor does a pane under a rail that is open over it.
        let is_on_the_sidebar = context
            .pointer
            .is_some_and(|at| self.sidebar_reaches(bounds, at, context.now));
        let panes = Context {
            pointer: below.pointer.filter(|_| !is_on_the_sidebar),
            ..below
        };
        self.main_area.draw(layout.main, panes, list);
        if let (Some(foot), Some(strip)) = (layout.foot, self.strip()) {
            strip.draw(foot, below, list);
        }
        // After the main area, which a rail that is open lies over.
        if let Some(sidebar) = layout.sidebar {
            self.sidebar.draw(sidebar, below, list);
        }
        if let Some(menu) = self.main_area.menu(layout.main, context) {
            let is_on_a_row = matches!(hit, Some(Hit::Menu(MenuHit::Row(_))));
            menu.draw(layout.main, with_pointer(is_on_a_row), list);
        }
        if let Some(over) = context.over {
            over.draw(bounds, self.below_the_title_bar(bounds), context, list);
        }
        // After that, so what a thing picked there has to say is not dimmed.
        if let Some(notice) = context.notice {
            NoticePill { notice }.draw(layout.main, context, list);
        }
        // Last, so it lies over whatever is under its button. The
        // pointer is on one button at most, so there is one at most.
        let tooltip = self
            .title_bar_tooltip(layout.title_bar, below)
            .or_else(|| {
                layout
                    .sidebar
                    .and_then(|sidebar| sidebar::tooltip(sidebar, below))
            })
            .or_else(|| layout.foot.and_then(|foot| foot::tooltip(foot, below)));
        if let Some(tooltip) = tooltip {
            tooltip.draw(bounds, context, list);
        }
        // Of the row under the pointer, beside it: over the panes.
        let card = layout
            .sidebar
            .and_then(|sidebar| TabCard::of(self.sidebar, sidebar, bounds, below));
        if let Some(card) = card {
            card.draw(context, list);
        }
    }

    // What lies over the window is all there is to press while it does. Else
    // the menu before all: it is over the panes, and nothing under it is
    // pressed through it. The sidebar before the main area: a rail that
    // is open is over it, and the full panel's edge can be taken hold of
    // from a little way into it. It is laid out as far as it reaches, and
    // not as far as it is drawn: a press ahead of an opening rail's
    // edge is the rail's, and lands on what is coming there.
    fn hit(&self, bounds: Rect, context: Context<'_>, at: Point) -> Option<Hit> {
        if let Some(over) = context.over {
            return over.hit(self.below_the_title_bar(bounds), context, at);
        }
        let layout = self.layout(bounds, context.now);
        self.on_the_menu(layout.main, context, at)
            .or_else(|| {
                self.title_bar().hit(
                    layout.title_bar.scaled(self.zoom),
                    self.of_the_window(context),
                    at.scaled(self.zoom),
                )
            })
            .or_else(|| {
                self.reach(bounds, context.now)
                    .and_then(|sidebar| self.sidebar.hit(sidebar, context, at))
            })
            .or_else(|| {
                let strip = self.strip()?;
                layout.foot.and_then(|foot| strip.hit(foot, context, at))
            })
            .or_else(|| self.main_area.hit(layout.main, context, at))
    }
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use flux_math::{Padding, Rect};

    use super::{Layout, Root};
    use crate::foot::FootIs;
    use crate::main_area::MainArea;
    use crate::sidebar::{Sidebar, SidebarForm};

    const WINDOW: Rect = Rect::new(0.0, 0.0, 1000.0, 600.0);
    const SHOWN: Root<'static> = Root {
        sidebar: &Sidebar::new(SidebarForm::Full, 230.0),
        main_area: &MainArea::new(Padding::NONE),
        window_buttons_width: 78.0,
        foot_is: FootIs::Off,
        zoom: 1.0,
    };
    const HIDDEN: Root<'static> = Root {
        sidebar: &Sidebar::new(SidebarForm::Hidden { as_rail: false }, 230.0),
        ..SHOWN
    };

    #[test]
    fn the_title_bar_is_on_top_and_a_shown_sidebar_takes_its_width_below_it() {
        assert_eq!(
            SHOWN.layout(WINDOW, Instant::now()),
            Layout {
                title_bar: Rect::new(0.0, 0.0, 1000.0, 34.0),
                sidebar: Some(Rect::new(0.0, 34.0, 230.0, 566.0)),
                main: Rect::new(230.0, 34.0, 770.0, 566.0),
                foot: None,
            }
        );
    }

    #[test]
    fn the_sidebar_is_as_wide_as_the_settings_say() {
        let wide = Root {
            sidebar: &Sidebar::new(SidebarForm::Full, 269.0),
            ..SHOWN
        };
        let layout = wide.layout(WINDOW, Instant::now());
        assert_eq!(layout.sidebar, Some(Rect::new(0.0, 34.0, 269.0, 566.0)));
        assert_eq!(layout.main, Rect::new(269.0, 34.0, 731.0, 566.0));
    }

    #[test]
    fn a_hidden_sidebar_leaves_the_main_area_all_below_the_title_bar() {
        let layout = HIDDEN.layout(WINDOW, Instant::now());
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
        let layout = rail.layout(WINDOW, Instant::now());
        assert_eq!(layout.title_bar, Rect::new(0.0, 0.0, 1000.0, 34.0));
        assert_eq!(layout.sidebar, Some(Rect::new(0.0, 34.0, 48.0, 566.0)));
        assert_eq!(layout.main, Rect::new(48.0, 34.0, 952.0, 566.0));
    }

    #[test]
    fn a_window_narrower_than_the_sidebar_is_all_sidebar_below_the_title_bar() {
        let narrow = Rect::new(0.0, 0.0, 100.0, 600.0);
        let layout = SHOWN.layout(narrow, Instant::now());
        assert_eq!(layout.sidebar, Some(Rect::new(0.0, 34.0, 100.0, 566.0)));
        assert_eq!(layout.main, Rect::new(100.0, 34.0, 0.0, 566.0));
    }

    #[test]
    fn a_window_shorter_than_the_title_bar_is_all_title_bar() {
        let short = Rect::new(0.0, 0.0, 1000.0, 20.0);
        let layout = SHOWN.layout(short, Instant::now());
        assert_eq!(layout.title_bar, short);
        assert_eq!(layout.sidebar, Some(Rect::new(0.0, 20.0, 230.0, 0.0)));
        assert_eq!(layout.main, Rect::new(230.0, 20.0, 770.0, 0.0));
    }
}

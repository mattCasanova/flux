use flux_renderer::{DrawList, Rect};

use crate::action::Action;
use crate::geometry::Point;
use crate::view::{Context, View};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Sidebar;

impl View for Sidebar {
    fn draw(&self, bounds: Rect, context: Context<'_>, list: &mut DrawList) {
        list.rect(bounds, context.theme.sidebar);
    }

    fn click(&self, _bounds: Rect, _context: Context<'_>, _at: Point) -> Option<Action> {
        None
    }
}

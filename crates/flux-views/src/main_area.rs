use flux_renderer::{DrawList, Rect};

use crate::action::Action;
use crate::geometry::Point;
use crate::view::{Context, View};

// Beside the sidebar: where tabs and panes will go.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct MainArea;

impl View for MainArea {
    fn draw(&self, bounds: Rect, context: Context<'_>, list: &mut DrawList) {
        list.rect(bounds, context.theme.background);
    }

    fn click(&self, _bounds: Rect, _context: Context<'_>, _at: Point) -> Option<Action> {
        None
    }
}

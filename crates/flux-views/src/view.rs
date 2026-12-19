use flux_math::{Point, Rect};
use flux_renderer::DrawList;

use crate::action::Action;
use crate::theme::Theme;

// What every view reads and none owns, like SwiftUI's environment.
#[derive(Clone, Copy, Debug)]
pub struct Context<'a> {
    pub theme: &'a Theme,
}

// Views are rebuilt from the engine's state on every change, so they
// hold no state of their own. `draw` and `click` lay out from the same
// bounds, so a click lands on what was drawn there.
pub trait View {
    fn draw(&self, bounds: Rect, context: Context<'_>, list: &mut DrawList);
    fn click(&self, bounds: Rect, context: Context<'_>, at: Point) -> Option<Action>;
}

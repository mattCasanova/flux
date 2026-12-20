use flux_math::{Point, Rect};
use flux_renderer::DrawList;

use flux_keys::Action;
use flux_theme::Theme;

// What every view reads and none owns, like SwiftUI's environment.
#[derive(Clone, Copy, Debug)]
pub struct Context<'a> {
    pub theme: &'a Theme,
    // Where the pointer is, while it is over the window.
    pub pointer: Option<Point>,
}

// Views are rebuilt from the engine's state on every change, so they
// hold no state of their own. `draw` and `click` lay out from the same
// bounds, so a click lands on what was drawn there.
pub trait View {
    fn draw(&self, bounds: Rect, context: Context<'_>, list: &mut DrawList);
    fn click(&self, bounds: Rect, context: Context<'_>, at: Point) -> Option<Action>;
}

#[cfg(test)]
pub(crate) mod tests {
    use flux_theme::{DEFAULT_THEME, Theme, Themes};

    pub(crate) fn theme() -> Theme {
        Themes::built_in()
            .load(DEFAULT_THEME)
            .unwrap_or_else(|error| panic!("{error}"))
            .theme
    }
}

//! Custom titlebar strip (macOS unified chrome): the native titlebar
//! is transparent and full-size-content, so this strip paints the
//! chrome color under the traffic lights and hosts the persistent
//! buttons — today, the sidebar panel toggle.

use crate::atlas::Icon;
use crate::renderer::Renderer;
use crate::ui::kit::{Canvas, Screen, measure};
use flux_types::{Node, Point, Rect, num};

/// The title bar on screen: the panel button, and what the strip was
/// drawn from.
#[derive(Default)]
pub(crate) struct Place {
    rect: (f32, f32, f32, f32),
    /// None draws the strip again.
    kept: Option<Kept>,
}

/// What a title bar was drawn from, so the same one is not sent again.
struct Kept {
    height: u32,
    toggle_x: u32,
    window: u32,
    screen: Screen,
}

/// What a title bar is asked to show.
struct Asked<'a> {
    height: f32,
    toggle_x: f32,
    window: u32,
    screen: &'a Screen,
}

impl Place {
    /// The panel button, in pixels: left, top, width, height.
    pub(crate) const fn rect(&self) -> (f32, f32, f32, f32) {
        self.rect
    }

    /// The glyphs are stale: draw the strip again the next time.
    pub(crate) fn stale(&mut self) {
        self.kept = None;
    }

    /// Whether the strip up was drawn from `ask`.
    fn same(&self, ask: &Asked<'_>) -> bool {
        let Some(kept) = &self.kept else {
            return false;
        };
        kept.height == ask.height.to_bits()
            && kept.toggle_x == ask.toggle_x.to_bits()
            && kept.window == ask.window
            && kept.screen == *ask.screen
    }

    /// Remember `rect` as drawn from `kept`.
    fn keep(&mut self, rect: (f32, f32, f32, f32), kept: Kept) {
        self.rect = rect;
        self.kept = Some(kept);
    }
}

impl Renderer {
    /// The panel-toggle button's current clickable rect (physical px),
    /// set by `set_titlebar`.
    pub const fn titlebar_toggle_rect(&self) -> (f32, f32, f32, f32) {
        self.titlebar_toggle.rect()
    }

    /// Whether (`x`, `y`), in pixels, is on the panel-toggle button.
    ///
    /// The button is one view. Its left and top edges count, and its
    /// right and bottom edges do not. Nothing is there when the
    /// strip has no button.
    #[must_use]
    pub fn titlebar_toggle_hit(&self, x: f32, y: f32) -> bool {
        let (x0, y0, width, height) = self.titlebar_toggle.rect();
        titlebar_tree(Rect::new(x0, y0, width, height))
            .hit(x, y)
            .is_some()
    }

    /// Rebuild the titlebar strip. `height` is the strip height,
    /// `toggle_x` the button's left edge (both physical px — the app
    /// clears the traffic lights with it).
    pub fn set_titlebar(&mut self, height: f32, toggle_x: f32) {
        let screen = self.screen();
        let window = self.gpu.surface_config.width;
        if self.titlebar_toggle.same(&Asked {
            height,
            toggle_x,
            window,
            screen: &screen,
        }) {
            return;
        }
        let rect = self.paint_titlebar(height, toggle_x);
        self.titlebar_toggle.keep(
            rect,
            Kept {
                height: height.to_bits(),
                toggle_x: toggle_x.to_bits(),
                window,
                screen,
            },
        );
    }

    /// Draw the strip `height` tall with its button at `toggle_x`.
    /// A strip with no height is taken down. Says where the button is.
    fn paint_titlebar(&mut self, height: f32, toggle_x: f32) -> (f32, f32, f32, f32) {
        let window_w = num::f32_from_u32(self.gpu.surface_config.width);
        let mut instances = std::mem::take(&mut self.titlebar_instances);
        instances.clear();
        let rect = if height > 0.0 {
            let ui = self.ui.clone();
            let mut canvas = Canvas::new(
                &mut self.atlas,
                &self.gpu.queue,
                self.ui_scale,
                &ui,
                &mut instances,
            );
            canvas.fill(Rect::new(0.0, 0.0, window_w, height), ui.titlebar_bg);
            // Hairline under the strip.
            canvas.fill(Rect::new(0.0, height - 1.0, window_w, 1.0), ui.divider);
            // The sidebar button, vertically centered. Sized in
            // points, so it is the same size next to the traffic
            // lights on any screen.
            let size = canvas.px(measure::TITLEBAR_ICON);
            let pad = canvas.px(measure::TITLEBAR_ICON_PAD);
            let gx = (toggle_x + pad).round();
            let gy = ((height - size) * 0.5).round();
            canvas.icon(Icon::PanelLeft, Point::new(gx, gy), size, ui.tab_text);
            (gx - pad, 0.0, size + pad * 2.0, height)
        } else {
            (0.0, 0.0, 0.0, 0.0)
        };
        self.titlebar_instances = instances;
        self.rebuild_combined_buffer();
        rect
    }
}

/// The panel-toggle button as one view. A button with no size holds
/// no point.
const fn titlebar_tree(button: Rect) -> Node<()> {
    Node::new(button, Some(()))
}

#[cfg(test)]
mod tests {
    use super::titlebar_tree;
    use flux_types::Rect;

    /// The button answers inside its edges. Its left and top count.
    /// Its right and bottom do not. A button with no size answers
    /// nothing.
    #[test]
    fn the_button_answers_inside_its_edges() {
        let button = Rect::new(80.0, 0.0, 40.0, 28.0);
        let tree = titlebar_tree(button);
        assert_eq!(tree.hit(80.0, 0.0).copied(), Some(()), "the top-left");
        assert_eq!(tree.hit(119.0, 27.0).copied(), Some(()), "inside");
        assert_eq!(tree.hit(120.0, 10.0).copied(), None, "the right edge");
        assert_eq!(tree.hit(90.0, 28.0).copied(), None, "the bottom edge");
        assert_eq!(tree.hit(79.0, 10.0).copied(), None, "past the left");
        let none = titlebar_tree(Rect::new(0.0, 0.0, 0.0, 28.0));
        assert_eq!(none.hit(0.0, 10.0).copied(), None, "no button");
    }
}

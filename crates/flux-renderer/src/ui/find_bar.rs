//! The find bar: what is being searched for, and where among the
//! matches the view is. It sits on the terminal's own grid and font,
//! in the top-right corner of the content area.

use crate::core::CellInstance;
use crate::renderer::Renderer;
use flux_types::{Node, Rect, cells, num};

/// What the find bar says after the query: where among the matches
/// the view is, how many there are, or that there are none.
fn find_status(query: &str, position: Option<usize>, total: usize) -> String {
    match (total, position) {
        (0, _) if query.is_empty() => String::new(),
        (0, _) => "no matches".to_string(),
        (_, Some(at)) => format!("{at}/{total}"),
        (_, None) => format!("{total}"),
    }
}

impl Renderer {
    /// Render the search bar (F14) in the top-right corner of the
    /// content area: `⌕ query▏  n/N`. It is drawn in the completion menu's list (`popup_instances`):
    /// the menu and the find bar never show together.
    pub fn set_search_bar(&mut self, query: &str, position: Option<usize>, total: usize) {
        let cell_w = self.atlas.cell_width;
        let cell_h = self.atlas.cell_height;
        let baseline = self.atlas.baseline_offset;
        let style = self.default_style;
        let window_w = num::f32_from_u32(self.gpu.surface_config.width);
        let top_y = self.content_top + self.padding_y * 0.5;

        let mut instances = std::mem::take(&mut self.popup_instances);
        instances.clear();
        self.forget_menu();

        let status = find_status(query, position, total);
        // ` ⌕ query▏  status ` — the caret is a thin cell after the query.
        let text = format!(" ⌕ {query}▏  {status} ");
        let width = num::f32_from_usize(cells::str_cells(&text).max(24)) * cell_w;
        let left_x = (window_w - self.padding_x - width).max(0.0);

        let bg = self.ui.popup_bg;
        let accent = self.ui.search_match;
        instances.push(CellInstance::solid([left_x, top_y], [width, cell_h], bg));
        // Accent stripe on the left edge.
        instances.push(CellInstance::solid([left_x, top_y], [2.0, cell_h], accent));

        let query_len = query.chars().count();
        for at in cells::placed(&text) {
            let (i, ch) = (at.index, at.character);
            if ch == ' ' {
                continue;
            }
            // Positions: 1 = magnifier, 3..3+len = query, then caret, then status.
            let color = if i == 1 {
                accent
            } else if i > 3 + query_len {
                self.ui.input_dim
            } else {
                self.ui.input_text
            };
            let x = left_x + num::f32_from_usize(at.col) * cell_w;
            self.render_glyph(ch, style, x, top_y, baseline, color, bg, &mut instances);
        }

        self.menu.find = Some(Rect::new(left_x, top_y, width, cell_h));
        self.popup_instances = instances;
        self.rebuild_combined_buffer();
    }

    /// Whether (`x`, `y`), in pixels, is on the find bar.
    ///
    /// The bar is one view. Its left and top edges count, and its
    /// right and bottom edges do not. Nothing is there when the bar
    /// is not up. A press is not taken here: the bar owns the keys,
    /// and a click still reaches whatever is under it.
    #[must_use]
    pub fn find_bar_hit(&self, x: f32, y: f32) -> bool {
        let Some(bar) = self.menu.find else {
            return false;
        };
        find_tree(bar).hit(x, y).is_some()
    }
}

/// The find bar as one view.
const fn find_tree(bar: Rect) -> Node<()> {
    Node::new(bar, Some(()))
}

#[cfg(test)]
mod tests {
    use super::find_tree;
    use flux_types::Rect;

    /// The bar answers inside its edges. Its left and top count.
    /// Its right and bottom do not.
    #[test]
    fn the_bar_answers_inside_its_edges() {
        let bar = Rect::new(400.0, 40.0, 180.0, 20.0);
        let tree = find_tree(bar);
        assert_eq!(tree.hit(400.0, 40.0).copied(), Some(()), "the top-left");
        assert_eq!(tree.hit(579.0, 59.0).copied(), Some(()), "inside");
        assert_eq!(tree.hit(580.0, 50.0).copied(), None, "the right edge");
        assert_eq!(tree.hit(450.0, 60.0).copied(), None, "the bottom edge");
        assert_eq!(tree.hit(399.0, 50.0).copied(), None, "past the left");
    }
}

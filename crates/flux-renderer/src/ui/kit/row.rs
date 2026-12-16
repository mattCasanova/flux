//! Rows: where a thing sits in a row's height, and the parts the
//! lists share — a row of an icon and a name in the terminal's font,
//! the mark behind a tab that is chosen or under the pointer.

use crate::atlas::{GlyphStyle, Icon, ui_line_height};
use flux_types::{Color, Point, Rect};

use super::{Canvas, between, measure};

/// Where something `size` pixels long starts to lie in the middle
/// of `room` pixels that start at `start`, on a whole pixel when
/// `start` is.
pub(crate) fn centered(start: f32, room: f32, size: f32) -> f32 {
    start + ((room - size) * 0.5).round()
}

/// A row's place down the screen: its top and its height, in pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Band {
    pub top: f32,
    pub height: f32,
}

impl Band {
    pub(crate) const fn new(top: f32, height: f32) -> Self {
        Self { top, height }
    }

    /// The band a box fills.
    pub(crate) const fn of(rect: Rect) -> Self {
        Self::new(rect.y, rect.height)
    }

    /// The top of something `size` pixels tall set in the middle of
    /// the band.
    pub(crate) fn center(self, size: f32) -> f32 {
        centered(self.top, self.height, size)
    }

    /// The top of the line box of UI text `size` pixels tall set in
    /// the middle of the band: what [`Canvas::draw`] takes.
    pub(crate) fn text_top(self, size: f32) -> f32 {
        self.center(ui_line_height(size))
    }
}

/// A stretch along one axis, in pixels: where it starts and where
/// it ends.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Span {
    pub from: f32,
    pub to: f32,
}

impl Span {
    pub(crate) const fn new(from: f32, to: f32) -> Self {
        Self { from, to }
    }

    /// From a box's left edge to its right.
    pub(crate) fn across(rect: Rect) -> Self {
        Self::new(rect.x, rect.x + rect.width)
    }

    /// From a box's top to its bottom.
    pub(crate) fn down(rect: Rect) -> Self {
        Self::new(rect.y, rect.y + rect.height)
    }
}

/// The height of a row that holds a line of the terminal's font (a
/// command, a file name): the terminal's line and a little more, and
/// no less than a row of the UI. `scale` is pixels per point.
pub(crate) fn list_row_height(cell_height: f32, scale: f32) -> f32 {
    (cell_height + measure::HISTORY_ROW_PAD * scale)
        .max(measure::HISTORY_ROW_LEAST * scale)
        .round()
}

/// `text` in at most `cells` cells (a wide character is two),
/// ending in `…` when something was cut.
pub(crate) fn cut_to_cells(text: &str, cells: usize) -> String {
    if flux_types::cells::str_cells(text) <= cells {
        return text.to_string();
    }
    if cells == 0 {
        return String::new();
    }
    let kept = flux_types::cells::chars_that_fit(text, cells - 1);
    text.chars()
        .take(kept)
        .chain(std::iter::once('…'))
        .collect()
}

/// One row of a list of names or commands: an icon, then text in the
/// terminal's font, both in the middle of the row's height.
pub(crate) struct ListRow<'t> {
    /// The bar behind a lit row; `None` for a row that is not lit.
    pub mark: Option<Rect>,
    pub icon: Icon,
    /// The icon's left edge, its size and its color.
    pub icon_x: f32,
    pub icon_size: f32,
    pub icon_color: Color,
    /// The text, already cut to the cells it has, its left edge and
    /// its color.
    pub text: &'t str,
    pub text_x: f32,
    pub text_color: Color,
}

impl Canvas<'_> {
    /// Draw a list's row in `band`, its text in `style`.
    pub(crate) fn list_row(&mut self, band: Band, style: GlyphStyle, row: &ListRow<'_>) {
        if let Some(mark) = row.mark {
            self.row_mark(mark, self.ui.popup_selected_bg);
        }
        let icon_at = Point::new(row.icon_x, band.center(row.icon_size));
        self.icon(row.icon, icon_at, row.icon_size, row.icon_color);
        let (_, cell_h) = self.cell();
        let text_at = Point::new(row.text_x, band.center(cell_h));
        self.mono(row.text, style, text_at, row.text_color);
    }

    /// The mark behind a tab or a section's name: the focused color
    /// for the one chosen, half of it for the one under the pointer,
    /// nothing for the rest. Says which color was drawn, if any.
    pub(crate) fn tab_mark(&mut self, rect: Rect, chosen: bool, hovered: bool) -> Option<Color> {
        let color = if chosen {
            self.ui.tab_focused_bg
        } else if hovered {
            between(self.ui.tab_bg, self.ui.tab_focused_bg)
        } else {
            return None;
        };
        self.row_mark(rect, color);
        Some(color)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_is_cut_to_its_cells_with_a_mark() {
        for (text, cells, want) in [
            ("src", 8, "src"),
            ("resources/", 10, "resources/"),
            ("resources/", 6, "resou…"),
            ("resources/", 1, "…"),
            ("resources/", 0, ""),
            ("", 0, ""),
            // A wide character is two cells, and is kept whole or
            // not at all.
            ("\u{65e5}\u{672c}\u{8a9e}", 6, "\u{65e5}\u{672c}\u{8a9e}"),
            ("\u{65e5}\u{672c}\u{8a9e}", 5, "\u{65e5}\u{672c}…"),
            ("\u{65e5}\u{672c}\u{8a9e}", 4, "\u{65e5}…"),
            ("a\u{65e5}", 2, "a…"),
        ] {
            assert_eq!(cut_to_cells(text, cells), want, "{text:?} in {cells}");
        }
    }

    #[test]
    #[expect(
        clippy::float_cmp,
        reason = "whole pixels in, whole pixels out: a pixel off by any amount is the bug"
    )]
    fn a_thing_is_centered_on_a_whole_pixel() {
        assert_eq!(centered(10.0, 20.0, 10.0), 15.0);
        // An odd gap is split to a whole pixel, not a half.
        assert_eq!(centered(10.0, 21.0, 10.0), 16.0);
        // Too big for its room: it starts before it.
        assert_eq!(Band::new(10.0, 8.0).center(12.0), 8.0);
        assert_eq!(Band::of(Rect::new(1.0, 10.0, 5.0, 20.0)).center(10.0), 15.0);
    }
}

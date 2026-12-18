//! Rows: where a thing sits in a row's height, text cut to the cells
//! it has, and the parts the lists share — a row of an icon and a
//! name in the terminal's font, the mark behind a tab that is chosen
//! or under the pointer.

use crate::atlas::{Icon, ui_line_height};
use flux_types::cells::{char_cells, str_cells};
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

/// The height of a row of a list (the history, the completion menu)
/// that holds a line of code (a command, a file name): a line of the
/// code face at the UI's size and a little more, and no less than a
/// row of the UI. The terminal's line spacing does not reach it.
/// `scale` is pixels per point.
pub(crate) fn list_row_height(scale: f32) -> f32 {
    (ui_line_height(measure::LABEL_PT * scale) + measure::HISTORY_ROW_PAD * scale)
        .max(measure::HISTORY_ROW_LEAST * scale)
        .round()
}

/// `text` in at most `cells` cells (a wide character is two),
/// ending in `…` when something was cut.
pub(crate) fn cut_to_cells(text: &str, cells: usize) -> String {
    if str_cells(text) <= cells {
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

/// The cells a path keeps while it can: its last part, the file's
/// own name, whole, after the `…` that says the rest was cut. All of
/// it when it is no longer than that.
pub(crate) fn least_of_path(path: &str) -> usize {
    let bare = path.trim_end_matches('/');
    let name = match bare.rsplit_once('/') {
        Some((_, name)) => name,
        None => bare,
    };
    // A `/` after the name, as git ends a folder's, goes with it.
    let name_cells = str_cells(name) + path.len().saturating_sub(bare.len());
    let whole = str_cells(path);
    if name_cells < whole {
        (name_cells + 1).min(whole)
    } else {
        whole
    }
}

/// `text` in at most `cells` cells, its start given up for a `…`
/// when it is too long, so a path keeps its file's name. A wide
/// character is kept whole or not at all.
pub(crate) fn cut_start_to_cells(text: &str, cells: usize) -> String {
    if str_cells(text) <= cells {
        return text.to_string();
    }
    if cells == 0 {
        return String::new();
    }
    let mut kept = Vec::new();
    let mut used = 0;
    for character in text.chars().rev() {
        let wide = char_cells(character);
        if used + wide > cells - 1 {
            break;
        }
        used += wide;
        kept.push(character);
    }
    // A mark that joins the character before it goes with it.
    while kept
        .last()
        .is_some_and(|character| char_cells(*character) == 0)
    {
        kept.pop();
    }
    std::iter::once('…').chain(kept.into_iter().rev()).collect()
}

/// One row of a list of names or commands: an icon, then text in the
/// code face at the UI's size, both in the middle of the row's
/// height.
pub(crate) struct ListRow<'t> {
    /// The bar behind a lit row; `None` for a row that is not lit.
    pub mark: Option<Rect>,
    pub icon: Icon,
    /// The icon's left edge, its size and its color.
    pub icon_x: f32,
    pub icon_size: f32,
    pub icon_color: Color,
    /// The text, already cut to the cells of the code face it has
    /// ([`Canvas::code_cell`]), its left edge and its color.
    pub text: &'t str,
    pub text_x: f32,
    pub text_color: Color,
}

impl Canvas<'_> {
    /// Draw a list's row in `band`.
    pub(crate) fn list_row(&mut self, band: Band, row: &ListRow<'_>) {
        if let Some(mark) = row.mark {
            self.row_mark(mark, self.ui.popup_selected_bg);
        }
        let icon_at = Point::new(row.icon_x, band.center(row.icon_size));
        self.icon(row.icon, icon_at, row.icon_size, row.icon_color);
        let size = self.pt(measure::LABEL_PT);
        let text = self.code(row.text, size);
        self.draw(&text, row.text_x, band.text_top(size), row.text_color);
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
    fn a_path_too_long_keeps_its_end() {
        for (path, cells, want) in [
            ("src/main.rs", 20, "src/main.rs"),
            ("src/main.rs", 11, "src/main.rs"),
            ("src/main.rs", 10, "…c/main.rs"),
            ("src/ui/changes/rows.rs", 12, "…ges/rows.rs"),
            ("src/main.rs", 1, "…"),
            ("src/main.rs", 0, ""),
            ("", 0, ""),
            // A wide character is two cells, kept whole or not at all.
            ("docs/\u{65e5}\u{672c}.md", 8, "…\u{65e5}\u{672c}.md"),
            ("docs/\u{65e5}\u{672c}.md", 7, "…\u{672c}.md"),
            ("docs/\u{65e5}\u{672c}.md", 6, "…\u{672c}.md"),
            ("docs/\u{65e5}\u{672c}.md", 5, "….md"),
            // A joining accent is not kept without its letter.
            ("cafe\u{301}", 1, "…"),
            ("cafe\u{301}", 2, "…e\u{301}"),
            ("cafe\u{301}", 3, "…fe\u{301}"),
        ] {
            assert_eq!(cut_start_to_cells(path, cells), want, "{path:?} in {cells}");
        }
    }

    #[test]
    fn a_path_keeps_its_files_name() {
        for (path, least) in [
            ("src/main.rs", 8),
            ("main.rs", 7),
            ("a/b.rs", 5),
            ("crates/flux-renderer/src/ui/changes.rs", 11),
            ("docs/", 5),
            ("old/docs/", 6),
            ("/", 1),
            ("", 0),
            ("docs/\u{65e5}\u{672c}.md", 8),
        ] {
            assert_eq!(least_of_path(path), least, "{path:?}");
            let kept = cut_start_to_cells(path, least);
            let name = path.trim_end_matches('/').rsplit('/').next().unwrap();
            assert!(kept.contains(name), "{path:?} keeps {name:?}: {kept:?}");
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

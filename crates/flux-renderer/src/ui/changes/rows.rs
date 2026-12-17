//! The rows of a column other than a card's header: a group's name,
//! and inside a card a hunk's first line, a line of the diff with its
//! numbers, a stretch that did not change, and the lines left out.

use super::layout::Gutter;
use super::paint::Painter;
use super::{ChangesHit, LineKind};
use crate::atlas::UiWeight;
use crate::ui::kit::{Band, cut_to_cells, measure};
use flux_types::Rect;
use flux_types::cells::str_cells;

/// A line of a diff as the view gives it.
pub(super) struct LineRow<'r> {
    /// Its card, and its place among the card's rows.
    pub(super) at: (usize, usize),
    pub(super) kind: LineKind,
    /// Its numbers in the old and the new file.
    pub(super) numbers: (Option<usize>, Option<usize>),
    pub(super) text: &'r str,
    pub(super) no_newline: bool,
}

/// What is said of a stretch that did not change, `hidden` lines long.
fn fold_words(hidden: usize) -> String {
    if hidden == 1 {
        "1 unchanged line".to_string()
    } else {
        format!("{hidden} unchanged lines")
    }
}

/// What is said of the `left_out` lines a card does not show.
fn more_words(left_out: usize) -> String {
    if left_out == 1 {
        "1 more line not shown".to_string()
    } else {
        format!("{left_out} more lines not shown")
    }
}

/// The mark at the end of a file's last line when the file has no
/// newline after it.
const NO_NEWLINE: &str = "no newline";

impl Painter<'_, '_> {
    /// The part of `band` a card covers, filled as a card's body is.
    /// Says where it is.
    fn card_ground(&mut self, band: Band) -> Rect {
        let row = self.layout.card_row(band);
        self.canvas.fill(row, self.canvas.ui.popup_bg);
        row
    }

    /// `words` in the small UI size, dim, from `x`, in the middle of
    /// `band`, cut to end before `right`.
    fn small_words(&mut self, words: &str, x: f32, right: f32, band: Band) {
        let size = self.canvas.pt(measure::DETAIL_PT);
        let line = self
            .canvas
            .text(words, size, UiWeight::Regular, (right - x).max(0.0));
        let dim = self.canvas.ui.input_dim;
        self.canvas.draw(&line, x, band.text_top(size), dim);
    }

    /// A group's name, and how many cards it holds, on the ground.
    pub(super) fn group(&mut self, name: &str, count: usize, band: Band) {
        let size = self.canvas.pt(measure::DETAIL_PT);
        let card = self.layout.card;
        let room = (card.to - card.from).max(0.0);
        let line = self.canvas.text(name, size, UiWeight::Semibold, room);
        let ink = self.canvas.ui.tab_text;
        self.canvas.draw(&line, card.from, band.text_top(size), ink);
        let after = card.from + line.width + self.layout.gap;
        self.small_words(&count.to_string(), after, card.to, band);
    }

    /// A hunk's first line, in the hunk's color, cut at the card's end.
    pub(super) fn hunk(&mut self, text: &str, band: Band) {
        self.card_ground(band);
        let inner = self.layout.inner;
        let cells = self.layout.cells_in(inner.to - inner.from);
        self.mono(
            &cut_to_cells(text, cells),
            inner.from,
            band.top,
            self.look.hunk,
        );
    }

    /// A line of the diff: its band, its numbers, its sign, its text
    /// cut at the card's end, and the mark of a last line with no
    /// newline when there is room for it.
    pub(super) fn line(&mut self, line: &LineRow<'_>, band: Band, gutter: Gutter) {
        let row = self.card_ground(band);
        let (sign, sign_color) = match line.kind {
            LineKind::Context => (" ", self.canvas.ui.input_text),
            LineKind::Added => {
                self.canvas.fill(row, self.look.added_band);
                ("+", self.look.added)
            }
            LineKind::Removed => {
                self.canvas.fill(row, self.look.removed_band);
                ("\u{2212}", self.look.removed)
            }
        };
        let dim = self.canvas.ui.input_dim;
        let (old, new) = line.numbers;
        if let Some(number) = old {
            self.mono(&number.to_string(), gutter.old_x(number), band.top, dim);
        }
        if let Some(number) = new {
            self.mono(&number.to_string(), gutter.new_x(number), band.top, dim);
        }
        self.mono(sign, gutter.sign_x(), band.top, sign_color);
        self.line_text(line, band, gutter.text_x());
        let (card, at) = line.at;
        self.hit(row, ChangesHit::Line(card, at));
    }

    /// A line's text from `x`, and after it the no-newline mark if
    /// the line has one and there is room for it beside some text.
    fn line_text(&mut self, line: &LineRow<'_>, band: Band, x: f32) {
        let right = self.layout.inner.to;
        let room = self.layout.cells_in(right - x);
        let ink = self.canvas.ui.input_text;
        if !line.no_newline {
            self.mono(&cut_to_cells(line.text, room), x, band.top, ink);
            return;
        }
        let size = self.canvas.pt(measure::DETAIL_PT);
        let mark = self
            .canvas
            .text(NO_NEWLINE, size, UiWeight::Regular, f32::INFINITY);
        let beside = self
            .layout
            .cells_in(right - x - self.layout.gap - mark.width);
        let wanted = str_cells(line.text);
        let fits = beside >= wanted.min(measure::CHANGES_LEAST_PATH);
        let cells = if fits { wanted.min(beside) } else { room };
        let text = cut_to_cells(line.text, cells);
        self.mono(&text, x, band.top, ink);
        if fits {
            let after = x + self.layout.cells_wide(str_cells(&text)) + self.layout.gap;
            let dim = self.canvas.ui.input_dim;
            self.canvas.draw(&mark, after, band.text_top(size), dim);
        }
    }

    /// A stretch of lines that did not change, said in words where a
    /// line's text would be.
    pub(super) fn fold(&mut self, hidden: usize, band: Band, gutter: Gutter) {
        self.card_ground(band);
        let right = self.layout.inner.to;
        self.small_words(&fold_words(hidden), gutter.text_x(), right, band);
    }

    /// How many lines the card leaves out, where a line's text would be.
    pub(super) fn more(&mut self, left_out: usize, band: Band, gutter: Gutter) {
        self.card_ground(band);
        let right = self.layout.inner.to;
        self.small_words(&more_words(left_out), gutter.text_x(), right, band);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_count_of_lines_is_said_in_words() {
        assert_eq!(fold_words(1), "1 unchanged line");
        assert_eq!(fold_words(391), "391 unchanged lines");
        assert_eq!(more_words(1), "1 more line not shown");
        assert_eq!(more_words(0), "0 more lines not shown");
        assert_eq!(more_words(40), "40 more lines not shown");
    }
}

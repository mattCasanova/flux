//! The rows of a column other than a card's header: a group's name,
//! and inside a card a hunk's first line, a line of the diff with its
//! numbers, a stretch that did not change, and the lines left out.

use super::header::cut_start_to_cells;
use super::layout::Gutter;
use super::paint::Painter;
use super::{ChangesHit, LineKind};
use crate::atlas::{UiWeight, ui_line_height};
use crate::ui::kit::{Band, cut_to_cells, measure};
use flux_types::cells::str_cells;
use flux_types::{Color, Rect};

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
pub(super) fn fold_words(hidden: usize) -> String {
    if hidden == 1 {
        "1 unchanged line".to_string()
    } else {
        format!("{hidden} unchanged lines")
    }
}

/// What is said of the `left_out` lines a card does not show.
pub(super) fn more_words(left_out: usize) -> String {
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

    /// Whether words in the small UI size fit in `band`'s height: if
    /// not, they are set in the terminal's font, which does.
    fn small_fits(&self, band: Band) -> bool {
        ui_line_height(self.canvas.pt(measure::DETAIL_PT)) <= band.height
    }

    /// How wide `text` is drawn in `band` by [`Self::words`] when it
    /// has room.
    fn words_width(&mut self, text: &str, band: Band) -> f32 {
        if self.small_fits(band) {
            let size = self.canvas.pt(measure::DETAIL_PT);
            let line = self
                .canvas
                .text(text, size, UiWeight::Regular, f32::INFINITY);
            return line.width;
        }
        self.layout.cells_wide(str_cells(text))
    }

    /// `text` from `x`, cut to end before `right`, in the middle of
    /// `band`: in the small UI size when its line fits the band, else
    /// in the terminal's font. Says how wide it was drawn.
    fn words(
        &mut self,
        text: &str,
        (x, right): (f32, f32),
        band: Band,
        (weight, color): (UiWeight, Color),
    ) -> f32 {
        if self.small_fits(band) {
            let size = self.canvas.pt(measure::DETAIL_PT);
            let line = self.canvas.text(text, size, weight, (right - x).max(0.0));
            self.canvas.draw(&line, x, band.text_top(size), color);
            return line.width;
        }
        let cut = cut_to_cells(text, self.layout.cells_in(right - x));
        self.mono(&cut, x, band.top, color);
        self.layout.cells_wide(str_cells(&cut))
    }

    /// A group's name, and how many cards it holds, on the ground.
    pub(super) fn group(&mut self, name: &str, count: usize, band: Band) {
        let card = self.layout.card;
        let ui = self.canvas.ui;
        let title = (UiWeight::Semibold, ui.tab_text);
        let width = self.words(name, (card.from, card.to), band, title);
        let after = card.from + width + self.layout.gap;
        let count_words = (UiWeight::Regular, ui.input_dim);
        self.words(&count.to_string(), (after, card.to), band, count_words);
    }

    /// A hunk's first line in card `card`, in the hunk's color, cut at
    /// the card's end.
    pub(super) fn hunk(&mut self, card: usize, text: &str, band: Band) {
        let row = self.card_ground(band);
        let inner = self.layout.inner;
        let cells = self.layout.cells_in(inner.to - inner.from);
        self.mono(
            &cut_to_cells(text, cells),
            inner.from,
            band.top,
            self.look.hunk,
        );
        self.hit(row, ChangesHit::Hunk(card));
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
        self.numbers(line.numbers, band, gutter);
        let (at, end) = gutter.sign();
        if end <= self.layout.inner.to {
            self.mono(sign, at, band.top, sign_color);
        }
        self.line_text(line, band, gutter.text_x());
        let (card, at) = line.at;
        self.hit(row, ChangesHit::Line(card, at));
    }

    /// A line's numbers in the old and the new file, each set to the
    /// right of its column and cut from its left when it has more
    /// digits than the column.
    fn numbers(&mut self, (old, new): (Option<usize>, Option<usize>), band: Band, gutter: Gutter) {
        if let Some(number) = old {
            let shown = cut_start_to_cells(&number.to_string(), gutter.digits);
            self.number(&shown, gutter.old_number(str_cells(&shown)), band);
        }
        if let Some(number) = new {
            let shown = cut_start_to_cells(&number.to_string(), gutter.digits);
            self.number(&shown, gutter.new_number(str_cells(&shown)), band);
        }
    }

    /// A number as `shown`, from `at` in a column that ends at `end`:
    /// left off when the column does not end inside the card.
    fn number(&mut self, shown: &str, (at, end): (f32, f32), band: Band) {
        if end <= self.layout.inner.to {
            let dim = self.canvas.ui.input_dim;
            self.mono(shown, at, band.top, dim);
        }
    }

    /// A line's text from `x`, and after it the no-newline mark if
    /// the line has one and there is room for the mark, beside some
    /// of the text.
    fn line_text(&mut self, line: &LineRow<'_>, band: Band, x: f32) {
        let right = self.layout.inner.to;
        let ink = self.canvas.ui.input_text;
        if line.no_newline {
            let free = right - x - self.layout.gap - self.words_width(NO_NEWLINE, band);
            let wanted = str_cells(line.text);
            let beside = self.layout.cells_in(free);
            if free >= 0.0 && beside >= wanted.min(measure::CHANGES_LEAST_PATH) {
                let text = cut_to_cells(line.text, wanted.min(beside));
                self.mono(&text, x, band.top, ink);
                let after = x + self.layout.cells_wide(str_cells(&text)) + self.layout.gap;
                let dim = (UiWeight::Regular, self.canvas.ui.input_dim);
                self.words(NO_NEWLINE, (after, right), band, dim);
                return;
            }
        }
        let room = self.layout.cells_in(right - x);
        self.mono(&cut_to_cells(line.text, room), x, band.top, ink);
    }

    /// A row of card `card` said in `words` where a line's text would
    /// be: a stretch that did not change, or the lines left out. It
    /// answers `hit`.
    pub(super) fn card_words(&mut self, hit: ChangesHit, words: &str, band: Band, gutter: Gutter) {
        let row = self.card_ground(band);
        let right = self.layout.inner.to;
        let dim = (UiWeight::Regular, self.canvas.ui.input_dim);
        self.words(words, (gutter.text_x(), right), band, dim);
        self.hit(row, hit);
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

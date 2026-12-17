//! Paints a column: its ground, the strip with its title, each row on
//! screen, the empty state and the scrollbar. Each row's own drawing
//! is in `header` and `rows`.

use super::header::HeaderRow;
use super::layout::{Gutter, Layout};
use super::rows::{LineRow, fold_words, more_words};
use super::{ChangesHit, ChangesLook, ChangesView, ColumnRow};
use crate::atlas::{GlyphStyle, Icon, UiWeight, ui_line_height};
use crate::ui::kit::{Band, Canvas, Label, centered, measure};
use flux_types::{Color, Point, Rect};

/// Paints one column: what it is drawn on, where its parts go, the
/// colors of its diff, and the list of what can be pressed, filled in
/// as it is drawn.
pub(super) struct Painter<'a, 'c> {
    pub(super) canvas: &'a mut Canvas<'c>,
    pub(super) layout: &'a Layout,
    pub(super) look: ChangesLook,
    hits: &'a mut Vec<(Rect, ChangesHit)>,
    /// The style the terminal's font is set in.
    pub(super) style: GlyphStyle,
    /// What the column is drawn on: the window's background.
    pub(super) ground: Color,
}

impl<'a, 'c> Painter<'a, 'c> {
    pub(super) const fn new(
        canvas: &'a mut Canvas<'c>,
        layout: &'a Layout,
        look: ChangesLook,
        hits: &'a mut Vec<(Rect, ChangesHit)>,
        (style, ground): (GlyphStyle, Color),
    ) -> Self {
        Self {
            canvas,
            layout,
            look,
            hits,
            style,
            ground,
        }
    }
}

impl Painter<'_, '_> {
    /// The whole column.
    pub(super) fn draw(mut self, view: &ChangesView) {
        self.canvas.fill(self.layout.rect, self.ground);
        self.title(view);
        let digits = view
            .digits
            .clamp(measure::CHANGES_LEAST_DIGITS, measure::CHANGES_MOST_DIGITS);
        let gutter = self.layout.gutter(digits);
        for (index, row) in view.rows.iter().enumerate() {
            let Some(band) = self.layout.band(index) else {
                break;
            };
            self.row(row, band, gutter);
        }
        if view.rows.is_empty() {
            self.empty(view.note.as_deref());
        }
        self.scrollbar(view);
    }

    /// Note that `rect` is `hit` when pressed: over what was noted
    /// before.
    pub(super) fn hit(&mut self, rect: Rect, hit: ChangesHit) {
        self.hits.push((rect, hit));
    }

    /// `text` in the terminal's font, its first cell's top-left
    /// corner at (`x`, `top`).
    pub(super) fn mono(&mut self, text: &str, x: f32, top: f32, color: Color) {
        self.canvas
            .mono(text, self.style, Point::new(x, top), color);
    }

    /// One row in `band`.
    fn row(&mut self, row: &ColumnRow, band: Band, gutter: Gutter) {
        match row {
            ColumnRow::Gap => {}
            ColumnRow::Group { name, count } => self.group(name, *count, band),
            ColumnRow::Header {
                card,
                path,
                mark,
                added,
                removed,
                collapsed,
                selected,
                note,
            } => self.header(
                &HeaderRow {
                    card: *card,
                    path,
                    mark: *mark,
                    counts: (*added, *removed),
                    collapsed: *collapsed,
                    selected: *selected,
                    note: note.as_deref(),
                },
                band,
            ),
            ColumnRow::Hunk { card, text } => self.hunk(*card, text, band),
            ColumnRow::Line {
                card,
                row,
                kind,
                old,
                new,
                text,
                no_newline,
            } => self.line(
                &LineRow {
                    at: (*card, *row),
                    kind: *kind,
                    numbers: (*old, *new),
                    text,
                    no_newline: *no_newline,
                },
                band,
                gutter,
            ),
            ColumnRow::Fold { card, hidden } => {
                let words = fold_words(*hidden);
                self.card_words(ChangesHit::Fold(*card), &words, band, gutter);
            }
            ColumnRow::More { card, left_out } => {
                let words = more_words(*left_out);
                self.card_words(ChangesHit::More(*card), &words, band, gutter);
            }
        }
    }

    /// The strip at the top: the title over the note, with a line at
    /// its foot. With no rows the note is shown in the middle of the
    /// column instead.
    fn title(&mut self, view: &ChangesView) {
        if !self.layout.title_fits() {
            return;
        }
        let strip = self.layout.title;
        let ui = self.canvas.ui;
        let line = self.canvas.hairline();
        let foot = Rect::new(strip.x, strip.y + strip.height - line, strip.width, line);
        self.canvas.fill(foot, ui.divider);
        let note = match (&view.note, view.rows.is_empty()) {
            (Some(note), false) => note.as_str(),
            _ => "",
        };
        let card = self.layout.card;
        let room = (card.to - card.from).max(0.0);
        let words = Label {
            text: &view.title,
            detail: note,
            weight: UiWeight::Semibold,
            color: ui.input_text,
            detail_color: ui.input_dim,
        };
        self.canvas.label(words, card.from, strip, room);
    }

    /// A column with no rows: the note, under an icon, in the middle
    /// of the room under the strip, if there is room for both. The
    /// icon is left off when the card's width does not hold it.
    fn empty(&mut self, note: Option<&str>) {
        let Some(note) = note else {
            return;
        };
        let rect = self.layout.rect;
        let body_h = rect.y + rect.height - self.layout.body_top;
        let size = self.canvas.pt(measure::LABEL_PT);
        let icon = self.canvas.px(measure::CHANGES_EMPTY_ICON);
        let gap = self.layout.gap;
        let whole = icon + gap + ui_line_height(size);
        if whole > body_h {
            return;
        }
        let top = centered(self.layout.body_top, body_h, whole);
        let dim = self.canvas.ui.input_dim;
        let room = self.layout.card.to - self.layout.card.from;
        if icon <= room {
            let at = Point::new(centered(rect.x, rect.width, icon), top);
            self.canvas.icon(Icon::GitBranch, at, icon, dim);
        }
        let words = self
            .canvas
            .text(note, size, UiWeight::Regular, room.max(0.0));
        let x = centered(rect.x, rect.width, words.width);
        self.canvas.draw(&words, x, top + icon + gap, dim);
    }

    /// The scrollbar, when there are more rows than fit.
    fn scrollbar(&mut self, view: &ChangesView) {
        let Some((track, thumb)) = self.layout.scrollbar(view.content_rows, view.scroll_row) else {
            return;
        };
        let ui = self.canvas.ui;
        self.canvas.fill(track, ui.scrollbar_track);
        self.canvas.rounded(thumb, thumb.width, ui.scrollbar_thumb);
    }
}

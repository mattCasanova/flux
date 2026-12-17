//! Where a column's parts go: the strip at its top, each row's band,
//! a card's sides, the parts of a header, the columns of a line's
//! numbers, and the scrollbar. Numbers only, worked out from the
//! rect, the screen's scale and the terminal's cell, so the draw and
//! its hits go by the same ones.

use crate::ui::kit::{Band, Span, centered, measure};
use flux_types::{Rect, num};

/// A column's sizes and places, in pixels.
#[derive(Debug, Clone, Copy)]
pub(super) struct Layout {
    pub(super) rect: Rect,
    /// The strip at the top, which holds the title.
    pub(super) title: Rect,
    /// The top of the first row, and the height of each: the
    /// terminal's line.
    pub(super) body_top: f32,
    pub(super) row_h: f32,
    pub(super) cell_w: f32,
    /// How many whole rows fit under the strip.
    pub(super) fits: usize,
    /// Where a card runs across, and the room inside its ends.
    pub(super) card: Span,
    pub(super) inner: Span,
    /// The gap between a header's parts.
    pub(super) gap: f32,
    button_gap: f32,
    /// The icon on a chevron or a button.
    pub(super) icon: f32,
    bar: f32,
    thumb_least: f32,
}

/// What a header has to show: its path, note and counts, each in
/// cells (0 for none), and whether its buttons are asked for.
#[derive(Debug, Clone, Copy)]
pub(super) struct HeaderWants {
    pub(super) path: usize,
    pub(super) note: usize,
    pub(super) counts: usize,
    pub(super) buttons: bool,
}

/// Where a header's parts go. A part with no room is `None`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct HeaderPlace {
    /// The whole row, across the card.
    pub(super) row: Rect,
    pub(super) chevron: Rect,
    pub(super) mark_x: f32,
    /// Where the path starts, and the cells it is cut to.
    pub(super) path_x: f32,
    pub(super) path_cells: usize,
    /// Where the note starts, and the cells it is cut to.
    pub(super) note: Option<(f32, usize)>,
    pub(super) counts_x: Option<f32>,
    /// The copy-path button, then the Open button.
    pub(super) buttons: Option<(Rect, Rect)>,
}

/// The columns of a diff line: its old and new numbers, each `digits`
/// cells wide and set to their right, its sign, then its text.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Gutter {
    pub(super) digits: usize,
    x: f32,
    cell_w: f32,
}

/// How many decimal digits `n` is written with.
pub(super) fn digits(n: usize) -> usize {
    match n.checked_ilog10() {
        Some(log) => num::usize_from_u32(log) + 1,
        None => 1,
    }
}

impl Gutter {
    /// The x of a cell `cells` from the gutter's start.
    fn at(&self, cells: usize) -> f32 {
        self.x + num::f32_from_usize(cells) * self.cell_w
    }

    /// Where `number` starts in the old file's column.
    pub(super) fn old_x(&self, number: usize) -> f32 {
        self.at(self.digits.saturating_sub(digits(number)))
    }

    /// Where `number` starts in the new file's column.
    pub(super) fn new_x(&self, number: usize) -> f32 {
        self.at(self.digits + 1 + self.digits.saturating_sub(digits(number)))
    }

    pub(super) fn sign_x(&self) -> f32 {
        self.at(self.digits * 2 + 2)
    }

    pub(super) fn text_x(&self) -> f32 {
        self.at(self.digits * 2 + 4)
    }
}

impl Layout {
    /// A column in `rect`, on a screen of `scale` pixels to the point,
    /// with the terminal's cell `cell` (width, height) pixels.
    pub(super) fn new(rect: Rect, scale: f32, cell: (f32, f32)) -> Self {
        let px = |points| measure::px(points, scale);
        let (cell_w, row_h) = cell;
        let title = Rect::new(rect.x, rect.y, rect.width, px(measure::CHANGES_TITLE_ROW));
        let body_top = title.y + title.height;
        let body_h = rect.y + rect.height - body_top;
        let fits = if row_h > 0.0 {
            num::usize_from_f32((body_h / row_h).floor())
        } else {
            0
        };
        let pad = px(measure::CHANGES_PAD);
        let right = rect.x + rect.width;
        let card = Span::new(rect.x + pad, (right - pad).max(rect.x + pad));
        let card_pad = px(measure::CHANGES_CARD_PAD);
        let inner = Span::new(
            card.from + card_pad,
            (card.to - card_pad).max(card.from + card_pad),
        );
        Self {
            rect,
            title,
            body_top,
            row_h,
            cell_w,
            fits,
            card,
            inner,
            gap: px(measure::CHANGES_GAP),
            button_gap: px(measure::CHANGES_BUTTON_GAP),
            icon: px(measure::CHANGES_ICON).min(row_h),
            bar: px(measure::CHANGES_SCROLLBAR),
            thumb_least: px(measure::CHANGES_THUMB_LEAST),
        }
    }

    /// Whether the strip at the top fits in the rect whole.
    pub(super) fn title_fits(&self) -> bool {
        self.title.height <= self.rect.height
    }

    /// Where the `index`th row on screen lies; `None` for one past
    /// the last that fits.
    pub(super) fn band(&self, index: usize) -> Option<Band> {
        (index < self.fits).then(|| {
            Band::new(
                self.body_top + num::f32_from_usize(index) * self.row_h,
                self.row_h,
            )
        })
    }

    /// The part of `band` a card covers.
    pub(super) fn card_row(&self, band: Band) -> Rect {
        Rect::new(
            self.card.from,
            band.top,
            self.card.to - self.card.from,
            band.height,
        )
    }

    /// How many whole cells fit in `width` pixels.
    pub(super) fn cells_in(&self, width: f32) -> usize {
        if self.cell_w > 0.0 {
            num::usize_from_f32((width / self.cell_w).floor())
        } else {
            0
        }
    }

    /// The width of `cells` cells.
    pub(super) fn cells_wide(&self, cells: usize) -> f32 {
        num::f32_from_usize(cells) * self.cell_w
    }

    /// The columns of a line's numbers, `digits` wide each.
    pub(super) const fn gutter(&self, digits: usize) -> Gutter {
        Gutter {
            digits,
            x: self.inner.from,
            cell_w: self.cell_w,
        }
    }

    /// Where a header in `band` puts what it `wants`. From the left: the
    /// chevron, the mark, the path. From the right: the counts, the
    /// buttons, the note. The path keeps its least cells
    /// ([`measure::CHANGES_LEAST_PATH`]): the buttons, then the counts,
    /// are left off before it gives them up, and the note is cut.
    pub(super) fn header(&self, band: Band, wants: HeaderWants) -> HeaderPlace {
        let side = band.height;
        let chevron = Rect::new(self.inner.from, band.top, side, side);
        let mark_x = chevron.x + side + self.gap;
        let path_x = mark_x + self.cells_wide(2);
        let least = path_x + self.cells_wide(wants.path.min(measure::CHANGES_LEAST_PATH));
        let buttons_w = side * 2.0 + self.button_gap + self.gap;
        let counts_w = self.cells_wide(wants.counts) + self.gap;
        let buttons = wants.buttons && least + buttons_w <= self.inner.to;
        let taken = if buttons { buttons_w } else { 0.0 };
        let counts = wants.counts > 0 && least + taken + counts_w <= self.inner.to;
        let mut edge = self.inner.to;
        let mut counts_x = None;
        if counts {
            counts_x = Some(edge - self.cells_wide(wants.counts));
            edge -= counts_w;
        }
        let mut pair = None;
        if buttons {
            let open = Rect::new(edge - side, band.top, side, side);
            let copy = Rect::new(open.x - self.button_gap - side, band.top, side, side);
            pair = Some((copy, open));
            edge = copy.x - self.gap;
        }
        let (path_cells, note) = self.path_and_note(path_x, edge, wants);
        HeaderPlace {
            row: self.card_row(band),
            chevron,
            mark_x,
            path_x,
            path_cells,
            note,
            counts_x,
            buttons: pair,
        }
    }

    /// The cells the path is cut to, and where the note goes, in the
    /// room from `path_x` to `edge`: the note, a cell clear of the
    /// path and set against `edge`, takes what the path's least
    /// cells leave, and is left off when that is too few.
    fn path_and_note(
        &self,
        path_x: f32,
        edge: f32,
        wants: HeaderWants,
    ) -> (usize, Option<(f32, usize)>) {
        let room = self.cells_in(edge - path_x);
        let keep = wants.path.min(measure::CHANGES_LEAST_PATH);
        let note_cells = wants.note.min(room.saturating_sub(keep + 1));
        let shown = wants.note > 0 && note_cells >= wants.note.min(measure::CHANGES_LEAST_NOTE);
        if !shown {
            return (wants.path.min(room), None);
        }
        let note_x = edge - self.cells_wide(note_cells);
        let path_room = room.saturating_sub(note_cells + 1);
        (wants.path.min(path_room), Some((note_x, note_cells)))
    }

    /// The scrollbar's track and thumb, against the column's right
    /// edge beside the rows: only when there are more rows than fit.
    pub(super) fn scrollbar(&self, content_rows: usize, scroll_row: usize) -> Option<(Rect, Rect)> {
        if content_rows <= self.fits || self.fits == 0 {
            return None;
        }
        let right = self.rect.x + self.rect.width;
        let x = centered(self.card.to, right - self.card.to, self.bar);
        let track_h = num::f32_from_usize(self.fits) * self.row_h;
        let shown = num::f32_from_usize(self.fits) / num::f32_from_usize(content_rows);
        let thumb_h = (track_h * shown).max(self.thumb_least).min(track_h);
        let most = content_rows - self.fits;
        let down = num::f32_from_usize(scroll_row.min(most)) / num::f32_from_usize(most);
        let thumb_y = self.body_top + ((track_h - thumb_h) * down).round();
        Some((
            Rect::new(x, self.body_top, self.bar, track_h),
            Rect::new(x, thumb_y, self.bar, thumb_h),
        ))
    }
}

#[cfg(test)]
mod tests;

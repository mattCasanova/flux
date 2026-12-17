//! Where a column's parts go: the strip at its top, each row's band,
//! a card's sides, the parts of a header, the columns of a line's
//! numbers, and the scrollbar. Numbers only, worked out from the
//! rect, the screen's scale and the terminal's cell, so the draw and
//! its hits go by the same ones. Every place is inside the rect: a
//! part with no room has no place, and is not drawn.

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

/// What a header has to show, each in cells (0 for none): its path,
/// the least of the path it keeps while it can (its file's name),
/// its note and its counts.
#[derive(Debug, Clone, Copy)]
pub(super) struct HeaderWants {
    pub(super) path: usize,
    pub(super) name: usize,
    pub(super) note: usize,
    pub(super) counts: usize,
}

/// Where a header's parts go. A part with no room is `None`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct HeaderPlace {
    /// The whole row, across the card.
    pub(super) row: Rect,
    pub(super) chevron: Option<Rect>,
    pub(super) mark_x: Option<f32>,
    /// Where the path starts, and the cells it is cut to.
    pub(super) path_x: f32,
    pub(super) path_cells: usize,
    /// Where the note starts, and the cells it is cut to.
    pub(super) note: Option<(f32, usize)>,
    pub(super) counts_x: Option<f32>,
    /// The copy-path button, then the Open button. Their room is kept
    /// on every header that has it, shown or not, so the pointer
    /// coming onto a card moves nothing on it.
    pub(super) buttons: Option<(Rect, Rect)>,
}

/// The parts of a header that give up their room when it is short,
/// in the order they do so. The path is not one: it has what they
/// leave, and keeps its file's name while any of them is kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Part {
    Note,
    Buttons,
    Counts,
    Mark,
    Chevron,
}

impl Part {
    /// Every part, first to give up its room to last.
    const ALL: [Self; 5] = [
        Self::Note,
        Self::Buttons,
        Self::Counts,
        Self::Mark,
        Self::Chevron,
    ];
}

/// The parts a header keeps: those from `first` on, in the order of
/// [`Part`]. `None`: it keeps none of them.
#[derive(Debug, Clone, Copy)]
struct Kept {
    first: Option<Part>,
}

impl Kept {
    fn keeps(self, part: Part) -> bool {
        self.first.is_some_and(|first| part >= first)
    }
}

/// The columns of a diff line: its old and new numbers, each `digits`
/// cells wide and set to their right, its sign, then its text. Each
/// is drawn only if it ends inside the card. Counted so that no
/// number of digits overflows: past the most a count can hold, the
/// columns are all far past the card.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Gutter {
    pub(super) digits: usize,
    x: f32,
    cell_w: f32,
}

impl Gutter {
    /// The x of a cell `cells` from the gutter's start.
    fn at(&self, cells: usize) -> f32 {
        self.x + num::f32_from_usize(cells) * self.cell_w
    }

    /// Where a number `cells` wide starts in the old file's column,
    /// and where that column ends.
    pub(super) fn old_number(&self, cells: usize) -> (f32, f32) {
        (
            self.at(self.digits.saturating_sub(cells)),
            self.at(self.digits),
        )
    }

    /// Where a number `cells` wide starts in the new file's column,
    /// and where that column ends.
    pub(super) fn new_number(&self, cells: usize) -> (f32, f32) {
        let from = self.digits.saturating_add(1);
        (
            self.at(from.saturating_add(self.digits.saturating_sub(cells))),
            self.at(from.saturating_add(self.digits)),
        )
    }

    /// Where the sign starts, and where it ends.
    pub(super) fn sign(&self) -> (f32, f32) {
        let from = self.digits.saturating_mul(2).saturating_add(2);
        (self.at(from), self.at(from.saturating_add(1)))
    }

    pub(super) fn text_x(&self) -> f32 {
        self.at(self.digits.saturating_mul(2).saturating_add(4))
    }
}

/// `span` with `pad` off each end, inside it: none of it, at its end,
/// when it is no wider than the two pads.
fn inset(span: Span, pad: f32) -> Span {
    let from = (span.from + pad).min(span.to);
    Span::new(from, (span.to - pad).max(from))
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
        let right = rect.x + rect.width;
        let card = inset(Span::new(rect.x, right), px(measure::CHANGES_PAD));
        let inner = inset(card, px(measure::CHANGES_CARD_PAD));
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

    /// Where a header in `band` puts what it `wants`. From the left:
    /// the chevron, the mark, the path, the note. From the right: the
    /// counts, then the buttons. The path has the room the others
    /// leave, cut from its start, and the note what the whole path
    /// leaves. A part is kept only while the path keeps its file's
    /// name beside it; when the row is too short for that, parts give
    /// up their room in this order, first to last: the note (cut,
    /// then left off), the buttons, the counts, the mark, the
    /// chevron. Past all of them, the name is cut too.
    pub(super) fn header(&self, band: Band, wants: HeaderWants) -> HeaderPlace {
        let side = band.height;
        let room = self.inner.to - self.inner.from;
        let first = Part::ALL.into_iter().find(|first| {
            let kept = Kept {
                first: Some(*first),
            };
            self.header_needs(side, kept, wants) <= room
        });
        let kept = Kept { first };
        let mut left = self.inner.from;
        let chevron = kept
            .keeps(Part::Chevron)
            .then(|| Rect::new(left, band.top, side, side));
        if chevron.is_some() {
            left += side + self.gap;
        }
        let mark_x = kept.keeps(Part::Mark).then_some(left);
        if mark_x.is_some() {
            left += self.cells_wide(2);
        }
        let mut edge = self.inner.to;
        let counts_x = (kept.keeps(Part::Counts) && wants.counts > 0)
            .then(|| edge - self.cells_wide(wants.counts));
        if let Some(x) = counts_x {
            edge = x - self.gap;
        }
        let buttons = kept.keeps(Part::Buttons).then(|| {
            let open = Rect::new(edge - side, band.top, side, side);
            let copy = Rect::new(open.x - self.button_gap - side, band.top, side, side);
            (copy, open)
        });
        if let Some((copy, _)) = buttons {
            edge = copy.x - self.gap;
        }
        let path_cells = wants.path.min(self.cells_in(edge - left));
        let note = (kept.keeps(Part::Note) && wants.note > 0)
            .then(|| self.note(left + self.cells_wide(path_cells), edge, wants));
        HeaderPlace {
            row: self.card_row(band),
            chevron,
            mark_x,
            path_x: left,
            path_cells,
            note: note.flatten(),
            counts_x,
            buttons,
        }
    }

    /// The width the `kept` parts of a header take, with the gaps
    /// between them, its buttons squares `side` on a side.
    fn header_needs(&self, side: f32, kept: Kept, wants: HeaderWants) -> f32 {
        // The path at its least, its file's name; with the note, all
        // of it, as the note has only what the whole path leaves.
        let mut cells = if kept.keeps(Part::Note) && wants.note > 0 {
            wants.path + 1 + wants.note.min(measure::CHANGES_LEAST_NOTE)
        } else {
            wants.name
        };
        let mut width = 0.0;
        if kept.keeps(Part::Chevron) {
            width += side + self.gap;
        }
        if kept.keeps(Part::Mark) {
            cells += 2;
        }
        if kept.keeps(Part::Buttons) {
            width += side * 2.0 + self.button_gap + self.gap;
        }
        if kept.keeps(Part::Counts) && wants.counts > 0 {
            cells += wants.counts;
            width += self.gap;
        }
        width + self.cells_wide(cells)
    }

    /// Where the note goes, and the cells it is cut to, in the room
    /// from the path's end, `after`, to `edge`: a cell clear of the
    /// path and set against `edge`, if its least cells fit.
    fn note(&self, after: f32, edge: f32, wants: HeaderWants) -> Option<(f32, usize)> {
        let room = self.cells_in(edge - after).saturating_sub(1);
        let cells = wants.note.min(room);
        (cells > 0 && cells >= wants.note.min(measure::CHANGES_LEAST_NOTE))
            .then(|| (edge - self.cells_wide(cells), cells))
    }

    /// The scrollbar's track and thumb, in the pad beside the rows:
    /// only when there are more rows than fit, and the pad has room.
    pub(super) fn scrollbar(&self, content_rows: usize, scroll_row: usize) -> Option<(Rect, Rect)> {
        let right = self.rect.x + self.rect.width;
        if content_rows <= self.fits || self.fits == 0 || right - self.card.to < self.bar {
            return None;
        }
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

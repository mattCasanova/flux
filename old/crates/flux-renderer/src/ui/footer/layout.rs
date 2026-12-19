//! Where the strip's chips go: how many cells of its words each
//! keeps, and its box. Numbers only, worked out from the rect, the
//! screen's scale and the terminal's cell, so the draw and its hits go
//! by the same ones. Every box is inside the rect: a chip with no room
//! has no box, and is not drawn.

use super::{Chip, ChipKind};
use crate::ui::kit::{Band, centered, least_of_path, measure};
use flux_types::cells::str_cells;
use flux_types::{Rect, num};

/// What a chip asks for, in cells: all its words, and the least it
/// keeps while it can (a folder its last name, the rest all).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Wants {
    pub(super) kind: ChipKind,
    pub(super) cells: usize,
    pub(super) least: usize,
}

impl Wants {
    pub(super) fn of(chip: &Chip) -> Self {
        let cells = str_cells(&chip.text);
        let least = match chip.kind {
            ChipKind::Folder => least_of_path(&chip.text),
            ChipKind::Branch | ChipKind::Changes => cells,
        };
        Self {
            kind: chip.kind,
            cells,
            least,
        }
    }
}

/// Where a chip goes: its box, which the pointer hits, and the cells
/// its words are cut to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct ChipPlace {
    pub(super) rect: Rect,
    pub(super) cells: usize,
}

/// How far a chip gives way in one step: down to what it keeps while
/// it can, or down to the fewest cells and then off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Floor {
    Least,
    Fewest,
}

/// The steps in which chips give up their room when the strip is
/// short, first to last. The changes chip is not in them: it is whole
/// or not drawn.
const STEPS: [(ChipKind, Floor); 3] = [
    (ChipKind::Folder, Floor::Least),
    (ChipKind::Branch, Floor::Fewest),
    (ChipKind::Folder, Floor::Fewest),
];

/// The strip's sizes and places, in pixels.
#[derive(Debug, Clone, Copy)]
pub(super) struct Layout {
    pub(super) rect: Rect,
    pub(super) cell: (f32, f32),
    /// Where the first chip may start and the last must end.
    left: f32,
    right: f32,
    gap: f32,
    /// The space inside each end of a chip.
    pub(super) inner: f32,
    pub(super) icon: f32,
    pub(super) icon_gap: f32,
    /// The size of the words, in pixels.
    pub(super) text_size: f32,
    /// A chip's box down the strip; `None` when the strip is too short
    /// to hold the words.
    pub(super) band: Option<Band>,
}

/// The strip's height on a screen of `scale` pixels to the point,
/// with a line of the chips' words `line_h` pixels high: the line,
/// the space above and below it in a chip, and the chip's inset.
pub(super) fn strip_height(line_h: f32, scale: f32) -> f32 {
    let around = measure::FOOTER_CHIP_PAD_Y * 2.0 + measure::FOOTER_INSET * 2.0;
    (line_h + measure::px(around, scale)).round()
}

impl Layout {
    /// A strip in `rect`, on a screen of `scale` pixels to the point,
    /// its words' cell `cell` (width, height) pixels, set at
    /// `text_size` pixels.
    pub(super) fn new(rect: Rect, scale: f32, cell: (f32, f32), text_size: f32) -> Self {
        let px = |points| measure::px(points, scale);
        let (_, cell_h) = cell;
        let icon = px(measure::FOOTER_ICON).min(cell_h);
        let chip_h =
            (strip_height(cell_h, scale) - px(measure::FOOTER_INSET) * 2.0).min(rect.height);
        let band =
            (chip_h >= cell_h).then(|| Band::new(centered(rect.y, rect.height, chip_h), chip_h));
        let pad = px(measure::FOOTER_PAD);
        Self {
            rect,
            cell,
            left: rect.x + pad,
            right: rect.x + rect.width - pad,
            gap: px(measure::FOOTER_GAP),
            inner: px(measure::FOOTER_CHIP_PAD),
            icon,
            icon_gap: px(measure::FOOTER_ICON_GAP),
            text_size,
            band,
        }
    }

    /// The width of a chip whose words are `cells` cells.
    fn chip_width(&self, cells: usize) -> f32 {
        let (cell_w, _) = self.cell;
        self.inner * 2.0 + self.icon + self.icon_gap + num::f32_from_usize(cells) * cell_w
    }

    /// Where each chip goes, in the order given, the chips with the
    /// cells in `kept` (`None` for one left off) laid out left to
    /// right from the strip's start with a gap between.
    fn lay_out(&self, kept: &[Option<usize>], band: Band) -> Vec<Option<ChipPlace>> {
        let mut x = self.left;
        kept.iter()
            .map(|cells| {
                cells.map(|cells| {
                    let width = self.chip_width(cells);
                    let rect = Rect::new(x, band.top, width, band.height);
                    x += width + self.gap;
                    ChipPlace { rect, cells }
                })
            })
            .collect()
    }

    /// How far past the strip's end the chips with `kept` cells reach:
    /// 0 or less when they fit.
    fn over(&self, kept: &[Option<usize>], band: Band) -> f32 {
        let end = self
            .lay_out(kept, band)
            .iter()
            .flatten()
            .map(|place| place.rect.x + place.rect.width)
            .fold(self.left, f32::max);
        end - self.right
    }

    /// Where each of the chips that `wants` go, in the order given;
    /// `None` for one with no room. A changes chip is kept whole while
    /// it fits beside the changes chips before it, and is otherwise
    /// left off. In the room the changes chips leave, the folder gives
    /// way first, from its start, down to its last name; then the
    /// branch, from its end, down to the fewest cells and then off;
    /// then the folder the same. A chip left off gives its room back:
    /// those kept are cut again from whole, without it.
    pub(super) fn places(&self, wants: &[Wants]) -> Vec<Option<ChipPlace>> {
        let Some(band) = self.band else {
            return vec![None; wants.len()];
        };
        let mut changes: Vec<Option<usize>> = vec![None; wants.len()];
        for (at, want) in wants.iter().enumerate() {
            let mut with = changes.clone();
            if want.kind == ChipKind::Changes
                && let Some(slot) = with.get_mut(at)
            {
                *slot = Some(want.cells);
            }
            if self.over(&with, band) <= 0.0 {
                changes = with;
            }
        }
        let whole: Vec<Option<usize>> = wants
            .iter()
            .zip(&changes)
            .map(|(want, change)| match want.kind {
                ChipKind::Changes => *change,
                ChipKind::Folder | ChipKind::Branch => Some(want.cells),
            })
            .collect();
        let first = self.cut(wants, whole.clone(), band);
        let again = whole
            .iter()
            .zip(&first)
            .map(|(whole, first)| first.and(*whole))
            .collect();
        let kept = self.cut(wants, again, band);
        self.lay_out(&kept, band)
    }

    /// The cells each chip keeps, from `kept`, as the chips give way
    /// in [`STEPS`] until they fit or have no more to give.
    fn cut(&self, wants: &[Wants], mut kept: Vec<Option<usize>>, band: Band) -> Vec<Option<usize>> {
        for (kind, floor) in STEPS {
            for at in 0..wants.len() {
                let over = self.over(&kept, band);
                if over <= 0.0 {
                    return kept;
                }
                if let (Some(want), Some(slot)) = (wants.get(at), kept.get_mut(at))
                    && want.kind == kind
                {
                    *slot = self.give_way(*want, *slot, over, floor);
                }
            }
        }
        kept
    }

    /// The cells a chip that `wants` and now has `now` keeps when the
    /// chips reach `over` pixels too far, giving way as far as `floor`.
    fn give_way(&self, wants: Wants, now: Option<usize>, over: f32, floor: Floor) -> Option<usize> {
        let now = now?;
        let (cell_w, _) = self.cell;
        let least = match floor {
            Floor::Least => wants.least,
            Floor::Fewest => wants.cells.min(measure::FOOTER_LEAST_TEXT),
        }
        .min(now);
        let short = num::usize_from_f32((over / cell_w).ceil());
        let spare = now - least;
        if short <= spare {
            Some(now - short)
        } else {
            match floor {
                Floor::Least => Some(least),
                Floor::Fewest => None,
            }
        }
    }
}

#[cfg(test)]
mod tests;

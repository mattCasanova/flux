//! Where the sidebar's rows are: the sizes the panel is laid out by,
//! the plus button over the rows, each row's band, its close button,
//! and, once the panel is drawn, what of it a point is over. The draw
//! and the hit both go by this, so they cannot disagree.

use super::{SidebarHit, SidebarLook};
use crate::ui::kit::{Band, measure};
use flux_types::{Node, Rect, num};

/// How far a row's band runs from the origin, in pixels. A row is
/// told apart by its y alone: the caller says whether the point is
/// on the panel, and a rail on its way open is wider than what is
/// drawn of it. The left edge sits this far past the origin too, so
/// a point just off the window's left side still finds its row.
const ACROSS: f32 = 1_048_576.0;
use std::ops::Range;

/// The panel's sizes this frame, in pixels: how it looks, on a screen
/// of this scale and a window this tall.
#[derive(Clone, Copy)]
pub(super) struct Layout {
    pub(super) look: SidebarLook,
    pub(super) window_h: f32,
    /// The band over the first row, and the plus button in it: `None`
    /// when the panel is too narrow for the button or the window too
    /// short for the band. With no button there is no band: the rows
    /// start at its top.
    head: Band,
    plus: Option<Rect>,
    /// The height of one row, and the top of the first.
    pub(super) entry_h: f32,
    pub(super) first_top: f32,
    /// Space between the panel's edge and a row's highlight, and
    /// inside the highlight left and right of its content.
    pub(super) inset: f32,
    pub(super) pad: f32,
    /// The hair of space above and below a row's highlight, and how
    /// far the open group's box pulls in the highlights inside it.
    gap: f32,
    pub(super) pull: f32,
    pub(super) icon: f32,
    /// Where a row's words start and where they must end.
    pub(super) text_left: f32,
    pub(super) text_right: f32,
    /// A close button's side.
    button: f32,
}

/// One row's place in the panel, and how it stands.
#[derive(Clone, Copy)]
pub(super) struct Slot {
    pub(super) index: usize,
    /// Top and height of the row.
    pub(super) band: Band,
    pub(super) focused: bool,
    pub(super) hovered: bool,
    /// The open group's box, when the row is inside it.
    pub(super) boxed: Option<Rect>,
}

impl Layout {
    /// `scale` is pixels per point.
    pub(super) fn new(look: SidebarLook, scale: f32, window_h: f32) -> Self {
        let px = |points| measure::px(points, scale);
        let (inset, pad) = (
            px(measure::SIDEBAR_ENTRY_INSET),
            px(measure::SIDEBAR_ENTRY_PAD),
        );
        let icon = px(measure::SIDEBAR_ICON);
        let head = Band::new(
            look.top + px(measure::SIDEBAR_TOP_PAD),
            px(measure::SIDEBAR_HEAD),
        );
        let mut layout = Self {
            look,
            window_h,
            head,
            plus: None,
            entry_h: px(measure::SIDEBAR_ENTRY),
            first_top: head.top,
            inset,
            pad,
            gap: px(measure::SIDEBAR_ENTRY_GAP),
            pull: px(measure::SIDEBAR_BOX_PULL),
            icon,
            text_left: inset + pad + icon + px(measure::SIDEBAR_ICON_GAP),
            text_right: look.width - inset - pad,
            button: px(measure::CLOSE_BUTTON),
        };
        layout.plus = layout.plus_square(px(measure::SIDEBAR_PLUS));
        if layout.plus.is_some() {
            layout.first_top = head.top + head.height;
        }
        layout
    }

    /// The plus button, `side` pixels square: over the icons' column,
    /// its middle on theirs, so it stays put as a rail opens; in the
    /// middle of the band's height. `None` when its right edge is past
    /// the panel's, or the band ends below the window's foot.
    fn plus_square(&self, side: f32) -> Option<Rect> {
        let x = self.inset + self.pad - ((side - self.icon) * 0.5).round();
        let fits = x + side <= self.look.width && self.head.top + self.head.height <= self.window_h;
        fits.then_some(Rect::new(x, self.head.center(side), side, side))
    }

    /// The plus button, where there is room for it.
    pub(super) const fn plus_button(&self) -> Option<Rect> {
        self.plus
    }

    /// Where row `index` lies down the panel; `None` when it would end
    /// past the window's foot, where no row is drawn.
    pub(super) fn band(&self, index: usize) -> Option<Band> {
        let top = self.first_top + num::f32_from_usize(index) * self.entry_h;
        (top + self.entry_h <= self.window_h).then_some(Band::new(top, self.entry_h))
    }

    /// Whether the rows' words are worth drawing: once they can be
    /// read.
    pub(super) fn words(&self) -> bool {
        self.look.labels > 0.05
    }

    /// The highlight behind `slot`'s row: across the panel but for the
    /// inset at each side, its band but for a hair above and below,
    /// and inside the open group's box by the box's pull when the row
    /// is in it.
    pub(super) fn highlight(&self, slot: Slot) -> Rect {
        let plain = Rect::new(
            self.inset,
            slot.band.top + self.gap,
            (self.look.width - self.inset * 2.0).max(0.0),
            self.entry_h - self.gap * 2.0,
        );
        let Some(outer) = slot.boxed else {
            return plain;
        };
        let top = plain.y.max(outer.y + self.pull);
        let foot = (plain.y + plain.height).min(outer.y + outer.height - self.pull);
        Rect::new(
            plain.x + self.pull,
            top,
            (plain.width - self.pull * 2.0).max(0.0),
            (foot - top).max(0.0),
        )
    }

    /// The open group's box around `rows`, as far down as rows are
    /// drawn: its sides where a highlight's are, its top that of its
    /// first row's highlight and its foot that of its last drawn
    /// row's. So it adds no height, and keeps out of the resize strip
    /// at the panel's edge as the highlights do. `None` when not even
    /// its first row is drawn.
    pub(super) fn box_around(&self, rows: Range<usize>) -> Option<Rect> {
        let first = self.band(rows.start)?;
        let last = rows.rev().find_map(|index| self.band(index))?;
        let top = first.top + self.gap;
        let foot = last.top + last.height - self.gap;
        Some(Rect::new(
            self.inset,
            top,
            (self.look.width - self.inset * 2.0).max(0.0),
            foot - top,
        ))
    }

    /// The close button of the row in `band`: a square in the middle
    /// of the row's height, just inside the right end of its
    /// highlight. A panel too narrow to hold it beside the status dot
    /// has none: the rect is empty.
    fn close_rect(&self, band: Band) -> Rect {
        let x = self.look.width - self.inset - self.pad * 0.5 - self.button;
        let size = if x < self.text_left { 0.0 } else { self.button };
        Rect::new(
            x.max(0.0),
            band.top + ((self.entry_h - size) * 0.5).round(),
            size,
            size,
        )
    }

    /// The close button `slot` shows, if it shows one: only the
    /// hovered row has it, only once the panel is fully open, and only
    /// when there is room for it.
    pub(super) fn close_button(&self, slot: Slot) -> Option<Rect> {
        let button = self.close_rect(slot.band);
        let shown = self.look.labels > 0.99 && slot.hovered && button.width > 0.0;
        shown.then_some(button)
    }
}

/// What was last drawn of the panel: the plus button if it was drawn,
/// each row's band, top to bottom, how wide the panel was, and the
/// close button where one is drawn.
#[derive(Debug)]
pub(crate) struct SidebarPlaces {
    width: f32,
    plus: Option<Rect>,
    rows: Vec<Band>,
    close: Option<(usize, Rect)>,
}

impl SidebarPlaces {
    /// No panel drawn: no plus and no rows to hit.
    pub(crate) const fn none() -> Self {
        Self::of(0.0, None)
    }

    /// The places of a panel `width` pixels wide with the plus button
    /// `plus`, its rows to come.
    pub(super) const fn of(width: f32, plus: Option<Rect>) -> Self {
        Self {
            width,
            plus,
            rows: Vec::new(),
            close: None,
        }
    }

    /// Where the plus button was drawn, if it was.
    pub(super) const fn plus(&self) -> Option<Rect> {
        self.plus
    }

    /// Note a row as it is drawn, in `slot`, with its close button
    /// if it shows one.
    pub(super) fn add(&mut self, slot: Slot, close: Option<Rect>) {
        self.rows.push(slot.band);
        if let Some(button) = close {
            self.close = Some((slot.index, button));
        }
    }

    /// What of the panel (`x`, `y`) is over. The walk is the view
    /// tree: the plus in front, then each row's band, and that row's
    /// close button in front of the band. A band runs across, so y
    /// alone tells the rows apart.
    pub(super) fn hit(&self, x: f32, y: f32) -> SidebarHit {
        let tree = self.tree();
        let Some(hit) = tree.hit(x, y) else {
            return SidebarHit::Nothing;
        };
        *hit
    }

    /// The panel as a parent, each row a child, the plus in front.
    fn tree(&self) -> Node<SidebarHit> {
        let root = Rect::new(-ACROSS, 0.0, ACROSS + ACROSS, ACROSS);
        let mut panel = Node::new(root, None);
        for (index, band) in self.rows.iter().enumerate() {
            let mut row = Node::new(
                Rect::new(0.0, band.top, root.width, band.height),
                Some(SidebarHit::Row(index)),
            );
            if let Some((_, button)) = self.close.filter(|(at, _)| *at == index) {
                row.push(Node::new(
                    Rect::new(
                        button.x - root.x,
                        button.y - band.top,
                        button.width,
                        button.height,
                    ),
                    Some(SidebarHit::Close(index)),
                ));
            }
            panel.push(row);
        }
        if let Some(plus) = self.plus {
            panel.push(Node::new(
                Rect::new(plus.x - root.x, plus.y, plus.width, plus.height),
                Some(SidebarHit::Plus),
            ));
        }
        panel
    }

    /// Where row `row` was drawn, across the panel's width.
    pub(super) fn row_rect(&self, row: usize) -> Option<Rect> {
        let band = self.rows.get(row)?;
        Some(Rect::new(0.0, band.top, self.width, band.height))
    }
}

#[cfg(test)]
mod tests;

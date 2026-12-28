use flux_drawlist::{DrawList, Icon};
use flux_math::{Point, Rect};

use crate::card;
use crate::constants::{
    ICON_SIZE, LINE, ROW_BUTTON, ROW_BUTTON_ICON, ROW_BUTTONS_INSET, ROW_BUTTONS_PAD,
    ROW_BUTTONS_RADIUS, ROW_ICON_GAP, ROW_PADDING, WASH_ALPHA, WASH_RADIUS,
};
use crate::hit::SidebarHit;
use crate::view::Context;

// The buttons of the row under the pointer, in a box of their own that floats
// over its top right corner, as Warp's do: so a row's words have all its
// width while the pointer is elsewhere.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum RowButton {
    More,
    Close,
}

// The close is last, at the row's end, where it was before it had company.
const ALL: [RowButton; 2] = [RowButton::More, RowButton::Close];

impl RowButton {
    const fn icon(self) -> Icon {
        match self {
            Self::More => Icon::EllipsisVertical,
            Self::Close => Icon::X,
        }
    }

    pub(super) const fn hit(self, row: usize) -> SidebarHit {
        match self {
            Self::More => SidebarHit::More(row),
            Self::Close => SidebarHit::Close(row),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Floating {
    frame: Rect,
}

impl Floating {
    // Over a row as the open sidebar has it. None where what is drawn of the
    // sidebar does not show them whole, or the row has no room for them
    // beside its icon.
    pub(super) fn over(open_row: Rect, drawn: Rect) -> Option<Self> {
        let buttons: f32 = ALL.iter().map(|_| ROW_BUTTON).sum();
        let across = 2.0_f32.mul_add(ROW_BUTTONS_PAD, buttons);
        let frame = Rect::new(
            open_row.right() - ROW_BUTTONS_INSET - across,
            open_row.origin.y + ROW_BUTTONS_INSET,
            across,
            ROW_BUTTON + 2.0 * ROW_BUTTONS_PAD,
        );
        let after_the_icon = open_row.origin.x + ROW_PADDING + ICON_SIZE + ROW_ICON_GAP;
        let is_whole = frame.right() <= drawn.right() - LINE && frame.origin.x >= after_the_icon;
        is_whole.then_some(Self { frame })
    }

    fn cells(self) -> impl Iterator<Item = (RowButton, Rect)> {
        let Rect { origin, .. } = self.frame;
        let top = origin.y + ROW_BUTTONS_PAD;
        let mut left = origin.x + ROW_BUTTONS_PAD;
        ALL.into_iter().map(move |button| {
            let cell = Rect::new(left, top, ROW_BUTTON, ROW_BUTTON);
            left += ROW_BUTTON;
            (button, cell)
        })
    }

    pub(super) fn place_of(self, wanted: RowButton) -> Option<Rect> {
        let mut cells = self.cells();
        cells.find_map(|(button, cell)| (button == wanted).then_some(cell))
    }

    // The button there. The box's own edge is the row's.
    pub(super) fn at(self, at: Point) -> Option<RowButton> {
        let mut cells = self.cells();
        cells.find_map(|(button, cell)| cell.contains(at).then_some(button))
    }

    pub(super) fn draw(self, context: Context<'_>, list: &mut DrawList) {
        let ui = &context.theme.ui;
        card::ground(self.frame, ROW_BUTTONS_RADIUS, ui, list);
        for (button, cell) in self.cells() {
            if context.pointer.is_some_and(|at| cell.contains(at)) {
                list.rounded(cell, WASH_RADIUS, ui.tab_text.with_alpha(WASH_ALPHA));
            }
            let inset = (ROW_BUTTON - ROW_BUTTON_ICON) / 2.0;
            let icon = Rect::new(
                cell.origin.x + inset,
                cell.origin.y + inset,
                ROW_BUTTON_ICON,
                ROW_BUTTON_ICON,
            );
            list.icon(button.icon(), icon, ui.tab_text);
        }
    }
}

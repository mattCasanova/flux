use flux_drawlist::{DrawList, Icon};
use flux_math::num::floor_u16;
use flux_math::{Point, Rect, RowsDown};
use flux_paneframe::BlockId;

use super::{PaneView, stuck};
use crate::constants::{HEADER_MENU_ROOM, ROW_BUTTON, ROW_BUTTON_ICON, WASH_ALPHA, WASH_RADIUS};
use crate::view::Context;

// The block a point of a pane is on, by its prompt's name, and the button
// its header has for the rest: in the room every header keeps at its right
// end, so nothing moves as the pointer comes (the old Flux's dots).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlockSpot {
    pub block: BlockId,
    pub button: Rect,
    pub is_on_the_button: bool,
}

impl PaneView<'_> {
    // In its header, on a row under that down to the next header, or under
    // the header that stays at the pane's top. None in the box, in a blank,
    // and on rows no header in view heads. A program that has the whole
    // screen has no headers, and only such a one is told of the mouse: so
    // no press on a block was a program's.
    pub(crate) fn block_at(
        self,
        bounds: Rect,
        at: Point,
        context: Context<'_>,
    ) -> Option<BlockSpot> {
        let (rows, _) = self.parted(bounds, context);
        if !rows.contains(at) {
            return None;
        }
        let cell = context.text.cell(context.terminal.font().size).height;
        let strip = self.frame.strip_height().get();
        let spot = |block: BlockId, top: f32| {
            let header = Rect::new(bounds.origin.x, top, bounds.size.width, strip * cell);
            let button = button_in(header);
            BlockSpot {
                block,
                button,
                is_on_the_button: button.contains(at),
            }
        };
        let stuck = self.frame.stuck().zip(stuck::place(self, bounds, context));
        let stuck = stuck.map(|(stuck, all)| (stuck.heads.prompt.block, all));
        if let Some((block, all)) = stuck.filter(|(_, all)| at.y < all.bottom()) {
            return Some(spot(block, all.origin.y));
        }
        let down = (at.y - bounds.origin.y) / cell;
        let top_of = |so_far: f32| bounds.origin.y + so_far * cell;
        let strips = self.frame.strips();
        let on_a_header = strips.iter().find(|header| {
            let top = header.top.get();
            down >= top && down < top + strip
        });
        if let Some(header) = on_a_header {
            return Some(spot(header.heads.prompt.block, top_of(header.top.get())));
        }
        let runs = self.frame.runs();
        let (run, into) = runs.iter().find_map(|run| {
            let into = down - run.top.get();
            let is_in = into >= 0.0 && into < RowsDown::of_rows(run.rows.len()).get();
            is_in.then_some((run, into))
        })?;
        let row = run.rows.start + usize::from(floor_u16(into));
        let above = strips.iter().rev().find(|header| header.above_row <= row);
        match above {
            Some(header) => Some(spot(header.heads.prompt.block, top_of(header.top.get()))),
            None => stuck.map(|(block, all)| spot(block, all.origin.y)),
        }
    }

    // Only on the header of the block the pointer is over, in whichever
    // pane, with the keys or without.
    pub(super) fn draw_button(self, bounds: Rect, context: Context<'_>, list: &mut DrawList) {
        let over = context
            .pointer
            .and_then(|at| self.block_at(bounds, at, context));
        let Some(BlockSpot {
            button,
            is_on_the_button,
            ..
        }) = over
        else {
            return;
        };
        let color = context.theme.ui.tab_text;
        if is_on_the_button {
            list.rounded(button, WASH_RADIUS, color.with_alpha(WASH_ALPHA));
        }
        let inset = (ROW_BUTTON - ROW_BUTTON_ICON) / 2.0;
        let icon = Rect::new(
            button.origin.x + inset,
            button.origin.y + inset,
            ROW_BUTTON_ICON,
            ROW_BUTTON_ICON,
        );
        list.icon(Icon::EllipsisVertical, icon, color);
    }
}

// As large as a tab's row has its buttons, in the middle of the room.
fn button_in(header: Rect) -> Rect {
    let room = Rect::new(
        header.right() - HEADER_MENU_ROOM,
        header.origin.y,
        HEADER_MENU_ROOM,
        header.size.height,
    );
    Rect::new(
        room.origin.x + (room.size.width - ROW_BUTTON) / 2.0,
        room.origin.y + (room.size.height - ROW_BUTTON) / 2.0,
        ROW_BUTTON,
        ROW_BUTTON,
    )
}

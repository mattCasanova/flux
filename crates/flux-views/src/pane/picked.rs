use flux_drawlist::DrawList;
use flux_math::{Rect, RowsDown};
use flux_paneframe::PaneFrame;

use crate::view::Context;

// The block a person picked out is washed from its header's top down to
// the next header's, or to the foot of what is written: under the rows, so
// what they hold is as bright as it was. The old Flux's tint. One whose
// header has left the pane's top is washed from that top, under the header
// that stays there. None where no part of it is in view.
pub(super) fn draw(frame: &PaneFrame, rows: Rect, context: Context<'_>, list: &mut DrawList) {
    let Some(wash) = place(frame, rows, context) else {
        return;
    };
    list.rect(wash, context.theme.ui.block_selected);
}

fn place(frame: &PaneFrame, rows: Rect, context: Context<'_>) -> Option<Rect> {
    let picked = frame.picked()?;
    let cell = context.text.cell(context.terminal.font().size).height;
    let strips = frame.strips();
    let own = strips
        .iter()
        .position(|strip| strip.heads.prompt.block == picked);
    let is_stuck = frame
        .stuck()
        .is_some_and(|stuck| stuck.heads.prompt.block == picked);
    let (top, next) = match own {
        Some(at) => (strips.get(at)?.top, strips.get(at + 1)),
        None if is_stuck => (RowsDown::NONE, strips.first()),
        None => return None,
    };
    // A run has room for rows down to the pane's foot: those it holds end
    // where the frame's do.
    let held = frame.rows().len();
    let written = frame.runs().last().map(|run| {
        let in_it = run.rows.end.min(held).saturating_sub(run.rows.start);
        run.top.get() + RowsDown::of_rows(in_it).get()
    });
    let foot = next.map(|strip| strip.top.get()).or(written)?;
    let from = rows.origin.y + top.get() * cell;
    let to = (rows.origin.y + foot * cell).min(rows.bottom());
    (to > from).then(|| Rect::new(rows.origin.x, from, rows.size.width, to - from))
}

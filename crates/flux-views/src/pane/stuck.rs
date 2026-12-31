use flux_drawlist::{CellGrid, CellRow, DrawList};
use flux_math::{Point, Rect};
use flux_paneframe::{Command, Run, Stuck};

use super::row_fills::{fills, line_thick};
use super::{PaneView, drawn_cells, looks_of};
use crate::block_header::BlockHeader;
use crate::constants::LINE;
use crate::look::Looks;
use crate::view::{Context, View as _};
use crate::wide::in_view;

// Where it lies, its header and the line under that: lifted off the pane's
// top by as much as the next header has pushed it.
pub(super) fn place(pane: PaneView<'_>, bounds: Rect, context: Context<'_>) -> Option<Rect> {
    let Stuck { typed, lift, .. } = pane.frame.stuck()?;
    let cell = context.text.cell(context.terminal.font().size).height;
    let strip = pane.frame.strip_height().get() * cell;
    let rows = if typed.is_some() { cell } else { 0.0 };
    let Rect { origin, size } = bounds;
    Some(Rect::new(
        origin.x,
        origin.y - lift.get() * cell,
        size.width,
        strip + rows,
    ))
}

// The old Flux's sticky header: the header of the block the pane's top is
// in, over the pane's top rows, with the line typed at its prompt under
// it, each as its block shows it. The rows it covers slide under it. A
// quiet rule at its foot parts it from them, but where the next header,
// which has a line of its own, is pushing it off.
pub(super) fn draw(pane: PaneView<'_>, bounds: Rect, context: Context<'_>, list: &mut DrawList) {
    let Some(Stuck { heads, typed, lift }) = pane.frame.stuck() else {
        return;
    };
    let Some(all) = place(pane, bounds, context) else {
        return;
    };
    let theme = context.theme;
    let font = context.terminal.font().size;
    let strip = pane.frame.strip_height().get() * context.text.cell(font).height;
    let ended = heads.command.as_ref().map(Command::run);
    let has_failed = matches!(ended, Some(Run::Ended(end)) if end.has_failed());
    let ground = if has_failed {
        theme.ui.sticky_failed_bg
    } else {
        theme.ui.sticky_bg
    };
    // What is under it does not show through the pane's own color.
    list.rect(all, theme.background);
    list.rect(all, ground);
    BlockHeader {
        heads,
        since: pane.running_since,
    }
    .draw(
        Rect::new(all.origin.x, all.origin.y, all.size.width, strip),
        context,
        list,
    );
    if let Some(row) = typed {
        let written = in_view(row, pane.frame.size().columns);
        let shown = looks_of((written, true), Looks::new(context), None);
        list.cell_grid(CellGrid {
            origin: Point::new(all.origin.x, all.origin.y + strip),
            size: font,
            rows: vec![CellRow {
                row: 0,
                cells: drawn_cells(written, &shown),
            }],
            fills: fills(0, &shown, line_thick(context.text.cell(font))),
        });
    }
    if lift.is_none() {
        let rule = Rect::new(all.origin.x, all.bottom() - LINE, all.size.width, LINE);
        list.rect(rule, theme.ui.divider);
    }
}

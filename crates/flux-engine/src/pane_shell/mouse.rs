use flux_keys::{MouseDid, MouseReport, mouse_report_bytes};
use flux_math::RowsTall;
use flux_paneframe::{PaneFrame, Spot};

use super::PaneShell;
use crate::asks::{MouseAsks, read};
use crate::constants::MOST_WHEEL_ARROWS;
use crate::scrolling::Scrolling;

// What the mouse did over a pane's rows, for the program there where it
// asked to be told: the old Flux's rules. At a press on one that had
// asked, whether it asks still is asked of the shell now, with a take, as
// for a turn of the wheel: a press that comes once vim has gone, with
// news of that still on its way, would else be sent to the shell's
// prompt. A move goes by what the last take said, and a press on one
// that had not asked selects: neither asks the shell anything.
//
// True where it is the program's, told or not: whoever selects with the
// pointer then leaves it be. A move is told once a cell.
pub(super) fn tell(
    pane: &mut PaneShell,
    did: MouseDid,
    at: Option<Spot>,
) -> (bool, Option<PaneFrame>) {
    let had_asked = read(pane.modes).mouse.is_some();
    let written = if did == MouseDid::Pressed && had_asked {
        pane.take()
    } else {
        None
    };
    let Some(asks) = read(pane.modes).mouse.filter(|_| !pane.ended) else {
        pane.mouse_at = None;
        return (false, written);
    };
    // With no place said, it is where the program last heard it was.
    let Some(cell) = at.map(|at| cell_at(pane, at)).or(pane.mouse_at) else {
        return (true, written);
    };
    let is_told = match did {
        MouseDid::Dragged => asks.drags && pane.mouse_at != Some(cell),
        MouseDid::Moved => asks.moves && pane.mouse_at != Some(cell),
        MouseDid::Pressed | MouseDid::Released | MouseDid::WheelUp | MouseDid::WheelDown => true,
    };
    if is_told {
        send(pane, did, cell, asks, 1);
        pane.mouse_at = (did != MouseDid::Released).then_some(cell);
    }
    (true, written)
}

// A turn of the wheel, for a program that asked to be told of the mouse:
// a report for each whole row, at the cell the pointer is over. What is
// under a row is carried to the next turn, as where the wheel is arrows.
pub(super) fn wheel(pane: &mut PaneShell, scrolling: Scrolling) {
    let rows = pane.arrows.rows(scrolling.by);
    let (Some(asks), Some(over)) = (read(pane.modes).mouse, scrolling.over) else {
        return;
    };
    if rows == 0 {
        return;
    }
    let did = if rows > 0 {
        MouseDid::WheelUp
    } else {
        MouseDid::WheelDown
    };
    let cell = cell_at(pane, over);
    send(
        pane,
        did,
        cell,
        asks,
        rows.unsigned_abs().min(MOST_WHEEL_ARROWS),
    );
}

// The cell of the program's screen a spot is on: its screen is the pane's
// rows from their top, with nothing of Flux's among them.
fn cell_at(pane: &PaneShell, at: Spot) -> (u16, u16) {
    let grid = pane.size.grid;
    let (down, _) = at.down.among(RowsTall::ROW);
    let row = u16::try_from(down).unwrap_or(u16::MAX);
    (
        at.column.min(grid.columns.saturating_sub(1)),
        row.min(grid.rows.saturating_sub(1)),
    )
}

fn send(pane: &mut PaneShell, did: MouseDid, cell: (u16, u16), asks: MouseAsks, times: usize) {
    let (column, row) = cell;
    let report = MouseReport { did, column, row };
    // The old form has no way to name a cell past its 223rd.
    if let Some(bytes) = mouse_report_bytes(report, asks.sgr) {
        let _said_in_the_log = pane.send_past_the_box(bytes.repeat(times));
    }
}

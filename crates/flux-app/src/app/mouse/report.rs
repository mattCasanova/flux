//! Mouse reports for a program that asked for them: the xterm button
//! codes and the two ways of writing a report.

use flux_terminal::PaneId;
use flux_types::CellPos;
use flux_types::num;
use std::time::Instant;

use super::super::App;
use crate::mux::Pane;

/// xterm mouse protocol button codes.
pub(in crate::app) const MOUSE_BTN_LEFT: u8 = 0;
pub(in crate::app) const MOUSE_BTN_WHEEL_UP: u8 = 64;
pub(in crate::app) const MOUSE_BTN_WHEEL_DOWN: u8 = 65;
pub(super) const MOUSE_DRAG_FLAG: u8 = 32;
/// "No button" + motion flag — hover events for DECSET 1003 tracking.
pub(super) const MOUSE_BTN_HOVER: u8 = 3 + MOUSE_DRAG_FLAG;

/// SGR encoding (DECSET 1006): `\x1b[<btn;col;row(M|m)`, 1-based cells.
fn encode_sgr(button: u8, cell: CellPos, pressed: bool) -> Vec<u8> {
    format!(
        "\x1b[<{};{};{}{}",
        button,
        cell.col + 1,
        cell.row + 1,
        if pressed { 'M' } else { 'm' }
    )
    .into_bytes()
}

/// Legacy X10 encoding: `\x1b[M` + three bytes offset by 32. Cells past
/// 223 can't be encoded — return None and drop the event.
fn encode_legacy(button: u8, cell: CellPos, pressed: bool) -> Option<Vec<u8>> {
    // Legacy has no per-button release — releases are always button 3.
    let b = if pressed { button } else { 3 };
    let cx = cell.col + 1 + 32;
    let cy = cell.row + 1 + 32;
    if cx > 255 || cy > 255 {
        return None;
    }
    Some(vec![
        0x1b,
        b'[',
        b'M',
        32 + b,
        num::u8_from_usize(cx),
        num::u8_from_usize(cy),
    ])
}

impl App {
    /// Encode one mouse event in the program's requested protocol and
    /// write it to the focused pane's PTY.
    pub(in crate::app) fn forward_mouse(&mut self, button: u8, cell: CellPos, pressed: bool) {
        let now = self.now();
        if let Some(pane) = self.term.pane_mut() {
            send_report(pane, (button, cell, pressed), now);
        }
    }

    /// The focus has left shell `id` for a surface. A press forwarded
    /// to its program gets the release it is owed, as
    /// `end_mouse_drag` sends it, but by the shell's id: the focused
    /// pane is not that shell any more.
    pub(in crate::app) fn end_mouse_drag_of(&mut self, id: PaneId) {
        if !self.mouse.end_pane_drag() {
            return;
        }
        let Some(cell) = self.mouse.last_forwarded_cell.take() else {
            log::error!(
                "a press was sent to shell {id} and no cell was noted for it; its release is not sent"
            );
            return;
        };
        let now = self.now();
        match self
            .term
            .mux
            .focused_tab_mut()
            .and_then(|tab| tab.root.find_mut(id))
        {
            Some(pane) => send_report(pane, (MOUSE_BTN_LEFT, cell, false), now),
            None => log::error!(
                "shell {id} was sent a press and is not in the tab in front; its release is not sent"
            ),
        }
    }

    /// The left button went down in a program that asked for the
    /// mouse: send it the press, and the drag from here is its own.
    /// A press off the grid is sent to no one and begins nothing.
    pub(super) fn forward_left_press(&mut self) {
        let Some(cell) = self.pixel_to_cell(self.mouse.last_cursor_pos) else {
            return;
        };
        self.begin_drag(super::Drag::Forwarding);
        self.mouse.last_forwarded_cell = Some(cell);
        self.forward_mouse(MOUSE_BTN_LEFT, cell, true);
    }

    /// The left button came up on a drag the program was sent the
    /// press of (`Drag::Forwarding`, and only then is this called):
    /// send it the release it is owed, wherever the pointer has got
    /// to. Off the grid, the release is at the last cell the program
    /// was told of.
    pub(super) fn forward_left_release(&mut self) {
        self.mouse.end_pane_drag();
        let last = self.mouse.last_forwarded_cell.take();
        match self.pixel_to_cell(self.mouse.last_cursor_pos).or(last) {
            Some(cell) => self.forward_mouse(MOUSE_BTN_LEFT, cell, false),
            // The press noted its cell, so there is always one.
            None => log::error!(
                "a press was sent to the program and no cell was noted for it; its release is not sent"
            ),
        }
        // The drag is over: the pointer may be on the rail.
        self.aim_rail();
    }
}

/// Send `pane`'s program one mouse event, `(button, cell, pressed)`,
/// in the protocol it asked for. Nothing where the old protocol cannot
/// name the cell.
fn send_report(pane: &mut Pane, (button, cell, pressed): (u8, CellPos, bool), now: Instant) {
    let bytes = if pane.terminal.sgr_mouse() {
        Some(encode_sgr(button, cell, pressed))
    } else {
        encode_legacy(button, cell, pressed)
    };
    if let Some(bytes) = bytes {
        pane.send(&bytes, now);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sgr_press_release_and_wheel() {
        let cell = CellPos { col: 4, row: 9 };
        assert_eq!(
            encode_sgr(MOUSE_BTN_LEFT, cell, true),
            b"\x1b[<0;5;10M".to_vec()
        );
        assert_eq!(
            encode_sgr(MOUSE_BTN_LEFT, cell, false),
            b"\x1b[<0;5;10m".to_vec()
        );
        assert_eq!(
            encode_sgr(MOUSE_BTN_WHEEL_UP, cell, true),
            b"\x1b[<64;5;10M".to_vec()
        );
    }

    #[test]
    fn legacy_encoding_offsets_by_32() {
        let cell = CellPos { col: 0, row: 0 };
        // press left: btn 32+0, col 33, row 33
        assert_eq!(
            encode_legacy(MOUSE_BTN_LEFT, cell, true),
            Some(vec![0x1b, b'[', b'M', 32, 33, 33])
        );
        // release is always button 3 in legacy
        assert_eq!(
            encode_legacy(MOUSE_BTN_LEFT, cell, false),
            Some(vec![0x1b, b'[', b'M', 35, 33, 33])
        );
    }

    #[test]
    fn legacy_encoding_drops_far_cells() {
        let cell = CellPos { col: 300, row: 0 };
        assert_eq!(encode_legacy(MOUSE_BTN_LEFT, cell, true), None);
    }
}

//! Mouse reports for a program that asked for them: the xterm button
//! codes and the two ways of writing a report.

use flux_types::CellPos;
use flux_types::num;
use winit::event::ElementState;

use super::super::App;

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
    /// write it to the PTY.
    pub(in crate::app) fn forward_mouse(&mut self, button: u8, cell: CellPos, pressed: bool) {
        let sgr = self
            .term
            .terminal()
            .is_some_and(flux_terminal::state::TerminalState::sgr_mouse);
        let bytes = if sgr {
            Some(encode_sgr(button, cell, pressed))
        } else {
            encode_legacy(button, cell, pressed)
        };
        let now = self.now();
        if let Some(bytes) = bytes
            && let Some(pane) = self.term.pane_mut()
        {
            pane.send(&bytes, now);
        }
    }

    /// Send a press or release of the left button to the program
    /// that asked for the mouse.
    pub(super) fn forward_left_button(&mut self, state: ElementState) {
        let cell = self.pixel_to_cell(self.mouse.last_cursor_pos);
        match state {
            ElementState::Pressed => {
                let Some(cell) = cell else { return };
                self.begin_drag(super::Drag::Forwarding);
                self.mouse.last_forwarded_cell = Some(cell);
                self.forward_mouse(MOUSE_BTN_LEFT, cell, true);
            }
            ElementState::Released => {
                // A press the program was sent is owed its
                // release wherever the pointer has got to: off
                // the grid, at the last cell it was told of.
                // The button is up: whatever was being dragged in
                // the pane is over, a selection begun before the
                // program took the mouse included.
                let was_down = self.mouse.end_pane_drag();
                let cell = match (cell, self.mouse.last_forwarded_cell.take()) {
                    (Some(cell), _) => Some(cell),
                    (None, last) if was_down => last,
                    (None, _) => None,
                };
                if let Some(cell) = cell {
                    self.forward_mouse(MOUSE_BTN_LEFT, cell, false);
                }
                // The drag is over: the pointer may be on the rail.
                self.aim_rail();
            }
        }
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

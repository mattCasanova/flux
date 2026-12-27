use crate::constants::{
    MOUSE_LEFT, MOUSE_MOVED, MOUSE_OLD_BEGINS, MOUSE_OLD_OFFSET, MOUSE_RELEASED, MOUSE_SGR_BEGINS,
    MOUSE_SGR_DOWN, MOUSE_SGR_UP, MOUSE_WHEEL_DOWN, MOUSE_WHEEL_UP,
};

// What the mouse did over a program that asked to be told of it. Only the
// left button is told, as in the old Flux.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MouseDid {
    Pressed,
    Released,
    // Moved with the button held.
    Dragged,
    // Moved with none held.
    Moved,
    WheelUp,
    WheelDown,
}

// One thing it did, and the cell it was over: counted from none, from
// the screen's top left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MouseReport {
    pub did: MouseDid,
    pub column: u16,
    pub row: u16,
}

// What a program is sent for it, in the newer form (mode 1006) where it
// asked for that. The old form writes a cell as one byte, and has none
// for a cell past the 223rd: such a report is not sent.
#[must_use]
pub fn mouse_report_bytes(report: MouseReport, sgr: bool) -> Option<Vec<u8>> {
    let MouseReport { did, column, row } = report;
    let code = match did {
        MouseDid::Pressed | MouseDid::Released => MOUSE_LEFT,
        MouseDid::Dragged => MOUSE_LEFT + MOUSE_MOVED,
        MouseDid::Moved => MOUSE_RELEASED + MOUSE_MOVED,
        MouseDid::WheelUp => MOUSE_WHEEL_UP,
        MouseDid::WheelDown => MOUSE_WHEEL_DOWN,
    };
    let is_up = did == MouseDid::Released;
    let (across, down) = (u32::from(column) + 1, u32::from(row) + 1);
    if sgr {
        let end = if is_up { MOUSE_SGR_UP } else { MOUSE_SGR_DOWN };
        return Some(format!("{MOUSE_SGR_BEGINS}{code};{across};{down}{end}").into_bytes());
    }
    let code = if is_up { MOUSE_RELEASED } else { code };
    let byte = |number: u32| u8::try_from(number + u32::from(MOUSE_OLD_OFFSET)).ok();
    let mut bytes = MOUSE_OLD_BEGINS.to_vec();
    bytes.extend([code + MOUSE_OLD_OFFSET, byte(across)?, byte(down)?]);
    Some(bytes)
}

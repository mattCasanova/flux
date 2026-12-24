use crate::constants::{KEYBOARD_GAINED, KEYBOARD_LOST};

// What a program that asked to be told of the keyboard (mode 1004,
// "focus reporting") is told: that the place it runs in gained the
// keyboard, or lost it. It is named for the keyboard, as the
// window's own gain and loss are, and is no focus of the mux's,
// which is one pane of each tab whether or not a key would reach
// it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyboardReport {
    Gained,
    Lost,
}

#[must_use]
pub const fn keyboard_report_bytes(report: KeyboardReport) -> &'static [u8] {
    match report {
        KeyboardReport::Gained => KEYBOARD_GAINED,
        KeyboardReport::Lost => KEYBOARD_LOST,
    }
}

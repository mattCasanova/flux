use flux_input::{Key, KeyInput, Modifiers, NamedKey, Press};
use flux_keys::{Asked, key_bytes};
use flux_math::RowsUp;

use crate::constants::MOST_WHEEL_ARROWS;
use crate::scrolling::Scrolling;

// The wheel over a program on the alternate screen that asked for
// no mouse (`less`, `man`, vim with no mouse set): the screen has
// nothing above it to scroll to, so the wheel is sent as the keys
// that move such a program, an arrow for each whole row, up for a
// wheel turned toward older lines. A program can ask for that to
// stop (mode 1007).
//
// A trackpad moves a part of a row at a time. The part that is
// under a row is kept and added to the next turn, the old Flux's
// rule, so a slow turn still comes to an arrow.
#[derive(Debug, Default)]
pub(crate) struct WheelArrows {
    carried: RowsUp,
}

impl WheelArrows {
    // The bytes of the arrows this turn comes to, with what was
    // carried: none while it is under a row. What an arrow sends is
    // the encoder's to say, by what the program asked, so the
    // arrows are in the form it asked its cursor keys in.
    pub(crate) fn bytes(&mut self, scrolling: Scrolling, asked: Asked) -> Vec<u8> {
        let rows = self.rows(scrolling.by);
        let arrow = if rows > 0 {
            NamedKey::ArrowUp
        } else {
            NamedKey::ArrowDown
        };
        let Some(one) = key_bytes(
            &pressed(arrow),
            Modifiers::default(),
            scrolling.keyboard,
            asked,
        ) else {
            log::error!("an arrow sends a program nothing: the wheel is sent as nothing");
            return Vec::new();
        };
        one.repeat(rows.unsigned_abs().min(MOST_WHEEL_ARROWS))
    }

    // The whole rows a turn comes to with what was carried, up where
    // more than none: what is under a row is kept for the next.
    pub(crate) fn rows(&mut self, by: RowsUp) -> isize {
        let (rows, left) = self.carried.and(by).whole();
        self.carried = left;
        rows
    }

    // A wheel that was not sent as arrows carries nothing over to
    // one that is.
    pub(crate) const fn forget(&mut self) {
        self.carried = RowsUp::NONE;
    }
}

const fn pressed(key: NamedKey) -> KeyInput {
    KeyInput {
        logical: Key::Named(key),
        unmodified: Key::Named(key),
        text: None,
        press: Press::Pressed,
        repeat: false,
    }
}

#[cfg(test)]
mod tests {
    use flux_keys::{Asked, Keyboard, OptionAsAlt};
    use flux_math::RowsUp;

    use super::WheelArrows;
    use crate::scrolling::Scrolling;

    const KEYBOARD: Keyboard = Keyboard::Mac(OptionAsAlt::Neither);

    const NOTHING_ASKED: Asked = Asked {
        app_cursor: false,
        tell_apart: false,
        all_keys: false,
        with_text: false,
    };

    fn turned(arrows: &mut WheelArrows, rows: f32) -> Vec<u8> {
        let scrolling = Scrolling {
            by: RowsUp::new(rows),
            keyboard: KEYBOARD,
            over: None,
        };
        arrows.bytes(scrolling, NOTHING_ASKED)
    }

    #[test]
    fn parts_of_a_row_are_carried_until_they_come_to_a_whole_one() {
        let mut arrows = WheelArrows::default();
        assert_eq!(turned(&mut arrows, 0.5), b"");
        assert_eq!(turned(&mut arrows, 0.25), b"");
        assert_eq!(turned(&mut arrows, 0.5), b"\x1b[A", "a row and a quarter");
        assert_eq!(turned(&mut arrows, 0.5), b"", "three quarters carried");
        assert_eq!(turned(&mut arrows, -1.0), b"", "a quarter down");
        assert_eq!(turned(&mut arrows, -1.0), b"\x1b[B");
    }

    #[test]
    fn what_was_carried_is_forgotten_when_told() {
        let mut arrows = WheelArrows::default();
        assert_eq!(turned(&mut arrows, 0.75), b"");
        arrows.forget();
        assert_eq!(turned(&mut arrows, 0.75), b"");
    }

    #[test]
    fn a_turn_of_more_rows_than_any_wheel_makes_sends_no_more_arrows_than_the_most() {
        let mut arrows = WheelArrows::default();
        let sent = turned(&mut arrows, 1.0e7);
        assert_eq!(sent, b"\x1b[A".repeat(super::MOST_WHEEL_ARROWS));
    }
}

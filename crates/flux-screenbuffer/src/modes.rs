use alacritty_terminal::term::TermMode;

use crate::happened::Screen;

// What a program has asked of the terminal that outlasts the bytes
// that asked: whoever sends the program a key, or turns the wheel
// over its screen, must know it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a separate thing a program may ask of the terminal, set on its own"
)]
pub struct Modes {
    // The arrows, Home and End in their application form (DECCKM,
    // `CSI ? 1 h`): vim and less ask for it.
    pub app_cursor: bool,
    // Which screen is in front. Only the main one has lines above
    // it to scroll to.
    pub in_front: Screen,
    // What of the mouse the program asked to be told, in the three ways
    // the library knows.
    pub mouse: Mouse,
    // Whether it asked for those in the newer form (`CSI ? 1006 h`),
    // which has no last column it can name.
    pub mouse_sgr: bool,
    // Whether, on the alternate screen, the wheel is to be sent as
    // the arrow keys (`CSI ? 1007 h`). The library has it on where
    // no program said, as xterm's own default is off and most
    // terminals' is on: so `less` and a plain vim scroll by the
    // wheel.
    pub alternate_scroll: bool,
    // Whether what is pasted is to come between two marks (`CSI ?
    // 2004 h`), so the program tells it from what is typed.
    pub bracketed_paste: bool,
    // Whether the program asked to be told when it gains the
    // keyboard and when it loses it (`CSI ? 1004 h`).
    pub focus_reports: bool,
}

// As a screen is before any program has asked anything.
impl Default for Modes {
    fn default() -> Self {
        Self {
            app_cursor: false,
            in_front: Screen::Main,
            mouse: Mouse::NotAsked,
            mouse_sgr: false,
            alternate_scroll: true,
            bracketed_paste: false,
            focus_reports: false,
        }
    }
}

// What of the mouse a program asked to be told, each with all the one
// before it tells.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mouse {
    #[default]
    NotAsked,
    // A button's press and release (`CSI ? 1000 h`), and the wheel.
    Presses,
    // And the pointer's moves while a button is held (1002).
    Drags,
    // And every move (1003).
    Moves,
}

impl Modes {
    pub(crate) const fn of(mode: TermMode, in_front: Screen) -> Self {
        Self {
            app_cursor: mode.contains(TermMode::APP_CURSOR),
            in_front,
            mouse: mouse_asked(mode),
            mouse_sgr: mode.contains(TermMode::SGR_MOUSE),
            alternate_scroll: mode.contains(TermMode::ALTERNATE_SCROLL),
            bracketed_paste: mode.contains(TermMode::BRACKETED_PASTE),
            focus_reports: mode.contains(TermMode::FOCUS_IN_OUT),
        }
    }
}

// The library keeps the way asked for last and no other: the order here
// matters only if it comes to keep more than one.
const fn mouse_asked(mode: TermMode) -> Mouse {
    if mode.contains(TermMode::MOUSE_MOTION) {
        Mouse::Moves
    } else if mode.contains(TermMode::MOUSE_DRAG) {
        Mouse::Drags
    } else if mode.contains(TermMode::MOUSE_REPORT_CLICK) {
        Mouse::Presses
    } else {
        Mouse::NotAsked
    }
}

use alacritty_terminal::term::{Config, Osc52};

use crate::constants::SHAPE_NOT_ASKED;

// The library's settings for a screen, but for its bound on the
// rows above the main one, which is `bound.rs`'.
pub(crate) fn settings() -> Config {
    Config {
        // An OSC is told with nothing read into it, a clipboard
        // request among them: the library is not to read one as
        // well.
        osc52: Osc52::Disabled,
        // Off, so a program that asks for the Kitty keyboard
        // protocol is not answered and takes the terminal as having
        // none. The library keeps each set of flags a program
        // pushes, and at the 4,096th push of them it panics: it
        // stays off until the step that holds a program to fewer.
        kitty_keyboard: false,
        // A shape no program can ask for, so that the library's
        // shape says whether a program asked for one: it gives its
        // default where none did, and no word of which.
        default_cursor_style: SHAPE_NOT_ASKED,
        ..Config::default()
    }
}

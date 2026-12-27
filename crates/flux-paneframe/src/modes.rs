// What a shell's program has asked of the terminal that whoever
// holds the pane must know between one take and the next: a key is
// turned into bytes by what the program asked of the keyboard, and
// the wheel does what the program's screen takes it as, on the
// thread that draws, with nothing asked of the shell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a separate thing a program may ask of the terminal, set on its own"
)]
pub struct Modes {
    // The arrows, Home and End in their application form (DECCKM):
    // vim and less ask for it.
    pub app_cursor: bool,
    // Which of the program's two screens is in front: the wheel
    // scrolls through the lines kept above the main one, and the
    // alternate one has none.
    pub in_front: Screen,
    // What of the mouse the program asked to be told: the wheel is then
    // its to hear of too.
    pub mouse: Mouse,
    // Whether it asked for that in the newer form (mode 1006).
    pub mouse_sgr: bool,
    // Whether the wheel, on the alternate screen, is sent as the
    // arrow keys (mode 1007). It is on where no program said.
    pub alternate_scroll: bool,
    // Whether what is pasted is to come between two marks (mode
    // 2004), so the program tells it from what is typed.
    pub bracketed_paste: bool,
    // Whether the program asked to be told when it gains the
    // keyboard and when it loses it (mode 1004).
    pub focus_reports: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Main,
    Alternate,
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
    // A button's press and release (mode 1000), and the wheel.
    Presses,
    // And the pointer's moves while a button is held (1002).
    Drags,
    // And every move (1003).
    Moves,
}

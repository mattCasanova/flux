// What a shell's program has asked of the terminal that whoever
// holds the pane must know between one take and the next: a key is
// turned into bytes by what the program asked of the keyboard, on
// the thread that draws, with nothing asked of the shell.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Modes {
    // The arrows, Home and End in their application form (DECCKM):
    // vim and less ask for it.
    pub app_cursor: bool,
}

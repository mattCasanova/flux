// What a program has asked of the terminal that outlasts the bytes
// that asked: whoever sends the program a key must know it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Modes {
    // The arrows, Home and End in their application form (DECCKM,
    // `CSI ? 1 h`): vim and less ask for it.
    pub app_cursor: bool,
}

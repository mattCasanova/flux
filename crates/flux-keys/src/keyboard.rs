// Which of a Mac's two Option keys are Alt. One that is not types
// characters, as the system has it (Option+B is `∫`, Option+E waits
// for the letter its accent goes on). One that is types what its key
// types without it, and is held as Alt. Two are told: the window,
// as only the system knows which Option is down, and the encoder,
// through `Keyboard`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OptionAsAlt {
    Neither,
    Left,
    Right,
    Both,
}

// What the person's side says of the keyboard, where `Asked` is the
// program's side: a plain value handed in, so the bytes of either
// platform are worked out, and tested, on any machine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Keyboard {
    // Its Option is Alt for a key that types only where the settings
    // say so, and Option with Left or Right is the shell's own "back
    // a word" and "forward a word".
    Mac(OptionAsAlt),
    // Alt is Alt, and there is nothing to set.
    Linux,
}

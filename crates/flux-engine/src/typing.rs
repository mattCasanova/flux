use flux_input::{Composed, Composing, KeyInput, Modifiers};

// What is typed to a pane, as one message: it is handed down, a
// method a layer, to whatever fills the pane, which alone knows
// what becomes of each kind and whether what is drawn changed. A
// new kind (a paste) is a variant here, and the compiler asks
// whoever matches on it for its arm.
//
// Each kind holds a `flux-input` type, whose `Debug` leaves out
// what was typed, so this one's does too.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Typing<'a> {
    Key { key: &'a KeyInput, held: Modifiers },
    Composed(&'a Composed),
    Composing(&'a Composing),
}

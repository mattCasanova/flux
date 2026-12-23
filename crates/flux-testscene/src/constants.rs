use flux_input::Modifiers;
use flux_keys::{Chord, KeySpec};

pub const HOME: &str = "/Users/someone";
pub(crate) const FOLDER: &str = "flux";

// The same on every platform, where the default keymap is not.
pub const SIDEBAR_CHORD: Chord = Chord::new(
    Modifiers {
        shift: false,
        control: true,
        alt: false,
        super_key: false,
    },
    KeySpec::Char('b'),
);

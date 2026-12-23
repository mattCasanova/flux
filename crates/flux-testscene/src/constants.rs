use flux_font::{CellSize, TerminalFace};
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

// The made-up `Measure`'s cell, whatever the size asked for, so a
// test knows every column and row without a font.
pub const CELL: CellSize = CellSize {
    width: 8.0,
    height: 16.0,
};

// The default settings' font, for a test that draws with the real
// renderer. Every Mac has Menlo; elsewhere another monospace family
// stands in.
pub const TERMINAL: TerminalFace<'static> = TerminalFace {
    family: "Menlo",
    line_spacing: 1.2,
};

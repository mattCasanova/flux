use flux_font::{CellSize, Face, Font, Slant, TerminalFace, Weight};
use flux_input::Modifiers;
use flux_keys::{Chord, KeySpec, Keyboard, OptionAsAlt};
use flux_math::{GridSize, PaneHeights, PixelSize, RowsTall, TerminalSize};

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

// The keyboard of a test that turns on none: the same on every
// machine, where the one Flux runs with is the platform's. A Mac's
// as the default settings have it, its Option keys typing.
pub const KEYBOARD: Keyboard = Keyboard::Mac(OptionAsAlt::Neither);

// The made-up `Measure`'s cell, whatever the size asked for, so a
// test knows every column and row without a font.
pub const CELL: CellSize = CellSize {
    width: 8.0,
    height: 16.0,
};

// The made-up cell in pixels: `CELL` on a plain screen, a pixel a
// point. Its two sides are not one number, so a test tells them
// apart.
pub const CELL_PIXELS: PixelSize = PixelSize {
    width: 8,
    height: 16,
};

// A header's 22 points in rows of that cell.
pub const STRIP_HEIGHT: RowsTall = RowsTall::new(22.0 / 16.0);

// A shell's size for a test that turns on none: 80 columns by 24
// rows of the made-up cell.
pub const TERMINAL_SIZE: TerminalSize = TerminalSize {
    grid: GridSize {
        columns: 80,
        rows: 24,
    },
    cell_pixels: CELL_PIXELS,
    heights: PaneHeights {
        strip: STRIP_HEIGHT,
        ..PaneHeights::NONE
    },
};

// The default settings' font, for a test that draws with the real
// renderer. Every Mac has Menlo; elsewhere another monospace family
// stands in.
pub const TERMINAL: TerminalFace<'static> = TerminalFace {
    family: "Menlo",
    line_spacing: 1.2,
};

// The default settings' terminal text, as a view's `Context` has it.
pub const TERMINAL_FONT: Font = Font {
    face: Face::Mono,
    size: 14.0,
    weight: Weight::Regular,
    slant: Slant::Upright,
};

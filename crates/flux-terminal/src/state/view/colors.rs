//! The colors a cell is drawn in: the theme's answer to the named,
//! indexed and direct colors a program asks for.

use alacritty_terminal::term::cell::Cell;
use alacritty_terminal::vte;
use flux_types::Color;

use crate::state::TerminalState;

/// The bright variant of one of the eight plain colors, however it
/// was asked for (by name, or as a number from 0 to 7). Any other
/// color — already bright, the default foreground, a number above
/// 15, an RGB value — has no bright variant and is returned as is.
const fn brightened(color: vte::ansi::Color) -> vte::ansi::Color {
    use alacritty_terminal::vte::ansi::{Color, NamedColor};
    match color {
        Color::Named(named) => Color::Named(match named {
            NamedColor::Black => NamedColor::BrightBlack,
            NamedColor::Red => NamedColor::BrightRed,
            NamedColor::Green => NamedColor::BrightGreen,
            NamedColor::Yellow => NamedColor::BrightYellow,
            NamedColor::Blue => NamedColor::BrightBlue,
            NamedColor::Magenta => NamedColor::BrightMagenta,
            NamedColor::Cyan => NamedColor::BrightCyan,
            NamedColor::White => NamedColor::BrightWhite,
            other => other,
        }),
        Color::Indexed(index @ 0..=7) => Color::Indexed(index + 8),
        other => other,
    }
}

impl TerminalState {
    /// The colors a cell shows in: its text's, then its background's.
    #[inline]
    pub(super) fn cell_colors(&self, cell: &Cell) -> (Color, Color) {
        use alacritty_terminal::term::cell::Flags;
        // Bold text in the bright variant of its color, where the
        // theme asks for it and the color has one. Not when it is
        // dim as well (SGR 1;2): bright and dim pull opposite ways,
        // so such text is bold in its plain color, and the renderer
        // dims that.
        let bold = cell.flags.contains(Flags::BOLD);
        let dim = cell.flags.contains(Flags::DIM);
        let fg = if bold && !dim && self.theme.bold_is_bright {
            self.convert_color(brightened(cell.fg))
        } else {
            self.convert_color(cell.fg)
        };
        let bg = self.convert_color(cell.bg);
        // Reversed text (SGR 7): the text takes the background's
        // color and the background the text's. Status lines in
        // `less` and `man`, the chosen row of a menu.
        if cell.flags.contains(Flags::INVERSE) {
            (bg, fg)
        } else {
            (fg, bg)
        }
    }

    /// Convert an alacritty color to our Color type.
    pub(super) fn convert_color(&self, color: vte::ansi::Color) -> Color {
        match color {
            vte::ansi::Color::Named(named) => self.named_color(named),
            vte::ansi::Color::Spec(rgb) => Color::from_rgb(rgb.r, rgb.g, rgb.b),
            vte::ansi::Color::Indexed(idx) => self.indexed_color(idx),
        }
    }

    /// Map named ANSI colors through the resolved theme.
    pub(super) const fn named_color(&self, color: vte::ansi::NamedColor) -> Color {
        use alacritty_terminal::vte::ansi::NamedColor;
        let t = &self.theme;
        match color {
            NamedColor::Black => t.ansi(0),
            NamedColor::Red => t.ansi(1),
            NamedColor::Green => t.ansi(2),
            NamedColor::Yellow => t.ansi(3),
            NamedColor::Blue => t.ansi(4),
            NamedColor::Magenta => t.ansi(5),
            NamedColor::Cyan => t.ansi(6),
            NamedColor::White => t.ansi(7),
            NamedColor::BrightBlack => t.ansi(8),
            NamedColor::BrightRed => t.ansi(9),
            NamedColor::BrightGreen => t.ansi(10),
            NamedColor::BrightYellow => t.ansi(11),
            NamedColor::BrightBlue => t.ansi(12),
            NamedColor::BrightMagenta => t.ansi(13),
            NamedColor::BrightCyan => t.ansi(14),
            NamedColor::BrightWhite => t.ansi(15),
            #[expect(
                clippy::match_same_arms,
                reason = "`Foreground` is the foreground by meaning; the wildcard is the fallback for names the theme has no slot for"
            )]
            NamedColor::Foreground => t.foreground,
            NamedColor::Background => t.background,
            NamedColor::Cursor => t.cursor,
            _ => t.foreground,
        }
    }

    /// Map 256-color index to RGB.
    pub(super) fn indexed_color(&self, idx: u8) -> Color {
        match idx {
            // Standard colors: the theme's sixteen, in this order
            // (the same slots `named_color` gives their names).
            0..=15 => self.theme.ansi(usize::from(idx)),
            16..=231 => {
                // 216-color cube
                let idx = idx - 16;
                let r = (idx / 36) * 51;
                let g = ((idx % 36) / 6) * 51;
                let b = (idx % 6) * 51;
                Color::from_rgb(r, g, b)
            }
            232..=255 => {
                // Grayscale ramp
                let gray = 8 + (idx - 232) * 10;
                Color::from_rgb(gray, gray, gray)
            }
        }
    }
}

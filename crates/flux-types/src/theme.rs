//! Resolved terminal color theme — plain data, no TOML/config logic.
//!
//! This is the *resolved* form: every color already parsed and
//! validated. Config parsing (and later, the F16 theme system with
//! named theme files) constructs one of these and hands it to
//! `flux-terminal`. `Default` is Tokyo Night Storm — the palette Flux
//! shipped with from day one.

mod shade;
#[cfg(test)]
mod tests;
mod ui;

pub use shade::{contrast, dimmed, is_light, tinted};
pub use ui::UiColors;

use crate::Color;
use shade::blend;

/// A color theme with every color settled: the base palette, the
/// block tints and the chrome.
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedTheme {
    /// ANSI colors 0–15: black, red, green, yellow, blue, magenta,
    /// cyan, white, then the bright variants in the same order.
    pub ansi: [Color; 16],
    /// Default text color, for cells that name no color of their own.
    pub foreground: Color,
    /// Default background color, for cells that name none.
    pub background: Color,
    /// The cursor color the theme names. `ui.cursor` starts as this.
    pub cursor: Color,
    /// Background tint for a completed command's header rows (prompt +
    /// echo) in the semantic stream. Derived from `background` unless
    /// the config sets it.
    pub block_header: Color,
    /// Header tint for a command that exited nonzero. Derived from
    /// `block_header` and the red ANSI slot.
    pub block_failed: Color,
    /// Every chrome color (input bar, tabs, popups, …). Derived from
    /// the base palette; each slot overridable via `[theme.ui]`.
    pub ui: UiColors,
    /// Draw bold text in the bright variant of its color, as iTerm
    /// and Terminal.app do: bold blue is drawn in bright blue. Only
    /// the eight plain colors have a bright variant; a color given
    /// by number above 15 or as RGB is left alone.
    pub bold_is_bright: bool,
}

impl ResolvedTheme {
    /// ANSI palette lookup for indices 0–15.
    #[must_use]
    #[expect(
        clippy::indexing_slicing,
        reason = "`idx & 0xf` is 15 at most, and the palette holds 16 colors"
    )]
    pub const fn ansi(&self, idx: usize) -> Color {
        self.ansi[idx & 0xf]
    }

    /// The default header tint for a background: nudged a step toward
    /// the foreground so it reads as "a shade lighter" on dark themes
    /// and "a shade darker" on light ones.
    #[must_use]
    pub fn derive_block_header(background: Color, foreground: Color) -> Color {
        blend(background, foreground, 0.08)
    }

    /// The default failed-header tint: the header tint with a little of
    /// the theme's red in it.
    #[must_use]
    pub fn derive_block_failed(block_header: Color, red: Color) -> Color {
        blend(block_header, red, 0.22)
    }

    /// Recompute the derived block colors from the current base colors.
    /// Config resolution calls this after applying overrides to
    /// `background` / `foreground` / `red`, then applies any explicit
    /// `block_header` on top.
    pub fn rederive_block_colors(&mut self) {
        self.block_header = Self::derive_block_header(self.background, self.foreground);
        self.block_failed = Self::derive_block_failed(self.block_header, self.ansi(1));
    }

    /// A theme from its base colors alone: the block tints and all
    /// the chrome are worked out from them ([`UiColors::from_palette`]).
    #[must_use]
    pub fn from_base(
        ansi: [Color; 16],
        foreground: Color,
        background: Color,
        cursor: Color,
    ) -> Self {
        let mut theme = Self {
            ansi,
            foreground,
            background,
            cursor,
            block_header: Color::default(),
            block_failed: Color::default(),
            ui: UiColors::from_palette(&ansi, foreground, background, cursor),
            bold_is_bright: true,
        };
        theme.rederive_block_colors();
        theme
    }

    /// Recompute the chrome palette from the current base colors.
    pub fn rederive_ui(&mut self) {
        self.ui = UiColors::derive(&self.ansi, self.foreground, self.background, self.cursor);
    }
}

impl Default for ResolvedTheme {
    fn default() -> Self {
        #[expect(
            clippy::expect_used,
            reason = "every color given to `hex` is a literal in this body, and the tests build this theme"
        )]
        let hex = |s: &str| Color::from_hex(s).expect("built-in palette hex is valid");
        let mut theme = Self {
            // Tokyo Night Storm
            ansi: [
                hex("#414868"), // black
                hex("#f7768e"), // red
                hex("#73daca"), // green
                hex("#e0af68"), // yellow
                hex("#7aa2f7"), // blue
                hex("#bb9af7"), // magenta
                hex("#7dcfff"), // cyan
                hex("#c0caf5"), // white
                hex("#6a7799"), // bright black
                hex("#ff99a8"), // bright red
                hex("#b8e986"), // bright green
                hex("#f4cc70"), // bright yellow
                hex("#9cc1ff"), // bright blue
                hex("#d6b3ff"), // bright magenta
                hex("#a3e6ff"), // bright cyan
                hex("#e0e6ff"), // bright white
            ],
            foreground: hex("#c0caf5"),
            background: hex("#24283b"),
            cursor: hex("#c0caf5"),
            block_header: Color::default(),
            block_failed: Color::default(),
            ui: UiColors::derive(
                &[Color::default(); 16],
                Color::default(),
                Color::default(),
                Color::default(),
            ),
            bold_is_bright: true,
        };
        theme.rederive_block_colors();
        theme.rederive_ui();
        theme
    }
}

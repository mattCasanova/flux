//! Resolved terminal color theme — plain data, no TOML/config logic.
//!
//! This is the *resolved* form: every color already parsed and
//! validated. Config parsing (and later, the F16 theme system with
//! named theme files) constructs one of these and hands it to
//! `flux-terminal`. `Default` is Tokyo Night Storm — the palette Flux
//! shipped with from day one.

use crate::Color;

/// Every chrome color the renderer paints, resolved.
///
/// One field per knob, so a config key (or, later, a theme-editing
/// UI) can override each individually. Defaults derive from the base palette
/// where a relationship is natural (accent = blue, dim = bright
/// black) and are fixed values matching the shipped look otherwise.
/// Alpha matters on the blend tints (selection, search) and the
/// scrollbar.
#[derive(Debug, Clone, PartialEq)]
pub struct UiColors {
    /// The one accent: prompt ❯, focused tab text, pane accent,
    /// sticky-header marker.
    pub accent: Color,
    /// Thin rules: input-bar divider, tab separators, split dividers.
    pub divider: Color,
    /// Shell cursor block (raw/passthrough modes) and the input bar's
    /// block cursor.
    pub cursor: Color,
    /// Glyph color drawn INSIDE the cursor block.
    pub cursor_text: Color,
    /// Selection tint blended over cell backgrounds (alpha applies).
    pub selection: Color,
    /// Whole-block highlight when a block is selected (click or the
    /// block-step keys). Alpha applies.
    pub block_selected: Color,
    /// Search match tint (alpha applies).
    pub search_match: Color,
    /// Focused search match tint (alpha applies).
    pub search_focus: Color,
    /// The scrollbar's thumb (alpha applies).
    pub scrollbar_thumb: Color,
    /// The track the scrollbar's thumb runs in (alpha applies).
    pub scrollbar_track: Color,
    /// Sidebar panel background (the `tab_*` names predate the
    /// sidebar; they style it now).
    pub tab_bg: Color,
    /// Titles and icons of the sidebar's tabs, other than the focused one.
    pub tab_text: Color,
    /// Background of the focused tab's row in the sidebar.
    pub tab_focused_bg: Color,
    /// Title and icon of the focused tab.
    pub tab_focused_text: Color,
    /// Running-command indicator dot in the sidebar.
    pub sidebar_running: Color,
    /// Sidebar dot: a command finished in a tab you were not looking at.
    pub sidebar_finished: Color,
    /// Sidebar dot: that command failed.
    pub sidebar_failed: Color,
    /// Sidebar dot: a program in a background tab rang the bell.
    pub sidebar_bell: Color,
    /// The program has stopped to ask the person something.
    pub sidebar_blocked: Color,
    /// Custom titlebar strip (macOS unified chrome). Defaults to the
    /// main terminal background so the window reads as one surface.
    pub titlebar_bg: Color,
    /// Input bar text (focused pane).
    pub input_text: Color,
    /// Input bar text on unfocused panes; also secondary UI text.
    pub input_dim: Color,
    /// Background of floating panels: the completion popup, menus,
    /// overlays and their controls.
    pub popup_bg: Color,
    /// Background of the chosen row in a popup or menu; also of an
    /// info notice and a state chip.
    pub popup_selected_bg: Color,
    /// Text on `popup_selected_bg`: the chosen row of a menu, a
    /// passing notice, a state chip.
    pub popup_selected_text: Color,
    /// A directory's name and icon in the completion popup.
    pub popup_directory: Color,
    /// A file's name and icon in the completion popup; anything
    /// that is not a directory or a symlink is drawn this way too.
    pub popup_file: Color,
    /// A symlink's name and icon in the completion popup.
    pub popup_symlink: Color,
    /// Background of a warning notice.
    pub notice_bg: Color,
    /// Text of a warning notice.
    pub notice_text: Color,
    /// Background of the floating block header.
    pub sticky_bg: Color,
    /// Background of the floating block header when the command failed.
    pub sticky_failed_bg: Color,
    /// Text of the floating block header.
    pub sticky_text: Color,
    /// Text of the floating block header when the command failed.
    pub sticky_failed_text: Color,
    /// The border drawn around the focused pane when there is more
    /// than one.
    pub pane_accent: Color,
    /// The rules above and below the input box, and its `❯`.
    pub input_rule: Color,
    /// The input box's `❯`. Takes `accent` unless the theme sets it.
    pub input_prompt: Color,
}

impl UiColors {
    /// Derive the full chrome palette from the base theme. Called
    /// after base-color overrides so a custom background/blue flows
    /// into the chrome automatically; individual `[theme.ui]` keys
    /// then override single slots.
    #[must_use]
    #[expect(
        clippy::missing_panics_doc,
        reason = "the only `expect` parses hex colors written in this body; none comes from the caller"
    )]
    pub fn derive(ansi: &[Color; 16], foreground: Color, background: Color, cursor: Color) -> Self {
        #[expect(
            clippy::expect_used,
            reason = "every color given to `hex` is a literal in this body, and the tests build this palette"
        )]
        let hex = |s: &str| Color::from_hex(s).expect("built-in ui hex is valid");
        let accent = ansi[4];
        Self {
            accent,
            divider: hex("#4d5473"),
            cursor,
            cursor_text: background,
            selection: with_alpha(accent, 0.30),
            block_selected: with_alpha(accent, 0.20),
            search_match: with_alpha(ansi[3], 0.35),
            search_focus: with_alpha(hex("#ff9e64"), 0.65),
            scrollbar_thumb: Color::new(0.60, 0.65, 0.80, 0.55),
            scrollbar_track: Color::new(0.60, 0.65, 0.80, 0.10),
            tab_bg: Color::new(0.10, 0.11, 0.17, 1.0),
            tab_text: Color::new(0.55, 0.60, 0.75, 1.0),
            tab_focused_bg: Color::new(0.16, 0.18, 0.28, 1.0),
            tab_focused_text: accent,
            sidebar_running: ansi[2],
            sidebar_finished: accent,
            sidebar_failed: ansi[1],
            sidebar_bell: ansi[3],
            sidebar_blocked: ansi[5],
            titlebar_bg: background,
            input_text: foreground,
            input_dim: ansi[8],
            popup_bg: hex("#1f2335"),
            popup_selected_bg: hex("#3b4261"),
            popup_selected_text: foreground,
            popup_directory: accent,
            popup_file: foreground,
            popup_symlink: ansi[5],
            notice_bg: hex("#3b2f2f"),
            notice_text: ansi[1],
            sticky_bg: Color::new(0.14, 0.16, 0.26, 0.96),
            sticky_failed_bg: Color::new(0.30, 0.16, 0.20, 0.96),
            sticky_text: Color::new(0.75, 0.79, 0.96, 1.0),
            sticky_failed_text: Color::new(0.97, 0.46, 0.56, 1.0),
            pane_accent: with_alpha(accent, 0.9),
            input_rule: hex("#4d5473"),
            input_prompt: accent,
        }
    }

    /// The chrome for any palette, light or dark, worked out from the
    /// palette alone: each slot is the background shaded toward the
    /// foreground or toward black, or one of the sixteen colors. A
    /// theme that names only its base colors gets chrome that sits
    /// with them; a theme file may then set any slot itself.
    ///
    /// ([`Self::derive`] is the older rule: it carries fixed colors
    /// taken from Tokyo Night Storm, and is kept for colors set in
    /// `config.toml` so that those configs look as they always did.)
    #[must_use]
    pub fn from_palette(
        ansi: &[Color; 16],
        foreground: Color,
        background: Color,
        cursor: Color,
    ) -> Self {
        // Text is held to a least contrast against the surface it
        // sits on: a palette whose own text or accent is soft would
        // otherwise give chrome too faint to read.
        const DIM: f32 = 3.0;
        const PLAIN: f32 = 4.5;
        let black = Color::new(0.0, 0.0, 0.0, 1.0);
        let white = Color::new(1.0, 1.0, 1.0, 1.0);
        let toward_text = |amount: f32| blend(background, foreground, amount);
        // A recessed surface: darker than the background, by more on
        // a dark theme, where a small step would not be seen. Where
        // darker cannot be told from the background (a black or
        // near-black one), lighter instead: a surface must always
        // stand apart from the window it sits in.
        let dark = luminance(background) < 0.5;
        let recessed = |amount: f32| {
            let darker = blend(background, black, if dark { amount } else { amount * 0.3 });
            if contrast(darker, background) >= 1.06 {
                return darker;
            }
            let mut lighter = darker;
            for step in 1..=20 {
                lighter = blend(background, white, crate::num::f32_from_i32(step) * 0.01);
                if contrast(lighter, background) >= 1.06 {
                    break;
                }
            }
            lighter
        };
        let (accent, red) = (ansi[4], ansi[1]);
        let tab_bg = recessed(0.28);
        let popup_bg = recessed(0.18);
        let tab_focused_bg = toward_text(0.10);
        let notice_bg = blend(background, red, 0.18);
        let sticky_bg = with_alpha(toward_text(0.10), 0.96);
        let sticky_failed_bg = with_alpha(blend(sticky_bg, red, 0.22), 0.96);
        Self {
            accent,
            divider: toward_text(0.22),
            cursor,
            cursor_text: background,
            selection: with_alpha(accent, 0.30),
            block_selected: with_alpha(accent, 0.20),
            search_match: with_alpha(ansi[3], 0.35),
            search_focus: with_alpha(ansi[3], 0.70),
            scrollbar_thumb: with_alpha(foreground, 0.45),
            scrollbar_track: with_alpha(foreground, 0.10),
            tab_bg,
            tab_text: readable(toward_text(0.60), tab_bg, DIM),
            tab_focused_bg,
            tab_focused_text: readable(accent, tab_focused_bg, DIM),
            sidebar_running: ansi[2],
            sidebar_finished: accent,
            sidebar_failed: red,
            sidebar_bell: ansi[3],
            sidebar_blocked: ansi[5],
            titlebar_bg: background,
            input_text: foreground,
            input_dim: readable(toward_text(0.45), background, DIM),
            popup_bg,
            popup_selected_bg: toward_text(0.20),
            popup_selected_text: foreground,
            popup_directory: readable(accent, popup_bg, DIM),
            popup_file: foreground,
            popup_symlink: readable(ansi[5], popup_bg, DIM),
            notice_bg,
            notice_text: readable(red, notice_bg, PLAIN),
            sticky_bg,
            sticky_failed_bg,
            sticky_text: foreground,
            sticky_failed_text: readable(red, sticky_failed_bg, PLAIN),
            pane_accent: with_alpha(accent, 0.9),
            input_rule: toward_text(0.22),
            input_prompt: accent,
        }
    }

    /// Slots that take their color from another unless set
    /// themselves: (the slot, the one it follows).
    pub const FOLLOWS: [(&'static str, &'static str); 3] = [
        ("input_rule", "divider"),
        ("input_prompt", "accent"),
        ("popup_selected_text", "input_text"),
    ];

    /// After a theme's own `[ui]` keys are applied: a slot that
    /// follows another takes that one's color, unless the theme set
    /// it too. So a theme that sets `accent` and has never heard of
    /// `input_prompt` still gets its accent on the prompt mark.
    pub fn follow(&mut self, set: impl Fn(&str) -> bool) {
        for (slot, leader) in Self::FOLLOWS {
            if set(leader)
                && !set(slot)
                && let Some(color) = self.get_by_name(leader)
            {
                self.set_by_name(slot, color);
            }
        }
    }

    /// The name of every slot, as a theme file spells it.
    pub const NAMES: [&'static str; 37] = [
        "accent",
        "divider",
        "cursor",
        "cursor_text",
        "selection",
        "block_selected",
        "search_match",
        "search_focus",
        "scrollbar_thumb",
        "scrollbar_track",
        "tab_bg",
        "tab_text",
        "tab_focused_bg",
        "tab_focused_text",
        "sidebar_running",
        "sidebar_finished",
        "sidebar_failed",
        "sidebar_bell",
        "sidebar_blocked",
        "titlebar_bg",
        "input_text",
        "input_dim",
        "popup_bg",
        "popup_selected_bg",
        "popup_selected_text",
        "popup_directory",
        "popup_file",
        "popup_symlink",
        "notice_bg",
        "notice_text",
        "sticky_bg",
        "sticky_failed_bg",
        "sticky_text",
        "sticky_failed_text",
        "pane_accent",
        "input_rule",
        "input_prompt",
    ];

    /// Override one slot by its config key name. Unknown names return
    /// false so the caller can warn.
    pub fn set_by_name(&mut self, name: &str, color: Color) -> bool {
        match self.slot_mut(name) {
            Some(slot) => {
                *slot = color;
                true
            }
            None => false,
        }
    }

    /// The color in the slot with this config key name, if there is
    /// such a slot.
    #[must_use]
    pub fn get_by_name(&self, name: &str) -> Option<Color> {
        self.clone().slot_mut(name).map(|slot| *slot)
    }

    fn slot_mut(&mut self, name: &str) -> Option<&mut Color> {
        let slot = match name {
            "accent" => &mut self.accent,
            "divider" => &mut self.divider,
            "cursor" => &mut self.cursor,
            "cursor_text" => &mut self.cursor_text,
            "selection" => &mut self.selection,
            "block_selected" => &mut self.block_selected,
            "search_match" => &mut self.search_match,
            "search_focus" => &mut self.search_focus,
            "scrollbar_thumb" => &mut self.scrollbar_thumb,
            "scrollbar_track" => &mut self.scrollbar_track,
            "tab_bg" => &mut self.tab_bg,
            "tab_text" => &mut self.tab_text,
            "tab_focused_bg" => &mut self.tab_focused_bg,
            "tab_focused_text" => &mut self.tab_focused_text,
            "sidebar_running" => &mut self.sidebar_running,
            "sidebar_finished" => &mut self.sidebar_finished,
            "sidebar_failed" => &mut self.sidebar_failed,
            "sidebar_bell" => &mut self.sidebar_bell,
            "sidebar_blocked" => &mut self.sidebar_blocked,
            "titlebar_bg" => &mut self.titlebar_bg,
            "input_text" => &mut self.input_text,
            "input_dim" => &mut self.input_dim,
            "popup_bg" => &mut self.popup_bg,
            "popup_selected_bg" => &mut self.popup_selected_bg,
            "popup_selected_text" => &mut self.popup_selected_text,
            "popup_directory" => &mut self.popup_directory,
            "popup_file" => &mut self.popup_file,
            "popup_symlink" => &mut self.popup_symlink,
            "notice_bg" => &mut self.notice_bg,
            "notice_text" => &mut self.notice_text,
            "sticky_bg" => &mut self.sticky_bg,
            "sticky_failed_bg" => &mut self.sticky_failed_bg,
            "sticky_text" => &mut self.sticky_text,
            "sticky_failed_text" => &mut self.sticky_failed_text,
            "pane_accent" => &mut self.pane_accent,
            "input_rule" => &mut self.input_rule,
            "input_prompt" => &mut self.input_prompt,
            _ => return None,
        };
        Some(slot)
    }
}

const fn with_alpha(color: Color, alpha: f32) -> Color {
    Color::new(color.r, color.g, color.b, alpha)
}

/// How light a color looks, from 0 (black) to 1 (white). A quick
/// measure on the stored values, good for telling light from dark.
fn luminance(color: Color) -> f32 {
    0.2126 * color.r + 0.7152 * color.g + 0.0722 * color.b
}

/// The contrast between two colors as WCAG measures it: 1 for the
/// same color, 21 for black on white. About 3 is the least for large
/// or dim text, 4.5 for body text.
#[must_use]
pub fn contrast(a: Color, b: Color) -> f32 {
    fn linear(channel: f32) -> f32 {
        if channel <= 0.04045 {
            channel / 12.92
        } else {
            ((channel + 0.055) / 1.055).powf(2.4)
        }
    }
    fn light(color: Color) -> f32 {
        0.2126 * linear(color.r) + 0.7152 * linear(color.g) + 0.0722 * linear(color.b)
    }
    let (a, b) = (light(a), light(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// `text`, moved toward black or white (whichever stands out more on
/// `surface`) by the least that gives it `least` contrast there.
/// Unchanged when it has that already.
fn readable(text: Color, surface: Color, least: f32) -> Color {
    let black = Color::new(0.0, 0.0, 0.0, 1.0);
    let white = Color::new(1.0, 1.0, 1.0, 1.0);
    let surface = Color::new(surface.r, surface.g, surface.b, 1.0);
    let end = if contrast(black, surface) > contrast(white, surface) {
        black
    } else {
        white
    };
    let mut result = text;
    for step in 0..=20 {
        result = blend(text, end, crate::num::f32_from_i32(step) / 20.0);
        if contrast(result, surface) >= least {
            break;
        }
    }
    Color::new(result.r, result.g, result.b, text.a)
}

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

/// Opaque source-over blend: `base` with `amount` of `tint` on top.
fn blend(base: Color, tint: Color, amount: f32) -> Color {
    Color::new(
        base.r + (tint.r - base.r) * amount,
        base.g + (tint.g - base.g) * amount,
        base.b + (tint.b - base.b) * amount,
        1.0,
    )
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

#[cfg(test)]
mod tests {
    /// A theme that sets `accent` and `divider` and knows nothing of
    /// the input box's own slots still colors the box with them; one
    /// that sets the box's slots keeps those.
    #[test]
    fn slots_that_follow_take_their_leaders_override() {
        let red = Color::new(1.0, 0.0, 0.0, 1.0);
        let green = Color::new(0.0, 1.0, 0.0, 1.0);
        let mut ui = ResolvedTheme::default().ui;
        let was = ui.input_rule;
        ui.set_by_name("accent", red);
        ui.follow(|name| name == "accent");
        assert_eq!(ui.input_prompt, red);
        assert_eq!(ui.input_rule, was, "divider was not set");

        ui.set_by_name("input_prompt", green);
        ui.follow(|name| name == "accent" || name == "input_prompt");
        assert_eq!(ui.input_prompt, green, "its own word wins");
    }

    use super::*;

    #[test]
    fn every_named_slot_can_be_set_and_none_is_missing_from_the_list() {
        let mut ui = ResolvedTheme::default().ui;
        let marker = Color::new(0.25, 0.5, 0.75, 1.0);
        for name in UiColors::NAMES {
            assert!(ui.set_by_name(name, marker), "{name} is not a slot");
        }
        // Every slot was reached: none still holds its old color.
        let all_marker = UiColors {
            accent: marker,
            divider: marker,
            cursor: marker,
            cursor_text: marker,
            selection: marker,
            block_selected: marker,
            search_match: marker,
            search_focus: marker,
            scrollbar_thumb: marker,
            scrollbar_track: marker,
            tab_bg: marker,
            tab_text: marker,
            tab_focused_bg: marker,
            tab_focused_text: marker,
            sidebar_running: marker,
            sidebar_finished: marker,
            sidebar_failed: marker,
            sidebar_bell: marker,
            sidebar_blocked: marker,
            titlebar_bg: marker,
            input_text: marker,
            input_dim: marker,
            popup_bg: marker,
            popup_selected_bg: marker,
            popup_selected_text: marker,
            popup_directory: marker,
            popup_file: marker,
            popup_symlink: marker,
            notice_bg: marker,
            notice_text: marker,
            sticky_bg: marker,
            sticky_failed_bg: marker,
            sticky_text: marker,
            sticky_failed_text: marker,
            pane_accent: marker,
            input_rule: marker,
            input_prompt: marker,
        };
        assert_eq!(ui, all_marker);
        assert!(!ui.set_by_name("no_such_slot", marker));
    }

    /// Chrome worked out from a palette keeps its text readable on
    /// its own surfaces, on a light theme as on a dark one.
    #[test]
    fn chrome_from_a_palette_stays_readable_light_or_dark() {
        let gray = |v: f32| Color::new(v, v, v, 1.0);
        for (background, foreground) in [(gray(0.1), gray(0.9)), (gray(0.95), gray(0.2))] {
            let mut ansi = [gray(0.5); 16];
            ansi[1] = Color::new(0.9, 0.2, 0.3, 1.0);
            ansi[4] = Color::new(0.3, 0.5, 0.9, 1.0);
            let ui = UiColors::from_palette(&ansi, foreground, background, foreground);
            let apart = |a: Color, b: Color| (luminance(a) - luminance(b)).abs();
            assert!(apart(ui.tab_text, ui.tab_bg) > 0.3, "sidebar text");
            assert!(apart(ui.input_text, background) > 0.5, "input text");
            assert!(apart(ui.popup_file, ui.popup_bg) > 0.5, "menu text");
            assert!(
                apart(ui.sticky_text, ui.sticky_bg) > 0.5,
                "sticky header text"
            );
            assert!(apart(ui.divider, background) > 0.05, "dividers can be seen");
            assert!(
                apart(ui.tab_bg, background) > 0.01,
                "the sidebar is a surface of its own"
            );
        }
    }

    /// A palette with soft text of its own (a blue on pale gray, as
    /// in a light Tokyo Night) still gets chrome that can be read,
    /// and a pure black background still gets surfaces that can be
    /// told from it.
    #[test]
    fn soft_palettes_and_black_backgrounds_still_get_usable_chrome() {
        let hex = |s: &str| Color::from_hex(s).unwrap();
        let mut ansi = [hex("#808080"); 16];
        ansi[1] = hex("#f52a65");
        ansi[4] = hex("#2e7de9");
        let (background, foreground) = (hex("#e1e2e7"), hex("#3760bf"));
        let ui = UiColors::from_palette(&ansi, foreground, background, foreground);
        assert!(contrast(ui.tab_text, ui.tab_bg) >= 3.0);
        assert!(contrast(ui.input_dim, background) >= 3.0);
        assert!(contrast(ui.tab_focused_text, ui.tab_focused_bg) >= 3.0);
        assert!(contrast(ui.notice_text, ui.notice_bg) >= 4.5);
        assert!(contrast(ui.sticky_failed_text, ui.sticky_failed_bg) >= 4.5);

        assert!(contrast(ui.popup_directory, ui.popup_bg) >= 3.0);
        assert!(contrast(ui.popup_symlink, ui.popup_bg) >= 3.0);

        // Black, and the dark grays just above it, where a darker
        // surface cannot be seen: the sidebar and menus still stand
        // apart from the window.
        for background in ["#000000", "#050505", "#080808", "#0d1117", "#101010"] {
            let background = hex(background);
            let ui = UiColors::from_palette(&ansi, hex("#ffffff"), background, hex("#ffffff"));
            for (surface, what) in [(ui.tab_bg, "sidebar"), (ui.popup_bg, "menu")] {
                let apart = contrast(surface, background);
                assert!(apart >= 1.06, "{what} on {background:?}: {apart}");
            }
            assert!(contrast(ui.tab_text, ui.tab_bg) >= 3.0);
        }
    }

    #[test]
    #[expect(
        clippy::float_cmp,
        reason = "contrast must be the very same number whichever color comes first"
    )]
    fn contrast_is_the_wcag_measure() {
        let black = Color::new(0.0, 0.0, 0.0, 1.0);
        let white = Color::new(1.0, 1.0, 1.0, 1.0);
        assert!((contrast(black, white) - 21.0).abs() < 0.01);
        assert!((contrast(white, white) - 1.0).abs() < 0.001);
        assert_eq!(contrast(black, white), contrast(white, black));
    }
}

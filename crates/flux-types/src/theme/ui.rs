//! The chrome colors: one slot per thing the renderer paints, and the
//! two rules that work them out from a base palette.

mod slots;

use super::shade::{blend, readable, recessed, tinted, with_alpha};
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
    /// The window's padding while the view is scrolled up into
    /// history, when the config asks for the theme's tint
    /// (`[scrollback] scrolled_background = "theme"`).
    pub scrolled_bg: Color,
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
            scrolled_bg: scrolled(background, foreground),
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
        let toward_text = |amount: f32| blend(background, foreground, amount);
        let (accent, red) = (ansi[4], ansi[1]);
        let tab_bg = recessed(background, 0.28);
        let popup_bg = recessed(background, 0.18);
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
            scrolled_bg: scrolled(background, foreground),
        }
    }

    /// The outline of the open group's box on the sidebar: the
    /// divider, moved toward black or white the least, to a twentieth
    /// of the way, that gives it 1.3 contrast on the sidebar
    /// (`tab_bg`) and on the box's fill (`tab_focused_bg` laid over
    /// the sidebar at `fill` of its strength). A divider that has that
    /// already is the outline as it is. Worked out from the colors in
    /// force, so it follows a theme's own; it is not a color a theme
    /// sets.
    ///
    /// It is moved for the fill, then for the sidebar; the second move
    /// can carry it back across the fill (a divider darker than both
    /// on a dark theme), and a second time round takes it on past.
    /// Where the two would send it opposite ways (one lighter than a
    /// middle gray, the other darker) no move is seen on both: it is
    /// then the end the sidebar takes, which a fill as faint as the
    /// box's is seen on too.
    #[must_use]
    pub fn sidebar_box_outline(&self, fill: f32) -> Color {
        const SEEN: f32 = 1.3;
        let tint = self.tab_focused_bg;
        let tint = Color::new(tint.r, tint.g, tint.b, tint.a * fill);
        let surfaces = [tinted(self.tab_bg, tint), self.tab_bg];
        let round = |line: Color| {
            surfaces
                .iter()
                .fold(line, |line, surface| readable(line, *surface, SEEN))
        };
        let line = round(round(self.divider));
        if round(line) == line {
            return line;
        }
        // Asked for more than any two colors have, `readable` goes
        // all the way.
        readable(line, self.tab_bg, 21.0)
    }
}

/// How far toward the text the scrolled tint moves the background.
const SCROLLED: f32 = 0.08;

/// The padding's tint while the view is scrolled up: the background
/// moved a little toward the text, so it is told from the background
/// and stays fainter than a selection.
fn scrolled(background: Color, foreground: Color) -> Color {
    blend(background, foreground, SCROLLED)
}

#[cfg(test)]
mod tests {
    use super::super::shade::{contrast, luminance};
    use super::*;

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

    fn gray(v: f32) -> Color {
        Color::new(v, v, v, 1.0)
    }

    /// The tint while scrolled up is the background moved 8% toward
    /// the text, by either rule, on a dark theme and a light one: told
    /// from the background, and short of a selection's strength.
    #[test]
    fn the_scrolled_tint_is_the_background_a_little_toward_the_text() {
        let ansi = [gray(0.5); 16];
        for (background, text, want) in [(0.1, 0.9, 0.164), (0.95, 0.2, 0.89)] {
            let (background, text) = (gray(background), gray(text));
            for ui in [
                UiColors::from_palette(&ansi, text, background, text),
                UiColors::derive(&ansi, text, background, text),
            ] {
                let tint = ui.scrolled_bg;
                let near = [tint.r, tint.g, tint.b, tint.a]
                    .into_iter()
                    .zip([want, want, want, 1.0])
                    .all(|(got, want)| (got - want).abs() < 1e-6);
                assert!(near, "{tint:?}, not a gray of {want}");
                let apart = contrast(tint, background);
                assert!((1.1..1.3).contains(&apart), "{apart}");
            }
        }
    }

    /// Gray chrome with this divider, sidebar and focused row.
    fn sidebar(divider: f32, ground: f32, focused: f32) -> UiColors {
        let ansi = [gray(0.5); 16];
        let mut ui = UiColors::from_palette(&ansi, gray(0.9), gray(0.1), gray(0.9));
        (ui.divider, ui.tab_bg, ui.tab_focused_bg) = (gray(divider), gray(ground), gray(focused));
        ui
    }

    /// `line` has 1.3 contrast on each of `surfaces`.
    fn seen(line: Color, surfaces: [Color; 2]) -> bool {
        surfaces
            .iter()
            .all(|surface| contrast(line, *surface) >= 1.3)
    }

    /// The box's outline is the divider where that is seen on the
    /// box's fill and on the sidebar. Where it is not, it is moved
    /// toward black or white until it is seen on both, and no more
    /// than a twentieth of the way past where it first would be: where
    /// only the fill needs it, where the divider lies between the
    /// two, where the sidebar is the fainter, on a light sidebar, and
    /// where the move for the sidebar carries it back across the fill.
    #[test]
    fn the_boxs_outline_is_the_divider_moved_the_least_that_is_seen() {
        let ui = sidebar(0.4, 0.1, 0.3);
        assert_eq!(ui.sidebar_box_outline(0.25), ui.divider, "seen already");

        // (divider, sidebar, focused row, the end it goes toward)
        let cases = [
            (0.2, 0.1, 0.5, 1.0),
            (0.2, 0.16, 0.4, 1.0),
            (0.2, 0.18, 0.0, 1.0),
            (0.75, 0.85, 0.25, 0.0),
            (0.22, 0.25, 0.65, 1.0),
        ];
        for (divider, ground, focused, end) in cases {
            let ui = sidebar(divider, ground, focused);
            let surfaces = [gray(ground + (focused - ground) * 0.25), gray(ground)];
            assert!(!seen(ui.divider, surfaces), "{divider} is seen already");
            let line = ui.sidebar_box_outline(0.25);
            assert!(seen(line, surfaces), "{divider} on {ground}: {line:?}");
            // How far toward `end` it has gone, and how far it must, to
            // a thousandth.
            let gone = (line.r - divider) / (end - divider);
            let must = (1..=1000)
                .map(|step| crate::num::f32_from_i32(step) / 1000.0)
                .find(|far| seen(gray(divider + (end - divider) * far), surfaces))
                .expect("white or black is seen");
            assert!(
                gone >= must - 0.001 && gone < must + 0.05,
                "{divider} on {ground}: {gone}, where {must} is enough"
            );
        }
    }

    /// Held once to the fill and then to the sidebar, a divider darker
    /// than both on a dark theme is carried back across the fill; it
    /// is taken on past it. A sidebar just darker than a middle gray
    /// under a fill just lighter would send it opposite ways, and no
    /// move is seen on both: it is the end the sidebar takes.
    #[test]
    fn the_boxs_outline_is_seen_on_both_where_one_move_undoes_the_other() {
        let ui = sidebar(0.22, 0.25, 0.65);
        let surfaces = [gray(0.35), gray(0.25)];
        let once = readable(readable(ui.divider, surfaces[0], 1.3), surfaces[1], 1.3);
        assert!(contrast(once, surfaces[0]) < 1.3, "once round, back under");
        assert!(seen(ui.sidebar_box_outline(0.25), surfaces));

        let ui = sidebar(0.45, 0.44, 0.55);
        let surfaces = [tinted(gray(0.44), with_alpha(gray(0.55), 0.25)), gray(0.44)];
        let line = ui.sidebar_box_outline(0.25);
        assert!(seen(line, surfaces), "{line:?}");
        assert!(
            line.r > 0.999 && line.g > 0.999 && line.b > 0.999,
            "{line:?}"
        );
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
}

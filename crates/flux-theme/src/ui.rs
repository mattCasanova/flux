use flux_color::Color;

use crate::constants::{
    BLOCK_SELECTED_ALPHA, BLUE, CYAN, DIM_CONTRAST, DIVIDER_SHARE, FOCUSED_TAB_SHARE, FOLLOWS,
    GREEN, INPUT_DIM_SHARE, MAGENTA, NOTICE_SHARE, PANE_ACCENT_ALPHA, PLAIN_CONTRAST, POPUP_DEPTH,
    POPUP_SELECTED_SHARE, RED, SCROLLBAR_THUMB_ALPHA, SCROLLBAR_TRACK_ALPHA, SEARCH_FOCUS_ALPHA,
    SEARCH_MATCH_ALPHA, SELECTION_ALPHA, SIDEBAR_DEPTH, STICKY_ALPHA, STICKY_FAILED_SHARE,
    STICKY_SHARE, TAB_TEXT_SHARE, YELLOW,
};
use crate::shade::{blend, readable, recessed, with_alpha};

// One list of Flux's own colors makes the struct, the names a theme
// file's `[ui]` uses (each field's own name), and the lookup by name,
// so the three cannot disagree.
macro_rules! ui_colors {
    ($($slot:ident),* $(,)?) => {
        #[derive(Clone, Debug, PartialEq)]
        pub struct UiColors {
            $(pub $slot: Color,)*
        }

        impl UiColors {
            pub const NAMES: &'static [&'static str] = &[$(stringify!($slot),)*];

            #[must_use]
            pub fn get(&self, name: &str) -> Option<Color> {
                match name {
                    $(stringify!($slot) => Some(self.$slot),)*
                    _ => None,
                }
            }

            // False for a name that is no color of Flux's.
            pub fn set(&mut self, name: &str, color: Color) -> bool {
                match name {
                    $(stringify!($slot) => {
                        self.$slot = color;
                        true
                    })*
                    _ => false,
                }
            }
        }
    };
}

ui_colors! {
    // The one accent: the prompt mark, the focused tab's name.
    accent,
    // Thin rules between panes and around the input box.
    divider,
    cursor,
    cursor_text,
    // A program's bold text that it gave no color of its own.
    bold_text,
    selection,
    block_selected,
    search_match,
    search_focus,
    scrollbar_thumb,
    scrollbar_track,
    // The sidebar, and the panel icon in the title bar.
    tab_bg,
    tab_text,
    tab_focused_bg,
    tab_focused_text,
    sidebar_running,
    sidebar_finished,
    sidebar_failed,
    sidebar_bell,
    sidebar_blocked,
    titlebar_bg,
    input_text,
    input_dim,
    popup_bg,
    popup_selected_bg,
    popup_selected_text,
    popup_directory,
    popup_file,
    popup_symlink,
    notice_bg,
    notice_text,
    sticky_bg,
    sticky_failed_bg,
    sticky_text,
    sticky_failed_text,
    pane_accent,
    input_rule,
    input_prompt,
    // The buttons at the window's foot: their words, icons and outlines.
    footer_button,
    // An icon button that is on or under the pointer: its icon and its mark.
    icon_button,
    // The quiet second line of the tab in front.
    tab_focused_dim,
}

// Every chrome color worked out from a theme's own: what a theme file
// leaves out under `[ui]` is this.
pub(crate) fn from_palette(
    ansi: &[Color; 16],
    foreground: Color,
    background: Color,
    cursor: Color,
) -> UiColors {
    let toward_text = |share: f32| blend(background, foreground, share);
    let (accent, red) = (ansi[BLUE], ansi[RED]);
    let tab_bg = recessed(background, SIDEBAR_DEPTH);
    let popup_bg = recessed(background, POPUP_DEPTH);
    let tab_focused_bg = toward_text(FOCUSED_TAB_SHARE);
    let notice_bg = blend(background, red, NOTICE_SHARE);
    let sticky_bg = with_alpha(toward_text(STICKY_SHARE), STICKY_ALPHA);
    let sticky_failed_bg = with_alpha(blend(sticky_bg, red, STICKY_FAILED_SHARE), STICKY_ALPHA);
    let input_dim = readable(toward_text(INPUT_DIM_SHARE), background, DIM_CONTRAST);
    UiColors {
        accent,
        divider: toward_text(DIVIDER_SHARE),
        cursor,
        cursor_text: background,
        bold_text: foreground,
        selection: with_alpha(accent, SELECTION_ALPHA),
        block_selected: with_alpha(accent, BLOCK_SELECTED_ALPHA),
        search_match: with_alpha(ansi[YELLOW], SEARCH_MATCH_ALPHA),
        search_focus: with_alpha(ansi[YELLOW], SEARCH_FOCUS_ALPHA),
        scrollbar_thumb: with_alpha(foreground, SCROLLBAR_THUMB_ALPHA),
        scrollbar_track: with_alpha(foreground, SCROLLBAR_TRACK_ALPHA),
        tab_bg,
        tab_text: readable(toward_text(TAB_TEXT_SHARE), tab_bg, DIM_CONTRAST),
        tab_focused_bg,
        tab_focused_text: readable(accent, tab_focused_bg, DIM_CONTRAST),
        sidebar_running: ansi[GREEN],
        sidebar_finished: accent,
        sidebar_failed: red,
        sidebar_bell: ansi[YELLOW],
        sidebar_blocked: ansi[MAGENTA],
        titlebar_bg: background,
        input_text: foreground,
        input_dim,
        popup_bg,
        popup_selected_bg: toward_text(POPUP_SELECTED_SHARE),
        popup_selected_text: foreground,
        popup_directory: readable(accent, popup_bg, DIM_CONTRAST),
        popup_file: foreground,
        popup_symlink: readable(ansi[MAGENTA], popup_bg, DIM_CONTRAST),
        notice_bg,
        notice_text: readable(red, notice_bg, PLAIN_CONTRAST),
        sticky_bg,
        sticky_failed_bg,
        sticky_text: foreground,
        sticky_failed_text: readable(red, sticky_failed_bg, PLAIN_CONTRAST),
        pane_accent: with_alpha(accent, PANE_ACCENT_ALPHA),
        input_rule: toward_text(DIVIDER_SHARE),
        input_prompt: accent,
        footer_button: readable(ansi[YELLOW], background, DIM_CONTRAST),
        icon_button: readable(ansi[CYAN], background, DIM_CONTRAST),
        tab_focused_dim: readable(input_dim, tab_focused_bg, DIM_CONTRAST),
    }
}

// A color left out takes the one it follows, when the theme set that.
pub(crate) fn follow(colors: &mut UiColors, set: impl Fn(&str) -> bool) {
    for (slot, leader) in FOLLOWS {
        if set(leader)
            && !set(slot)
            && let Some(color) = colors.get(leader)
        {
            colors.set(slot, color);
        }
    }
}

#[cfg(test)]
mod tests {
    use flux_color::Color;

    use super::{UiColors, follow, from_palette};
    use crate::constants::{BLUE, RED};
    use crate::shade::contrast;

    fn gray(value: f32) -> Color {
        Color::new(value, value, value, 1.0)
    }

    fn palette(background: Color, foreground: Color) -> UiColors {
        let mut ansi = [gray(0.5); 16];
        ansi[RED] = Color::new(0.9, 0.2, 0.3, 1.0);
        ansi[BLUE] = Color::new(0.3, 0.5, 0.9, 1.0);
        from_palette(&ansi, foreground, background, foreground)
    }

    // Set by one name, a color is found by that name and no other, so
    // no two names share a slot.
    #[test]
    fn every_name_finds_its_own_color_and_no_other() {
        let marked = Color::new(0.123, 0.456, 0.789, 0.5);
        for name in UiColors::NAMES {
            let mut colors = palette(gray(0.1), gray(0.9));
            assert!(colors.set(name, marked), "{name}");
            let found: Vec<&str> = UiColors::NAMES
                .iter()
                .copied()
                .filter(|other| colors.get(other) == Some(marked))
                .collect();
            assert_eq!(found, [*name]);
        }
        assert_eq!(UiColors::NAMES.len(), 41);
    }

    #[test]
    fn a_name_that_is_no_color_finds_nothing() {
        let mut colors = palette(gray(0.1), gray(0.9));
        assert_eq!(colors.get("acent"), None);
        assert!(!colors.set("acent", Color::WHITE));
    }

    #[test]
    fn a_color_left_out_follows_the_one_set() {
        let mut colors = palette(gray(0.1), gray(0.9));
        colors.divider = Color::WHITE;
        follow(&mut colors, |name| name == "divider");
        assert_eq!(colors.input_rule, Color::WHITE);
        let mut both = palette(gray(0.1), gray(0.9));
        both.divider = Color::WHITE;
        let own = both.input_rule;
        follow(&mut both, |name| name == "divider" || name == "input_rule");
        assert_eq!(both.input_rule, own, "set too, so it keeps its own");
    }

    #[test]
    fn chrome_from_a_palette_can_be_read_light_or_dark() {
        for (background, foreground) in [(gray(0.1), gray(0.9)), (gray(0.95), gray(0.2))] {
            let ui = palette(background, foreground);
            assert!(contrast(ui.tab_text, ui.tab_bg) >= 3.0, "sidebar text");
            assert!(contrast(ui.tab_focused_text, ui.tab_focused_bg) >= 3.0);
            assert!(contrast(ui.input_dim, background) >= 3.0, "dim text");
            assert!(contrast(ui.notice_text, ui.notice_bg) >= 4.5, "notice");
            assert!(
                contrast(ui.tab_bg, background) >= 1.06,
                "the sidebar is a surface"
            );
        }
    }

    // Black, and the dark grays just above it, where a darker surface
    // cannot be seen: the sidebar and menus still stand apart.
    #[test]
    fn on_black_the_sidebar_and_menus_still_stand_apart() {
        for value in [0.0, 0.02, 0.03, 0.06] {
            let background = gray(value);
            let ui = palette(background, Color::WHITE);
            for (surface, what) in [(ui.tab_bg, "sidebar"), (ui.popup_bg, "menu")] {
                let apart = contrast(surface, background);
                assert!(apart >= 1.06, "{what} on {value}: {apart}");
            }
        }
    }
}

//! Chrome slots by name, as a theme file spells them: the list of
//! names, set and get by name, and the slots that follow another.

use super::UiColors;
use crate::Color;

impl UiColors {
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
    pub const NAMES: [&'static str; 38] = [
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
        "scrolled_bg",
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
            "scrolled_bg" => &mut self.scrolled_bg,
            _ => return None,
        };
        Some(slot)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::ResolvedTheme;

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
            scrolled_bg: marker,
        };
        assert_eq!(ui, all_marker);
        assert!(!ui.set_by_name("no_such_slot", marker));
    }
}

use flux_color::Color;
use flux_theme::Slot;

use crate::change::Change;
use crate::constants::NOT_A_COLOR;
use crate::has::Has;
use crate::setting::Setting;

// A color's row: a swatch of it and its code, which is typed over. The
// code is what a theme's file holds.

// The rows of "Theme and colors": the theme's, then one for each color a
// theme sets, in the order its file lists them.
pub(crate) const ROWS: [Setting; Slot::COUNT + 1] = rows();

#[expect(
    clippy::indexing_slicing,
    reason = "run only to make a constant, where an index past the end fails the build"
)]
const fn rows() -> [Setting; Slot::COUNT + 1] {
    let mut rows = [Setting::Theme; Slot::COUNT + 1];
    let mut nth = 0;
    while nth < Slot::COUNT {
        rows[nth + 1] = Setting::Color(Slot::ALL[nth]);
        nth += 1;
    }
    rows
}

// The row's second line: where the color is seen. The old Flux's words,
// for the colors it had words for.
pub(crate) fn detail(slot: Slot) -> &'static str {
    if slot == Slot::CURSOR {
        return "The terminal's cursor";
    }
    match slot.key() {
        "background" => "Behind the terminal's text",
        "foreground" => "The terminal's text",
        "cursor" => "The cursor in the input box and in fields",
        "accent" => "Prompt mark, headings, the focused tab's name",
        "divider" => "Lines between panes and around panels",
        "selection" => "Behind selected text",
        "block_selected" => "Behind the selected command block",
        "search_match" | "search_focus" => "Find: every match, and the one in focus",
        "tab_bg" => "The sidebar",
        "tab_focused_bg" => "Behind the tab in front",
        "input_text" => "Text you type, and panel text",
        "input_dim" => "Hints and second lines",
        "popup_bg" => "Panels, fields and menus",
        "popup_selected_bg" => "The selected row of a panel",
        "popup_selected_text" => "Text on the selected row",
        "notice_bg" | "notice_text" => "Warnings at the top of the window",
        "sticky_bg" | "sticky_text" => "The running command's header",
        "pane_accent" => "The border of the pane in focus",
        "input_rule" => "The lines above and below the input box",
        "input_prompt" => "The input box's \u{276f}",
        "footer_button" => "The footer's folder, branch and count",
        "icon_button" => "An icon button that is on, or under the pointer",
        "tab_focused_dim" => "The second line of the tab in front",
        "sidebar_running" | "sidebar_finished" | "sidebar_failed" | "sidebar_bell" => {
            "A tab's status dot"
        }
        "sidebar_blocked" => "The dot of a tab that needs you",
        _ => "",
    }
}

// The code of the color the window has.
pub(crate) fn shown(slot: Slot, has: &Has) -> String {
    slot.color_in(&has.theme).to_hex()
}

// The code is taken with or without its `#`.
pub(crate) fn typed(slot: Slot, text: &str) -> Result<Change, String> {
    Color::from_hex(text.trim())
        .map(|color| Change::Color(slot, color))
        .ok_or_else(|| NOT_A_COLOR.to_owned())
}

pub(crate) const fn takes(typed: char) -> bool {
    typed.is_ascii_hexdigit() || typed == '#'
}

// Whether the window has the color already: as its code says it, which is
// all a theme's file can hold.
pub(crate) fn is_had(slot: Slot, color: Color, has: &Has) -> bool {
    shown(slot, has) == color.to_hex()
}

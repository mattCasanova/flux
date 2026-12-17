//! The settings screen's content: which settings it shows, how each
//! reads its value from the config, and what a press does to it.
//!
//! Plain data and pure functions; the app (`app/settings.rs`) shows
//! the page, applies a change to the running window and writes it to
//! the config file. A setting listed here is one that takes effect
//! without a restart unless its line of explanation says otherwise.

mod control;
mod state;

pub(crate) use control::SIDEBAR_WIDTH_RANGE;
pub(crate) use control::Typing;
pub(crate) use state::SettingsState;

use flux_types::num;

use crate::config::FluxConfig;
use crate::keys::Action;
use crate::theme::Slot;

/// What a color is for, where its name does not say.
fn color_detail(slot: Slot) -> &'static str {
    match slot.key() {
        "background" => "Behind the terminal's text",
        "foreground" => "The terminal's text",
        "cursor" => "The terminal's cursor",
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
        "input_prompt" => "The input box's ❯",
        "scrolled_bg" => {
            "The window's edge while scrolled up, when scrolled_background is \"theme\""
        }
        "sidebar_running" | "sidebar_finished" | "sidebar_failed" | "sidebar_bell" => {
            "A tab's status dot"
        }
        "sidebar_blocked" => "The dot of a tab that needs you",
        _ => "",
    }
}

/// One row of the settings screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Setting {
    Theme,
    FontSize,
    FontFamily,
    LineHeight,
    UiSize,
    Padding,
    BoldBright,
    InputColor,
    CompletionHidden,
    CursorUnderline,
    CursorBlink,
    SidebarVisible,
    SidebarWidth,
    SidebarRail,
    SidebarAnimate,
    RestoreTabs,
    ScrollbackLines,
    ClipboardWrite,
    ConfirmQuit,
    ConfigFile,
    Shortcuts,
    /// One color of the theme in use.
    Color(Slot),
}

/// A value a setting is given.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Value {
    Bool(bool),
    Int(i64),
    Float(f64),
    Text(String),
}

/// One setting set to one value: what is applied to the running
/// window and written to the config file.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Change {
    pub setting: Setting,
    pub value: Value,
}

/// What a press on a row asks for.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Outcome {
    Nothing,
    Set(Change),
    /// Nothing changes, and this says why.
    Refused(String),
    /// Start typing over the row's text, which is this now.
    Edit(String),
    /// Not a value: something to do.
    Run(Action),
}

/// The sections, in order, each with its rows.
pub(crate) fn sections() -> Vec<(&'static str, Vec<Setting>)> {
    let colors = std::iter::once(Setting::Theme)
        .chain(Slot::all().into_iter().map(Setting::Color))
        .collect();
    vec![
        (
            "Appearance",
            vec![
                Setting::FontSize,
                Setting::FontFamily,
                Setting::LineHeight,
                Setting::Padding,
                Setting::BoldBright,
                Setting::InputColor,
                Setting::CompletionHidden,
                Setting::CursorUnderline,
                Setting::CursorBlink,
            ],
        ),
        ("Theme and colors", colors),
        (
            "Sidebar",
            vec![
                Setting::SidebarVisible,
                Setting::SidebarRail,
                Setting::SidebarWidth,
                Setting::SidebarAnimate,
            ],
        ),
        (
            "Session",
            vec![
                Setting::RestoreTabs,
                Setting::ScrollbackLines,
                Setting::ClipboardWrite,
                Setting::ConfirmQuit,
            ],
        ),
        (
            "Files and keys",
            vec![Setting::ConfigFile, Setting::Shortcuts],
        ),
        // Alone on its page: changing it resizes the page under the
        // pointer, and there must be no other row for the next click
        // to land on.
        ("Interface", vec![Setting::UiSize]),
    ]
}

impl Setting {
    pub(crate) fn label(self) -> String {
        let fixed = match self {
            Self::Color(slot) => return slot.label(),
            Self::Theme => "Theme",
            Self::FontSize => "Text size",
            Self::FontFamily => "Font",
            Self::LineHeight => "Line height",
            Self::UiSize => "Interface text size",
            Self::Padding => "Padding",
            Self::BoldBright => "Bright bold text",
            Self::InputColor => "Color the command line",
            Self::CompletionHidden => "Complete hidden names",
            Self::CursorUnderline => "Underline cursor",
            Self::CursorBlink => "Blinking cursor",
            Self::SidebarVisible => "Show sidebar",
            Self::SidebarWidth => "Sidebar width",
            Self::SidebarRail => "Icons only",
            Self::SidebarAnimate => "Slide open",
            Self::RestoreTabs => "Restore tabs",
            Self::ScrollbackLines => "Scrollback",
            Self::ClipboardWrite => "Programs may copy",
            Self::ConfirmQuit => "Ask before quitting",
            Self::ConfigFile => "Settings file",
            Self::Shortcuts => "Keyboard shortcuts",
        };
        fixed.to_string()
    }

    pub(crate) fn detail(self) -> &'static str {
        match self {
            Self::Theme => "A built-in theme is copied when you change it",
            Self::Color(slot) => color_detail(slot),
            Self::FontSize => "Terminal text, in points",
            Self::FontFamily => "A monospace font installed on this computer",
            Self::LineHeight => "Row height as a multiple of the text size",
            Self::UiSize => {
                "The sidebar, menus and this page, in points. The page moves as it changes"
            }
            Self::Padding => "Space between the window's edge and the text, in points",
            Self::InputColor => {
                "As you type: green for a command that exists, red for one that does not"
            }
            Self::CompletionHidden => {
                "Tab offers names that start with a dot; off, only once you type the dot"
            }
            Self::CursorUnderline => "A bar under the character; off is a block over it",
            Self::CursorBlink => "On and off about once a second",
            Self::BoldBright => "Draw bold text in the bright variant of its color, as iTerm does",
            Self::SidebarVisible => "The list of tabs down the left",
            Self::SidebarWidth => "Of the full panel, in points",
            Self::SidebarRail => "A rail of icons that opens over the panes under the pointer",
            Self::SidebarAnimate => "Off makes the rail jump open and closed",
            Self::RestoreTabs => "Reopen tabs and splits at launch. Starts with the next launch",
            Self::ScrollbackLines => "Lines kept per pane. Applies to new tabs and splits",
            Self::ClipboardWrite => {
                "A program in a pane may put text on the clipboard. None may read it"
            }
            Self::ConfirmQuit => "While a command is running in any pane, always, or never",
            Self::ConfigFile => "Everything here is saved to it, and it has more",
            Self::Shortcuts => "Every key, on one sheet. Rebind them in the settings file",
        }
    }

    /// Where the setting lives in the config file: table and key.
    /// None for a row that is not a value.
    pub(crate) const fn place(self) -> Option<(&'static str, &'static str)> {
        match self {
            Self::Theme => Some(("theme", "name")),
            Self::FontSize => Some(("font", "size")),
            Self::FontFamily => Some(("font", "family")),
            Self::LineHeight => Some(("font", "line_height")),
            Self::UiSize => Some(("ui", "font_size")),
            // One number for both; see `Change::keys`.
            Self::Padding => Some(("window", "padding_horizontal")),
            Self::BoldBright => Some(("theme", "bold_is_bright")),
            Self::InputColor => Some(("input", "color")),
            Self::CompletionHidden => Some(("completion", "show_hidden")),
            Self::CursorUnderline => Some(("cursor", "style")),
            Self::CursorBlink => Some(("cursor", "blink")),
            Self::SidebarVisible => Some(("sidebar", "visible")),
            Self::SidebarWidth => Some(("sidebar", "width")),
            Self::SidebarRail => Some(("sidebar", "rail")),
            Self::SidebarAnimate => Some(("sidebar", "animate")),
            Self::RestoreTabs => Some(("session", "restore")),
            Self::ScrollbackLines => Some(("scrollback", "lines")),
            Self::ClipboardWrite => Some(("terminal", "osc52_write")),
            Self::ConfirmQuit => Some(("window", "confirm_quit")),
            // A color lives in the theme's file, not the config.
            Self::ConfigFile | Self::Shortcuts | Self::Color(_) => None,
        }
    }
}

/// An `f32` from the config as the two-decimal number it stands for
/// (0.05 steps of an `f32` do not survive a trip through `f64`).
fn round2(value: f32) -> f64 {
    (f64::from(value) * 100.0).round() / 100.0
}

impl Change {
    /// Put the change into `config`. A value of the wrong kind for
    /// its setting is a bug in this file: it says so in the log,
    /// changes nothing, and the answer is false.
    #[must_use = "a change that was not made must not be written or shown as made"]
    pub(crate) fn apply(&self, config: &mut FluxConfig) -> bool {
        match (self.setting, &self.value) {
            (Setting::Theme, Value::Text(name)) => config.theme.name = Some(name.clone()),
            (Setting::FontSize, Value::Float(v)) => config.font.size = num::f32_from_f64(*v),
            (Setting::FontFamily, Value::Text(family)) => config.font.family.clone_from(family),
            (Setting::LineHeight, Value::Float(v)) => {
                config.font.line_height = num::f32_from_f64(*v);
            }
            (Setting::UiSize, Value::Float(v)) => config.ui.font_size = num::f32_from_f64(*v),
            (Setting::Padding, Value::Float(v)) => {
                config.window.padding_horizontal = num::f32_from_f64(*v);
                config.window.padding_vertical = num::f32_from_f64(*v);
            }
            (Setting::BoldBright, Value::Bool(v)) => config.theme.bold_is_bright = Some(*v),
            (Setting::InputColor, Value::Bool(v)) => config.input.color = *v,
            (Setting::CompletionHidden, Value::Bool(v)) => config.completion.show_hidden = *v,
            (Setting::CursorUnderline, Value::Text(style)) => config.cursor.style.clone_from(style),
            (Setting::CursorBlink, Value::Bool(v)) => config.cursor.blink = *v,
            (Setting::SidebarVisible, Value::Bool(v)) => config.sidebar.visible = *v,
            (Setting::SidebarWidth, Value::Float(v)) => {
                config.sidebar.width = num::f32_from_f64(*v);
            }
            (Setting::SidebarRail, Value::Bool(v)) => config.sidebar.rail = *v,
            (Setting::SidebarAnimate, Value::Bool(v)) => config.sidebar.animate = *v,
            (Setting::RestoreTabs, Value::Bool(v)) => config.session.restore = *v,
            (Setting::ClipboardWrite, Value::Bool(v)) => config.terminal.osc52_write = *v,
            (Setting::ScrollbackLines, Value::Int(v)) => {
                // In range by construction; a change built wrongly
                // says so and changes nothing.
                match usize::try_from(*v) {
                    Ok(lines) if lines <= crate::config::SCROLLBACK_MOST => {
                        config.scrollback.lines = lines;
                    }
                    Ok(_) | Err(_) => {
                        log::error!("a scrollback of {v} lines cannot be set; nothing is changed");
                        return false;
                    }
                }
            }
            (Setting::ConfirmQuit, Value::Text(when)) => {
                config.window.confirm_quit.clone_from(when);
            }
            // Kept in the theme's file; the config does not hold it.
            (Setting::Color(_), Value::Text(_)) => {}
            (setting, value) => {
                log::error!("{setting:?} cannot be set to {value:?}; nothing is changed");
                return false;
            }
        }
        true
    }

    /// Every (table, key) in the config file the change is written
    /// to. Padding is one number on the page and two keys in the file.
    pub(crate) fn keys(&self) -> Vec<(&'static str, &'static str)> {
        match self.setting {
            Setting::Padding => vec![
                ("window", "padding_horizontal"),
                ("window", "padding_vertical"),
            ],
            other => other.place().into_iter().collect(),
        }
    }
}

#[cfg(test)]
mod tests;

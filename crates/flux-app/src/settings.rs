//! The settings screen's content: which settings it shows, how each
//! reads its value from the config, and what a press does to it.
//!
//! Plain data and pure functions; the app (`app/settings.rs`) shows
//! the page, applies a change to the running window and writes it to
//! the config file. A setting listed here is one that takes effect
//! without a restart unless its line of explanation says otherwise.

use flux_renderer::{Control, PageRow, PageView, RowPart};
use flux_types::num;

use flux_types::{Color, ResolvedTheme};

use crate::config::FluxConfig;
use crate::keys::Action;
use crate::palette::moved;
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
    CursorUnderline,
    CursorBlink,
    SidebarVisible,
    SidebarWidth,
    SidebarRail,
    SidebarAnimate,
    RestoreTabs,
    ScrollbackLines,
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
            vec![Setting::RestoreTabs, Setting::ScrollbackLines],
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

/// Limits a stepper stops at, and how far one press moves.
const FONT_SIZE: (f64, f64, f64) = (6.0, 48.0, 1.0);
const LINE_HEIGHT: (f64, f64, f64) = (0.8, 2.5, 0.05);
const UI_SIZE: (f64, f64, f64) = (10.0, 20.0, 1.0);
const PADDING: (f64, f64, f64) = (0.0, 64.0, 2.0);
const SIDEBAR_WIDTH: (f64, f64, f64) = (120.0, 480.0, 10.0);
/// The narrowest and widest the sidebar is set to here or by
/// dragging its edge, in points.
pub(crate) const SIDEBAR_WIDTH_RANGE: (f64, f64) = (SIDEBAR_WIDTH.0, SIDEBAR_WIDTH.1);
const SCROLLBACK: (i64, i64, i64) = (1_000, 1_000_000, 1_000);

/// `value` moved one step up or down within `(least, most, step)`,
/// kept on the step's grid so repeated presses do not drift.
fn stepped(value: f64, (least, most, step): (f64, f64, f64), up: bool) -> f64 {
    let moved = if up { value + step } else { value - step };
    let on_grid = (moved / step).round() * step;
    // Two decimals is finer than any step here, and keeps 1.2500001
    // out of the config file.
    ((on_grid.clamp(least, most)) * 100.0).round() / 100.0
}

/// A number as the page and the config file show it: no trailing
/// zeros, no `.0` on a whole number.
fn plain(value: f64) -> String {
    if value.fract() == 0.0 {
        format!("{value:.0}")
    } else {
        format!("{value}")
    }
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
            Self::CursorUnderline => "Underline cursor",
            Self::CursorBlink => "Blinking cursor",
            Self::SidebarVisible => "Show sidebar",
            Self::SidebarWidth => "Sidebar width",
            Self::SidebarRail => "Icons only",
            Self::SidebarAnimate => "Slide open",
            Self::RestoreTabs => "Restore tabs",
            Self::ScrollbackLines => "Scrollback",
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
            Self::CursorUnderline => "A bar under the character; off is a block over it",
            Self::CursorBlink => "On and off about once a second",
            Self::BoldBright => "Draw bold text in the bright variant of its color, as iTerm does",
            Self::SidebarVisible => "The list of tabs down the left",
            Self::SidebarWidth => "Of the full panel, in points",
            Self::SidebarRail => "A rail of icons that opens over the panes under the pointer",
            Self::SidebarAnimate => "Off makes the rail jump open and closed",
            Self::RestoreTabs => "Reopen tabs and splits at launch. Starts with the next launch",
            Self::ScrollbackLines => "Lines kept per pane. Applies to new tabs and splits",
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
            Self::CursorUnderline => Some(("cursor", "style")),
            Self::CursorBlink => Some(("cursor", "blink")),
            Self::SidebarVisible => Some(("sidebar", "visible")),
            Self::SidebarWidth => Some(("sidebar", "width")),
            Self::SidebarRail => Some(("sidebar", "rail")),
            Self::SidebarAnimate => Some(("sidebar", "animate")),
            Self::RestoreTabs => Some(("session", "restore")),
            Self::ScrollbackLines => Some(("scrollback", "lines")),
            // A color lives in the theme's file, not the config.
            Self::ConfigFile | Self::Shortcuts | Self::Color(_) => None,
        }
    }

    /// The control showing the setting's value. `theme` is the title
    /// of the theme in use and `colors` the theme itself; `typing` is
    /// the text being typed into this row, if it is being edited.
    pub(crate) fn control(
        self,
        config: &FluxConfig,
        theme: &str,
        colors: &ResolvedTheme,
        typing: Option<&str>,
    ) -> Control {
        match self {
            Self::Theme => Control::Choice(theme.to_string()),
            Self::Color(slot) => {
                // A slot that cannot be read is said in the log by
                // `color_in`; its swatch is the text color.
                let color = slot.color_in(colors).unwrap_or(colors.foreground);
                Control::Swatch {
                    // What is typed so far shows as a color as soon
                    // as it is one.
                    color: typing.and_then(Color::from_hex).unwrap_or(color),
                    hex: typing.map_or_else(|| color.to_hex(), str::to_string),
                    editing: typing.is_some(),
                }
            }
            Self::FontSize => Control::Stepper(plain(f64::from(config.font.size))),
            Self::FontFamily => Control::Text {
                value: typing.unwrap_or(&config.font.family).to_string(),
                editing: typing.is_some(),
            },
            Self::LineHeight => Control::Stepper(plain(round2(config.font.line_height))),
            Self::UiSize => Control::Stepper(plain(f64::from(config.ui.font_size))),
            Self::Padding => Control::Stepper(plain(f64::from(config.window.padding_horizontal))),
            Self::BoldBright => Control::Toggle(config.theme.bold_is_bright.unwrap_or(true)),
            Self::InputColor => Control::Toggle(config.input.color),
            Self::CursorUnderline => Control::Toggle(config.cursor.style == "underline"),
            Self::CursorBlink => Control::Toggle(config.cursor.blink),
            Self::SidebarVisible => Control::Toggle(config.sidebar.visible),
            Self::SidebarWidth => Control::Stepper(plain(f64::from(config.sidebar.width))),
            Self::SidebarRail => Control::Toggle(config.sidebar.rail),
            Self::SidebarAnimate => Control::Toggle(config.sidebar.animate),
            Self::RestoreTabs => Control::Toggle(config.session.restore),
            Self::ScrollbackLines => Control::Stepper(config.scrollback.lines.to_string()),
            Self::ConfigFile => Control::Button("Open".into()),
            Self::Shortcuts => Control::Button("Show".into()),
        }
    }

    /// What a press on `part` of the row asks for, given `config`
    /// and the theme in use.
    pub(crate) fn pressed(
        self,
        part: RowPart,
        config: &FluxConfig,
        colors: &ResolvedTheme,
    ) -> Outcome {
        let set = |value| {
            Outcome::Set(Change {
                setting: self,
                value,
            })
        };
        // Which way a stepper goes; the row's body and a plain press
        // of the control do nothing to a number.
        let up = match part {
            RowPart::More => Some(true),
            RowPart::Less => Some(false),
            RowPart::Body | RowPart::Control => None,
        };
        let step = |value: f64, range| self.step_number(up, value, range);
        match self {
            Self::Theme => Outcome::Run(Action::PickTheme),
            // A slot that cannot be read (said in the log by
            // `color_in`) is not opened for editing.
            Self::Color(slot) => slot
                .color_in(colors)
                .map_or(Outcome::Nothing, |color| Outcome::Edit(color.to_hex())),
            Self::ConfigFile => Outcome::Run(Action::OpenConfig),
            Self::Shortcuts => Outcome::Run(Action::ShowShortcuts),
            Self::BoldBright => set(Value::Bool(!config.theme.bold_is_bright.unwrap_or(true))),
            Self::InputColor => set(Value::Bool(!config.input.color)),
            Self::CursorUnderline => set(Value::Text(
                if config.cursor.style == "underline" {
                    "block"
                } else {
                    "underline"
                }
                .into(),
            )),
            Self::CursorBlink => set(Value::Bool(!config.cursor.blink)),
            Self::SidebarVisible => set(Value::Bool(!config.sidebar.visible)),
            Self::SidebarRail => set(Value::Bool(!config.sidebar.rail)),
            Self::SidebarAnimate => set(Value::Bool(!config.sidebar.animate)),
            Self::RestoreTabs => set(Value::Bool(!config.session.restore)),
            Self::FontFamily => Outcome::Edit(config.font.family.clone()),
            Self::FontSize => step(f64::from(config.font.size), FONT_SIZE),
            Self::LineHeight => step(f64::from(config.font.line_height), LINE_HEIGHT),
            Self::UiSize => step(f64::from(config.ui.font_size), UI_SIZE),
            Self::Padding => step(f64::from(config.window.padding_horizontal), PADDING),
            Self::SidebarWidth => step(f64::from(config.sidebar.width), SIDEBAR_WIDTH),
            Self::ScrollbackLines => self.step_scrollback(up, config.scrollback.lines),
        }
    }

    /// A press on a stepper whose number is `value`: one step `up`
    /// or down within `range`, or nothing for a press that is on
    /// neither arrow.
    fn step_number(self, up: Option<bool>, value: f64, range: (f64, f64, f64)) -> Outcome {
        let Some(up) = up else {
            return Outcome::Nothing;
        };
        let next = stepped(value, range, up);
        // At an end, or outside the range already: a press
        // never moves a value the other way.
        if (up && next <= value) || (!up && next >= value) {
            Outcome::Nothing
        } else {
            Outcome::Set(Change {
                setting: self,
                value: Value::Float(next),
            })
        }
    }

    /// As [`Self::step_number`], for the scrollback's whole number
    /// of lines.
    fn step_scrollback(self, up: Option<bool>, lines: usize) -> Outcome {
        let Some(up) = up else {
            return Outcome::Nothing;
        };
        let (least, most, by) = SCROLLBACK;
        let now = i64::try_from(lines).unwrap_or(most);
        let next = if up { now + by } else { now - by }.clamp(least, most);
        if next == now {
            Outcome::Nothing
        } else {
            Outcome::Set(Change {
                setting: self,
                value: Value::Int(next),
            })
        }
    }

    /// Whether the config file writes this setting's whole numbers
    /// without a decimal point (`width = 230`, not `230.0`).
    pub(crate) const fn whole_numbers_are_integers(self) -> bool {
        matches!(self, Self::Padding | Self::SidebarWidth)
    }

    /// The change that typed text asks for, or why it cannot be one.
    pub(crate) fn typed(self, text: &str) -> Result<Change, String> {
        match self {
            Self::FontFamily => {
                let family = text.trim();
                if family.is_empty() {
                    return Err("a font needs a name".into());
                }
                Ok(Change {
                    setting: self,
                    value: Value::Text(family.to_string()),
                })
            }
            Self::Color(_) => {
                let hex = text.trim();
                // `from_hex` takes the code with or without its `#`.
                if Color::from_hex(hex).is_none() {
                    return Err("a color is # and six or eight hex digits, like #7aa2f7".into());
                }
                Ok(Change {
                    setting: self,
                    value: Value::Text(hex.to_string()),
                })
            }
            other => Err(format!("{} is not typed", other.label())),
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
            (Setting::CursorUnderline, Value::Text(style)) => config.cursor.style.clone_from(style),
            (Setting::CursorBlink, Value::Bool(v)) => config.cursor.blink = *v,
            (Setting::SidebarVisible, Value::Bool(v)) => config.sidebar.visible = *v,
            (Setting::SidebarWidth, Value::Float(v)) => {
                config.sidebar.width = num::f32_from_f64(*v);
            }
            (Setting::SidebarRail, Value::Bool(v)) => config.sidebar.rail = *v,
            (Setting::SidebarAnimate, Value::Bool(v)) => config.sidebar.animate = *v,
            (Setting::RestoreTabs, Value::Bool(v)) => config.session.restore = *v,
            (Setting::ScrollbackLines, Value::Int(v)) => {
                let (least, most, _) = SCROLLBACK;
                // In range by construction; clamped so the cast is
                // exact whatever built the change.
                config.scrollback.lines = num::usize_from_i64((*v).clamp(least, most));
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

/// Where the settings screen is: the section shown, the row the keys
/// are on, how far it is scrolled, and any text being typed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct SettingsState {
    pub section: usize,
    pub focus: Option<usize>,
    pub first_row: usize,
    /// The row whose text is being typed over, and the text so far.
    pub typing: Option<(Setting, String)>,
}

impl SettingsState {
    /// The rows of the section shown.
    pub(crate) fn rows(&self) -> Vec<Setting> {
        let mut sections = sections();
        let index = self.section.min(sections.len() - 1);
        sections.swap_remove(index).1
    }

    /// Show section `index`, from its top, with nothing being typed.
    pub(crate) fn show_section(&mut self, index: usize) {
        self.section = index.min(sections().len() - 1);
        self.focus = None;
        self.first_row = 0;
        self.typing = None;
    }

    /// Move the keyboard's row by `by`, stopping at both ends, and
    /// scroll so that it is one of the `fits` rows on screen.
    pub(crate) fn step(&mut self, by: i32, fits: usize) {
        let last = self.rows().len().saturating_sub(1);
        let next = match self.focus {
            None if by >= 0 => 0,
            None => last,
            Some(row) => moved(row, by, last),
        };
        self.focus = Some(next);
        self.keep_in_view(next, fits);
    }

    /// Scroll by `by` rows, stopping at both ends.
    pub(crate) fn scroll(&mut self, by: i32, fits: usize) {
        let most = self.rows().len().saturating_sub(fits.max(1));
        self.first_row = moved(self.first_row, by, most);
    }

    fn keep_in_view(&mut self, row: usize, fits: usize) {
        let fits = fits.max(1);
        if row < self.first_row {
            self.first_row = row;
        } else if row >= self.first_row + fits {
            self.first_row = row + 1 - fits;
        }
    }

    /// The page to draw for `config` and the theme in use.
    pub(crate) fn view(
        &self,
        config: &FluxConfig,
        theme: &str,
        colors: &ResolvedTheme,
        file: &str,
    ) -> PageView {
        let all = sections();
        let section = self.section.min(all.len().saturating_sub(1));
        // With no sections there is nothing to show: an empty page.
        let (heading, rows): (&str, &[Setting]) = all
            .get(section)
            .map_or(("", &[]), |(heading, rows)| (*heading, rows.as_slice()));
        PageView {
            sections: all.iter().map(|(name, _)| (*name).to_string()).collect(),
            section,
            heading: heading.to_string(),
            rows: rows
                .iter()
                .map(|setting| {
                    let typing = self
                        .typing
                        .as_ref()
                        .filter(|(row, _)| row == setting)
                        .map(|(_, text)| text.as_str());
                    PageRow {
                        label: setting.label(),
                        detail: setting.detail().into(),
                        control: setting.control(config, theme, colors, typing),
                    }
                })
                .collect(),
            focus: self.focus,
            footer: file.to_string(),
            first_row: self.first_row,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config() -> FluxConfig {
        toml::from_str(include_str!("../../../resources/default-config.toml"))
            .expect("the shipped default config parses")
    }

    /// Every value row says where it lives in the file, and that
    /// place exists in the shipped config: a row cannot write a key
    /// the config does not read.
    #[test]
    fn every_value_setting_names_a_real_config_key() {
        let shipped: toml::Table =
            toml::from_str(include_str!("../../../resources/default-config.toml")).unwrap();
        for (_, rows) in sections() {
            for setting in rows {
                let change_keys = match setting.place() {
                    Some(place) => vec![place],
                    None => continue,
                };
                for (table, key) in change_keys {
                    let found = shipped
                        .get(table)
                        .and_then(|t| t.as_table())
                        .is_some_and(|t| t.contains_key(key));
                    assert!(
                        found,
                        "{setting:?}: [{table}] {key} is not in the default config"
                    );
                }
            }
        }
    }

    #[test]
    fn each_setting_is_listed_once() {
        let all: Vec<Setting> = sections().into_iter().flat_map(|(_, rows)| rows).collect();
        for setting in &all {
            assert_eq!(
                all.iter().filter(|s| *s == setting).count(),
                1,
                "{setting:?}"
            );
        }
    }

    #[test]
    fn a_toggle_flips_and_a_change_lands_in_the_config() {
        let mut config = config();
        let was = config.session.restore;
        let Outcome::Set(change) =
            Setting::RestoreTabs.pressed(RowPart::Control, &config, &ResolvedTheme::default())
        else {
            panic!("a toggle press sets a value");
        };
        assert_eq!(change.value, Value::Bool(!was));
        assert!(change.apply(&mut config));
        assert_eq!(config.session.restore, !was);
        assert_eq!(
            Setting::RestoreTabs.control(&config, "", &ResolvedTheme::default(), None),
            Control::Toggle(!was)
        );
    }

    #[test]
    fn a_stepper_moves_by_its_step_and_stops_at_its_ends() {
        let mut config = config();
        config.font.size = 14.0;
        let press = |part, config: &FluxConfig| {
            Setting::FontSize.pressed(part, config, &ResolvedTheme::default())
        };
        assert_eq!(
            press(RowPart::More, &config),
            Outcome::Set(Change {
                setting: Setting::FontSize,
                value: Value::Float(15.0)
            })
        );
        assert_eq!(press(RowPart::Body, &config), Outcome::Nothing);
        assert_eq!(press(RowPart::Control, &config), Outcome::Nothing);
        config.font.size = 48.0;
        assert_eq!(
            press(RowPart::More, &config),
            Outcome::Nothing,
            "at the top"
        );
        config.font.size = 6.0;
        assert_eq!(
            press(RowPart::Less, &config),
            Outcome::Nothing,
            "at the bottom"
        );
        // A size between steps goes to the next whole one.
        config.font.size = 13.5;
        let Outcome::Set(change) = press(RowPart::More, &config) else {
            panic!()
        };
        assert_eq!(change.value, Value::Float(15.0));
    }

    /// Twenty presses up and twenty down of a 0.05 step land exactly
    /// where they began, and never show a number like 1.2500001.
    #[test]
    fn small_steps_do_not_drift() {
        let mut config = config();
        config.font.line_height = 1.2;
        let mut press = |part| {
            if let Outcome::Set(change) =
                Setting::LineHeight.pressed(part, &config, &ResolvedTheme::default())
            {
                assert!(change.apply(&mut config));
            }
            let Control::Stepper(shown) =
                Setting::LineHeight.control(&config, "", &ResolvedTheme::default(), None)
            else {
                panic!()
            };
            assert!(shown.len() <= 4, "shown as {shown}");
            shown
        };
        for _ in 0..20 {
            press(RowPart::More);
        }
        assert_eq!(press(RowPart::Body), "2.2");
        let mut last = String::new();
        for _ in 0..20 {
            last = press(RowPart::Less);
        }
        assert_eq!(last, "1.2");
    }

    #[test]
    fn padding_is_one_number_and_two_keys() {
        let mut config = config();
        config.window.padding_horizontal = 10.0;
        config.window.padding_vertical = 4.0;
        let Outcome::Set(change) =
            Setting::Padding.pressed(RowPart::More, &config, &ResolvedTheme::default())
        else {
            panic!()
        };
        assert_eq!(change.keys().len(), 2);
        assert!(change.apply(&mut config));
        assert_eq!(
            (
                config.window.padding_horizontal,
                config.window.padding_vertical
            ),
            (12.0, 12.0)
        );
    }

    #[test]
    fn typed_text_is_trimmed_and_an_empty_font_is_refused() {
        assert_eq!(
            Setting::FontFamily.typed("  Menlo "),
            Ok(Change {
                setting: Setting::FontFamily,
                value: Value::Text("Menlo".into())
            })
        );
        assert!(Setting::FontFamily.typed("   ").is_err());
        assert!(Setting::FontSize.typed("12").is_err());
    }

    #[test]
    fn the_keyboard_row_stays_in_view() {
        let mut state = SettingsState::default();
        let rows = state.rows().len();
        assert!(rows > 3, "more rows than fit, or this tests nothing");
        state.step(1, 3);
        assert_eq!((state.focus, state.first_row), (Some(0), 0));
        for _ in 0..rows + 4 {
            state.step(1, 3);
        }
        assert_eq!(
            (state.focus, state.first_row),
            (Some(rows - 1), rows - 3),
            "last row, scrolled"
        );
        state.step(-(num::i32_from_usize(rows) - 1), 3);
        assert_eq!((state.focus, state.first_row), (Some(0), 0));
        state.scroll(num::i32_from_usize(rows) + 4, 3);
        assert_eq!(state.first_row, rows - 3, "scrolling stops at the end");
        state.show_section(1);
        assert_eq!((state.focus, state.first_row), (None, 0));
    }

    #[test]
    fn the_view_shows_what_is_being_typed() {
        let config = config();
        let state = SettingsState {
            typing: Some((Setting::FontFamily, "Menl".into())),
            ..SettingsState::default()
        };
        let page = state.view(
            &config,
            "Tokyo Night Storm",
            &ResolvedTheme::default(),
            "~/config.toml",
        );
        assert_eq!(page.heading, "Appearance");
        assert_eq!(
            page.rows[1].control,
            Control::Text {
                value: "Menl".into(),
                editing: true
            }
        );
        assert_eq!(page.footer, "~/config.toml");
    }

    /// The colors section leads with the theme, then one swatch per
    /// color a theme can set, each showing the theme's own color.
    #[test]
    fn the_colors_section_has_a_swatch_for_every_slot() {
        let config = config();
        let theme = ResolvedTheme::default();
        let state = SettingsState {
            section: 1,
            typing: Some((Setting::Color(Slot::Base("red")), "#00ff".into())),
            ..SettingsState::default()
        };
        let page = state.view(&config, "Tokyo Night Storm", &theme, "");
        assert_eq!(page.heading, "Theme and colors");
        assert_eq!(
            page.rows[0].control,
            Control::Choice("Tokyo Night Storm".into())
        );
        assert_eq!(page.rows.len(), 1 + Slot::all().len());
        assert_eq!(page.rows[1].label, "Background");
        assert_eq!(
            page.rows[1].control,
            Control::Swatch {
                color: theme.background,
                hex: theme.background.to_hex(),
                editing: false
            }
        );
        // Being typed, and not yet a color: the swatch keeps the old one.
        let red = page.rows.iter().find(|row| row.label == "Red").unwrap();
        assert_eq!(
            red.control,
            Control::Swatch {
                color: theme.ansi[1],
                hex: "#00ff".into(),
                editing: true
            }
        );
    }

    #[test]
    fn a_typed_color_must_be_a_hex_code() {
        let red = Setting::Color(Slot::Base("red"));
        assert!(red.typed("#12345").is_err());
        assert!(red.typed("tomato").is_err());
        assert_eq!(
            red.typed(" #FF8800 "),
            Ok(Change {
                setting: red,
                value: Value::Text("#FF8800".into())
            })
        );
        assert!(red.typed("ff880080").is_ok(), "eight digits, no #");
    }
}

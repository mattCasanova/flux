//! The settings screen's content: which settings it shows, how each
//! reads its value from the config, and what a press does to it.
//!
//! Plain data and pure functions; the app (`app/settings.rs`) shows
//! the page, applies a change to the running window and writes it to
//! the config file. A setting listed here is one that takes effect
//! without a restart unless its line of explanation says otherwise.

use flux_renderer::{Control, PageRow, PageView, RowPart};

use flux_types::{Color, ResolvedTheme};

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
            Setting::Color(slot) => return slot.label(),
            Setting::Theme => "Theme",
            Setting::FontSize => "Text size",
            Setting::FontFamily => "Font",
            Setting::LineHeight => "Line height",
            Setting::UiSize => "Interface text size",
            Setting::Padding => "Padding",
            Setting::BoldBright => "Bright bold text",
            Setting::InputColor => "Color the command line",
            Setting::CursorUnderline => "Underline cursor",
            Setting::CursorBlink => "Blinking cursor",
            Setting::SidebarVisible => "Show sidebar",
            Setting::SidebarWidth => "Sidebar width",
            Setting::SidebarRail => "Icons only",
            Setting::SidebarAnimate => "Slide open",
            Setting::RestoreTabs => "Restore tabs",
            Setting::ScrollbackLines => "Scrollback",
            Setting::ConfigFile => "Settings file",
            Setting::Shortcuts => "Keyboard shortcuts",
        };
        fixed.to_string()
    }

    pub(crate) fn detail(self) -> &'static str {
        match self {
            Setting::Theme => "A built-in theme is copied when you change it",
            Setting::Color(slot) => color_detail(slot),
            Setting::FontSize => "Terminal text, in points",
            Setting::FontFamily => "A monospace font installed on this computer",
            Setting::LineHeight => "Row height as a multiple of the text size",
            Setting::UiSize => {
                "The sidebar, menus and this page, in points. The page moves as it changes"
            }
            Setting::Padding => "Space between the window's edge and the text, in points",
            Setting::InputColor => {
                "As you type: green for a command that exists, red for one that does not"
            }
            Setting::CursorUnderline => "A bar under the character; off is a block over it",
            Setting::CursorBlink => "On and off about once a second",
            Setting::BoldBright => {
                "Draw bold text in the bright variant of its color, as iTerm does"
            }
            Setting::SidebarVisible => "The list of tabs down the left",
            Setting::SidebarWidth => "Of the full panel, in points",
            Setting::SidebarRail => "A rail of icons that opens over the panes under the pointer",
            Setting::SidebarAnimate => "Off makes the rail jump open and closed",
            Setting::RestoreTabs => "Reopen tabs and splits at launch. Starts with the next launch",
            Setting::ScrollbackLines => "Lines kept per pane. Applies to new tabs and splits",
            Setting::ConfigFile => "Everything here is saved to it, and it has more",
            Setting::Shortcuts => "Every key, on one sheet. Rebind them in the settings file",
        }
    }

    /// Where the setting lives in the config file: table and key.
    /// None for a row that is not a value.
    pub(crate) fn place(self) -> Option<(&'static str, &'static str)> {
        match self {
            Setting::Theme => Some(("theme", "name")),
            Setting::FontSize => Some(("font", "size")),
            Setting::FontFamily => Some(("font", "family")),
            Setting::LineHeight => Some(("font", "line_height")),
            Setting::UiSize => Some(("ui", "font_size")),
            // One number for both; see `Change::keys`.
            Setting::Padding => Some(("window", "padding_horizontal")),
            Setting::BoldBright => Some(("theme", "bold_is_bright")),
            Setting::InputColor => Some(("input", "color")),
            Setting::CursorUnderline => Some(("cursor", "style")),
            Setting::CursorBlink => Some(("cursor", "blink")),
            Setting::SidebarVisible => Some(("sidebar", "visible")),
            Setting::SidebarWidth => Some(("sidebar", "width")),
            Setting::SidebarRail => Some(("sidebar", "rail")),
            Setting::SidebarAnimate => Some(("sidebar", "animate")),
            Setting::RestoreTabs => Some(("session", "restore")),
            Setting::ScrollbackLines => Some(("scrollback", "lines")),
            // A color lives in the theme's file, not the config.
            Setting::ConfigFile | Setting::Shortcuts | Setting::Color(_) => None,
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
            Setting::Theme => Control::Choice(theme.to_string()),
            Setting::Color(slot) => {
                let color = slot.color_in(colors);
                Control::Swatch {
                    // What is typed so far shows as a color as soon
                    // as it is one.
                    color: typing.and_then(Color::from_hex).unwrap_or(color),
                    hex: typing.map_or_else(|| color.to_hex(), str::to_string),
                    editing: typing.is_some(),
                }
            }
            Setting::FontSize => Control::Stepper(plain(f64::from(config.font.size))),
            Setting::FontFamily => Control::Text {
                value: typing.unwrap_or(&config.font.family).to_string(),
                editing: typing.is_some(),
            },
            Setting::LineHeight => Control::Stepper(plain(round2(config.font.line_height))),
            Setting::UiSize => Control::Stepper(plain(f64::from(config.ui.font_size))),
            Setting::Padding => {
                Control::Stepper(plain(f64::from(config.window.padding_horizontal)))
            }
            Setting::BoldBright => Control::Toggle(config.theme.bold_is_bright.unwrap_or(true)),
            Setting::InputColor => Control::Toggle(config.input.color),
            Setting::CursorUnderline => Control::Toggle(config.cursor.style == "underline"),
            Setting::CursorBlink => Control::Toggle(config.cursor.blink),
            Setting::SidebarVisible => Control::Toggle(config.sidebar.visible),
            Setting::SidebarWidth => Control::Stepper(plain(f64::from(config.sidebar.width))),
            Setting::SidebarRail => Control::Toggle(config.sidebar.rail),
            Setting::SidebarAnimate => Control::Toggle(config.sidebar.animate),
            Setting::RestoreTabs => Control::Toggle(config.session.restore),
            Setting::ScrollbackLines => Control::Stepper(config.scrollback.lines.to_string()),
            Setting::ConfigFile => Control::Button("Open".into()),
            Setting::Shortcuts => Control::Button("Show".into()),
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
        let step = |value: f64, range| match up {
            Some(up) => {
                let next = stepped(value, range, up);
                // At an end, or outside the range already: a press
                // never moves a value the other way.
                if (up && next <= value) || (!up && next >= value) {
                    Outcome::Nothing
                } else {
                    set(Value::Float(next))
                }
            }
            None => Outcome::Nothing,
        };
        match self {
            Setting::Theme => Outcome::Run(Action::PickTheme),
            Setting::Color(slot) => Outcome::Edit(slot.color_in(colors).to_hex()),
            Setting::ConfigFile => Outcome::Run(Action::OpenConfig),
            Setting::Shortcuts => Outcome::Run(Action::ShowShortcuts),
            Setting::BoldBright => set(Value::Bool(!config.theme.bold_is_bright.unwrap_or(true))),
            Setting::InputColor => set(Value::Bool(!config.input.color)),
            Setting::CursorUnderline => set(Value::Text(
                if config.cursor.style == "underline" {
                    "block"
                } else {
                    "underline"
                }
                .into(),
            )),
            Setting::CursorBlink => set(Value::Bool(!config.cursor.blink)),
            Setting::SidebarVisible => set(Value::Bool(!config.sidebar.visible)),
            Setting::SidebarRail => set(Value::Bool(!config.sidebar.rail)),
            Setting::SidebarAnimate => set(Value::Bool(!config.sidebar.animate)),
            Setting::RestoreTabs => set(Value::Bool(!config.session.restore)),
            Setting::FontFamily => Outcome::Edit(config.font.family.clone()),
            Setting::FontSize => step(f64::from(config.font.size), FONT_SIZE),
            Setting::LineHeight => step(f64::from(config.font.line_height), LINE_HEIGHT),
            Setting::UiSize => step(f64::from(config.ui.font_size), UI_SIZE),
            Setting::Padding => step(f64::from(config.window.padding_horizontal), PADDING),
            Setting::SidebarWidth => step(f64::from(config.sidebar.width), SIDEBAR_WIDTH),
            Setting::ScrollbackLines => match up {
                Some(up) => {
                    let (least, most, by) = SCROLLBACK;
                    let now = i64::try_from(config.scrollback.lines).unwrap_or(most);
                    let next = if up { now + by } else { now - by }.clamp(least, most);
                    if next == now {
                        Outcome::Nothing
                    } else {
                        set(Value::Int(next))
                    }
                }
                None => Outcome::Nothing,
            },
        }
    }

    /// Whether the config file writes this setting's whole numbers
    /// without a decimal point (`width = 230`, not `230.0`).
    pub(crate) fn whole_numbers_are_integers(self) -> bool {
        matches!(self, Setting::Padding | Setting::SidebarWidth)
    }

    /// The change that typed text asks for, or why it cannot be one.
    pub(crate) fn typed(self, text: &str) -> Result<Change, String> {
        match self {
            Setting::FontFamily => {
                let family = text.trim();
                if family.is_empty() {
                    return Err("a font needs a name".into());
                }
                Ok(Change {
                    setting: self,
                    value: Value::Text(family.to_string()),
                })
            }
            Setting::Color(_) => {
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
    /// its setting is a bug in this file, and says so.
    pub(crate) fn apply(&self, config: &mut FluxConfig) {
        match (self.setting, &self.value) {
            (Setting::Theme, Value::Text(name)) => config.theme.name = Some(name.clone()),
            (Setting::FontSize, Value::Float(v)) => config.font.size = *v as f32,
            (Setting::FontFamily, Value::Text(family)) => config.font.family = family.clone(),
            (Setting::LineHeight, Value::Float(v)) => config.font.line_height = *v as f32,
            (Setting::UiSize, Value::Float(v)) => config.ui.font_size = *v as f32,
            (Setting::Padding, Value::Float(v)) => {
                config.window.padding_horizontal = *v as f32;
                config.window.padding_vertical = *v as f32;
            }
            (Setting::BoldBright, Value::Bool(v)) => config.theme.bold_is_bright = Some(*v),
            (Setting::InputColor, Value::Bool(v)) => config.input.color = *v,
            (Setting::CursorUnderline, Value::Text(style)) => config.cursor.style = style.clone(),
            (Setting::CursorBlink, Value::Bool(v)) => config.cursor.blink = *v,
            (Setting::SidebarVisible, Value::Bool(v)) => config.sidebar.visible = *v,
            (Setting::SidebarWidth, Value::Float(v)) => config.sidebar.width = *v as f32,
            (Setting::SidebarRail, Value::Bool(v)) => config.sidebar.rail = *v,
            (Setting::SidebarAnimate, Value::Bool(v)) => config.sidebar.animate = *v,
            (Setting::RestoreTabs, Value::Bool(v)) => config.session.restore = *v,
            (Setting::ScrollbackLines, Value::Int(v)) => {
                let (least, most, _) = SCROLLBACK;
                // In range by construction; clamped so the cast is
                // exact whatever built the change.
                config.scrollback.lines = (*v).clamp(least, most) as usize;
            }
            // Kept in the theme's file; the config does not hold it.
            (Setting::Color(_), Value::Text(_)) => {}
            (setting, value) => {
                unreachable!("{setting:?} cannot be set to {value:?}")
            }
        }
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
#[derive(Debug, Clone, Default, PartialEq)]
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
            Some(row) => row.saturating_add_signed(by as isize).min(last),
        };
        self.focus = Some(next);
        self.keep_in_view(next, fits);
    }

    /// Scroll by `by` rows, stopping at both ends.
    pub(crate) fn scroll(&mut self, by: i32, fits: usize) {
        let most = self.rows().len().saturating_sub(fits.max(1));
        self.first_row = self.first_row.saturating_add_signed(by as isize).min(most);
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
        let section = self.section.min(all.len() - 1);
        let (heading, rows) = &all[section];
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
        change.apply(&mut config);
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
                change.apply(&mut config);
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
        change.apply(&mut config);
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
        state.step(-(rows as i32 - 1), 3);
        assert_eq!((state.focus, state.first_row), (Some(0), 0));
        state.scroll(rows as i32 + 4, 3);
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

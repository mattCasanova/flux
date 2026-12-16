//! What each setting's control shows, and what a press or typed text
//! does to its value.

use flux_renderer::{Control, RowPart};
use flux_types::{Color, ResolvedTheme};

use crate::config::{ConfirmQuit, FluxConfig};
use crate::keys::Action;

use super::{Change, Outcome, Setting, Value, round2};

/// Limits a stepper stops at, and how far one press moves.
const FONT_SIZE: (f64, f64, f64) = (6.0, 48.0, 1.0);
const LINE_HEIGHT: (f64, f64, f64) = (0.8, 2.5, 0.05);
const UI_SIZE: (f64, f64, f64) = (10.0, 20.0, 1.0);
const PADDING: (f64, f64, f64) = (0.0, 64.0, 2.0);
const SIDEBAR_WIDTH: (f64, f64, f64) = (120.0, 480.0, 10.0);
/// The narrowest and widest the sidebar is set to here or by
/// dragging its edge, in points.
pub(crate) const SIDEBAR_WIDTH_RANGE: (f64, f64) = (SIDEBAR_WIDTH.0, SIDEBAR_WIDTH.1);
pub(super) const SCROLLBACK: (i64, i64, i64) = (1_000, 1_000_000, 1_000);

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

/// The answer a press moves "ask before quitting" to: the next of
/// the three, and round again.
const fn next_confirm_quit(now: ConfirmQuit) -> ConfirmQuit {
    match now {
        ConfirmQuit::Running => ConfirmQuit::Always,
        ConfirmQuit::Always => ConfirmQuit::Never,
        ConfirmQuit::Never => ConfirmQuit::Running,
    }
}

impl Setting {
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
            Self::ConfirmQuit => Control::Choice(
                match config.window.confirm_quit() {
                    ConfirmQuit::Running => "While a command runs",
                    ConfirmQuit::Always => "Always",
                    ConfirmQuit::Never => "Never",
                }
                .into(),
            ),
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
            Self::ConfirmQuit => set(Value::Text(
                next_confirm_quit(config.window.confirm_quit())
                    .name()
                    .into(),
            )),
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

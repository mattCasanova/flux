//! What each setting's control shows, and what a press or typed text
//! does to its value.

use flux_renderer::{Control, RowPart};
use flux_types::{Color, ResolvedTheme, num};

use crate::config::{ConfirmQuit, FluxConfig};
use crate::keys::Action;

use super::{Change, Outcome, Setting, Value, round2};

/// Where each stepper's + and − stop, and how far one press moves.
/// A typed number may go further: as far as the config file takes
/// (the ranges in `config.rs`, read by [`numbers`]).
const FONT_SIZE: (f64, f64, f64) = (6.0, 48.0, 1.0);
/// A press moves the line height by this much. Its buttons stop
/// where the config file does.
const LINE_HEIGHT_STEP: f64 = 0.05;
const UI_SIZE: (f64, f64, f64) = (10.0, 20.0, 1.0);
const PADDING: (f64, f64, f64) = (0.0, 64.0, 2.0);
const SIDEBAR_WIDTH: (f64, f64, f64) = (120.0, 480.0, 10.0);
/// The narrowest and widest the sidebar is set to by dragging its
/// edge, in points.
pub(crate) const SIDEBAR_WIDTH_RANGE: (f64, f64) = (SIDEBAR_WIDTH.0, SIDEBAR_WIDTH.1);
const SCROLLBACK: (i32, i32, i32) = (1_000, 1_000_000, 1_000);

/// One of the config file's ranges, as the page's numbers.
fn file_range((least, most): (f32, f32)) -> (f64, f64) {
    (round2(least), round2(most))
}

/// A number to two decimals: finer than any step here, and it keeps
/// 1.2500001 out of the config file.
fn two_decimals(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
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

/// Text being typed into a row, and whether all of it is selected:
/// the next key typed then replaces it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Typing<'t> {
    pub text: &'t str,
    pub selected: bool,
}

/// A setting that is a number: shown in a stepper, stepped by its
/// buttons, and typed over.
struct Number {
    setting: Setting,
    /// Where + and − stop, and how far one press moves.
    range: (f64, f64, f64),
    /// The least and the most a typed number may be: what the
    /// config file takes for this setting.
    typed_range: (f64, f64),
    /// Whole numbers only (a count of lines).
    whole: bool,
    /// The number as `config` has it, to two decimals.
    read: fn(&FluxConfig) -> f64,
}

/// Every setting that is a number.
fn numbers() -> [Number; 6] {
    use crate::config as file;
    let number = |setting, range, typed_range, read| Number {
        setting,
        range,
        typed_range: file_range(typed_range),
        whole: false,
        read,
    };
    let (least, most) = file_range(file::LINE_HEIGHT);
    let line_height = (least, most, LINE_HEIGHT_STEP);
    let (least, most, by) = SCROLLBACK;
    [
        number(Setting::FontSize, FONT_SIZE, file::FONT_SIZE, |c| {
            round2(c.font.size)
        }),
        number(Setting::LineHeight, line_height, file::LINE_HEIGHT, |c| {
            round2(c.font.line_height)
        }),
        number(Setting::UiSize, UI_SIZE, file::UI_FONT_SIZE_RANGE, |c| {
            round2(c.ui.font_size)
        }),
        number(Setting::Padding, PADDING, file::PADDING, |c| {
            round2(c.window.padding_horizontal)
        }),
        number(
            Setting::SidebarWidth,
            SIDEBAR_WIDTH,
            file::SIDEBAR_WIDTH,
            |c| round2(c.sidebar.width),
        ),
        Number {
            setting: Setting::ScrollbackLines,
            range: (f64::from(least), f64::from(most), f64::from(by)),
            // None at all is a scrollback the file takes.
            typed_range: (0.0, num::f64_from_usize(file::SCROLLBACK_MOST)),
            whole: true,
            read: |c| num::f64_from_usize(c.scrollback.lines),
        },
    ]
}

impl Number {
    /// `setting` as a number, if it is one.
    fn of(setting: Setting) -> Option<Self> {
        numbers()
            .into_iter()
            .find(|number| number.setting == setting)
    }

    /// The change that sets the number to `value`.
    const fn set(&self, value: f64) -> Change {
        Change {
            setting: self.setting,
            value: if self.whole {
                Value::Int(num::i64_from_f64(value))
            } else {
                Value::Float(value)
            },
        }
    }

    /// The control: a stepper showing the number, or the text being
    /// typed over it.
    fn control(&self, config: &FluxConfig, typing: Option<Typing<'_>>) -> Control {
        match typing {
            Some(Typing { text, selected }) => Control::StepperTyping {
                value: text.to_string(),
                selected,
            },
            None => Control::Stepper(plain((self.read)(config))),
        }
    }

    /// A press on `part` of the stepper. An arrow moves the number
    /// one step from where it is, on the step's grid or off it, and
    /// stops at the range's ends. A press on the number itself
    /// starts typing over it.
    fn pressed(&self, part: RowPart, config: &FluxConfig) -> Outcome {
        let value = (self.read)(config);
        let up = match part {
            RowPart::More => true,
            RowPart::Less => false,
            RowPart::Control => return Outcome::Edit(plain(value)),
            RowPart::Body => return Outcome::Nothing,
        };
        let (least, most, by) = self.range;
        // A number typed past where the buttons stop is not pulled
        // back by them: a press moves it one step toward their range
        // and never away.
        let next = two_decimals(if up {
            (value + by).min(most.max(value))
        } else {
            (value - by).max(least.min(value))
        });
        if (up && next > value) || (!up && next < value) {
            return Outcome::Set(self.set(next));
        }
        let name = self.setting.label().to_lowercase();
        if up && value > most {
            Outcome::Refused(format!("{name} is above {}, where + stops", plain(most)))
        } else if !up && value < least {
            Outcome::Refused(format!("{name} is below {}, where − stops", plain(least)))
        } else {
            // At an end of the buttons' range: nothing more to say.
            Outcome::Nothing
        }
    }

    /// The change typed `text` asks for. Text that is not a number,
    /// or a number outside what the config file takes, is refused
    /// with that range named: it is never moved to the nearest end.
    fn typed(&self, text: &str) -> Result<Change, String> {
        let (least, most) = self.typed_range;
        let refusal = || {
            format!(
                "{} is {} to {}",
                self.setting.label().to_lowercase(),
                plain(least),
                plain(most)
            )
        };
        let value: f64 = text.trim().parse().map_err(|e| {
            log::debug!("{text:?} typed for {:?} is not a number: {e}", self.setting);
            refusal()
        })?;
        let fits = value >= least && value <= most && (!self.whole || value.fract() == 0.0);
        if fits {
            Ok(self.set(two_decimals(value)))
        } else {
            Err(refusal())
        }
    }

    /// Whether `c` may be typed after `so_far`: a digit, or the one
    /// `.` of a number that may have one, and no more than two
    /// digits after it.
    fn takes(&self, so_far: &str, c: char) -> bool {
        match so_far.split_once('.') {
            Some((_, decimals)) => c.is_ascii_digit() && decimals.len() < 2,
            None => c.is_ascii_digit() || (c == '.' && !self.whole),
        }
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
        typing: Option<Typing<'_>>,
    ) -> Control {
        match self {
            Self::Theme => Control::Choice(theme.to_string()),
            Self::Color(slot) => {
                // A slot that cannot be read is said in the log by
                // `color_in`; its swatch is the text color.
                let color = slot.color_in(colors).unwrap_or(colors.foreground);
                let typed = typing.map(|typing| typing.text);
                Control::Swatch {
                    // What is typed so far shows as a color as soon
                    // as it is one.
                    color: typed.and_then(Color::from_hex).unwrap_or(color),
                    hex: typed.map_or_else(|| color.to_hex(), str::to_string),
                    editing: typing.is_some(),
                }
            }
            Self::FontFamily => Control::Text {
                value: match typing {
                    Some(typing) => typing.text.to_string(),
                    None => config.font.family.clone(),
                },
                editing: typing.is_some(),
            },
            Self::FontSize
            | Self::LineHeight
            | Self::UiSize
            | Self::Padding
            | Self::SidebarWidth
            | Self::ScrollbackLines => self.number_control(config, typing),
            Self::BoldBright => Control::Toggle(config.theme.bold_is_bright.unwrap_or(true)),
            Self::InputColor => Control::Toggle(config.input.color),
            Self::CompletionHidden => Control::Toggle(config.completion.show_hidden),
            Self::CursorUnderline => Control::Toggle(config.cursor.style == "underline"),
            Self::CursorBlink => Control::Toggle(config.cursor.blink),
            Self::SidebarVisible => Control::Toggle(config.sidebar.visible),
            Self::SidebarRail => Control::Toggle(config.sidebar.rail),
            Self::SidebarAnimate => Control::Toggle(config.sidebar.animate),
            Self::RestoreTabs => Control::Toggle(config.session.restore),
            Self::ClipboardWrite => Control::Toggle(config.terminal.osc52_write),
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
            Self::CompletionHidden => set(Value::Bool(!config.completion.show_hidden)),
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
            Self::ClipboardWrite => set(Value::Bool(!config.terminal.osc52_write)),
            Self::ConfirmQuit => set(Value::Text(
                next_confirm_quit(config.window.confirm_quit())
                    .name()
                    .into(),
            )),
            Self::FontFamily => Outcome::Edit(config.font.family.clone()),
            Self::FontSize
            | Self::LineHeight
            | Self::UiSize
            | Self::Padding
            | Self::SidebarWidth
            | Self::ScrollbackLines => self.number_pressed(part, config),
        }
    }

    /// A press on `part` of the stepper of a setting that is a number.
    fn number_pressed(self, part: RowPart, config: &FluxConfig) -> Outcome {
        let Some(number) = Number::of(self) else {
            log::error!("{self:?} is shown as a stepper and is not listed as a number");
            return Outcome::Nothing;
        };
        number.pressed(part, config)
    }

    /// The control of a setting that is a number.
    fn number_control(self, config: &FluxConfig, typing: Option<Typing<'_>>) -> Control {
        let Some(number) = Number::of(self) else {
            log::error!("{self:?} is shown as a stepper and is not listed as a number");
            return Control::None;
        };
        number.control(config, typing)
    }

    /// Whether the setting is a number, typed over in its stepper.
    pub(crate) fn is_number(self) -> bool {
        Number::of(self).is_some()
    }

    /// Whether `c` may be typed into the row after `so_far`. A
    /// number takes digits and one `.`; any other row takes anything.
    pub(crate) fn takes(self, so_far: &str, c: char) -> bool {
        Number::of(self).is_none_or(|number| number.takes(so_far, c))
    }

    /// Whether the config file writes this setting's whole numbers
    /// without a decimal point (`width = 230`, not `230.0`).
    pub(crate) const fn whole_numbers_are_integers(self) -> bool {
        matches!(self, Self::Padding | Self::SidebarWidth)
    }

    /// The change that typed text asks for, or why it cannot be one.
    pub(crate) fn typed(self, text: &str) -> Result<Change, String> {
        if let Some(number) = Number::of(self) {
            return number.typed(text);
        }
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

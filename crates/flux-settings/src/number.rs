use flux_config::{Config, rows as file};
use flux_math::num::{f32_from_u32, whole_i64};

use crate::change::Change;
use crate::constants::{
    Buttons, DECIMALS_KEPT, INTERFACE_SIZE_BUTTONS, LINE_HEIGHT_STEP, PADDING_BUTTONS,
    SCROLLBACK_BUTTONS, SIDEBAR_WIDTH_BUTTONS, TEXT_SIZE_BUTTONS,
};
use crate::rows::{Outcome, Part};
use crate::setting::Setting;

// A setting that is a number: shown in a stepper, moved by its buttons,
// and typed over. Ported from the old Flux's `settings/control.rs`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Number {
    setting: Setting,
    buttons: Buttons,
    // The least and the most a typed number may be: what the settings
    // file takes.
    typed: (f32, f32),
    // A count: no fraction.
    whole: bool,
    read: fn(&Config) -> f32,
    // None for a number its setting cannot hold, which none that passed
    // `typed` or came from a step is.
    set: fn(f32) -> Option<Change>,
}

impl Number {
    pub(crate) fn text_size() -> Self {
        Self::in_file(
            Setting::TextSize,
            TEXT_SIZE_BUTTONS,
            file::FONT_SIZE.kind,
            |config| config.font.size,
            |size| Some(Change::TextSize(size)),
        )
    }

    pub(crate) fn line_height() -> Self {
        let takes = file::FONT_LINE_HEIGHT.kind;
        Self::in_file(
            Setting::LineHeight,
            Buttons::new(takes.least, takes.most, LINE_HEIGHT_STEP),
            takes,
            |config| config.font.line_height,
            |height| Some(Change::LineHeight(height)),
        )
    }

    pub(crate) fn padding_across() -> Self {
        Self::in_file(
            Setting::PaddingAcross,
            PADDING_BUTTONS,
            file::WINDOW_PADDING_HORIZONTAL.kind,
            |config| config.window.padding.across,
            |points| Some(Change::PaddingAcross(points)),
        )
    }

    pub(crate) fn padding_down() -> Self {
        Self::in_file(
            Setting::PaddingDown,
            PADDING_BUTTONS,
            file::WINDOW_PADDING_VERTICAL.kind,
            |config| config.window.padding.down,
            |points| Some(Change::PaddingDown(points)),
        )
    }

    pub(crate) fn sidebar_width() -> Self {
        Self::in_file(
            Setting::SidebarWidth,
            SIDEBAR_WIDTH_BUTTONS,
            file::SIDEBAR_WIDTH.kind,
            |config| config.sidebar.width,
            |points| Some(Change::SidebarWidth(points)),
        )
    }

    pub(crate) fn interface_size() -> Self {
        Self::in_file(
            Setting::InterfaceSize,
            INTERFACE_SIZE_BUTTONS,
            file::UI_FONT_SIZE.kind,
            |config| config.ui.font_size,
            |points| Some(Change::InterfaceSize(points)),
        )
    }

    pub(crate) fn scrollback() -> Self {
        let takes = file::SCROLLBACK_LINES.kind;
        Self {
            setting: Setting::Scrollback,
            buttons: SCROLLBACK_BUTTONS,
            typed: (f32_from_u32(takes.least), f32_from_u32(takes.most)),
            whole: true,
            read: |config| f32_from_u32(config.scrollback.lines),
            set: |lines| {
                let lines = whole_i64(lines).and_then(|lines| u32::try_from(lines).ok())?;
                Some(Change::Scrollback(lines))
            },
        }
    }

    fn in_file(
        setting: Setting,
        buttons: Buttons,
        takes: flux_config::Number,
        read: fn(&Config) -> f32,
        set: fn(f32) -> Option<Change>,
    ) -> Self {
        Self {
            setting,
            buttons,
            typed: (takes.least, takes.most),
            whole: false,
            read,
            set,
        }
    }

    // The number as the page shows it and as a person would type it: no
    // `.0` on a whole number.
    pub(crate) fn shown(&self, config: &Config) -> String {
        plain(self.value(config))
    }

    fn value(&self, config: &Config) -> f32 {
        two_decimals((self.read)(config))
    }

    // A press on a part of the stepper. A button moves the number one step
    // from where it is, on the step's grid or off it, and stops at the
    // buttons' ends. A press on the number itself begins typing over it.
    pub(crate) fn pressed(&self, part: Part, config: &Config) -> Outcome {
        let value = self.value(config);
        let up = match part {
            Part::More => true,
            Part::Less => false,
            Part::Control => return Outcome::Edit(plain(value)),
            Part::Body => return Outcome::Nothing,
        };
        let Buttons { least, most, by } = self.buttons;
        // A number typed past where the buttons stop is not pulled back by
        // them: a press moves it one step toward their range and never away.
        let next = two_decimals(if up {
            (value + by).min(most.max(value))
        } else {
            (value - by).max(least.min(value))
        });
        if (up && next > value) || (!up && next < value) {
            return self.change(next).map_or(Outcome::Nothing, Outcome::Set);
        }
        let name = self.setting.label().to_lowercase();
        if up && value > most {
            Outcome::Refused(format!("{name} is above {}, where + stops", plain(most)))
        } else if !up && value < least {
            Outcome::Refused(format!("{name} is below {}, where − stops", plain(least)))
        } else {
            // At an end of the buttons' range, with nothing more to say.
            Outcome::Nothing
        }
    }

    // The change typed text asks for. Text that is no number, or a number
    // outside what the file takes, is refused with that range named: it is
    // never moved to the nearest end.
    pub(crate) fn typed(&self, text: &str) -> Result<Change, String> {
        let (least, most) = self.typed;
        let refusal = || {
            format!(
                "{} is {} to {}",
                self.setting.label().to_lowercase(),
                plain(least),
                plain(most)
            )
        };
        let Ok(value) = text.trim().parse::<f32>() else {
            return Err(refusal());
        };
        let fits = value >= least && value <= most && (!self.whole || value.fract() == 0.0);
        if !fits {
            return Err(refusal());
        }
        self.change(two_decimals(value)).ok_or_else(refusal)
    }

    // A digit, or the point of a number that may have one.
    pub(crate) const fn takes(&self, typed: char) -> bool {
        typed.is_ascii_digit() || (typed == '.' && !self.whole)
    }

    fn change(&self, to: f32) -> Option<Change> {
        let change = (self.set)(to);
        if change.is_none() {
            log::error!("{:?} cannot be set to {to}: nothing changes", self.setting);
        }
        change
    }
}

fn two_decimals(value: f32) -> f32 {
    (value * DECIMALS_KEPT).round() / DECIMALS_KEPT
}

fn plain(value: f32) -> String {
    format!("{value}")
}

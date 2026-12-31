use flux_config::{Config, CursorStyle, FontStyle, FontWeight};
use flux_theme::Slot;

use crate::change::Change;
use crate::constants::SECTIONS;
use crate::fonts::{self, Which};
use crate::has::Has;
use crate::number::Number;
use crate::setting::Setting;
use crate::{color, theme, weight};

// What a row offers to change its value. The view draws it, and the
// model says what a press on it means.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Control {
    Toggle(bool),
    // A number, with a button either side to lower and raise it.
    Stepper(String),
    // One of a list, which a press opens.
    Choice(String),
    // A color, by its code: a swatch of it, and the code to type over.
    Swatch(String),
}

// One of the things a row's list offers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    pub says: String,
    // The one the window has.
    pub is_current: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub setting: Setting,
    pub control: Control,
}

// Where on a row a press lands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Part {
    Body,
    Control,
    Less,
    More,
}

// What a press on a row asks for.
#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    Nothing,
    Set(Change),
    // Nothing changes, and this says why.
    Refused(String),
    // Begin typing over the row's text, which is this now.
    Edit(String),
    // Open the row's list (`choices`).
    Choose,
}

// What kind of row a setting is: every setting is one of the six.
enum Kind {
    Number(Number),
    Toggle {
        read: fn(&Config) -> bool,
        set: fn(bool) -> Change,
    },
    Font(Which),
    Theme,
    Weight,
    Color(Slot),
}

fn kind(setting: Setting) -> Kind {
    let toggle = |read, set| Kind::Toggle { read, set };
    match setting {
        Setting::TextSize => Kind::Number(Number::text_size()),
        Setting::LineHeight => Kind::Number(Number::line_height()),
        Setting::PaddingAcross => Kind::Number(Number::padding_across()),
        Setting::PaddingDown => Kind::Number(Number::padding_down()),
        Setting::SidebarWidth => Kind::Number(Number::sidebar_width()),
        Setting::Scrollback => Kind::Number(Number::scrollback()),
        Setting::InterfaceSize => Kind::Number(Number::interface_size()),
        Setting::Font => Kind::Font(Which::Terminal),
        Setting::InterfaceFont => Kind::Font(Which::Interface),
        Setting::Theme => Kind::Theme,
        Setting::InterfaceWeight => Kind::Weight,
        Setting::Color(slot) => Kind::Color(slot),
        Setting::AllFonts => toggle(|config| config.ui.all_fonts, Change::AllFonts),
        Setting::Bold => toggle(
            |config| config.font.weight == FontWeight::Bold,
            Change::Bold,
        ),
        Setting::Italic => toggle(
            |config| config.font.style == FontStyle::Italic,
            Change::Italic,
        ),
        Setting::BoldIsBright => toggle(|config| config.theme.bold_is_bright, Change::BoldIsBright),
        Setting::InputColor => toggle(|config| config.input.color, Change::InputColor),
        Setting::CompletionHidden => toggle(
            |config| config.completion.show_hidden,
            Change::CompletionHidden,
        ),
        Setting::CursorUnderline => toggle(
            |config| config.cursor.style == CursorStyle::Underline,
            Change::CursorUnderline,
        ),
        Setting::CursorBlink => toggle(|config| config.cursor.blink, Change::CursorBlink),
        Setting::RestoreTabs => toggle(|config| config.session.restore, Change::RestoreTabs),
        Setting::ProgramsCopy => toggle(|config| config.terminal.osc52_write, Change::ProgramsCopy),
        Setting::SidebarShown => toggle(|config| config.sidebar.shown, Change::SidebarShown),
        Setting::SidebarRail => toggle(|config| config.sidebar.rail, Change::SidebarRail),
        Setting::SidebarAnimate => toggle(|config| config.sidebar.animate, Change::SidebarAnimate),
        Setting::FooterShown => toggle(|config| config.footer.show, Change::FooterShown),
        Setting::FooterMuted => toggle(|config| config.footer.muted, Change::FooterMuted),
    }
}

#[must_use]
pub fn is_number(setting: Setting) -> bool {
    matches!(kind(setting), Kind::Number(_))
}

fn control(setting: Setting, has: &Has) -> Control {
    let config = &has.config;
    match kind(setting) {
        Kind::Number(number) => Control::Stepper(number.shown(config)),
        Kind::Toggle { read, .. } => Control::Toggle(read(config)),
        Kind::Font(which) => Control::Choice(fonts::shown(which, has)),
        Kind::Theme => Control::Choice(theme::shown(has)),
        Kind::Weight => Control::Choice(weight::shown(has)),
        Kind::Color(slot) => Control::Swatch(color::shown(slot, has)),
    }
}

// The rows of a section, each with its value in what the window has, so
// a row says what the window has. A section the page does not have is
// said in the log and has no rows.
#[must_use]
pub fn rows(section: usize, has: &Has) -> Vec<Row> {
    let Some(section) = SECTIONS.get(section) else {
        log::error!("the settings page has no section {section}: no rows are shown");
        return Vec::new();
    };
    let row = |setting: &Setting| Row {
        setting: *setting,
        control: control(*setting, has),
    };
    section.rows.iter().map(row).collect()
}

// What a press on `part` of a setting's row asks for. The keys ask a
// toggle for less and more too: off, and on; and a list for the one
// before and the one after.
#[must_use]
pub fn pressed(setting: Setting, part: Part, has: &Has) -> Outcome {
    let config = &has.config;
    match kind(setting) {
        Kind::Number(number) => number.pressed(part, config),
        Kind::Toggle { read, set } => {
            let on = read(config);
            let to = match part {
                Part::Body | Part::Control => !on,
                Part::Less => false,
                Part::More => true,
            };
            if to == on {
                Outcome::Nothing
            } else {
                Outcome::Set(set(to))
            }
        }
        Kind::Font(which) => match part {
            Part::Control => Outcome::Choose,
            Part::Less => fonts::stepped(which, false, has),
            Part::More => fonts::stepped(which, true, has),
            Part::Body => Outcome::Nothing,
        },
        Kind::Theme => match part {
            Part::Control => Outcome::Choose,
            Part::Less => theme::stepped(false, has),
            Part::More => theme::stepped(true, has),
            Part::Body => Outcome::Nothing,
        },
        Kind::Weight => match part {
            Part::Control => Outcome::Choose,
            Part::Less => weight::stepped(false, has),
            Part::More => weight::stepped(true, has),
            Part::Body => Outcome::Nothing,
        },
        Kind::Color(slot) if part == Part::Control => Outcome::Edit(color::shown(slot, has)),
        // Only its field is pressed.
        Kind::Color(_) => Outcome::Nothing,
    }
}

// What the list of a setting's row offers, in order. None for a row with
// no list.
#[must_use]
pub fn choices(setting: Setting, has: &Has) -> Vec<Choice> {
    match kind(setting) {
        Kind::Theme => theme::choices(has),
        Kind::Weight => weight::choices(has),
        Kind::Font(which) => fonts::choices(which, has),
        Kind::Number(_) | Kind::Toggle { .. } | Kind::Color(_) => Vec::new(),
    }
}

// What picking the one at `index` of a setting's list asks for.
#[must_use]
pub fn chosen(setting: Setting, index: usize, has: &Has) -> Outcome {
    match kind(setting) {
        Kind::Theme => theme::chosen(index, has),
        Kind::Weight => weight::chosen(index, has),
        Kind::Font(which) => fonts::chosen(which, index, has),
        Kind::Number(_) | Kind::Toggle { .. } | Kind::Color(_) => {
            log::error!(
                "{} has no list to pick from: nothing is changed",
                setting.label()
            );
            Outcome::Nothing
        }
    }
}

// The change text typed into a setting's row asks for, or why it can be
// none, in words for a notice.
pub fn typed(setting: Setting, text: &str) -> Result<Change, String> {
    match kind(setting) {
        Kind::Number(number) => number.typed(text),
        Kind::Color(slot) => color::typed(slot, text),
        Kind::Toggle { .. } | Kind::Font(_) | Kind::Theme | Kind::Weight => {
            Err(format!("{} is not typed", setting.label()))
        }
    }
}

// Whether a character may be typed into a setting's row: a number takes
// digits and a point, a color's code its digits, and a name anything that
// is not a control.
#[must_use]
pub fn takes(setting: Setting, typed: char) -> bool {
    match kind(setting) {
        Kind::Number(number) => number.takes(typed),
        Kind::Color(_) => color::takes(typed),
        Kind::Toggle { .. } | Kind::Font(_) | Kind::Theme | Kind::Weight => false,
    }
}

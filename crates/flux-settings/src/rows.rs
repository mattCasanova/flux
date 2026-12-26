use flux_config::{Config, CursorStyle, FontStyle, FontWeight};

use crate::change::Change;
use crate::constants::SECTIONS;
use crate::number::Number;
use crate::setting::Setting;

// What a row offers to change its value. The view draws it, and the
// model says what a press on it means.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Control {
    Toggle(bool),
    // A number, with a button either side to lower and raise it.
    Stepper(String),
    // A line to type over.
    Text(String),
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
}

// What kind of row a setting is: every setting is one of the three.
enum Kind {
    Number(Number),
    Toggle {
        read: fn(&Config) -> bool,
        set: fn(bool) -> Change,
    },
    Font,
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
        Setting::Font => Kind::Font,
        Setting::Bold => toggle(
            |config| config.font.weight == FontWeight::Bold,
            Change::Bold,
        ),
        Setting::Italic => toggle(
            |config| config.font.style == FontStyle::Italic,
            Change::Italic,
        ),
        Setting::BoldIsBright => toggle(|config| config.theme.bold_is_bright, Change::BoldIsBright),
        Setting::CursorUnderline => toggle(
            |config| config.cursor.style == CursorStyle::Underline,
            Change::CursorUnderline,
        ),
        Setting::SidebarShown => toggle(|config| config.sidebar.shown, Change::SidebarShown),
        Setting::SidebarRail => toggle(|config| config.sidebar.rail, Change::SidebarRail),
        Setting::SidebarAnimate => toggle(|config| config.sidebar.animate, Change::SidebarAnimate),
    }
}

// A number is opened whole, to be typed over, and one half typed is
// dropped where a half-typed name is kept.
#[must_use]
pub fn is_number(setting: Setting) -> bool {
    matches!(kind(setting), Kind::Number(_))
}

fn control(setting: Setting, config: &Config) -> Control {
    match kind(setting) {
        Kind::Number(number) => Control::Stepper(number.shown(config)),
        Kind::Toggle { read, .. } => Control::Toggle(read(config)),
        Kind::Font => Control::Text(config.font.family.clone()),
    }
}

// The rows of a section, each with its value in `config`: the settings
// the window runs on, so a row says what the window has. A section the
// page does not have is said in the log and has no rows.
#[must_use]
pub fn rows(section: usize, config: &Config) -> Vec<Row> {
    let Some(section) = SECTIONS.get(section) else {
        log::error!("the settings page has no section {section}: no rows are shown");
        return Vec::new();
    };
    let row = |setting: &Setting| Row {
        setting: *setting,
        control: control(*setting, config),
    };
    section.rows.iter().map(row).collect()
}

// What a press on `part` of a setting's row asks for. The keys ask a
// toggle for less and more too: off, and on.
#[must_use]
pub fn pressed(setting: Setting, part: Part, config: &Config) -> Outcome {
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
        Kind::Font if part == Part::Control => Outcome::Edit(config.font.family.clone()),
        Kind::Font => Outcome::Nothing,
    }
}

// The change text typed into a setting's row asks for, or why it can be
// none, in words for a notice.
pub fn typed(setting: Setting, text: &str) -> Result<Change, String> {
    match kind(setting) {
        Kind::Number(number) => number.typed(text),
        Kind::Font => {
            let family = text.trim();
            if family.is_empty() {
                return Err("a font needs a name".to_owned());
            }
            Ok(Change::Font(family.to_owned()))
        }
        Kind::Toggle { .. } => Err(format!("{} is not typed", setting.label())),
    }
}

// Whether a character may be typed into a setting's row: a number takes
// digits and a point, and a name anything that is not a control.
#[must_use]
pub fn takes(setting: Setting, typed: char) -> bool {
    match kind(setting) {
        Kind::Number(number) => number.takes(typed),
        Kind::Font => !typed.is_control(),
        Kind::Toggle { .. } => false,
    }
}

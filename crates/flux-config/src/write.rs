use std::path::PathBuf;

use flux_file::{Change, NewValue, Writer, Written};
use flux_math::num::whole_i64;

use crate::constants::FORMAT;
use crate::setting::{Choice, Name, Number, OnOrOff, Setting, Text, Whole};

// The settings file, as something to save a setting in: one line of
// it, the rest left as the person wrote it. A save does not wait for
// the disk (`flux-file`'s `Writer`): what became of it is told to
// `report`, on the writing thread.
#[derive(Debug)]
pub struct SettingsFile {
    writer: Writer,
}

impl SettingsFile {
    pub fn open<R>(file: PathBuf, report: R) -> std::io::Result<Self>
    where
        R: Fn(Written) + Send + 'static,
    {
        Writer::start(file, FORMAT, report).map(|writer| Self { writer })
    }

    // False where no report of these will come: the thread that writes
    // has ended.
    #[must_use]
    pub fn save(&self, changes: Vec<Change>) -> bool {
        self.writer.set(changes)
    }
}

// A setting's line of the file with a new value in it: what `save` is
// handed. Each kind of row takes the value its reader gives.
impl<K> Setting<K> {
    const fn line(&self, to: NewValue) -> Change {
        Change {
            table: Some(self.section),
            key: self.key,
            to,
        }
    }
}

impl Setting<OnOrOff> {
    #[must_use]
    pub const fn set_to(&self, on: bool) -> Change {
        self.line(NewValue::Flag(on))
    }
}

impl Setting<Number> {
    #[must_use]
    pub fn set_to(&self, value: f32) -> Change {
        self.line(number(value))
    }
}

impl Setting<Whole> {
    #[must_use]
    pub fn set_to(&self, value: u32) -> Change {
        self.line(NewValue::Whole(i64::from(value)))
    }
}

impl Setting<Text> {
    #[must_use]
    pub fn set_to(&self, text: &str) -> Change {
        self.line(NewValue::Text(text.to_owned()))
    }
}

impl Setting<Name> {
    #[must_use]
    pub fn set_to(&self, name: &str) -> Change {
        self.line(NewValue::Text(name.to_owned()))
    }
}

impl<T: Copy + PartialEq + std::fmt::Debug> Setting<Choice<T>> {
    #[must_use]
    pub fn set_to(&self, value: T) -> Change {
        self.line(NewValue::Text(self.kind.word(value).to_owned()))
    }
}

// As a person would write it, and as the old Flux did: `width = 269`,
// not `269.0`, and `line_height = 1.05`, not the 1.0499999523162842 that
// the same `f32` is as an `f64`.
fn number(value: f32) -> NewValue {
    whole_i64(value).map_or_else(|| NewValue::Number(as_written(value)), NewValue::Whole)
}

// An `f32` prints as the shortest number that reads back as itself, and
// that number is the one the person meant.
fn as_written(value: f32) -> f64 {
    value.to_string().parse().unwrap_or_else(|error| {
        log::error!("{value} does not read back as a number ({error}): written as it is held");
        f64::from(value)
    })
}

#[cfg(test)]
mod tests {
    use flux_file::NewValue;

    use super::number;
    use crate::config::CursorStyle;
    use crate::constants::{
        CURSOR_STYLE, FONT_FAMILY, FONT_LINE_HEIGHT, SCROLLBACK_LINES, SIDEBAR_VISIBLE,
        SIDEBAR_WIDTH, THEME_NAME,
    };

    #[test]
    fn a_whole_width_is_written_with_no_fraction() {
        assert_eq!(number(269.0), NewValue::Whole(269));
        assert_eq!(number(269.5), NewValue::Number(269.5));
    }

    #[test]
    fn a_number_is_written_as_a_person_would_write_it() {
        assert_eq!(number(1.05), NewValue::Number(1.05));
        assert_eq!(
            FONT_LINE_HEIGHT.set_to(1.2 + 0.05).to_string(),
            "[font] line_height = 1.25"
        );
    }

    #[test]
    fn each_kind_of_row_makes_its_line_of_the_file() {
        assert_eq!(
            SIDEBAR_WIDTH.set_to(300.0).to_string(),
            "[sidebar] width = 300"
        );
        assert_eq!(
            SIDEBAR_VISIBLE.set_to(false).to_string(),
            "[sidebar] visible = false"
        );
        assert_eq!(
            SCROLLBACK_LINES.set_to(5_000).to_string(),
            "[scrollback] lines = 5000"
        );
        assert_eq!(
            FONT_FAMILY.set_to("Menlo").to_string(),
            "[font] family = \"Menlo\""
        );
        assert_eq!(
            THEME_NAME.set_to("nord").to_string(),
            "[theme] name = \"nord\""
        );
        assert_eq!(
            CURSOR_STYLE.set_to(CursorStyle::Underline).to_string(),
            "[cursor] style = \"underline\""
        );
    }
}

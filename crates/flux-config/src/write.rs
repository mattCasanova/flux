use std::path::PathBuf;

use flux_file::{Change, NewValue, Writer, Written};
use flux_math::num::whole_i64;

use crate::constants::{FORMAT, SIDEBAR_WIDTH};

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

// The old Flux's, for a width the person dragged to.
#[must_use]
pub fn sidebar_width(width: f32) -> Change {
    Change {
        table: SIDEBAR_WIDTH.section,
        key: SIDEBAR_WIDTH.key,
        to: number(width),
    }
}

// As a person would write it, and as the old Flux did: `width = 269`,
// not `269.0`.
fn number(value: f32) -> NewValue {
    whole_i64(value).map_or_else(|| NewValue::Number(f64::from(value)), NewValue::Whole)
}

#[cfg(test)]
mod tests {
    use flux_file::NewValue;

    use super::{number, sidebar_width};

    #[test]
    fn a_whole_width_is_written_with_no_fraction() {
        assert_eq!(number(269.0), NewValue::Whole(269));
        assert_eq!(number(269.5), NewValue::Number(269.5));
    }

    #[test]
    fn the_sidebars_width_is_the_width_line_under_sidebar() {
        assert_eq!(sidebar_width(300.0).to_string(), "[sidebar] width = 300");
    }
}

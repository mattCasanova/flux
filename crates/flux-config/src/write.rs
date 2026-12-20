use std::path::PathBuf;

use flux_file::{Change, NewValue, Writer, Written};
use flux_math::num::whole_i64;

use crate::constants::{FORMAT, SIDEBAR, WIDTH};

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

    // The old Flux's, for a width the person dragged to.
    pub fn save_sidebar_width(&self, width: f32) {
        self.writer.set(vec![sidebar_width(width)]);
    }
}

fn sidebar_width(width: f32) -> Change {
    Change {
        table: SIDEBAR,
        key: WIDTH,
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
    use std::sync::mpsc::channel;

    use flux_file::NewValue;
    use flux_testdir::Scratch;

    use super::{SettingsFile, number, sidebar_width};
    use crate::read::read;

    #[test]
    fn a_whole_width_is_written_with_no_fraction() {
        assert_eq!(number(269.0), NewValue::Whole(269));
        assert_eq!(number(269.5), NewValue::Number(269.5));
    }

    #[test]
    fn the_sidebars_width_is_the_width_line_under_sidebar() {
        assert_eq!(sidebar_width(300.0).to_string(), "[sidebar] width = 300");
    }

    #[test]
    fn the_width_saved_is_the_width_read_back_and_the_rest_of_the_file_stands() {
        let before = "# mine\n[window]\ntitle = \"Flux\" # short\n\n[sidebar]\nvisible = false\nwidth = 200\n";
        let scratch = Scratch::with_files("config-save-width", &[("config.toml", before)]);
        let file = scratch.path().join("config.toml");
        let (reports, arriving) = channel();
        let settings = SettingsFile::open(file.clone(), move |written| {
            let _unheard = reports.send(written);
        })
        .unwrap_or_else(|error| panic!("{error}"));
        settings.save_sidebar_width(300.0);
        let written = arriving.recv().unwrap_or_else(|error| panic!("{error}"));
        assert!(written.result.is_ok(), "{:?}", written.result);

        let text = std::fs::read_to_string(&file).unwrap_or_else(|error| panic!("{error}"));
        assert_eq!(text, before.replacen("width = 200", "width = 300", 1));
        let loaded = read(&file)
            .unwrap_or_else(|error| panic!("{error}"))
            .unwrap_or_else(|| panic!("no file"));
        assert!((loaded.config.sidebar.width - 300.0).abs() < f32::EPSILON);
        assert!(!loaded.config.sidebar.shown);
        assert_eq!(loaded.problems, []);
    }

    #[test]
    fn a_settings_file_dropped_has_saved_what_it_was_asked_to() {
        let scratch = Scratch::with_files(
            "config-save-width-drop",
            &[("config.toml", "[theme]\nname = \"nord\"\n")],
        );
        let file = scratch.path().join("config.toml");
        let settings =
            SettingsFile::open(file.clone(), |_| {}).unwrap_or_else(|error| panic!("{error}"));
        settings.save_sidebar_width(300.0);
        drop(settings);
        let text = std::fs::read_to_string(&file).unwrap_or_else(|error| panic!("{error}"));
        assert_eq!(text, "[theme]\nname = \"nord\"\n\n[sidebar]\nwidth = 300\n");
    }
}

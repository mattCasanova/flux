use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Instant, SystemTime};

use flux_lookup::LookupWorker;
use flux_theme::Themes;

use crate::constants::{SETTINGS_LOOKED_AT_EVERY, THEME_FILE_ENDS};
use crate::inbox::Messenger;
use crate::live::{FaceNamed, Live, SettingsRead};
use crate::news::News;
use crate::settings;

// The old Flux's way (`reload.rs`): a look at the settings file, and at the
// file of the theme it names, about once a second, and no package that
// watches files. A look is two `stat` calls, made on a thread of its own, as
// a folder on a network may take any time. The engine says when: it alone
// reads the clock.
#[derive(Debug)]
pub struct SettingsWatch {
    worker: Option<LookupWorker<Look>>,
    next: Option<Instant>,
    // A read is owed: the next look reads the file whatever its stamp
    // says. Shared with the thread that looks, which takes it.
    owed: Arc<AtomicBool>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Look;

// When a file was last written and how long it is; none where it is not
// there or cannot be asked.
type Stamp = Option<(SystemTime, u64)>;

#[derive(Debug)]
struct Files {
    settings: PathBuf,
    themes_folder: PathBuf,
    themes: Themes,
}

#[derive(Debug)]
struct Watched {
    files: Files,
    seen: Option<Seen>,
}

impl Watched {
    fn look(&mut self, whatever_the_stamps: bool) -> Option<SettingsRead> {
        look(&self.files, &mut self.seen, whatever_the_stamps)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Seen {
    settings: Stamp,
    theme: Stamp,
    theme_name: Option<String>,
}

impl SettingsWatch {
    // Looks at nothing: there is no settings folder, or this is a test.
    #[must_use]
    pub fn none() -> Self {
        Self {
            worker: None,
            next: None,
            owed: Arc::new(AtomicBool::new(false)),
        }
    }

    pub(crate) fn start(folder: &Path, messenger: Messenger) -> Self {
        let files = Files {
            settings: flux_config::file_in(folder),
            themes_folder: flux_config::themes_in(folder),
            themes: settings::themes(Some(folder)),
        };
        // Behind a lock: what loads a theme keeps what it has said once, and
        // a question may be taken by any of the worker's threads.
        let watched = Mutex::new(Watched { files, seen: None });
        let owed = Arc::new(AtomicBool::new(false));
        let asked_for = Arc::clone(&owed);
        let worker = LookupWorker::start(move |Look| {
            // Taken before the file is read: one owed after this is the
            // next look's.
            let is_owed = asked_for.swap(false, Ordering::SeqCst);
            let read = if let Ok(mut watched) = watched.lock() {
                watched.look(is_owed)
            } else {
                log::error!(
                    "a panic left what was seen of the settings file half-changed: it is looked at no more"
                );
                None
            };
            if let Some(read) = read {
                messenger.tell(News::Settings(read));
            }
        });
        Self {
            worker: Some(worker),
            next: None,
            owed,
        }
    }

    // The engine dropped a read, or Flux's own write has landed: the file
    // is read at the next look, which is due at once, though the look
    // that noted its stamp found it no different.
    pub(crate) fn owe(&mut self) {
        self.owed.store(true, Ordering::SeqCst);
        self.next = None;
    }

    // Asks for a look where one is due, and says when the next is.
    pub(crate) fn look(&mut self, now: Instant) -> Option<Instant> {
        let worker = self.worker.as_mut()?;
        if self.next.is_none_or(|due| now >= due) {
            worker.ask(Look, now);
            self.next = Some(now + SETTINGS_LOOKED_AT_EVERY);
        }
        self.next
    }
}

fn stamp(file: &Path) -> Stamp {
    let about = fs::metadata(file).ok()?;
    Some((about.modified().ok()?, about.len()))
}

fn theme_file(files: &Files, name: Option<&str>) -> Stamp {
    let name = name?;
    stamp(
        &files
            .themes_folder
            .join(format!("{name}.{THEME_FILE_ENDS}")),
    )
}

// The first look only notes what is there: the engine started on that. A
// later one that finds either file changed reads both again, and so does
// any look where a read is owed.
fn look(files: &Files, seen: &mut Option<Seen>, whatever_the_stamps: bool) -> Option<SettingsRead> {
    let settings = stamp(&files.settings);
    let named_before = match seen.as_ref() {
        None if !whatever_the_stamps => {
            let theme_name = name_in(&files.settings);
            *seen = Some(Seen {
                settings,
                theme: theme_file(files, theme_name.as_deref()),
                theme_name,
            });
            return None;
        }
        None => None,
        Some(before) => {
            let theme = theme_file(files, before.theme_name.as_deref());
            if !whatever_the_stamps && settings == before.settings && theme == before.theme {
                return None;
            }
            before.theme_name.clone()
        }
    };
    let (read, theme_name) = read(files, named_before);
    *seen = Some(Seen {
        settings,
        theme: theme_file(files, theme_name.as_deref()),
        theme_name,
    });
    read
}

fn name_in(file: &Path) -> Option<String> {
    match flux_config::read(file) {
        Ok(Some(loaded)) => loaded.config.theme.name,
        Ok(None) | Err(_) => None,
    }
}

// What was read, and the theme the file names now: the one it named before
// where it cannot be read.
fn read(files: &Files, named_before: Option<String>) -> (Option<SettingsRead>, Option<String>) {
    let loaded = match flux_config::read(&files.settings) {
        Ok(Some(loaded)) => loaded,
        Ok(None) => {
            log::warn!("the settings file is gone: Flux keeps what it had");
            return (None, named_before);
        }
        Err(error) => {
            let why = flux_log::chain(&error);
            log::warn!("settings file: {why}; Flux keeps what it had");
            let refused = format!("settings file: {why}");
            return (Some(SettingsRead::Refused(refused)), named_before);
        }
    };
    settings::say(&loaded);
    let name = loaded.config.theme.name.clone();
    let read = match settings::theme(&files.themes, name.as_deref()) {
        Ok(theme) => SettingsRead::Taken {
            live: Live::of(&loaded.config),
            theme: Box::new(theme),
            problems: loaded.problems.iter().map(ToString::to_string).collect(),
            face: FaceNamed::of(&loaded.config.font),
        },
        Err(error) => {
            let why = flux_log::chain(&error);
            log::error!("no theme could be loaded: {why}; Flux keeps what it had");
            SettingsRead::Refused(format!("theme: {why}"))
        }
    };
    (Some(read), name)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;
    use std::time::{Duration, Instant};

    use flux_testdir::Scratch;

    use super::{Files, SettingsWatch, look};
    use crate::live::SettingsRead;
    use crate::settings;

    fn files(folder: &Path) -> Files {
        Files {
            settings: flux_config::file_in(folder),
            themes_folder: flux_config::themes_in(folder),
            themes: settings::themes(Some(folder)),
        }
    }

    // A file's length is part of its stamp, so a change within one tick of the
    // disk's clock is seen where it is longer or shorter.
    fn write(folder: &Path, text: &str) {
        fs::write(flux_config::file_in(folder), text).unwrap_or_else(|error| panic!("{error}"));
    }

    #[test]
    fn the_first_look_notes_the_file_and_a_later_one_reads_it_only_once_it_has_changed() {
        let scratch = Scratch::for_this_test(&[]);
        let folder = scratch.path();
        write(folder, "[font]\nsize = 14.0\n");
        let (files, mut seen) = (files(folder), None);
        assert!(
            look(&files, &mut seen, false).is_none(),
            "the engine started on it"
        );
        assert!(
            look(&files, &mut seen, false).is_none(),
            "nothing has changed"
        );

        write(
            folder,
            "[font]\nsize = 20.0\nfamily = \"Courier\"\nline_height = 1.5\n[footer]\nshow = false\n",
        );
        let Some(SettingsRead::Taken {
            live,
            problems,
            face,
            ..
        }) = look(&files, &mut seen, false)
        else {
            panic!("a changed file is read");
        };
        assert_eq!(face.family, "Courier");
        assert!((face.line_height - 1.5).abs() < f32::EPSILON);
        assert!((live.terminal.font().size - 20.0).abs() < f32::EPSILON);
        assert!(!live.footer.show);
        assert_eq!(problems, [""; 0]);
        assert!(look(&files, &mut seen, false).is_none(), "read once");
    }

    #[test]
    fn a_file_that_is_no_settings_file_is_refused_and_a_value_out_of_range_is_a_problem() {
        let scratch = Scratch::for_this_test(&[]);
        let folder = scratch.path();
        write(folder, "");
        let (files, mut seen) = (files(folder), None);
        assert!(look(&files, &mut seen, false).is_none());

        write(folder, "[font\nsize = ");
        let refused = look(&files, &mut seen, false);
        assert!(
            matches!(&refused, Some(SettingsRead::Refused(why)) if why.starts_with("settings file: ")),
            "{refused:?}"
        );

        write(folder, "[font]\nsize = 100000.0\n");
        let Some(SettingsRead::Taken { problems, .. }) = look(&files, &mut seen, false) else {
            panic!("a file with one bad value is read");
        };
        assert_eq!(problems.len(), 1, "{problems:?}");
    }

    #[test]
    fn a_file_that_is_gone_changes_nothing() {
        let scratch = Scratch::for_this_test(&[]);
        let folder = scratch.path();
        write(folder, "[font]\nsize = 14.0\n");
        let (files, mut seen) = (files(folder), None);
        assert!(look(&files, &mut seen, false).is_none());
        fs::remove_file(flux_config::file_in(folder)).unwrap_or_else(|error| panic!("{error}"));
        assert!(look(&files, &mut seen, false).is_none());
    }

    // The engine dropped the read that noted this stamp.
    #[test]
    fn where_a_read_is_owed_the_file_is_read_though_its_stamp_is_as_it_was() {
        let scratch = Scratch::for_this_test(&[]);
        let folder = scratch.path();
        write(folder, "[footer]\nshow = false\n");
        let (files, mut seen) = (files(folder), None);
        let first = look(&files, &mut seen, true);
        assert!(
            matches!(first, Some(SettingsRead::Taken { .. })),
            "{first:?}"
        );
        assert!(
            look(&files, &mut seen, false).is_none(),
            "its stamp is noted"
        );
        let again = look(&files, &mut seen, true);
        assert!(
            matches!(again, Some(SettingsRead::Taken { .. })),
            "{again:?}"
        );

        fs::remove_file(flux_config::file_in(folder)).unwrap_or_else(|error| panic!("{error}"));
        assert!(
            look(&files, &mut seen, true).is_none(),
            "gone: nothing to read"
        );
    }

    #[test]
    fn a_watch_of_nothing_asks_for_no_wake() {
        let mut watch = SettingsWatch::none();
        let now = Instant::now();
        assert_eq!(watch.look(now), None);
        assert_eq!(watch.look(now + Duration::from_secs(5)), None);
    }
}

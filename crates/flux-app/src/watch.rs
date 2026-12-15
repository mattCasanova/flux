//! Following the config file and the theme file on disk.
//!
//! Once a second the files are looked at (their times and sizes, not
//! their contents). A changed config is read and compared with the
//! config as it was last read, so that a setting changed once is
//! reported once. This file does the looking and the reading and
//! says what it found; what to do about it — put a theme on screen,
//! show a notice — is the app's (`app/reload.rs`).
//!
//! A config that cannot be read is tried again at the next look. One
//! that does not parse changes nothing and is reported, with its
//! line, once.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use crate::config::FluxConfig;

/// How often the files are looked at.
pub(crate) const POLL: Duration = Duration::from_secs(1);

/// What is known of a file without reading it: enough to tell that
/// it has changed. `None` for a file that is not there.
type Stamp = Option<(SystemTime, u64)>;

fn stamp(file: &Path) -> Stamp {
    let about = std::fs::metadata(file).ok()?;
    Some((about.modified().ok()?, about.len()))
}

/// The files being followed, as last seen.
pub(crate) struct ConfigWatch {
    config: PathBuf,
    config_seen: Stamp,
    /// The config as last read from the file: what the next reading
    /// is compared with.
    config_read: FluxConfig,
    /// The theme's own file, when the theme in use is the user's.
    theme: Option<PathBuf>,
    theme_seen: Stamp,
    /// When to look next.
    pub due: Instant,
}

/// What one look found.
#[derive(Debug, PartialEq)]
pub(crate) struct Seen {
    /// What a changed config file said, if it changed and was read.
    pub config: Option<ConfigRead>,
    /// The theme's own file changed.
    pub theme_file_changed: bool,
}

/// A changed config file, read.
#[derive(Debug, PartialEq)]
pub(crate) enum ConfigRead {
    /// It parses. `config` is what it holds and `before` what the
    /// file held when last read; the flags say what differs.
    Taken {
        config: Box<FluxConfig>,
        before: Box<FluxConfig>,
        theme_changed: bool,
        rest_changed: bool,
    },
    /// It does not parse. The words are for the screen: one line,
    /// with the line of the fault where the parser gave one.
    Refused(String),
}

impl ConfigWatch {
    /// Follow `config`, which was read as `loaded`, and `theme`, the
    /// file of the theme it names if that is one of the user's.
    pub(crate) fn new(
        config: PathBuf,
        loaded: FluxConfig,
        theme: Option<PathBuf>,
        now: Instant,
    ) -> Self {
        Self {
            config_seen: stamp(&config),
            config_read: loaded,
            theme_seen: theme.as_deref().and_then(stamp),
            config,
            theme,
            due: now + POLL,
        }
    }

    /// The config file being followed.
    pub(crate) fn file(&self) -> &Path {
        &self.config
    }

    /// Look at the files if it is time to. `None` when it is not.
    pub(crate) fn look(&mut self, now: Instant) -> Option<Seen> {
        if now < self.due {
            return None;
        }
        self.due = now + POLL;
        let config_now = stamp(&self.config);
        let theme_now = self.theme.as_deref().and_then(stamp);
        let theme_file_changed = theme_now != self.theme_seen;
        self.theme_seen = theme_now;
        let config = if config_now == self.config_seen {
            None
        } else {
            self.read(config_now)
        };
        Some(Seen {
            config,
            theme_file_changed,
        })
    }

    /// The config file changed: read it. `seen` is the stamp it had
    /// when the change was noticed. `None` when it could not be read
    /// this time (gone, or caught mid-save): the next look tries
    /// again.
    fn read(&mut self, seen: Stamp) -> Option<ConfigRead> {
        let text = match std::fs::read_to_string(&self.config) {
            Ok(text) => text,
            // Gone or unreadable: what is in force stays. Said once
            // in the log, not every second; when the file comes back
            // its stamp differs again and it is read.
            Err(e) => {
                log::warn!("config not re-read ({}): {e}", self.config.display());
                self.config_seen = seen;
                return None;
            }
        };
        // An editor that empties the file and then fills it can be
        // caught between the two. If the file moved while it was
        // being read, what was read may be half of it: wait.
        if stamp(&self.config) != seen {
            return None;
        }
        // Read, whatever it holds: seen, so that a fault in it is not
        // said again every second.
        self.config_seen = seen;
        let new: FluxConfig = match toml::from_str(&text) {
            Ok(new) => new,
            Err(e) => {
                log::warn!("config not applied: {e}");
                let line = e
                    .span()
                    .map(|span| text[..span.start.min(text.len())].matches('\n').count() + 1);
                let why = e.message().lines().collect::<Vec<_>>().join(", ");
                let why: String = why.chars().take(70).collect();
                return Some(ConfigRead::Refused(match line {
                    Some(line) => format!("config not applied — line {line}: {why}"),
                    None => format!("config not applied — {why}"),
                }));
            }
        };
        // Compared with the file as last read, by value: a setting
        // changed once is said once.
        let theme_changed = self.config_read.theme != new.theme;
        let rest_changed = {
            let mut before = self.config_read.clone();
            before.theme = new.theme.clone();
            before != new
        };
        let before = Box::new(std::mem::replace(&mut self.config_read, new.clone()));
        Some(ConfigRead::Taken {
            config: Box::new(new),
            before,
            theme_changed,
            rest_changed,
        })
    }

    /// The config now names a theme kept in `theme` (or a built-in
    /// one, or none): follow that file from here on, as it now is.
    pub(crate) fn follow_theme(&mut self, theme: Option<PathBuf>) {
        self.theme_seen = theme.as_deref().and_then(stamp);
        self.theme = theme;
    }

    /// Flux itself has just written the config, changing it as
    /// `change` does: note the file as seen, so the next look does
    /// not take it for the user's edit, and that what was last read
    /// from it now holds the change too.
    pub(crate) fn wrote_config(&mut self, change: impl FnOnce(&mut FluxConfig)) {
        self.config_seen = stamp(&self.config);
        change(&mut self.config_read);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHIPPED: &str = include_str!("../../../resources/default-config.toml");

    /// A config file in a folder of its own, and a watch on it that
    /// is due at once.
    fn watching(name: &str) -> (PathBuf, ConfigWatch, Instant) {
        let dir = std::env::temp_dir().join(format!("flux-watch-{name}-{}", std::process::id()));
        drop(std::fs::remove_dir_all(&dir));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("config.toml");
        std::fs::write(&file, SHIPPED).unwrap();
        let loaded: FluxConfig = toml::from_str(SHIPPED).unwrap();
        let start = Instant::now();
        let watch = ConfigWatch::new(file.clone(), loaded, None, start);
        (file, watch, start + POLL)
    }

    /// Save `text` so that the file's stamp is sure to differ: its
    /// length does.
    fn save(file: &Path, text: &str) {
        std::fs::write(file, text).unwrap();
    }

    #[test]
    fn nothing_is_looked_at_before_its_time_and_nothing_found_unchanged() {
        let (file, mut watch, due) = watching("quiet");
        assert_eq!(
            watch.look(due.checked_sub(Duration::from_millis(1)).unwrap()),
            None
        );
        assert_eq!(
            watch.look(due),
            Some(Seen {
                config: None,
                theme_file_changed: false
            })
        );
        assert_eq!(watch.due, due + POLL, "and the next look is a second on");
        std::fs::remove_dir_all(file.parent().unwrap()).unwrap();
    }

    #[test]
    #[expect(
        clippy::float_cmp,
        reason = "the size read from the file is stored as parsed, with no arithmetic between"
    )]
    fn a_change_is_reported_once_and_says_what_kind() {
        let (file, mut watch, due) = watching("kinds");
        save(&file, &SHIPPED.replace("size = 14.0", "size = 15.25"));
        let Some(Seen {
            config:
                Some(ConfigRead::Taken {
                    theme_changed,
                    rest_changed,
                    ..
                }),
            ..
        }) = watch.look(due)
        else {
            panic!("the change was not read");
        };
        assert!(rest_changed && !theme_changed);
        // The same file again: nothing new.
        assert_eq!(watch.look(due + POLL).unwrap().config, None);

        save(
            &file,
            &SHIPPED.replace("size = 14.0", "size = 15.25").replace(
                "name = \"tokyo-night-storm\"",
                "name = \"catppuccin-latte\"",
            ),
        );
        let Some(Seen {
            config:
                Some(ConfigRead::Taken {
                    config,
                    before,
                    theme_changed,
                    rest_changed,
                }),
            ..
        }) = watch.look(due + POLL * 2)
        else {
            panic!("the change was not read");
        };
        assert!(
            theme_changed && !rest_changed,
            "the size was said last time"
        );
        assert_eq!(config.theme.name.as_deref(), Some("catppuccin-latte"));
        assert_eq!(config.font.size, 15.25);
        assert_eq!(before.theme.name.as_deref(), Some("tokyo-night-storm"));
        assert_eq!(before.font.size, 15.25, "the file as it was last read");
        std::fs::remove_dir_all(file.parent().unwrap()).unwrap();
    }

    #[test]
    fn a_config_that_does_not_parse_is_refused_once_with_its_line() {
        let (file, mut watch, due) = watching("broken");
        save(&file, "[font]\nsize = \n");
        let Some(Seen {
            config: Some(ConfigRead::Refused(words)),
            ..
        }) = watch.look(due)
        else {
            panic!("a broken config was not refused");
        };
        assert!(words.starts_with("config not applied — line 2:"), "{words}");
        assert_eq!(watch.look(due + POLL).unwrap().config, None, "said once");
        // Mended: read, and compared with the last config that parsed.
        save(&file, SHIPPED);
        let Some(Seen {
            config:
                Some(ConfigRead::Taken {
                    theme_changed,
                    rest_changed,
                    ..
                }),
            ..
        }) = watch.look(due + POLL * 2)
        else {
            panic!("the mended config was not read");
        };
        assert!(!theme_changed && !rest_changed);
        std::fs::remove_dir_all(file.parent().unwrap()).unwrap();
    }

    #[test]
    fn a_config_that_is_gone_is_tried_again_when_it_is_back() {
        let (file, mut watch, due) = watching("gone");
        std::fs::remove_file(&file).unwrap();
        assert_eq!(watch.look(due).unwrap().config, None);
        assert_eq!(watch.look(due + POLL).unwrap().config, None);
        save(&file, &SHIPPED.replace("size = 14.0", "size = 20.0"));
        assert!(matches!(
            watch.look(due + POLL * 2).unwrap().config,
            Some(ConfigRead::Taken {
                rest_changed: true,
                ..
            })
        ));
        std::fs::remove_dir_all(file.parent().unwrap()).unwrap();
    }

    #[test]
    fn flux_does_not_take_its_own_write_for_an_edit() {
        let (file, mut watch, due) = watching("own");
        save(&file, &SHIPPED.replace("size = 14.0", "size = 16.0"));
        watch.wrote_config(|config| config.font.size = 16.0);
        assert_eq!(watch.look(due).unwrap().config, None);
        // A later edit by the user reports only what the user changed.
        save(
            &file,
            &SHIPPED
                .replace("size = 14.0", "size = 16.0")
                .replace("name = \"tokyo-night-storm\"", "name = \"tokyo-night\""),
        );
        assert!(matches!(
            watch.look(due + POLL).unwrap().config,
            Some(ConfigRead::Taken {
                theme_changed: true,
                rest_changed: false,
                ..
            })
        ));
        std::fs::remove_dir_all(file.parent().unwrap()).unwrap();
    }

    #[test]
    fn the_theme_file_is_followed_and_can_be_changed_for_another() {
        let (file, mut watch, due) = watching("theme");
        let dir = file.parent().unwrap().to_path_buf();
        let mine = dir.join("mine.toml");
        save(
            &mine,
            "background = \"#000000\"\nforeground = \"#ffffff\"\n",
        );
        watch.follow_theme(Some(mine.clone()));
        assert!(
            !watch.look(due).unwrap().theme_file_changed,
            "followed as it is"
        );
        save(
            &mine,
            "background = \"#000000\"\nforeground = \"#fffffe\"\n# edited\n",
        );
        assert!(watch.look(due + POLL).unwrap().theme_file_changed);
        assert!(
            !watch.look(due + POLL * 2).unwrap().theme_file_changed,
            "once"
        );
        std::fs::remove_file(&mine).unwrap();
        assert!(
            watch.look(due + POLL * 3).unwrap().theme_file_changed,
            "gone is a change"
        );
        watch.follow_theme(None);
        assert!(!watch.look(due + POLL * 4).unwrap().theme_file_changed);
        std::fs::remove_dir_all(dir).unwrap();
    }
}

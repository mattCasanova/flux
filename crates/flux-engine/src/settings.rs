use std::path::Path;

use flux_config::{Config, CreateError, Loaded, SettingsFile, WriteError, Written};
use flux_keys::Keymap;
use flux_paths::NoFolder;
use flux_theme::{DEFAULT_THEME, Theme, ThemeError, Themes};

use crate::inbox::Messenger;
use crate::news::{News, NotSaved};
use crate::saved::Settings;
use crate::theme_files::ThemeFiles;
use crate::theme_writer::ThemeWriter;

// What the person set, read once at start. No setting stops Flux: one
// that cannot be used is said in the log, and its default stands in.
pub(crate) fn read_config(folder: Result<&Path, &NoFolder>) -> Config {
    let folder = match folder {
        Ok(folder) => folder,
        Err(error) => {
            log::warn!("{error}: no settings file is read");
            return Config::default();
        }
    };
    let file = flux_config::file_in(folder);
    log::info!("settings: {}", file.display());
    match flux_config::read(&file) {
        Ok(Some(loaded)) => {
            say(&loaded);
            loaded.config
        }
        Ok(None) => first_start(&file),
        Err(error) => {
            log::warn!(
                "settings file: {}; Flux runs on its defaults",
                flux_log::chain(&error)
            );
            Config::default()
        }
    }
}

// The old Flux's: with no settings file, its default one is written,
// for the person to change and for Flux to save in.
fn first_start(file: &Path) -> Config {
    match flux_config::create_default(file) {
        Ok(loaded) => {
            log::info!("no settings file was there: made one with Flux's defaults");
            say(&loaded);
            loaded.config
        }
        // Another Flux, starting at the same moment, made it between
        // the look and the write: it is the settings file now.
        Err(CreateError::Exists) => made_meanwhile(file),
        Err(error) => {
            log::warn!(
                "no settings file is there, and none could be made: {}; Flux runs on its defaults",
                flux_log::chain(&error)
            );
            Config::default()
        }
    }
}

fn made_meanwhile(file: &Path) -> Config {
    match flux_config::read(file) {
        Ok(Some(loaded)) => {
            say(&loaded);
            loaded.config
        }
        Ok(None) => {
            log::warn!("a settings file was there and is gone again: Flux runs on its defaults");
            Config::default()
        }
        Err(error) => {
            log::warn!(
                "settings file: {}; Flux runs on its defaults",
                flux_log::chain(&error)
            );
            Config::default()
        }
    }
}

// The settings file, to save in. None, said in the log, where there
// is none to save in: what the person changes in the window then
// holds until Flux closes.
pub(crate) fn file_to_save_in(
    folder: Option<&Path>,
    messenger: Messenger,
) -> Option<Box<dyn Settings>> {
    let Some(folder) = folder else {
        log::info!("no settings folder: nothing changed in the window is saved");
        return None;
    };
    match SettingsFile::open(flux_config::file_in(folder), move |written| {
        report(written, &messenger);
    }) {
        Ok(settings) => Some(Box::new(settings)),
        Err(error) => {
            log::error!(
                "nothing changed in the window is saved, the thread that writes the settings file did not start: {error}"
            );
            None
        }
    }
}

// Who writes themes' files. None, said in the log, where its thread did
// not start: a color set on the settings page is then refused in words.
pub(crate) fn theme_files(
    folder: Option<&Path>,
    messenger: Messenger,
) -> Option<Box<dyn ThemeFiles>> {
    match ThemeWriter::start(folder, messenger) {
        Ok(writer) => Some(Box::new(writer)),
        Err(error) => {
            log::error!(
                "no color set on the settings page is kept, the thread that writes themes did not start: {error}"
            );
            None
        }
    }
}

// On the thread that writes the file. The log has every write, and the
// engine is told of every one: a write that was not made is said on
// screen, and until it has heard of a write it takes no read of the file
// (`own_writes.rs`).
fn report(written: Written, messenger: &Messenger) {
    say_saved(&written.changes_listed(), &written.file, &written.result);
    messenger.tell(match written.result {
        Ok(()) => News::Saved(written.changes),
        Err(cause) => News::NotSaved(NotSaved {
            changes: written.changes,
            cause,
        }),
    });
}

// Flux makes no settings file of its own accord, so one that is not
// there is no error.
fn say_saved(changes: &str, file: &Path, result: &Result<(), WriteError>) {
    let file = file.display();
    match result {
        Ok(()) => log::info!("saved {changes} in {file}"),
        Err(WriteError::NoFile) => {
            log::info!("{changes} is not saved, there is no {file}: it holds until Flux closes");
        }
        Err(error) => log::error!(
            "{changes} is not saved in {file}: {}. It holds until Flux closes",
            flux_log::chain(error)
        ),
    }
}

pub(crate) fn say(loaded: &Loaded) {
    for problem in &loaded.problems {
        log::warn!("settings: {problem}");
    }
    if !loaded.later.is_empty() {
        log::info!(
            "settings Flux does not use yet: {}",
            loaded.later.join(", ")
        );
    }
}

pub(crate) fn themes(folder: Option<&Path>) -> Themes {
    folder.map_or_else(Themes::built_in, |folder| {
        Themes::with_folder(flux_config::themes_in(folder))
    })
}

// A theme that cannot be used is said, and the default stands in. Only
// a built-in default that does not load, a bug, stops Flux.
pub(crate) fn theme(themes: &Themes, name: Option<&str>) -> Result<Theme, ThemeError> {
    let name = name.unwrap_or(DEFAULT_THEME);
    match themes.load(name) {
        Ok(loaded) => {
            for problem in &loaded.problems {
                log::warn!("theme {name}: {problem}");
            }
            if let Some(file) = themes.hidden_file(name) {
                log::warn!(
                    "your {file} is not used: a built-in theme has its name. Rename it to use it"
                );
            }
            log::info!("theme: {}", loaded.title);
            Ok(loaded.theme)
        }
        Err(error) => {
            log::warn!("{}; using {DEFAULT_THEME}", flux_log::chain(&error));
            Ok(Themes::built_in().load(DEFAULT_THEME)?.theme)
        }
    }
}

// A line naming an action Flux will have is no mistake, so it goes to
// the log quietly.
pub(crate) fn keymap(keys: &[(String, String)]) -> Keymap {
    let (keymap, problems) = Keymap::defaults().with_overrides(keys);
    for problem in &problems {
        if problem.is_mistake() {
            log::warn!("settings: {problem}");
        } else {
            log::info!("settings: {problem}");
        }
    }
    keymap
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::sync::mpsc::channel;
    use std::time::{Duration, Instant, SystemTime};

    use flux_clipboard::{ClipboardError, Held};
    use flux_config::{Config, FileError, SettingsFile, WriteError};
    use flux_history::Entry;
    use flux_keys::{Action, Chord, Keymap};
    use flux_paths::NoFolder;
    use flux_testdir::Scratch;
    use flux_testlog::{at, logged};
    use flux_testscene::{HalfItsSize, KEYBOARD, TERMINAL_FONT};
    use flux_theme::{DEFAULT_THEME, Theme, Themes};
    use flux_views::TerminalStyle;
    use log::Level;

    use super::{file_to_save_in, keymap, read_config, report, say_saved, theme};
    use crate::branches::{BranchAsked, EngineBranches};
    use crate::changes::{ChangesAsked, EngineChanges};
    use crate::clipboard::EngineClipboard;
    use crate::completion::{CompletionAsked, EngineCompletions};
    use crate::handed::Handed;
    use crate::history::EngineHistory;
    use crate::inbox::{Inbox, Messenger};
    use crate::live::{FaceNamed, PaneRules};
    use crate::news::News;
    use crate::paths::{DetailAsked, EnginePaths, PathsAsked};
    use crate::router::{Router, StateStart, WindowShape};
    use crate::terminal_font;
    use crate::test_card::TestCards;
    use crate::wake::Wake;

    const PAPER: &str = "background = \"#fafafa\"\nforeground = \"#111111\"\n";

    // No pane here has a prompt.
    #[derive(Debug)]
    struct NobodyLooks;

    impl EngineBranches for NobodyLooks {
        fn ask(&mut self, _: BranchAsked) {}
    }

    impl EngineChanges for NobodyLooks {
        fn ask(&mut self, _: ChangesAsked) {}
    }

    impl EngineCompletions for NobodyLooks {
        fn look_up(&mut self, _: CompletionAsked, _: Instant) {}
    }

    impl EnginePaths for NobodyLooks {
        fn look_at(&mut self, _: PathsAsked, _: Instant) {}

        fn look_closely(&mut self, _: DetailAsked, _: Instant) {}
    }

    // Nothing run here is kept.
    #[derive(Debug)]
    struct NobodyKeeps;

    impl EngineHistory for NobodyKeeps {
        fn keep(&mut self, _: Entry) {}

        fn read_again(&mut self) {}
    }

    // No test reads the system's clipboard, and none here pastes.
    #[derive(Debug)]
    struct NothingCopied;

    impl EngineClipboard for NothingCopied {
        fn read(&mut self) -> Result<Held, ClipboardError> {
            Ok(Held::Nothing)
        }

        fn write(&mut self, _: String) -> Result<(), ClipboardError> {
            Ok(())
        }
    }

    fn built_in(name: &str) -> Theme {
        Themes::built_in()
            .load(name)
            .unwrap_or_else(|error| panic!("{error}"))
            .theme
    }

    fn picked(themes: &Themes, name: Option<&str>) -> (Theme, Vec<(Level, String)>) {
        logged(|| theme(themes, name).unwrap_or_else(|error| panic!("{error}")))
    }

    #[test]
    fn with_no_settings_folder_no_settings_are_read_and_the_log_says_why() {
        let none = NoFolder {
            holds: "settings",
            variable: "XDG_CONFIG_HOME",
        };
        let (config, lines) = logged(|| read_config(Err(&none)));
        assert_eq!(config, Config::default());
        assert_eq!(
            at(&lines, Level::Warn),
            [
                "no settings folder: neither XDG_CONFIG_HOME nor HOME names one: \
              no settings file is read"
            ]
        );
    }

    #[test]
    fn with_no_settings_file_the_default_one_is_made_and_the_log_says_so() {
        let scratch = Scratch::with_files("settings-none", &[]);
        let folder = scratch.path().join("flux");
        let (config, lines) = logged(|| read_config(Ok(&folder)));
        assert_eq!(config.window, Config::default().window);
        assert_eq!(config.sidebar, Config::default().sidebar);
        assert_eq!(config.theme.name.as_deref(), Some(DEFAULT_THEME));
        let said = at(&lines, Level::Info);
        assert_eq!(
            said[..2],
            [
                format!("settings: {}", folder.join("config.toml").display()).as_str(),
                "no settings file was there: made one with Flux's defaults",
            ]
        );
        assert_eq!(at(&lines, Level::Warn), Vec::<&str>::new());

        let made = std::fs::read_to_string(folder.join("config.toml"))
            .unwrap_or_else(|error| panic!("{error}"));
        assert!(made.starts_with("# Flux Terminal Configuration"), "{made}");
        let (again, second) = logged(|| read_config(Ok(&folder)));
        assert_eq!(again, config, "the file made reads as it was given");
        assert!(
            !at(&second, Level::Info)
                .contains(&"no settings file was there: made one with Flux's defaults")
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_settings_file_that_cannot_be_made_is_a_warning_and_the_defaults_stand_in() {
        use std::os::unix::fs::PermissionsExt as _;

        let scratch = Scratch::new("settings-locked");
        let folder = scratch.path();
        let lock = |mode| {
            std::fs::set_permissions(folder, std::fs::Permissions::from_mode(mode))
                .unwrap_or_else(|error| panic!("{error}"));
        };
        lock(0o555);
        let (config, lines) = logged(|| read_config(Ok(folder)));
        lock(0o755);
        assert_eq!(config, Config::default());
        let warned = at(&lines, Level::Warn);
        assert_eq!(warned.len(), 1, "{warned:?}");
        assert!(
            warned[0].starts_with(
                "no settings file is there, and none could be made: the file could not be written: "
            ),
            "{warned:?}"
        );
        assert!(
            warned[0].ends_with("; Flux runs on its defaults"),
            "{warned:?}"
        );
        assert!(!folder.join("config.toml").exists());
    }

    #[test]
    fn a_settings_file_from_a_newer_flux_is_a_warning_and_the_defaults_stand_in() {
        let newer = "version = 2\n[sidebar]\nwidth = 269\n";
        let scratch = Scratch::with_files("settings-newer", &[("config.toml", newer)]);
        let (config, lines) = logged(|| read_config(Ok(scratch.path())));
        assert_eq!(config, Config::default(), "no part of it is used");
        assert_eq!(
            at(&lines, Level::Warn),
            [
                "settings file: version 2, from a newer Flux: this one reads up to version 1; \
              Flux runs on its defaults"
            ]
        );
        let left = std::fs::read_to_string(scratch.path().join("config.toml"));
        assert_eq!(left.ok().as_deref(), Some(newer), "the file is untouched");
    }

    #[test]
    fn a_settings_file_that_is_not_toml_is_a_warning_and_the_defaults_stand_in() {
        let scratch = Scratch::with_files("settings-broken", &[("config.toml", "[window\n")]);
        let folder = scratch.path();
        let (config, lines) = logged(|| read_config(Ok(folder)));
        assert_eq!(config, Config::default());
        let warned = at(&lines, Level::Warn);
        assert_eq!(warned.len(), 1, "{warned:?}");
        assert!(
            warned[0].starts_with("settings file: not valid TOML (line 1): "),
            "{}",
            warned[0]
        );
        assert!(warned[0].ends_with("; Flux runs on its defaults"));
    }

    #[test]
    fn each_setting_that_cannot_be_used_is_a_warning_and_what_waits_is_listed() {
        let scratch = Scratch::with_files(
            "settings-mixed",
            &[(
                "config.toml",
                "[window]\nwidht = 900\n[blocks]\nenabled = true\n[sidebar]\nwidth = 269\n",
            )],
        );
        let folder = scratch.path();
        let (config, lines) = logged(|| read_config(Ok(folder)));
        assert_eq!(config.sidebar.width, 269.0);
        assert_eq!(
            at(&lines, Level::Warn),
            ["settings: [window] \"widht\" is not a setting Flux has"]
        );
        assert_eq!(
            at(&lines, Level::Info).last().copied(),
            Some("settings Flux does not use yet: [blocks] enabled")
        );
    }

    #[test]
    fn the_theme_the_settings_name_is_the_one_used_and_the_log_names_it() {
        let (picked, lines) = picked(&Themes::built_in(), Some("nord"));
        assert_eq!(picked, built_in("nord"));
        assert_eq!(at(&lines, Level::Info), ["theme: Nord"]);
        assert_eq!(at(&lines, Level::Warn), Vec::<&str>::new());
    }

    #[test]
    fn with_no_theme_named_flux_uses_the_default() {
        let (picked, _) = picked(&Themes::built_in(), None);
        assert_eq!(picked, built_in(DEFAULT_THEME));
    }

    #[test]
    fn a_theme_that_cannot_be_loaded_is_a_warning_and_gives_way_to_the_default() {
        let themes = Themes::built_in();
        let (missing, lines) = picked(&themes, Some("no-such-theme"));
        assert_eq!(missing, built_in(DEFAULT_THEME));
        let warned = at(&lines, Level::Warn);
        assert_eq!(warned.len(), 1, "{warned:?}");
        assert!(warned[0].starts_with("no theme called \"no-such-theme\" (there are: "));
        assert!(warned[0].ends_with("); using tokyo-night-storm"));

        let (escape, escape_lines) = picked(&themes, Some("../escape"));
        assert_eq!(escape, built_in(DEFAULT_THEME));
        assert_eq!(
            at(&escape_lines, Level::Warn),
            [
                "\"../escape\" is not a theme name: use letters, digits, - and _; using tokyo-night-storm"
            ]
        );
    }

    #[test]
    fn a_persons_file_a_built_in_name_hides_is_said_at_start() {
        let scratch = Scratch::with_files("settings-hidden", &[("miami.toml", PAPER)]);
        let folder = scratch.path();
        let (miami, lines) = picked(&Themes::with_folder(folder.to_path_buf()), Some("miami"));
        assert_eq!(miami, built_in("miami"));
        assert_eq!(
            at(&lines, Level::Warn),
            ["your miami.toml is not used: a built-in theme has its name. Rename it to use it"]
        );
    }

    #[test]
    fn a_persons_theme_with_a_mistake_still_loads_and_the_mistake_is_said() {
        let half = format!("{PAPER}colour = \"#123456\"\n");
        let scratch = Scratch::with_files("settings-half", &[("half.toml", &half)]);
        let folder = scratch.path();
        let (picked, lines) = picked(&Themes::with_folder(folder.to_path_buf()), Some("half"));
        assert_eq!(picked.background, flux_color::Color::hex(0xfa_fa_fa));
        assert_eq!(
            at(&lines, Level::Warn),
            ["theme half: `colour` is not a key a theme has"]
        );
        assert_eq!(at(&lines, Level::Info), ["theme: half"]);
    }

    #[test]
    fn keys_set_in_the_settings_rebind_their_actions() {
        let keys = [("toggle_sidebar".to_owned(), "ctrl+alt+s".to_owned())];
        let chord = Chord::parse("ctrl+alt+s").unwrap_or_else(|error| panic!("{error}"));
        assert_eq!(keymap(&keys).chord_for(Action::ToggleSidebar), Some(chord));
        assert_eq!(keymap(&[]), Keymap::defaults());
    }

    #[test]
    fn a_key_line_that_is_wrong_is_a_warning_and_one_that_waits_is_not() {
        let keys = [
            ("new_group".to_owned(), "cmd+g".to_owned()),
            ("nope".to_owned(), "cmd+n".to_owned()),
        ];
        let (_, lines) = logged(|| keymap(&keys));
        assert_eq!(
            at(&lines, Level::Warn),
            ["settings: [keys] unknown action \"nope\"; ignoring"]
        );
        assert_eq!(
            at(&lines, Level::Info),
            ["settings: [keys] new_group: Flux has no such action yet; kept for when it does"]
        );
    }

    const WIDTH: &str = "[sidebar] width = 300";
    // Only a build that never wakes waits this long, and then fails.
    const NEVER_WOKEN: Duration = Duration::from_secs(30);

    fn said_of(result: &Result<(), WriteError>) -> Vec<(Level, String)> {
        let ((), said) = logged(|| say_saved(WIDTH, Path::new("/etc/flux/config.toml"), result));
        said
    }

    #[test]
    fn a_setting_saved_is_said_with_its_file() {
        let said = said_of(&Ok(()));
        assert_eq!(
            at(&said, Level::Info),
            ["saved [sidebar] width = 300 in /etc/flux/config.toml"]
        );
    }

    #[test]
    fn a_setting_with_no_file_to_go_in_is_said_and_is_no_error() {
        let said = said_of(&Err(WriteError::NoFile));
        assert_eq!(
            at(&said, Level::Info),
            [
                "[sidebar] width = 300 is not saved, there is no /etc/flux/config.toml: it holds until Flux closes"
            ]
        );
        assert_eq!(at(&said, Level::Error), Vec::<&str>::new());
    }

    #[test]
    fn a_setting_that_could_not_be_saved_is_an_error_with_each_cause() {
        let said = said_of(&Err(WriteError::Unread(FileError::NotAFile)));
        assert_eq!(
            at(&said, Level::Error),
            [
                "[sidebar] width = 300 is not saved in /etc/flux/config.toml: the file as it stands cannot be used: not a plain file. It holds until Flux closes"
            ]
        );
    }

    fn nobody() -> Messenger {
        Inbox::new(Wake::new(|| {})).1
    }

    #[test]
    fn with_no_settings_folder_there_is_no_file_to_save_in_and_the_log_says_so() {
        let (settings, said) = logged(|| file_to_save_in(None, nobody()));
        assert!(settings.is_none());
        assert_eq!(
            at(&said, Level::Info),
            ["no settings folder: nothing changed in the window is saved"]
        );
    }

    #[test]
    fn a_settings_folder_gives_a_file_to_save_in_whether_or_not_the_file_is_there() {
        let scratch = Scratch::new("settings-to-save-in");
        assert!(file_to_save_in(Some(scratch.path()), nobody()).is_some());
        assert!(
            !scratch.path().join("config.toml").exists(),
            "reading at start makes the file; this does not"
        );
    }

    // The real thread that writes the file, and the real file. The
    // test's wake sends on a channel, so it waits for the writing
    // thread as the loop does, and for no fixed time.
    #[test]
    fn a_write_the_writing_thread_could_not_make_is_told_to_the_engine_which_is_woken() {
        let scratch = Scratch::new("settings-vanished");
        let (woke, wakes) = channel();
        let (inbox, messenger) = Inbox::new(Wake::new(move || {
            let _still_waiting = woke.send(());
        }));
        let settings = file_to_save_in(Some(scratch.path()), messenger)
            .unwrap_or_else(|| panic!("no file to save in"));
        assert!(settings.save(vec![flux_config::rows::SIDEBAR_WIDTH.set_to(300.0)]));
        wakes
            .recv_timeout(NEVER_WOKEN)
            .unwrap_or_else(|error| panic!("the engine was not woken: {error}"));
        let told = inbox.take();
        let [News::NotSaved(not_saved)] = told.as_slice() else {
            panic!("{told:?}");
        };
        assert_eq!(
            flux_log::chain(not_saved),
            "[sidebar] width = 300 is not saved: there is no file to change"
        );
        drop(settings);
        assert!(wakes.try_recv().is_err(), "woken once");
    }

    // The engine takes no read of the file while it has not heard of a
    // write it asked for, so it is told of one that was made too.
    #[test]
    fn a_write_that_was_made_is_told_to_the_engine_which_is_woken() {
        let scratch = Scratch::with_files("settings-kept", &[("config.toml", "[sidebar]\n")]);
        let (woke, wakes) = channel();
        let (inbox, messenger) = Inbox::new(Wake::new(move || {
            let _still_waiting = woke.send(());
        }));
        let settings = file_to_save_in(Some(scratch.path()), messenger)
            .unwrap_or_else(|| panic!("no file to save in"));
        assert!(settings.save(vec![flux_config::rows::SIDEBAR_WIDTH.set_to(300.0)]));
        drop(settings);
        let written = std::fs::read_to_string(scratch.path().join("config.toml"))
            .unwrap_or_else(|error| panic!("{error}"));
        assert_eq!(written, "[sidebar]\nwidth = 300\n");
        assert!(wakes.try_recv().is_ok(), "woken");
        let told = inbox.take();
        let [News::Saved(changes)] = told.as_slice() else {
            panic!("{told:?}");
        };
        assert_eq!(changes, &[flux_config::rows::SIDEBAR_WIDTH.set_to(300.0)]);
    }

    // One failure, one judgement of it in the log: the report's,
    // here run on the test's thread so that its line is caught. The
    // write it reports is a real one, of a file that may not be
    // changed, handed over by the real writing thread.
    #[cfg(unix)]
    fn router_with_default_settings() -> Router {
        Router::new(
            StateStart {
                window: WindowShape {
                    size: Config::default().window.size,
                    buttons_width: 0.0,
                },
                keymap: Keymap::defaults(),
                keyboard: KEYBOARD,
                home: None,
                theme: built_in(DEFAULT_THEME),
                theme_named: None,
                sidebar: Config::default().sidebar,
                padding: Config::default().window.padding,
                terminal: TerminalStyle::new(TERMINAL_FONT),
                face: FaceNamed::of(&Config::default()),
                scrollback_lines: terminal_font::scrollback_lines(&Config::default()),
                rules: PaneRules::of(&Config::default()),
                footer: Config::default().footer,
                keeps_tabs: true,
                settings_file: None,
                shells: Box::new(TestCards),
                clipboard: Box::new(NothingCopied),
                branches: Box::new(NobodyLooks),
                changes: Box::new(NobodyLooks),
                completions: Box::new(NobodyLooks),
                paths: Box::new(NobodyLooks),
                history: Box::new(NobodyKeeps),
            },
            Handed {
                text: &HalfItsSize,
                pixels: &HalfItsSize,
                now: Instant::now(),
                date: SystemTime::UNIX_EPOCH,
                zoom: 1.0,
            },
        )
    }

    #[test]
    fn a_setting_that_could_not_be_saved_is_in_the_log_once_and_on_screen() {
        use std::os::unix::fs::PermissionsExt as _;

        let scratch = Scratch::with_files("settings-read-only", &[("config.toml", "[sidebar]\n")]);
        let file = scratch.path().join("config.toml");
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o444))
            .unwrap_or_else(|error| panic!("{error}"));
        let (hand_over, handed_over) = channel();
        let settings = SettingsFile::open(file.clone(), move |written| {
            let _still_waiting = hand_over.send(written);
        })
        .unwrap_or_else(|error| panic!("{error}"));
        assert!(settings.save(vec![flux_config::rows::SIDEBAR_WIDTH.set_to(300.0)]));
        let written = handed_over
            .recv_timeout(NEVER_WOKEN)
            .unwrap_or_else(|error| panic!("nothing was written: {error}"));

        let (inbox, messenger) = Inbox::new(Wake::new(|| {}));
        let mut router = router_with_default_settings();
        let handed = Handed {
            text: &HalfItsSize,
            pixels: &HalfItsSize,
            now: Instant::now(),
            date: SystemTime::UNIX_EPOCH,
            zoom: 1.0,
        };
        let ((), lines) = logged(|| {
            report(written, &messenger);
            for news in inbox.take() {
                assert!(router.hear(news, handed), "the notice is new");
            }
        });
        assert_eq!(
            lines,
            [(
                Level::Error,
                format!(
                    "[sidebar] width = 300 is not saved in {}: the file is read-only. \
                     It holds until Flux closes",
                    file.display()
                )
            )]
        );
        let on_screen: Vec<String> = router
            .draw_list(handed)
            .texts()
            .map(|text| text.content.clone())
            .collect();
        assert!(
            on_screen
                .contains(&"[sidebar] width = 300 is not saved: the file is read-only".to_owned()),
            "{on_screen:?}"
        );
    }
}

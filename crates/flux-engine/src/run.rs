use std::env;
use std::error::Error;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use flux_config::Config;
use flux_git::Git;
use flux_history::Wrote;
use flux_keys::Keymap;
use flux_lookup::{HistoryFiles, ShellsHistory};
use flux_paths::NoFolder;
use flux_shell::{HistoryFile, WrittenBy};
use flux_window::{MenuConfig, WindowConfig};

use crate::constants::{
    APP_NAME, FOLDER, LOG, ON_A_MAC, SCRIPTS_FOLDER, VERSION, ZDOTDIR_VARIABLE,
};
use crate::engine::{Engine, Settled};
use crate::marked_shells::MarkedShells;
use crate::shell_sessions::ShellToStart;
use crate::{keyboard, settings, shell_choice};

pub fn run() -> ExitCode {
    let state = match flux_paths::state(FOLDER) {
        Ok(state) => state,
        Err(error) => {
            tell_terminal(&error);
            return ExitCode::FAILURE;
        }
    };
    let _log = match flux_log::start(LOG, &state) {
        Ok(log) => log,
        Err(error) => {
            tell_terminal(&error);
            return ExitCode::FAILURE;
        }
    };
    let surroundings = Surroundings {
        state,
        config: flux_paths::config(FOLDER),
        data: flux_paths::data(FOLDER),
        home: env::home_dir(),
        variables: env::vars_os().collect(),
    };
    let settled = Settled::read(surroundings, shell_choice::from_environment);
    match flux_window::run(settled.window_config(), move |window, waker| {
        Engine::start(window, waker, settled)
    }) {
        Ok(()) => {
            log::info!("{APP_NAME} closed");
            ExitCode::SUCCESS
        }
        Err(error) => {
            log::error!("{}", flux_log::chain(&error));
            ExitCode::FAILURE
        }
    }
}

// What Flux reads of the system it runs on, before its window opens.
// `run` alone reads the environment, and hands this on; a test hands
// one of folders made for it, so that a start is run whole against
// files that are nobody's own.
#[derive(Debug)]
pub struct Surroundings {
    // Flux's own: its scripts for shells, and the tabs it closed with.
    pub state: PathBuf,
    // Where the settings file and the themes are, if anything names it.
    pub config: Result<PathBuf, NoFolder>,
    // Where the commands run in Flux are kept, the same.
    pub data: Result<PathBuf, NoFolder>,
    pub home: Option<PathBuf>,
    // The environment Flux was started with.
    pub variables: Vec<(OsString, OsString)>,
}

impl Settled {
    // Before the window opens: its title and size are settings. `shell`
    // says which shell every pane starts, once it is told what
    // `[shell] login` says of this system.
    pub fn read<S>(surroundings: Surroundings, shell: S) -> Self
    where
        S: FnOnce(bool) -> ShellToStart,
    {
        let Surroundings {
            state,
            config: folder,
            data,
            home,
            variables,
        } = surroundings;
        let config = settings::read_config(folder.as_deref());
        // Made once: the menu bar shows the keys the state runs.
        let keymap = settings::keymap(&config.keys);
        // Chosen once: every pane starts the same shell.
        let shell = shell(config.shell.login.on(ON_A_MAC));
        let variable = |name: &str| {
            let named = variables.iter().find(|(known, _)| known == name);
            named.map(|(_, value)| value.clone())
        };
        let marks = marked_shells(&shell, &state, variable);
        if home.is_none() {
            log::warn!("no home folder (HOME is not set): the first tab is called \"shell\"");
        }
        let history = HistoryFiles {
            folder: data
                .inspect_err(|error| log::warn!("commands run in Flux are not kept: {error}"))
                .ok(),
            shells: shells_history(&shell, home.as_deref(), variable),
        };
        // `[terminal] option_as_alt` is told twice: to the window
        // (`window_config`), which has the system leave out what an
        // Option that is Alt would type, and, in the keyboard, to
        // whoever turns a key into bytes, which then sends Alt for it.
        let keyboard = keyboard::of(ON_A_MAC, config.terminal.option_as_alt);
        log::info!("keys typed to a shell are read as {keyboard:?}");
        Self {
            keymap,
            keyboard,
            folder: folder.ok(),
            home,
            shell,
            marks,
            history,
            // git is handed what Flux was started with, and takes its own
            // names off it: where its program is found, and a person's
            // home and config.
            git: Git::new(variables),
            state,
            config,
        }
    }

    // What the window is opened as.
    #[must_use]
    pub fn window_config(&self) -> WindowConfig {
        window_config(&self.config, self.keymap.clone())
    }
}

// `variable` gives what the environment has by a name.
fn marked_shells<V>(shell: &ShellToStart, state: &Path, variable: V) -> Option<MarkedShells>
where
    V: Fn(&str) -> Option<OsString>,
{
    let zdotdir = variable(ZDOTDIR_VARIABLE);
    MarkedShells::of(&shell.program, &state.join(SCRIPTS_FOLDER), zdotdir)
}

// The same. The file is not opened here. Each shell writes its own way,
// and whoever reads the file is told whose it is.
fn shells_history<V>(
    shell: &ShellToStart,
    home: Option<&Path>,
    variable: V,
) -> Option<ShellsHistory>
where
    V: Fn(&str) -> Option<OsString>,
{
    let HistoryFile { path, written_by } =
        flux_shell::history_file(&shell.program, home, variable)?;
    let wrote = match written_by {
        WrittenBy::Zsh => Wrote::Zsh,
        WrittenBy::Bash => Wrote::Bash,
        WrittenBy::Fish => Wrote::Fish,
    };
    Some(ShellsHistory { file: path, wrote })
}

fn window_config(config: &Config, keymap: Keymap) -> WindowConfig {
    WindowConfig {
        title: config.window.title.clone(),
        size: config.window.size,
        place: config.window.place,
        option_as_alt: keyboard::option_as_alt(config.terminal.option_as_alt),
        menu: MenuConfig {
            app_name: APP_NAME,
            version: VERSION,
            keymap,
        },
    }
}

#[expect(
    clippy::print_stderr,
    reason = "the log did not start, so the terminal is the only place left to say why"
)]
fn tell_terminal(error: &(dyn Error + 'static)) {
    eprintln!("{APP_NAME} could not start: {}", flux_log::chain(error));
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;
    use std::path::{Path, PathBuf};

    use flux_config::{Config, Terminal};
    use flux_history::Wrote;
    use flux_keys::{Keymap, OptionAsAlt};
    use flux_math::Point;
    use flux_shell::Known;
    use flux_terminal::TerminalSetup;
    use flux_testdir::Scratch;
    use flux_testscene::default_theme;

    use super::{marked_shells, shells_history, window_config};
    use crate::shell_sessions::ShellToStart;

    #[test]
    fn a_zsh_is_handed_the_zdotdir_the_environment_has_and_none_where_it_has_none() {
        let state = Scratch::for_this_test(&[]);
        let shell = ShellToStart {
            program: PathBuf::from("/bin/zsh"),
            login: true,
        };
        for theirs in [Some("/their/zdotdir"), None] {
            let marked = marked_shells(&shell, state.path(), |name| {
                theirs.filter(|_| name == "ZDOTDIR").map(OsString::from)
            })
            .unwrap_or_else(|| panic!("zsh has a script"));
            let known = Known {
                program: Path::new("/bin/zsh"),
                login: true,
                folder: None,
                term: "",
                colorterm: "",
                term_program: "",
                term_program_version: "",
                marks: None,
            };
            let setup = TerminalSetup::new(default_theme().palette());
            let (launch, _) = marked
                .for_one_shell()
                .unwrap_or_else(|| panic!("its files are written"))
                .ready(known, setup)
                .unwrap_or_else(|error| panic!("{error}"));
            let handed = launch
                .set
                .iter()
                .find_map(|(name, value)| (name == "FLUX_ZDOTDIR").then(|| value.clone()));
            assert_eq!(handed, theirs.map(OsString::from));
        }
        assert!(
            state.path().join("shell").is_dir(),
            "under the state folder"
        );
    }

    #[test]
    fn the_shells_history_is_the_one_the_environment_names_or_the_one_in_the_home_folder() {
        let shell = ShellToStart {
            program: PathBuf::from("/bin/zsh"),
            login: true,
        };
        for (named, file) in [
            (Some("/their/history"), "/their/history"),
            (None, "/home/me/.zsh_history"),
        ] {
            let found = shells_history(&shell, Some(Path::new("/home/me")), |name| {
                named.filter(|_| name == "HISTFILE").map(OsString::from)
            });
            let found = found.expect("zsh has one");
            assert_eq!(
                (found.file.as_path(), found.wrote),
                (Path::new(file), Wrote::Zsh)
            );
        }
    }

    // Each shell writes its file its own way: whoever reads it is told
    // which wrote it, by the program a pane starts.
    #[test]
    fn the_shells_history_is_said_to_be_written_by_the_shell_that_is_started() {
        for (program, file, wrote) in [
            ("/bin/bash", "/home/me/.bash_history", Wrote::Bash),
            (
                "/usr/bin/fish",
                "/home/me/.local/share/fish/fish_history",
                Wrote::Fish,
            ),
        ] {
            let shell = ShellToStart {
                program: PathBuf::from(program),
                login: true,
            };
            let found = shells_history(&shell, Some(Path::new("/home/me")), |_| None);
            let found = found.expect("it has one");
            assert_eq!(
                (found.file.as_path(), found.wrote),
                (Path::new(file), wrote)
            );
        }
        let plain = ShellToStart {
            program: PathBuf::from("/bin/sh"),
            login: true,
        };
        assert_eq!(
            shells_history(&plain, Some(Path::new("/home/me")), |_| None),
            None
        );
    }

    #[test]
    fn the_window_is_told_the_settings_title_size_and_which_option_keys_are_alt() {
        for (setting, told) in [
            (flux_config::OptionAsAlt::Neither, OptionAsAlt::Neither),
            (flux_config::OptionAsAlt::Left, OptionAsAlt::Left),
            (flux_config::OptionAsAlt::Right, OptionAsAlt::Right),
            (flux_config::OptionAsAlt::Both, OptionAsAlt::Both),
        ] {
            let config = Config {
                terminal: Terminal {
                    option_as_alt: setting,
                    ..Config::default().terminal
                },
                ..Config::default()
            };
            let window = window_config(&config, Keymap::defaults());
            assert_eq!(window.option_as_alt, told, "{setting:?}");
            assert_eq!(window.title, config.window.title);
            assert_eq!(window.size, config.window.size);
            assert_eq!(window.place, None, "the system places it");
            assert_eq!(window.menu.keymap, Keymap::defaults());
        }
    }

    #[test]
    fn the_window_is_told_the_place_the_settings_have_it_left_at() {
        let mut config = Config::default();
        config.window.place = Some(Point::new(-1440.0, 25.0));
        let window = window_config(&config, Keymap::defaults());
        assert_eq!(window.place, Some(Point::new(-1440.0, 25.0)));
    }
}

// Clippy counts only what is under `#[cfg(test)]` as test code:
// without it, it refuses these tests and the panics they use.
#![cfg(test)]

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use flux_shell::{Known, Launch, LaunchError, launch};

// Made up, so that a value read from the machine the tests run on
// would not pass for one.
const TERM: &str = "made-up-term";
const COLORTERM: &str = "made-up-colors";
const FOLDER: &str = "/made/up/folder";
// All of them, so that one added without a thought fails a test.
const EVERY_NAME_TAKEN_OUT: [&str; 21] = [
    "COLUMNS",
    "LINES",
    "TERMCAP",
    "TERMINFO",
    "TERMINFO_DIRS",
    "TERM_PROGRAM",
    "TERM_PROGRAM_VERSION",
    "TERM_SESSION_ID",
    "TMUX",
    "TMUX_PANE",
    "STY",
    "ITERM_SESSION_ID",
    "KITTY_WINDOW_ID",
    "KITTY_PID",
    "WEZTERM_PANE",
    "WEZTERM_UNIX_SOCKET",
    "ALACRITTY_WINDOW_ID",
    "ALACRITTY_SOCKET",
    "GHOSTTY_RESOURCES_DIR",
    "WINDOWID",
    "VTE_VERSION",
];

fn known(program: &str, login: bool) -> Known<'_> {
    Known {
        program: Path::new(program),
        login,
        folder: Some(Path::new(FOLDER)),
        term: TERM,
        colorterm: COLORTERM,
    }
}

fn launched(program: &str, login: bool) -> Launch {
    launch(known(program, login)).expect("a program with a name")
}

fn pairs(pairs: &[(&str, &str)]) -> Vec<(OsString, OsString)> {
    pairs
        .iter()
        .map(|(name, value)| (OsString::from(name), OsString::from(value)))
        .collect()
}

#[test]
fn a_login_shell_is_started_under_its_own_name_with_a_dash_before_it() {
    assert_eq!(
        launched("/bin/zsh", true).arg0,
        Some(OsString::from("-zsh"))
    );
    assert_eq!(
        launched("/opt/homebrew/bin/bash", true).arg0,
        Some(OsString::from("-bash"))
    );
}

#[test]
fn a_shell_that_is_not_a_login_shell_is_started_under_its_path() {
    assert_eq!(launched("/bin/zsh", false).arg0, None);
    assert_eq!(launched("/opt/homebrew/bin/bash", false).arg0, None);
}

#[test]
fn the_program_is_the_one_named_and_is_passed_no_arguments_login_or_not() {
    for program in ["/bin/zsh", "/opt/homebrew/bin/bash"] {
        for login in [true, false] {
            let launch = launched(program, login);
            assert_eq!(launch.program, PathBuf::from(program));
            assert_eq!(launch.arguments, Vec::<OsString>::new());
        }
    }
}

#[test]
fn the_terminal_says_what_it_is_in_term_and_colorterm_as_handed_in() {
    for program in ["/bin/zsh", "/opt/homebrew/bin/bash"] {
        for login in [true, false] {
            assert_eq!(
                launched(program, login).set,
                pairs(&[("TERM", TERM), ("COLORTERM", COLORTERM)])
            );
        }
    }
}

// The old Flux set `LANG=en_US.UTF-8` over the person's own locale.
#[test]
fn what_is_the_persons_own_is_neither_set_nor_taken_out() {
    for login in [true, false] {
        let launch = launched("/bin/zsh", login);
        let named: Vec<&OsString> = launch
            .set
            .iter()
            .map(|(name, _)| name)
            .chain(&launch.unset)
            .collect();
        for theirs in [
            "LANG",
            "LC_ALL",
            "LC_CTYPE",
            "PWD",
            "OLDPWD",
            "CDPATH",
            "SHLVL",
            "SSH_AUTH_SOCK",
            "HOME",
            "PATH",
            "SHELL",
        ] {
            assert!(!named.contains(&&OsString::from(theirs)), "{named:?}");
        }
        assert!(
            !named
                .iter()
                .any(|name| name.to_string_lossy().starts_with("GIT_")),
            "{named:?}"
        );
    }
}

fn taken_out(program: &str, login: bool, name: &str) -> bool {
    launched(program, login)
        .unset
        .contains(&OsString::from(name))
}

fn each_is_taken_out(names: &[&str]) {
    for program in ["/bin/zsh", "/opt/homebrew/bin/bash"] {
        for login in [true, false] {
            for name in names {
                assert!(taken_out(program, login, name), "{name} is handed on");
            }
        }
    }
}

#[test]
fn another_terminals_size_and_how_to_draw_on_it_are_taken_out() {
    each_is_taken_out(&["COLUMNS", "LINES", "TERMCAP", "TERMINFO", "TERMINFO_DIRS"]);
}

#[test]
fn which_terminal_flux_was_started_from_is_taken_out() {
    each_is_taken_out(&["TERM_PROGRAM", "TERM_PROGRAM_VERSION", "TERM_SESSION_ID"]);
}

#[test]
fn which_window_or_session_of_another_terminal_this_is_is_taken_out() {
    each_is_taken_out(&[
        "TMUX",
        "TMUX_PANE",
        "STY",
        "ITERM_SESSION_ID",
        "KITTY_WINDOW_ID",
        "KITTY_PID",
        "WEZTERM_PANE",
        "WEZTERM_UNIX_SOCKET",
        "ALACRITTY_WINDOW_ID",
        "ALACRITTY_SOCKET",
        "GHOSTTY_RESOURCES_DIR",
        "WINDOWID",
        "VTE_VERSION",
    ]);
}

// `TERM` and `COLORTERM` are set, to Flux's own: taken out as well,
// the order of the two would decide what the shell is told.
#[test]
fn nothing_is_both_set_and_taken_out_and_nothing_is_taken_out_twice() {
    let launch = launched("/bin/zsh", true);
    for (name, _) in &launch.set {
        assert!(!launch.unset.contains(name), "{name:?}");
    }
    let mut once = launch.unset.clone();
    once.sort();
    once.dedup();
    assert_eq!(once.len(), launch.unset.len());
}

#[test]
fn the_shell_starts_in_the_folder_handed_in_or_in_none() {
    assert_eq!(
        launched("/bin/zsh", true).folder,
        Some(PathBuf::from(FOLDER))
    );
    let nowhere = Known {
        folder: None,
        ..known("/bin/bash", false)
    };
    assert_eq!(launch(nowhere).expect("a launch").folder, None);
}

#[test]
fn a_path_with_no_last_part_cannot_be_a_login_shell_and_the_error_names_it() {
    for nameless in ["/", "..", "/bin/.."] {
        let refused = launch(known(nameless, true));
        assert_eq!(refused, Err(LaunchError::NoName(PathBuf::from(nameless))));
    }
    assert_eq!(
        LaunchError::NoName(PathBuf::from("/")).to_string(),
        "\"/\" names no program to start as a login shell"
    );
}

// It is asked for no name to start under, so nothing is refused:
// starting it is what says it cannot be run.
#[test]
fn a_path_with_no_last_part_that_is_not_a_login_shell_is_handed_on_as_it_is() {
    let launch = launched("/", false);
    assert_eq!(launch.program, PathBuf::from("/"));
    assert_eq!(launch.arg0, None);
}

// The same launch whatever the machine's own `TERM`, `SHELL` or
// `HOME`: every value in it was handed in.
#[test]
fn a_launch_holds_only_what_it_was_handed() {
    let launch = launched("/made/up/zsh", true);
    assert_eq!(
        launch,
        Launch {
            program: PathBuf::from("/made/up/zsh"),
            arg0: Some(OsString::from("-zsh")),
            arguments: Vec::new(),
            set: pairs(&[("TERM", TERM), ("COLORTERM", COLORTERM)]),
            unset: EVERY_NAME_TAKEN_OUT.map(OsString::from).to_vec(),
            folder: Some(PathBuf::from(FOLDER)),
        }
    );
}

fn sources() -> Vec<PathBuf> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    fs::read_dir(folder)
        .expect("the crate's sources")
        .map(|entry| entry.expect("an entry").path())
        .collect()
}

// The crate is pure: what it is handed in, a launch out.
#[test]
fn the_shell_crate_names_no_thread_file_environment_clock_or_process() {
    let sources = sources();
    assert!(sources.len() >= 4, "{sources:?}");
    for source in sources {
        let text = fs::read_to_string(&source).expect("a source file");
        for banned in [
            "std::thread",
            "std::fs",
            "std::env",
            "std::net",
            "std::process",
            "std::io",
            "std::time",
            "Instant",
            "SystemTime",
        ] {
            assert!(
                !text.contains(banned),
                "{} names {banned}",
                source.display()
            );
        }
    }
}

#[test]
fn the_shell_crate_names_none_of_fluxs_crates_and_nothing_that_opens_a_pty() {
    let manifest = include_str!("../Cargo.toml");
    let dependencies = manifest
        .split("[dependencies]")
        .nth(1)
        .expect("a list of dependencies");
    for banned in ["flux-", "rustix", "pty-process", "winit", "wgpu"] {
        assert!(
            !dependencies.contains(banned),
            "flux-shell must not depend on {banned}: it is handed values and gives a value"
        );
    }
}

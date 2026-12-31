// Clippy counts only what is under `#[cfg(test)]` as test code:
// without it, it refuses these tests and the panics they use.
#![cfg(test)]

use std::ffi::{OsStr, OsString};
use std::fs;
use std::path::{Path, PathBuf};

use std::convert::Infallible;

use flux_keys::paste_bytes;
use flux_shell::{
    Chosen, Known, Launch, LaunchError, LineKeys, Marks, NotNamed, ScriptFile, Scripts, WrittenBy,
    WrittenScripts, choose, history_file, launch, sends_marks,
};

// Made up, so that a value read from the machine the tests run on
// would not pass for one.
const TERM: &str = "made-up-term";
const COLORTERM: &str = "made-up-colors";
const TERM_PROGRAM: &str = "MadeUpTerminal";
const TERM_PROGRAM_VERSION: &str = "1.2.3";
const FOLDER: &str = "/made/up/folder";
// All of them, so that one added without a thought fails a test.
const EVERY_NAME_TAKEN_OUT: [&str; 19] = [
    "COLUMNS",
    "LINES",
    "TERMCAP",
    "TERMINFO",
    "TERMINFO_DIRS",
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
        term_program: TERM_PROGRAM,
        term_program_version: TERM_PROGRAM_VERSION,
        marks: None,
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

// `SHELL` is what a program in the pane starts when it wants a shell.
// Flux's own may name another: the shell the account had at its login.
#[test]
fn the_terminal_says_what_it_is_and_which_shell_it_started() {
    for program in ["/bin/zsh", "/opt/homebrew/bin/bash"] {
        for login in [true, false] {
            let set = [
                ("TERM", TERM),
                ("COLORTERM", COLORTERM),
                ("TERM_PROGRAM", TERM_PROGRAM),
                ("TERM_PROGRAM_VERSION", TERM_PROGRAM_VERSION),
                ("SHELL", program),
                ("PWD", FOLDER),
            ];
            assert_eq!(launched(program, login).set, pairs(&set));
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
            "OLDPWD",
            "CDPATH",
            "SHLVL",
            "SSH_AUTH_SOCK",
            "HOME",
            "PATH",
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

// Its name and version are not taken out but written over with
// Flux's own (`the_terminal_says_what_it_is_and_which_shell_it_started`):
// a name set is set whatever Flux itself was started with.
#[test]
fn which_session_of_the_terminal_flux_was_started_from_is_taken_out() {
    each_is_taken_out(&["TERM_SESSION_ID"]);
    for name in ["TERM_PROGRAM", "TERM_PROGRAM_VERSION"] {
        assert!(
            !taken_out("/bin/zsh", true, name),
            "{name} is set, and so not taken out"
        );
    }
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

const NONCE: &str = "made-up-nonce";

const UNDER: &str = "/made/up/state/shell";

// As whoever wrote them would have it, with nothing written.
fn scripts() -> WrittenScripts {
    let written: Result<WrittenScripts, Infallible> =
        Scripts::under(Path::new(UNDER)).write(|_| Ok(()));
    written.expect("nothing to go wrong")
}

fn marked(program: &str, zdotdir: Option<&str>) -> Launch {
    marked_as(program, true, zdotdir)
}

fn marked_as(program: &str, login: bool, zdotdir: Option<&str>) -> Launch {
    launch(Known {
        marks: Some(Marks {
            nonce: NONCE,
            scripts: &scripts(),
            zdotdir: zdotdir.map(OsStr::new),
        }),
        ..known(program, login)
    })
    .expect("a program with a name")
}

fn value_of<'a>(launch: &'a Launch, wanted: &str) -> Option<&'a OsStr> {
    launch
        .set
        .iter()
        .find(|(name, _)| name == wanted)
        .map(|(_, value)| value.as_os_str())
}

#[test]
fn a_shell_flux_has_no_script_for_is_started_the_same_with_marks_asked_for() {
    for program in ["/bin/dash", "/bin/sh", "/bin/bash-5"] {
        assert_eq!(marked(program, Some("/theirs")), launched(program, true));
        assert!(!sends_marks(Path::new(program)), "{program}");
    }
    assert!(sends_marks(Path::new("/bin/zsh")));
    assert!(sends_marks(Path::new("/opt/homebrew/bin/fish")));
    assert!(sends_marks(Path::new("/bin/bash")));
}

#[test]
fn a_zsh_is_started_in_the_folder_its_first_file_is_in() {
    let launch = marked("/bin/zsh", None);
    let folder = Path::new(value_of(&launch, "ZDOTDIR").expect("a folder"));
    assert_eq!(folder.parent(), Some(Path::new(UNDER)));
    let scripts = Scripts::under(Path::new(UNDER));
    let paths: Vec<&Path> = scripts
        .files()
        .iter()
        .map(|file| file.path.as_path())
        .collect();
    assert!(paths.contains(&folder.join(".zshenv").as_path()));
    assert!(paths.contains(&folder.join("marks.zsh").as_path()));
    assert!(scripts.files().iter().all(|file| !file.contents.is_empty()));
    assert_eq!(value_of(&launch, "FLUX_NONCE"), Some(OsStr::new(NONCE)));
    assert_eq!(launch.arguments, Vec::<OsString>::new());
}

#[test]
fn a_fish_is_started_with_the_command_that_reads_its_script() {
    let launch = marked("/opt/homebrew/bin/fish", None);
    assert_eq!(value_of(&launch, "FLUX_NONCE"), Some(OsStr::new(NONCE)));
    // Before the command: a fish that asks its terminal nothing, so it
    // never waits on an answer with a line of Flux's on its way.
    let [features, asks_nothing, init, command] = &*launch.arguments else {
        panic!("four arguments: {:?}", launch.arguments);
    };
    assert_eq!(
        [features, asks_nothing, init],
        ["--features", "no-query-term", "--init-command"]
    );
    let command = command.to_string_lossy();
    assert!(command.starts_with("source '"), "{command}");
    assert!(command.ends_with("marks.fish'"), "{command}");
    assert!(value_of(&launch, "ZDOTDIR").is_none());
}

const A_BASH: &str = "/opt/homebrew/bin/bash";

fn script_paths() -> Vec<PathBuf> {
    let scripts = Scripts::under(Path::new(UNDER));
    scripts
        .files()
        .iter()
        .map(|file| file.path.clone())
        .collect()
}

// Flux's startup file for bash, beside its marks, and nothing left of
// what the file that starts a login bash tells it: one a shell above
// left is not this one's.
fn assert_starts_with_fluxs_file(launch: &Launch, startup: &OsString) {
    let (startup, paths) = (PathBuf::from(startup), script_paths());
    assert_eq!(startup.file_name(), Some(OsStr::new("bashrc")));
    assert!(paths.contains(&startup));
    assert!(paths.contains(&startup.with_file_name("marks.bash")));
    for said in ["FLUX_BASH_LOGIN", "FLUX_BASH_ENV"] {
        assert!(launch.unset.contains(&OsString::from(said)), "{said}");
        assert!(value_of(launch, said).is_none(), "{said}");
    }
    assert_eq!(launch.arg0, None);
    assert_eq!(value_of(launch, "FLUX_NONCE"), Some(OsStr::new(NONCE)));
    assert!(value_of(launch, "ZDOTDIR").is_none());
    assert!(value_of(launch, "ENV").is_none());
}

#[test]
fn a_bash_that_is_no_login_shell_is_started_with_fluxs_file() {
    let launch = marked_as(A_BASH, false, None);
    let [rcfile, startup] = &*launch.arguments else {
        panic!("two arguments: {:?}", launch.arguments);
    };
    assert_eq!(rcfile, "--rcfile");
    assert_starts_with_fluxs_file(&launch, startup);
}

// A login bash reads no file it is started with. So one that is to be
// a login shell first runs a file of Flux's, in the mode in which it
// reads no file of anyone's, and that file starts the shell: it is
// handed Flux's startup file, the login name and the bash.
#[test]
fn a_login_bash_is_started_by_fluxs_file_that_starts_one() {
    let launch = marked_as(A_BASH, true, None);
    let [posix, starter, startup, name, bash] = &*launch.arguments else {
        panic!("five arguments: {:?}", launch.arguments);
    };
    assert_eq!(posix, "--posix");
    let starter = PathBuf::from(starter);
    assert_eq!(starter.file_name(), Some(OsStr::new("login.bash")));
    assert!(script_paths().contains(&starter));
    assert_eq!([name, bash], ["-bash", A_BASH]);
    assert_starts_with_fluxs_file(&launch, startup);
}

#[test]
fn scripts_are_written_once_each_is_and_not_where_one_could_not_be() {
    let scripts = Scripts::under(Path::new(UNDER));
    let mut asked: Vec<ScriptFile> = Vec::new();
    let written: Result<WrittenScripts, Infallible> = scripts.clone().write(|file| {
        asked.push(file.clone());
        Ok(())
    });
    assert!(written.is_ok());
    assert_eq!(asked, scripts.files());
    let last = scripts.files().last().expect("a file").path.clone();
    let refused = scripts.write(|file| {
        if file.path == last {
            Err("no room")
        } else {
            Ok(())
        }
    });
    assert_eq!(refused, Err("no room"));
}

// An empty one is not one that is not set: zsh reads `/.zshenv` for
// the first and the home's for the second.
#[test]
fn a_zdotdir_of_the_persons_is_handed_on_as_it_is_and_none_is_said_by_nothing() {
    for theirs in ["/theirs", "", "a b"] {
        let launch = marked("/bin/zsh", Some(theirs));
        assert_eq!(value_of(&launch, "FLUX_ZDOTDIR"), Some(OsStr::new(theirs)));
    }
    let none = marked("/bin/zsh", None);
    assert_eq!(value_of(&none, "FLUX_ZDOTDIR"), None);
    assert!(none.unset.contains(&OsString::from("FLUX_ZDOTDIR")));
}

// What the terminal is, by its four names, the shell and the folder:
// what any shell is told, and no script or secret of Flux's.
#[test]
fn a_zsh_no_marks_are_asked_of_is_started_with_nothing_of_fluxs() {
    assert_eq!(launched("/bin/zsh", true).set.len(), 6);
}

#[test]
fn the_nonce_is_printed_with_neither_what_is_known_nor_the_launch() {
    let launch = marked("/bin/zsh", None);
    let printed = format!("{launch:?} {launch:#?}");
    assert!(!printed.contains(NONCE), "{printed}");
    assert!(printed.contains("FLUX_NONCE"), "{printed}");
    assert!(printed.contains(TERM), "the rest is there: {printed}");
    let marks = Marks {
        nonce: NONCE,
        scripts: &scripts(),
        zdotdir: None,
    };
    let known = Known {
        marks: Some(marks),
        ..known("/bin/zsh", true)
    };
    assert!(!format!("{known:?} {known:#?}").contains(NONCE));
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
    let launch = launch(nowhere).expect("a launch");
    assert_eq!(launch.folder, None);
    assert_eq!(value_of(&launch, "PWD"), None, "it is where Flux is");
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
            set: pairs(&[
                ("TERM", TERM),
                ("COLORTERM", COLORTERM),
                ("TERM_PROGRAM", TERM_PROGRAM),
                ("TERM_PROGRAM_VERSION", TERM_PROGRAM_VERSION),
                ("SHELL", "/made/up/zsh"),
                ("PWD", FOLDER),
            ]),
            unset: EVERY_NAME_TAKEN_OUT.map(OsString::from).to_vec(),
            folder: Some(PathBuf::from(FOLDER)),
            keys: LineKeys::of(Path::new("/made/up/zsh")),
        }
    );
}

fn everything_is_there(_: &Path) -> bool {
    true
}

fn only_zsh_is_there(program: &Path) -> bool {
    program == Path::new("/bin/zsh")
}

fn the_named(program: &str) -> Chosen {
    Chosen {
        program: PathBuf::from(program),
        not_the_named: None,
    }
}

fn instead(program: &str, why: NotNamed) -> Chosen {
    Chosen {
        program: PathBuf::from(program),
        not_the_named: Some(why),
    }
}

#[test]
fn the_shell_the_environment_names_by_its_path_is_the_one_chosen() {
    for path in [
        "/opt/homebrew/bin/zsh",
        "/usr/local/bin/bash",
        "/usr/bin/nu",
    ] {
        assert_eq!(
            choose(Some(OsStr::new(path)), &[], everything_is_there),
            the_named(path)
        );
    }
}

#[test]
fn with_no_shell_named_zsh_is_chosen_and_the_choice_says_why() {
    assert_eq!(
        choose(None, &[], everything_is_there),
        instead("/bin/zsh", NotNamed::Unset)
    );
    assert_eq!(NotNamed::Unset.to_string(), "SHELL is not set");
}

#[test]
fn a_shell_named_that_is_not_there_gives_way_to_zsh_and_the_choice_names_it() {
    for missing in ["/usr/bin/nu", "/opt/zsh", "/gone/fish"] {
        assert_eq!(
            choose(Some(OsStr::new(missing)), &[], only_zsh_is_there),
            instead("/bin/zsh", NotNamed::NotThere(missing.into()))
        );
    }
    assert_eq!(
        NotNamed::NotThere("/gone/fish".into()).to_string(),
        "SHELL is \"/gone/fish\", which is not there"
    );
}

// Whatever is on the machine: none of these is the name of a file.
#[test]
fn a_path_with_no_last_part_names_no_shell() {
    for no_file in ["/", "..", "/bin/.."] {
        let chosen = choose(Some(OsStr::new(no_file)), &[], everything_is_there);
        assert_eq!(chosen.program, PathBuf::from("/bin/zsh"), "{no_file}");
        assert!(chosen.not_the_named.is_some(), "{no_file}");
    }
}

// The second folder has no name: it stands for wherever Flux was
// started, and no shell is taken from there.
#[test]
fn a_bare_name_is_looked_for_along_the_search_path_in_its_order() {
    let search = ["/first", "", "/second", "/third"].map(PathBuf::from);
    let there = |program: &Path| {
        ["/second/zsh", "/third/zsh", "/third/nu", "/bin/zsh", "zsh"]
            .iter()
            .any(|file| program == Path::new(file))
    };
    assert_eq!(
        choose(Some(OsStr::new("zsh")), &search, there),
        the_named("/second/zsh")
    );
    assert_eq!(
        choose(Some(OsStr::new("nu")), &search, there),
        the_named("/third/nu")
    );
    for (name, along) in [("bash", &search[..]), ("zsh", &[]), ("", &search[..])] {
        assert_eq!(
            choose(Some(OsStr::new(name)), along, there),
            instead("/bin/zsh", NotNamed::NotOnTheSearchPath(name.into())),
            "{name:?}"
        );
    }
    assert_eq!(
        NotNamed::NotOnTheSearchPath("bash".into()).to_string(),
        "SHELL is \"bash\", which is not on the search path"
    );
}

// A Linux as installed. `/bin/sh` is not looked for: with neither,
// nothing can be started, and starting the pane says so.
#[test]
fn on_a_machine_with_no_zsh_the_last_resort_is_sh() {
    let nothing_is_there = |_: &Path| false;
    assert_eq!(
        choose(None, &[], nothing_is_there),
        instead("/bin/sh", NotNamed::Unset)
    );
    assert_eq!(
        choose(Some(OsStr::new("/usr/bin/nu")), &[], nothing_is_there),
        instead("/bin/sh", NotNamed::NotThere("/usr/bin/nu".into()))
    );
}

const END: &str = "\x1b[201~";

// A shell's program, and the two keys its script binds.
struct Sent {
    program: &'static str,
    submit: &'static str,
    hand_back: &'static str,
}

const EACH_SHELL: [Sent; 3] = [
    Sent {
        program: "/bin/zsh",
        submit: "\x1b[=133;1~",
        hand_back: "\x1b[=133;2~",
    },
    Sent {
        program: "/bin/bash",
        submit: "\x1b[=133;1~",
        hand_back: "\x1b[=133;2~",
    },
    Sent {
        program: "/opt/homebrew/bin/fish",
        submit: "\x1b[983345u\x1b[200~",
        hand_back: "\x1b[983346u\x1b[200~",
    },
];

impl Sent {
    fn keys(&self) -> LineKeys {
        LineKeys::of(Path::new(self.program))
    }

    fn submitted(&self, line: &str, awaited: Option<u32>) -> String {
        let sent = self.keys().submit(7, line.as_bytes(), awaited);
        String::from_utf8(sent).expect("printable, but for its escapes")
    }
}

// Each count worked out by hand.
#[test]
fn each_is_its_key_its_number_the_ask_awaited_the_line_if_any_a_count_and_an_end() {
    for shell in &EACH_SHELL {
        for (line, awaited, between) in [
            ("ls -l", None, "7;;ls -l;9"),
            ("", None, "7;;;4"),
            ("ls", Some(0), "7;0;ls;7"),
            ("ls", Some(u32::MAX), "7;4294967295;ls;16"),
            (
                "a;b 100% \\n\t\n\u{e9}",
                None,
                "7;;a%3Bb 100%25 %5Cn%09%0A%C3%A9;33",
            ),
        ] {
            let expected = [shell.submit, between, END].concat();
            assert_eq!(shell.submitted(line, awaited), expected, "{line:?}");
        }
        for (awaited, between) in [(None, "41;;4"), (Some(7), "41;7;5")] {
            assert_eq!(
                shell.keys().hand_back(41, awaited),
                [shell.hand_back, between, END].concat().as_bytes()
            );
        }
    }
}

// The script a pane's shell has is the one for its program, and so are
// the keys: a shell Flux has no script for is sent neither, whatever is
// here for it.
#[test]
fn the_keys_are_those_of_the_program_started() {
    let [zsh, bash, fish] = EACH_SHELL.map(|shell| shell.keys());
    assert_ne!(zsh, fish);
    // bash's editor binds any run of bytes, as zsh's does.
    assert_eq!(zsh, bash);
    assert_eq!(marked("/bin/zsh", None).keys, zsh);
    assert_eq!(marked("/bin/bash", None).keys, bash);
    assert_eq!(marked("/usr/bin/fish", None).keys, fish);
    assert_eq!(launched("/usr/bin/fish", false).keys, fish);
}

// Bytes and no text, and the keys and the end themselves: none can end a
// submit early, nor is one a key.
#[test]
fn no_byte_of_a_line_is_a_key() {
    let every: Vec<u8> = (0..=u8::MAX).collect();
    for shell in &EACH_SHELL {
        let keys = [shell.submit, shell.hand_back, END].concat().into_bytes();
        let sent = shell
            .keys()
            .submit(7, &[every.clone(), keys].concat(), None);
        let body = sent
            .strip_prefix(shell.submit.as_bytes())
            .and_then(|rest| rest.strip_suffix(END.as_bytes()))
            .expect("a key, what goes with it and an end");
        assert!(body.iter().all(|byte| matches!(byte, b' '..=b'~')));
        let parts = body.split(|byte| *byte == b';').count();
        assert_eq!(parts, 4, "a number, an ask, the line and the count");
    }
}

// One that no program asked to have marked goes as it is, its Enters too:
// such a paste runs what is in it by itself.
#[test]
fn no_marked_paste_holds_either_key() {
    for shell in &EACH_SHELL {
        let ask = String::from_utf8(shell.keys().hand_back(1, Some(1)))
            .expect("printable, but for its escapes");
        for key in [
            shell.submitted("rm x", None),
            shell.submitted("", Some(1)),
            ask,
        ] {
            for text in [
                key.clone(),
                key.replace('\x1b', "\x1b\x1b"),
                key.replace("\x1b[", "\u{9b}"),
                key.replace("\x1b[", "\x1b\x1b[201~["),
            ] {
                let pasted = paste_bytes(&text, true);
                let escapes = pasted.iter().filter(|byte| **byte == b'\x1b');
                assert_eq!(escapes.count(), 2, "its own two marks: {text:?}");
            }
        }
    }
}

fn script_of(shell: &Sent) -> String {
    let named = Path::new(shell.program).file_name().expect("a name");
    let scripts = Scripts::under(Path::new("/flux"));
    let its = scripts.files().iter().filter(|file| {
        let folder = file.path.parent().and_then(Path::file_name);
        folder.is_some_and(|folder| {
            folder
                .to_string_lossy()
                .starts_with(&*named.to_string_lossy())
        })
    });
    its.map(|file| file.contents).collect()
}

// Written once here and once in the script, which nothing else would hold
// alike where no shell can be started.
#[test]
fn each_script_binds_each_key_that_is_sent_to_its_own_function() {
    let [zsh, bash, fish] = &EACH_SHELL;
    let bashs = script_of(bash);
    for (key, function) in [(bash.submit, "\\C-x\\C-^"), (bash.hand_back, "\\C-x\\C-_")] {
        let bound = format!("'\"{}\": \"{function}", key.replace('\x1b', "\\e"));
        assert!(bashs.contains(&bound), "{bound}");
    }
    for (short, function) in [
        ("\\C-x\\C-^", "__flux_key submit"),
        ("\\C-x\\C-_", "__flux_key hand_back"),
    ] {
        let bound = format!("-x '\"{short}\": {function}");
        assert!(bashs.contains(&bound), "{bound}");
    }
    let script = script_of(zsh);
    for (key, widget) in [
        (zsh.submit, "__flux_submit"),
        (zsh.hand_back, "__flux_hand_back"),
    ] {
        let bound = format!("'{}' {widget}", key.replace('\x1b', "\\e"));
        assert!(script.contains(&bound), "{bound}");
    }
    let fishs = script_of(fish);
    for (key, function) in [
        (fish.submit, "__flux_expect submit"),
        (fish.hand_back, "__flux_expect hand_back"),
    ] {
        let key = key.strip_suffix("\x1b[200~").expect("then a paste");
        let bound = format!("{} '{function}'", key.replace("\x1b[", "\\e\\["));
        assert!(fishs.contains(&bound), "{bound}");
    }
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
        .and_then(|after| after.split("[dev-dependencies]").next())
        .expect("a list of dependencies");
    for banned in ["flux-", "rustix", "pty-process", "winit", "wgpu"] {
        assert!(
            !dependencies.contains(banned),
            "flux-shell must not depend on {banned}: it is handed values and gives a value"
        );
    }
}

// A file's name is bytes, and need not be text: the shell is the
// file named, byte for byte, and what is said of one that is not
// there shows the byte that is no text and puts nothing in its place.
#[test]
fn a_shell_whose_name_is_not_text_is_chosen_and_named_as_it_is() {
    use std::os::unix::ffi::OsStrExt as _;

    let not_text = OsStr::from_bytes(b"/opt/\xffsh");
    let chosen = choose(Some(not_text), &[], everything_is_there);
    assert_eq!(chosen.program.as_os_str(), not_text);
    assert_eq!(chosen.not_the_named, None);

    let bare = OsStr::from_bytes(b"\xffsh");
    let found = choose(Some(bare), &[PathBuf::from("/opt")], everything_is_there);
    assert_eq!(
        found.program.as_os_str(),
        not_text,
        "looked for by its bytes"
    );

    let missing = choose(Some(not_text), &[], only_zsh_is_there);
    assert_eq!(
        missing.not_the_named.map(|why| why.to_string()),
        Some("SHELL is \"/opt/\\xFFsh\", which is not there".to_owned())
    );
}

#[test]
fn a_zshs_or_a_bashs_history_is_where_histfile_says_or_in_the_home_folder() {
    use std::os::unix::ffi::OsStrExt as _;

    let of = |shell: &str, named: Option<&[u8]>, home: Option<&str>| {
        let found = history_file(Path::new(shell), home.map(Path::new), |name| {
            named
                .filter(|_| name == "HISTFILE")
                .map(|named| OsStr::from_bytes(named).to_owned())
        });
        found.map(|found| found.path)
    };
    let home = Some("/home/me");
    for (shell, its_own) in [("/bin/zsh", ".zsh_history"), ("/bin/bash", ".bash_history")] {
        let usual = Some(Path::new("/home/me").join(its_own));
        assert_eq!(of(shell, None, home), usual);
        assert_eq!(of(shell, Some(b""), home), usual);
        let not_text = Some(PathBuf::from(OsStr::from_bytes(b"/data/\xff")));
        assert_eq!(of(shell, Some(b"/data/\xff"), home), not_text);
        assert_eq!(of(shell, Some(b"/data/\xff"), None), not_text);
        assert_eq!(of(shell, Some(b"here"), home), None);
        assert_eq!(of(shell, None, None), None);
    }
    // fish has a file of its own, whatever `HISTFILE` names, and a shell
    // Flux has no script for has none it knows of.
    let fishs = Some(PathBuf::from("/home/me/.local/share/fish/fish_history"));
    assert_eq!(of("/usr/bin/fish", Some(b"/data/history"), home), fishs);
    assert_eq!(of("/bin/sh", Some(b"/data/history"), home), None);
    let by = |shell: &str| history_file(Path::new(shell), home.map(Path::new), |_| None);
    let wrote = ["/bin/zsh", "/bin/bash", "/usr/bin/fish"]
        .map(|shell| by(shell).map(|found| found.written_by));
    let each = [WrittenBy::Zsh, WrittenBy::Bash, WrittenBy::Fish].map(Some);
    assert_eq!(wrote, each);
}

// In the folder of a person's data, which the environment may name, and
// named for the session, which it may name too.
#[test]
fn fishs_history_is_in_its_folder_of_the_persons_data_and_named_for_its_session() {
    let of = |set: &[(&str, &str)], home: Option<&str>| {
        let found = history_file(Path::new("/usr/bin/fish"), home.map(Path::new), |name| {
            let named = set.iter().find(|(its, _)| *its == name);
            named.map(|(_, value)| OsString::from(value))
        });
        found.map(|found| found.path)
    };
    let home = Some("/home/me");
    let at = |file: &str| Some(PathBuf::from(file));
    let usual = at("/home/me/.local/share/fish/fish_history");
    assert_eq!(of(&[], home), usual);
    assert_eq!(of(&[("XDG_DATA_HOME", "")], home), usual);
    let named = [("XDG_DATA_HOME", "/data")];
    assert_eq!(of(&named, home), at("/data/fish/fish_history"));
    assert_eq!(of(&named, None), at("/data/fish/fish_history"));
    assert_eq!(
        of(&[("XDG_DATA_HOME", "data")], home),
        None,
        "where is not known"
    );
    assert_eq!(of(&[], None), None);

    let session = |its_name| of(&[("fish_history", its_name)], home);
    assert_eq!(
        session("work_1"),
        at("/home/me/.local/share/fish/work_1_history")
    );
    // fish's word for the usual one, and a name it would not take.
    assert_eq!(session("default"), usual);
    assert_eq!(session("no/name"), usual);
    // With no name fish keeps none on the disk.
    assert_eq!(session(""), None);
}

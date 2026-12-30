// A person's startup files, read as they would be without Flux: the
// same shell is started with its script and without, and what each
// saw is held to be the same.

use std::path::Path;
use std::time::{Duration, Instant};

use crate::running::{HOW, How, Zsh};

// What a file says of itself as it is read. `$0` is left out: zsh
// gives it another for a file read by another file, and the
// `.zshenv` of a person's is.
const SAYS: &str = r#"print -r -- "${${(%):-%x}#$HOME/} zdotdir=${ZDOTDIR-unset} type=${(t)ZDOTDIR} $options[login] $options[rcs] $options[globalrcs] left=$?" >> $HOME/log
"#;

// All a person could look at from their prompt: the environment, the
// options, and the names of every parameter, function and alias.
const PROBE: &str = concat!(
    r#"{ print -r -- "zdotdir=${ZDOTDIR-unset} histfile=$HISTFILE $options[rcs]"; env | grep -v '^_=' | sort; "#,
    "setopt; alias; bindkey -lL main; bindkey | sort; print -rl -- ${(ok)parameters}; ",
    "print -rl -- ${(ok)functions}; trap; umask } > $HOME/probe; exit\r"
);

// Beside its own names, two of them in the list of keys, what the script leaves to be seen: the clock's
// parameter, which it loads, the lists of hooks, and the option that has
// zsh write a `%` after output that ends no line.
const FLUXS_OWN: [&str; 4] = [
    "EPOCHREALTIME",
    "precmd_functions",
    "preexec_functions",
    "nopromptsp",
];

const NONE: [&str; 0] = [];

struct Seen {
    log: String,
    probe: Vec<String>,
}

fn seen(how: &How<'_>) -> Option<Seen> {
    let mut zsh = Zsh::start(how)?;
    zsh.send(PROBE);
    zsh.until_ended();
    assert_eq!(how.marked, !zsh.moments.is_empty(), "{zsh}");
    let probe = zsh
        .read_home("probe")
        .lines()
        .filter(|line| !line.is_empty() && !line.contains("__flux_") && !FLUXS_OWN.contains(line))
        .map(str::to_owned)
        .collect();
    Some(Seen {
        log: zsh.read_home("log"),
        probe,
    })
}

fn is_as_without_flux(named: &str, how: &How<'_>) -> Option<Seen> {
    let with = seen(&How {
        marked: true,
        ..*how
    })?;
    let without = seen(&How {
        marked: false,
        ..*how
    })?;
    assert_eq!(with.log, without.log, "{named}");
    assert!(without.probe.len() > 100, "{named}: {:?}", without.probe);
    let only = |these: &[String], those: &[String]| -> Vec<String> {
        these
            .iter()
            .filter(|line| !those.contains(line))
            .cloned()
            .collect()
    };
    assert_eq!(only(&with.probe, &without.probe), NONE, "{named}: added");
    assert_eq!(only(&without.probe, &with.probe), NONE, "{named}: gone");
    assert_eq!(with.probe, without.probe, "{named}");
    Some(with)
}

fn read_in_order(log: &str) -> Vec<&str> {
    log.lines()
        .filter_map(|line| line.split_whitespace().next())
        .collect()
}

#[test]
fn a_homes_files_are_read_in_their_order_login_or_not() {
    let files = [".zshenv", ".zprofile", ".zshrc", ".zlogin"].map(|name| (name, SAYS));
    for login in [true, false] {
        let how = How {
            files: &files,
            login,
            ..HOW
        };
        let Some(seen) = is_as_without_flux(&format!("login {login}"), &how) else {
            return;
        };
        let expected: &[&str] = if login {
            &[".zshenv", ".zprofile", ".zshrc", ".zlogin"]
        } else {
            &[".zshenv", ".zshrc"]
        };
        assert_eq!(read_in_order(&seen.log), expected);
        assert!(seen.log.contains("zdotdir=unset"), "{}", seen.log);
    }
}

#[test]
fn a_folder_of_the_persons_own_is_read_in_place_of_the_home() {
    let files = [
        (".zshenv", SAYS),
        (".zshrc", SAYS),
        ("theirs/.zshenv", SAYS),
        ("theirs/.zprofile", SAYS),
        ("theirs/.zshrc", SAYS),
        ("theirs/.zlogin", SAYS),
    ];
    for login in [true, false] {
        let how = How {
            files: &files,
            login,
            zdotdir: Some("theirs"),
            ..HOW
        };
        let Some(seen) = is_as_without_flux(&format!("login {login}"), &how) else {
            return;
        };
        assert!(
            read_in_order(&seen.log)
                .iter()
                .all(|file| file.starts_with("theirs/")),
            "{}",
            seen.log
        );
        assert!(seen.log.contains("type=scalar-export"), "{}", seen.log);
    }
}

#[test]
fn a_first_file_that_is_compiled_or_cannot_be_read_or_is_in_an_odd_folder_is_as_it_would_be() {
    let files = [(".zshenv", SAYS), (".zshrc", SAYS)];
    let in_an_odd_one = [("a b;$c/.zshenv", SAYS), ("a b;$c/.zshrc", SAYS)];
    for (named, how, read) in [
        (
            "only compiled",
            How {
                files: &files,
                first: "zcompile .zshenv && /bin/rm .zshenv",
                ..HOW
            },
            2,
        ),
        (
            "unreadable",
            How {
                files: &files,
                first: "/bin/chmod 000 .zshenv",
                ..HOW
            },
            1,
        ),
        (
            "an odd folder",
            How {
                files: &in_an_odd_one,
                zdotdir: Some("a b;$c"),
                ..HOW
            },
            2,
        ),
    ] {
        let Some(seen) = is_as_without_flux(named, &how) else {
            return;
        };
        assert_eq!(seen.log.lines().count(), read, "{named}: {}", seen.log);
    }
}

#[test]
fn a_shell_with_the_plain_locale_or_none_starts_as_it_would() {
    for locale in ["C", ""] {
        let how = How {
            set: &[("LANG", locale), ("LC_ALL", locale)],
            ..HOW
        };
        if is_as_without_flux(locale, &how).is_none() {
            return;
        }
    }
}

#[test]
fn a_folder_that_is_not_there_is_read_as_one_with_no_files() {
    let how = How {
        files: &[(".zshrc", SAYS)],
        zdotdir: Some("nowhere"),
        ..HOW
    };
    let Some(seen) = is_as_without_flux("not there", &how) else {
        return;
    };
    assert_eq!(seen.log, "");
    assert!(seen.probe[0].contains("/nowhere"), "{}", seen.probe[0]);
}

fn asks_a_new_user(zsh: &Zsh) -> bool {
    zsh.rows()
        .iter()
        .any(|row| row.contains("Type one of the keys in parentheses"))
}

fn seen_of(zsh: &Zsh) -> Seen {
    Seen {
        log: zsh.read_home("log"),
        probe: zsh
            .read_home("probe")
            .lines()
            .filter(|line| {
                !line.is_empty() && !line.contains("__flux_") && !FLUXS_OWN.contains(line)
            })
            .map(str::to_owned)
            .collect(),
    }
}

// A login shell may print before zsh asks a new user, so the questions
// are waited for a moment after the first output.
fn wait_for_a_start(zsh: &mut Zsh, marked: bool) {
    zsh.until("a start or a new user's questions", |zsh| {
        asks_a_new_user(zsh)
            || (marked && zsh.prompts() >= 1)
            || (!marked && zsh.rows().iter().any(|row| !row.trim().is_empty()))
    });
    if asks_a_new_user(zsh) {
        return;
    }
    let until = Instant::now() + Duration::from_secs(2);
    while Instant::now() < until && !asks_a_new_user(zsh) {
        zsh.more_comes();
    }
}

#[test]
fn a_home_with_no_files_starts_as_it_would() {
    for login in [true, false] {
        let how = How {
            files: &[],
            login,
            ..HOW
        };
        let named = format!("login {login}");
        let Some(mut with) = Zsh::start(&How {
            marked: true,
            ..how
        }) else {
            return;
        };
        // zsh asks a new user where they have no file at all. Flux's
        // `.zshenv` makes it look again, so the questions come with Flux
        // too, and nothing is typed into them.
        wait_for_a_start(&mut with, true);
        let Some(mut without) = Zsh::start(&How {
            marked: false,
            ..how
        }) else {
            return;
        };
        wait_for_a_start(&mut without, false);
        assert_eq!(
            asks_a_new_user(&with),
            asks_a_new_user(&without),
            "{named}: {:?} and {:?}",
            with.rows(),
            without.rows()
        );
        if asks_a_new_user(&with) {
            continue;
        }
        with.send(PROBE);
        with.until_ended();
        without.send(PROBE);
        without.until_ended();
        assert!(!with.moments.is_empty(), "{with}");
        assert!(without.moments.is_empty(), "{without}");
        let with = seen_of(&with);
        let without = seen_of(&without);
        assert_eq!(with.log, without.log, "{named}");
        assert!(without.probe.len() > 100, "{named}: {:?}", without.probe);
        assert_eq!(with.probe, without.probe, "{named}");
    }
}

// Each does to the rest of the start what it does without Flux.
#[test]
fn a_zshenv_may_change_what_is_read_after_it() {
    for (named, zshenv, zshrc_read) in [
        ("another folder", "ZDOTDIR=$HOME/theirs\n", "theirs/.zshrc"),
        (
            "the same, exported",
            "export ZDOTDIR=$HOME/theirs\n",
            "theirs/.zshrc",
        ),
        ("no files", "setopt no_rcs\n", ""),
        ("none of the system's", "setopt no_global_rcs\n", ".zshrc"),
        ("a fault in it", "print ${nothing:?at all}\n", ""),
        ("a line that does not parse", "if )\n", ".zshrc"),
        ("a return", "return 3\n", ".zshrc"),
        ("everything exported", "setopt all_export\n", ".zshrc"),
        ("a trace", "setopt xtrace 2>/dev/null\n", ".zshrc"),
    ] {
        let zshenv = format!("{SAYS}{zshenv}");
        let how = How {
            files: &[
                (".zshenv", &zshenv),
                (".zshrc", SAYS),
                ("theirs/.zshrc", SAYS),
            ],
            ..HOW
        };
        let Some(seen) = is_as_without_flux(named, &how) else {
            return;
        };
        let read = read_in_order(&seen.log);
        assert_eq!(read[0], ".zshenv", "{named}");
        assert_eq!(
            read.get(1).copied().unwrap_or_default(),
            zshrc_read,
            "{named}"
        );
    }
}

// The line editor picks them by `EDITOR` as it is loaded: loaded too
// early, by a widget of Flux's, it would not have seen theirs.
#[test]
fn the_line_editor_has_vis_keys_where_a_persons_editor_is_vi() {
    let how = How {
        files: &[(".zshenv", "export EDITOR=vim\n")],
        ..HOW
    };
    let Some(seen) = is_as_without_flux("vi", &how) else {
        return;
    };
    assert!(
        seen.probe
            .iter()
            .any(|line| line == "bindkey -A viins main"),
        "{:?}",
        seen.probe
    );
}

#[test]
fn nothing_is_written_in_the_home_nor_in_fluxs_own_folder() {
    let Some(zsh) = Zsh::at_a_prompt(crate::running::PLAIN) else {
        return;
    };
    let names = |folder: &Path| -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(folder)
            .expect("a folder")
            .map(|entry| {
                entry
                    .expect("an entry")
                    .file_name()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        names.sort();
        names
    };
    let home = names(&zsh.home());
    // Ubuntu's zshrc runs compinit, which writes a dump of its own.
    assert!(
        home.iter()
            .all(|name| name == ".zshrc" || name.starts_with(".zcompdump")),
        "{home:?}"
    );
    assert!(home.iter().any(|name| name == ".zshrc"), "{home:?}");
    // A folder for each shell Flux has a script for, whichever is started.
    let flux = zsh.home().with_file_name("flux");
    let folders = names(&flux);
    let [bashs, fishs, zshs] = &*folders else {
        panic!("a folder a shell: {folders:?}");
    };
    assert!(bashs.starts_with("bash-") && fishs.starts_with("fish-") && zshs.starts_with("zsh-"));
    assert_eq!(
        names(&flux.join(bashs)),
        ["bashrc", "login.bash", "marks.bash"]
    );
    assert_eq!(names(&flux.join(zshs)), [".zshenv", "marks.zsh"]);
    assert_eq!(names(&flux.join(fishs)), ["marks.fish"]);
}

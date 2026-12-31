use flux_config::{Config, Loaded, Login, read, rows};
use flux_testdir::Scratch;

const DEFAULT_FILE: &str = include_str!("../../default-config.toml");

fn loaded(text: &str) -> Loaded {
    let scratch = Scratch::for_this_test(&[("config.toml", text)]);
    read(&scratch.path().join("config.toml"))
        .unwrap_or_else(|error| panic!("{error}"))
        .unwrap_or_else(|| panic!("no file was read"))
}

fn said(loaded: &Loaded) -> Vec<String> {
    loaded.problems.iter().map(ToString::to_string).collect()
}

// The old Flux's: both are on where the file does not say.
#[test]
fn the_line_is_colored_and_hidden_names_are_offered_until_the_file_says_not() {
    for text in ["", "[input]\n[completion]\n", DEFAULT_FILE] {
        let unset = loaded(text);
        assert!(unset.config.input.color);
        assert!(unset.config.completion.show_hidden);
        assert_eq!(unset.problems, []);
    }
    let off = loaded("[input]\ncolor = false\n[completion]\nshow_hidden = false\n");
    assert!(!off.config.input.color);
    assert!(!off.config.completion.show_hidden);
    assert_eq!(off.problems, []);
    assert_eq!(off.later, Vec::<String>::new(), "neither waits any more");

    let wrong = loaded("[input]\ncolor = \"green\"\n[completion]\nshow_hidden = 1\n");
    assert_eq!(wrong.config, Config::default());
    assert_eq!(
        said(&wrong),
        [
            "[input] color must be true or false",
            "[completion] show_hidden must be true or false"
        ]
    );
    assert_eq!(
        rows::INPUT_COLOR.set_to(false).to_string(),
        "[input] color = false"
    );
    assert_eq!(
        rows::COMPLETION_SHOW_HIDDEN.set_to(true).to_string(),
        "[completion] show_hidden = true"
    );
}

#[test]
fn a_shell_is_a_login_shell_on_a_mac_and_where_the_file_says() {
    for (text, login) in [
        ("", Login::Auto),
        ("[shell]\n", Login::Auto),
        (DEFAULT_FILE, Login::Auto),
        ("[shell]\nlogin = \"auto\"\n", Login::Auto),
        ("[shell]\nlogin = true\n", Login::Always),
        ("[shell]\nlogin = false\n", Login::Never),
    ] {
        let loaded = loaded(text);
        assert_eq!(loaded.config.shell.login, login, "{text:?}");
        assert_eq!(loaded.problems, [], "{text:?}");
        assert!(!loaded.later.contains(&"[shell] login".to_owned()));
    }
    let on = |login: Login| (login.on(true), login.on(false));
    assert_eq!(on(Login::Auto), (true, false), "a Mac, and another system");
    assert_eq!(on(Login::Always), (true, true));
    assert_eq!(on(Login::Never), (false, false));
}

// The old Flux's: neither a word but "auto" nor a number is one of the
// three, and it is then "auto".
#[test]
fn a_login_that_is_none_of_the_three_is_named_and_is_auto() {
    for text in [
        "[shell]\nlogin = \"yes\"\n",
        "[shell]\nlogin = \"Auto\"\n",
        "[shell]\nlogin = 1\n",
    ] {
        let loaded = loaded(text);
        assert_eq!(loaded.config.shell.login, Login::Auto, "{text:?}");
        assert_eq!(
            said(&loaded),
            ["[shell] login must be true, false or \"auto\""],
            "{text:?}"
        );
    }
}

// On by default with a switch (Matt, 2026-12-13).
#[test]
fn the_tabs_flux_closed_with_are_restored_until_the_file_says_not() {
    for text in ["", "[session]\n", DEFAULT_FILE] {
        let unset = loaded(text);
        assert!(unset.config.session.restore);
        assert_eq!(unset.problems, []);
    }
    let off = loaded("[session]\nrestore = false\n");
    assert!(!off.config.session.restore);
    assert_eq!(off.problems, []);
    assert_eq!(off.later, Vec::<String>::new(), "it waits no more");
    let wrong = loaded("[session]\nrestore = \"yes\"\n");
    assert_eq!(wrong.config, Config::default());
    assert_eq!(said(&wrong), ["[session] restore must be true or false"]);
    assert_eq!(
        rows::SESSION_RESTORE.set_to(false).to_string(),
        "[session] restore = false"
    );
}

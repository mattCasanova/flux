//! A terminal font named in the config that is not installed, at
//! launch.

use flux_testlog::{at, logged};

use super::test_app::TestApp;

/// Launched with a terminal font that is not installed, Flux draws
/// in a monospace font it knows and says so: a warning in the log
/// with both names, a notice in the window with both, and the
/// config in use holds the font drawn in, so that the settings page
/// shows it and a later rebuild asks for it. The cells are that
/// font's: as many columns as with the font named outright.
#[test]
fn a_missing_terminal_font_at_launch_falls_back_and_says_so() {
    let Some(known) = TestApp::new() else {
        return;
    };
    let (missing, log) = logged(|| {
        let mut t = TestApp::bare_with(|config| config.font.family = "NoSuchFontXyz".into())
            .expect("a renderer was built a moment ago");
        t.app.new_tab();
        t
    });
    let used = known.app.prefs.config.font.family.clone();
    assert_eq!(missing.app.prefs.config.font.family, used);
    let cols = |t: &TestApp| t.app.term.mux.focused_pane().unwrap().terminal.cols();
    assert_eq!(cols(&missing), cols(&known), "the cells are {used}'s");
    let notice = missing.notice_text();
    assert_eq!(
        notice,
        format!("config: no font named \"NoSuchFontXyz\" is installed; using {used}")
    );
    let warned = at(&log, log::Level::Warn);
    assert!(
        warned
            .iter()
            .any(|line| line.contains("\"NoSuchFontXyz\"") && line.contains(&used)),
        "{warned:?}"
    );
}

/// With the font installed nothing is said and the config is as it
/// was.
#[test]
fn an_installed_terminal_font_is_taken_without_a_word() {
    let (t, log) = logged(TestApp::bare);
    let Some(t) = t else {
        return;
    };
    assert_eq!(t.app.prefs.config.font.family, "Menlo");
    assert!(!t.notice(), "no notice");
    let of_fonts = |line: &&str| line.contains("font");
    let warned: Vec<&str> = at(&log, log::Level::Warn)
        .into_iter()
        .filter(of_fonts)
        .collect();
    assert_eq!(warned, Vec::<&str>::new());
}

//! A terminal font named in the config that is not installed.

use flux_testlog::{at, logged};

use super::scratch::{SHIPPED_CONFIG, Scratch};
use super::test_app::TestApp;

/// The shipped config with its terminal font named `family`, and
/// with `padding` points beside the text.
fn config_naming(family: &str, padding: u32) -> String {
    SHIPPED_CONFIG
        .replacen("family = \"Menlo\"", &format!("family = \"{family}\""), 1)
        .replacen(
            "padding_horizontal = 10",
            &format!("padding_horizontal = {padding}"),
            1,
        )
}

/// Launched with a terminal font that is not installed, Flux draws
/// in a monospace font it knows and says so: a warning in the log
/// with both names and a notice in the window with both. The cells
/// are that font's: as many columns as with the font named outright.
/// The setting is still the font the user named: the one drawn with
/// is beside it, not in its place.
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
    assert_eq!(missing.app.prefs.config.font.family, "NoSuchFontXyz");
    let renderer = missing.app.view.renderer.as_ref().unwrap();
    assert_eq!(renderer.terminal_family(), "Menlo");
    let cols = |t: &TestApp| t.app.term.mux.focused_pane().unwrap().terminal.cols();
    assert_eq!(cols(&missing), cols(&known), "the cells are Menlo's");
    assert_eq!(
        missing.notice_text(),
        "config: no font named \"NoSuchFontXyz\" is installed; using Menlo"
    );
    let warned = at(&log, log::Level::Warn);
    let both = |line: &&&str| line.contains("\"NoSuchFontXyz\"") && line.contains("Menlo");
    assert_eq!(warned.iter().filter(both).count(), 1, "{warned:?}");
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

/// While the font named is still missing, saving the config with
/// something else changed says nothing more of the font: the change
/// is applied, the setting is still the font named, and the text is
/// still in the font used in its place. A changed text size does
/// not say it again either. Naming another font that is missing is
/// refused by name, and the notice says what the text stays in.
#[test]
fn a_missing_font_is_said_once_not_at_every_save() {
    let scratch = Scratch::new("missing-font-saves");
    let file = scratch.dir().join("config.toml");
    std::fs::write(&file, config_naming("NoSuchFontXyz", 10)).unwrap();
    let Some(mut t) = TestApp::bare_with(|config| config.font.family = "NoSuchFontXyz".into())
    else {
        return;
    };
    t.app.new_tab();
    let now = t.app.now();
    t.app.prefs.watch_config(file.clone(), now);
    assert_eq!(t.app.prefs.config.font.family, "NoSuchFontXyz");
    t.app.notices.drop_passing();

    let ((), log) = logged(|| {
        std::fs::write(&file, config_naming("NoSuchFontXyz", 14)).unwrap();
        t.look();
        t.app.set_font_size(18.0);
    });
    assert!((t.app.prefs.config.window.padding_horizontal - 14.0).abs() < 0.01);
    assert_eq!(t.notice_text(), "config applied");
    assert_eq!(t.app.prefs.config.font.family, "NoSuchFontXyz");
    let renderer = t.app.view.renderer.as_ref().unwrap();
    assert_eq!(renderer.terminal_family(), "Menlo");
    let of_the_font = |line: &&str| line.contains("NoSuchFontXyz");
    let said: Vec<&str> = at(&log, log::Level::Warn)
        .into_iter()
        .filter(of_the_font)
        .collect();
    assert_eq!(said, Vec::<&str>::new(), "not said again");

    t.app.notices.drop_passing();
    std::fs::write(&file, config_naming("AlsoMissing", 14)).unwrap();
    t.look();
    assert_eq!(
        t.notice_text(),
        "config: no font named \"AlsoMissing\" is installed; keeping Menlo"
    );
    assert_eq!(t.app.prefs.config.font.family, "NoSuchFontXyz");
}

/// The settings page shows the font the user named, and beside it
/// that it is not installed and which font is used.
#[test]
fn the_settings_page_names_the_font_asked_for_and_the_one_used() {
    use crate::keys::Action;
    let Some(mut t) = TestApp::bare_with(|config| config.font.family = "NoSuchFontXyz".into())
    else {
        return;
    };
    t.app.new_tab();
    t.act(Action::OpenSettings);
    let page = t.app.settings_page().expect("the settings page is open");
    let row = page
        .rows
        .iter()
        .find(|row| row.label == crate::settings::Setting::FontFamily.label())
        .expect("a row for the font");
    assert_eq!(row.detail, "Not installed: the text is in Menlo");
    let flux_renderer::Control::Text { value, .. } = &row.control else {
        panic!("the font is a text field: {:?}", row.control);
    };
    assert_eq!(value, "NoSuchFontXyz");
}

//! Theme colors on the settings page: a built-in theme is edited as
//! a copy; and the bright-bold switch.

use winit::keyboard::NamedKey;

use crate::keys::Action;

use super::scratch::{Scratch, shipped_config_with};
use super::test_app::{RUNNING, TestApp};

/// Changing a color of a built-in theme makes a copy, switches to
/// it, and says so; the next color goes into the same copy. The
/// window shows the color at once.
#[test]
fn a_color_changed_on_a_built_in_theme_edits_a_copy() {
    use flux_renderer::RowPart;
    let scratch = Scratch::new("settings-color");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    assert_eq!(
        t.app.prefs.config.theme.name.as_deref(),
        Some("tokyo-night-storm")
    );
    t.act(Action::OpenSettings);
    let (x, y) = t.settings_section(1);
    t.click(x, y);
    // Theme, background, foreground, …
    let type_over = |t: &mut TestApp, row: usize, hex: &str| {
        let (x, y) = t.settings_part(row, RowPart::Control);
        t.click(x, y);
        for _ in 0..9 {
            t.key(NamedKey::Backspace);
        }
        t.type_text(hex);
        t.key(NamedKey::Enter);
    };
    type_over(&mut t, 2, "#ffffff");
    let white = flux_types::Color::from_hex("#ffffff").unwrap();
    assert_eq!(t.app.prefs.theme.foreground, white, "on screen at once");
    assert_eq!(
        t.app.prefs.config.theme.name.as_deref(),
        Some("tokyo-night-storm-custom")
    );
    assert!(scratch.dir().join("tokyo-night-storm-custom.toml").exists());
    assert!(
        TestApp::config_text(&scratch).contains("name = \"tokyo-night-storm-custom\""),
        "the config names the copy"
    );
    assert!(
        t.notice_text().contains("now editing a copy"),
        "{:?}",
        t.notice_text()
    );

    // A second color: the same file, no second copy.
    type_over(&mut t, 1, "#000000");
    assert_eq!(t.app.prefs.theme.background.to_hex(), "#000000");
    let foreground = t.app.prefs.theme.foreground;
    assert_eq!(foreground, white, "the first change is kept");
    assert!(
        !scratch
            .dir()
            .join("tokyo-night-storm-custom-2.toml")
            .exists()
    );

    // Flux wrote both files itself: the next look takes neither for
    // an edit.
    t.app.notices.drop_passing();
    t.app.refresh_notice();
    t.look();
    assert!(!t.notice(), "said: {:?}", t.notice_text());

    // Not a color: refused, with the reason on screen.
    type_over(&mut t, 1, "tomato");
    assert_eq!(t.app.prefs.theme.background.to_hex(), "#000000");
    assert!(
        t.notice_text().contains("hex digits"),
        "{:?}",
        t.notice_text()
    );
}

/// Pressing Enter on a color without changing it changes nothing —
/// also for a worked-out color that falls between two hex codes, and
/// so reads back a hair different from what is on screen.
#[test]
fn a_color_typed_back_as_it_was_makes_no_copy() {
    use flux_renderer::RowPart;
    let scratch = Scratch::new("settings-color-noop");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    // Mocha works most of its chrome out, off the hex grid.
    std::fs::write(
        scratch.dir().join("config.toml"),
        shipped_config_with(
            "name = \"tokyo-night-storm\"",
            "name = \"catppuccin-mocha\"",
        ),
    )
    .unwrap();
    t.look();
    assert_eq!(
        t.app.prefs.config.theme.name.as_deref(),
        Some("catppuccin-mocha")
    );
    let files = |scratch: &Scratch| std::fs::read_dir(scratch.dir()).unwrap().count();
    let before = files(&scratch);
    t.act(Action::OpenSettings);
    let (x, y) = t.settings_section(1);
    t.click(x, y);
    // Every row on screen: focus its field, then Enter.
    for row in 1..6 {
        let (x, y) = t.settings_part(row, RowPart::Control);
        t.click(x, y);
        t.key(NamedKey::Enter);
    }
    // And far down the list, among the worked-out chrome colors.
    for _ in 0..30 {
        t.key(NamedKey::ArrowDown);
        t.key(NamedKey::Enter);
        t.key(NamedKey::Enter);
    }
    assert_eq!(
        t.app.prefs.config.theme.name.as_deref(),
        Some("catppuccin-mocha")
    );
    assert_eq!(files(&scratch), before, "no theme file was made");
}

/// The copy made for a built-in theme is followed like any theme
/// file: a save of it by hand shows in the window.
#[test]
fn the_copy_of_a_built_in_theme_is_followed_for_edits() {
    use flux_renderer::RowPart;
    let scratch = Scratch::new("settings-color-watch");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    t.act(Action::OpenSettings);
    let (x, y) = t.settings_section(1);
    t.click(x, y);
    let (x, y) = t.settings_part(2, RowPart::Control);
    t.click(x, y);
    for _ in 0..9 {
        t.key(NamedKey::Backspace);
    }
    t.type_text("#ffffff");
    t.key(NamedKey::Enter);
    let copy = scratch.dir().join("tokyo-night-storm-custom.toml");
    let text = std::fs::read_to_string(&copy).unwrap();
    assert!(text.contains("#ffffff"));
    std::fs::write(&copy, text.replace("#ffffff", "#00ff00")).unwrap();
    t.look();
    assert_eq!(t.app.prefs.theme.foreground.to_hex(), "#00ff00");
}

/// If the config cannot be written, a copy of a built-in theme would
/// be forgotten and made again at every edit: it is undone instead,
/// and the failure said.
#[test]
fn a_copy_is_undone_when_the_config_cannot_name_it() {
    use flux_renderer::RowPart;
    let scratch = Scratch::new("settings-color-readonly");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    let file = scratch.dir().join("config.toml");
    let mut permissions = std::fs::metadata(&file).unwrap().permissions();
    permissions.set_readonly(true);
    std::fs::set_permissions(&file, permissions).unwrap();
    let before = t.app.prefs.theme.clone();
    t.act(Action::OpenSettings);
    let (x, y) = t.settings_section(1);
    t.click(x, y);
    let (x, y) = t.settings_part(2, RowPart::Control);
    t.click(x, y);
    for _ in 0..9 {
        t.key(NamedKey::Backspace);
    }
    t.type_text("#ffffff");
    t.key(NamedKey::Enter);
    assert_eq!(
        t.app.prefs.config.theme.name.as_deref(),
        Some("tokyo-night-storm")
    );
    assert_eq!(t.app.prefs.theme, before);
    assert!(!scratch.dir().join("tokyo-night-storm-custom.toml").exists());
    assert!(
        t.notice_text().starts_with("color not changed"),
        "{:?}",
        t.notice_text()
    );
}

/// The bright-bold switch in settings changes what is on screen at
/// once, and says so in the config.
#[test]
fn bright_bold_can_be_switched_off_in_settings() {
    use flux_renderer::RowPart;
    let scratch = Scratch::new("settings-bold");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    assert!(t.app.prefs.theme.bold_is_bright);
    // Bold cyan, as `ls` prints a folder.
    t.feed(0, RUNNING);
    t.feed(0, b"\x1b[1;36mfolder\x1b[0m\r\n");
    let bright = t.app.prefs.theme.ansi(14);
    let plain = t.app.prefs.theme.ansi(6);
    let shown = |t: &mut TestApp| {
        t.app.term.mux.tabs[0]
            .focused_pane_mut()
            .unwrap()
            .terminal
            .grid_snapshot()
            .cells
            .iter()
            .find(|cell| cell.character == 'f')
            .map(|cell| cell.fg)
            .expect("the folder's name is on screen")
    };
    assert_eq!(shown(&mut t), bright);

    t.act(Action::OpenSettings);
    // Appearance: text size, font, line height, padding, bright bold.
    let (x, y) = t.settings_part(4, RowPart::Control);
    t.click(x, y);
    assert!(!t.app.prefs.theme.bold_is_bright);
    assert_eq!(shown(&mut t), plain, "old output too, at once");
    assert!(TestApp::config_text(&scratch).contains("bold_is_bright = false"));
}

/// A theme previewed in the picker is colors only: bright bold, when
/// the config has it off, stays off while themes are tried.
#[test]
fn a_previewed_theme_keeps_the_bright_bold_setting() {
    let scratch = Scratch::new("picker-bold");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    std::fs::write(
        scratch.dir().join("config.toml"),
        shipped_config_with("bold_is_bright = true", "bold_is_bright = false"),
    )
    .unwrap();
    t.look();
    assert!(!t.app.prefs.theme.bold_is_bright);
    t.act(Action::PickTheme);
    for _ in 0..3 {
        t.key(NamedKey::ArrowDown);
        assert!(!t.app.prefs.theme.bold_is_bright, "while previewing");
    }
    t.key(NamedKey::Enter);
    assert!(!t.app.prefs.theme.bold_is_bright, "and after keeping one");
}

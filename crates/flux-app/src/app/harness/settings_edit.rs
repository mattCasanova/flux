//! Changing settings on the page: steppers, typed values, fonts, and
//! what is written to the config file.

use winit::keyboard::NamedKey;

use crate::config::FluxConfig;
use crate::keys::Action;

use super::scratch::{SHIPPED_CONFIG, Scratch, shipped_config_with};
use super::test_app::TestApp;

/// A stepper press changes the window at once and one line of the
/// config file, and Flux does not take its own write for an edit.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "the value checked is a setting as stored or a size laid out in whole pixels; close is not what is promised"
)]
fn a_setting_changes_the_window_and_one_line_of_the_file() {
    use flux_renderer::RowPart;
    let scratch = Scratch::new("settings-size");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    let size = t.app.view.font_size;
    let cols = t.app.term.mux.focused_pane().unwrap().terminal.cols();
    t.act(Action::OpenSettings);
    // Appearance: text size, font, line height, padding.
    let (x, y) = t.settings_part(0, RowPart::More);
    t.click(x, y);
    t.click(x, y);
    assert_eq!(t.app.view.font_size, size + 2.0);
    assert_eq!(t.app.prefs.config.font.size, size + 2.0);
    assert_eq!(
        TestApp::config_text(&scratch),
        shipped_config_with(
            &format!("size = {size:.1}"),
            &format!("size = {:.1}", size + 2.0)
        )
    );
    // The next look at the files says nothing: Flux wrote it.
    t.look();
    assert!(!t.notice(), "said: {:?}", t.notice_text());
    assert!(t.app.term.settings_shown());
    // Back on the shell's tab, its pane is fitted to the new size.
    let (x, y) = t.sidebar_entry(0);
    t.click(x, y);
    assert!(
        t.app.term.mux.focused_pane().unwrap().terminal.cols() < cols,
        "bigger text, fewer columns"
    );
}

/// A toggle on the Sidebar section hides the sidebar now and says so
/// in the file; the keyboard can do everything the mouse can.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "the value checked is a setting as stored or a size laid out in whole pixels; close is not what is promised"
)]
fn settings_work_from_the_keyboard() {
    let scratch = Scratch::new("settings-keys");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    assert!(t.app.sidebar.visible);
    t.act(Action::OpenSettings);
    t.key(NamedKey::Tab);
    t.key(NamedKey::Tab);
    assert_eq!(t.app.settings.as_ref().unwrap().section, 2, "Sidebar");
    t.key(NamedKey::ArrowDown);
    t.key(NamedKey::Enter);
    assert!(!t.app.sidebar.visible, "Enter flipped the toggle");
    assert!(TestApp::config_text(&scratch).contains("visible = false"));
    // Right means "on" for a toggle; again changes nothing.
    t.key(NamedKey::ArrowRight);
    assert!(t.app.sidebar.visible);
    t.key(NamedKey::ArrowRight);
    assert!(t.app.sidebar.visible);
    assert!(TestApp::config_text(&scratch).contains("visible = true"));

    // Width (past "Icons only"), by the arrow keys.
    let width = t.app.prefs.config.sidebar.width;
    t.key(NamedKey::ArrowDown);
    t.key(NamedKey::ArrowDown);
    t.key(NamedKey::ArrowLeft);
    assert_eq!(t.app.prefs.config.sidebar.width, width - 10.0);
}

/// Typing a font name: Enter keeps it, Escape drops it, and an empty
/// name is refused with the reason on screen.
#[test]
fn a_typed_setting_is_kept_on_enter_and_dropped_on_escape() {
    use flux_renderer::RowPart;
    let scratch = Scratch::new("settings-font");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    let before = t.app.prefs.config.font.family.clone();
    t.act(Action::OpenSettings);
    let (x, y) = t.settings_part(1, RowPart::Control);
    t.click(x, y);
    for _ in 0..before.chars().count() {
        t.key(NamedKey::Backspace);
    }
    t.type_text("Monaco");
    assert_eq!(t.app.prefs.config.font.family, before, "not until Enter");
    t.key(NamedKey::Escape);
    assert_eq!(t.app.prefs.config.font.family, before, "Escape drops it");
    assert!(t.app.term.settings_shown(), "and only ends the typing");

    t.click(x, y);
    for _ in 0..before.chars().count() {
        t.key(NamedKey::Backspace);
    }
    t.key(NamedKey::Enter);
    assert_eq!(
        t.app.prefs.config.font.family, before,
        "an empty name is refused"
    );
    assert!(
        t.notice_text().contains("a font needs a name"),
        "{:?}",
        t.notice_text()
    );

    t.click(x, y);
    for _ in 0..before.chars().count() {
        t.key(NamedKey::Backspace);
    }
    t.type_text("Monaco");
    t.key(NamedKey::Enter);
    assert_eq!(t.app.prefs.config.font.family, "Monaco");
    assert!(TestApp::config_text(&scratch).contains("family = \"Monaco\""));
}

/// The theme row opens the picker over the page, and the section
/// list switches sections.
#[test]
fn the_theme_row_opens_the_picker_and_sections_switch() {
    use flux_renderer::RowPart;
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::OpenSettings);
    let (x, y) = t.settings_section(2);
    t.click(x, y);
    assert_eq!(t.app.settings.as_ref().unwrap().section, 2);
    // Theme and colors: the theme is its first row.
    let (x, y) = t.settings_section(1);
    t.click(x, y);
    let (x, y) = t.settings_part(0, RowPart::Control);
    t.click(x, y);
    assert!(t.picker_open());
    assert!(t.app.term.settings_shown(), "the page is still under it");
    t.key(NamedKey::Escape);
    assert!(!t.picker_open() && t.app.term.settings_shown());
}

/// A config that cannot be written: the change holds for the window
/// and the failure is said.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "the value checked is a setting as stored or a size laid out in whole pixels; close is not what is promised"
)]
fn a_setting_that_cannot_be_saved_says_so() {
    use flux_renderer::RowPart;
    let scratch = Scratch::new("settings-readonly");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    let file = scratch.dir().join("config.toml");
    let mut permissions = std::fs::metadata(&file).unwrap().permissions();
    permissions.set_readonly(true);
    std::fs::set_permissions(&file, permissions).unwrap();
    let size = t.app.view.font_size;
    t.act(Action::OpenSettings);
    let (x, y) = t.settings_part(0, RowPart::Less);
    t.click(x, y);
    assert_eq!(t.app.view.font_size, size - 1.0, "changed in the window");
    assert!(
        t.notice_text().contains("could not be written"),
        "{:?}",
        t.notice_text()
    );
    assert_eq!(TestApp::config_text(&scratch), SHIPPED_CONFIG);
}

/// The page shows what is on screen, not only what the file says:
/// after Cmd+B the toggle reads off, and after zooming the stepper
/// steps from the size in the window.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "the value checked is a setting as stored or a size laid out in whole pixels; close is not what is promised"
)]
fn settings_show_and_step_from_what_the_window_has() {
    use flux_renderer::{Control, RowPart};
    let scratch = Scratch::new("settings-live");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    let size = t.app.view.font_size;
    t.act(Action::FontBigger);
    t.act(Action::FontBigger);
    t.act(Action::FontBigger);
    t.act(Action::OpenSettings);
    let (x, y) = t.settings_part(0, RowPart::More);
    t.click(x, y);
    assert_eq!(
        t.app.view.font_size,
        size + 4.0,
        "one more than the zoomed size"
    );
    assert_eq!(t.app.prefs.config.font.size, size + 4.0);

    t.act(Action::ToggleSidebar);
    assert!(!t.app.sidebar.visible);
    let (x, y) = t.settings_section(2);
    t.click(x, y);
    let shown = t.app.settings_config();
    assert_eq!(
        crate::settings::Setting::SidebarVisible.control(&shown, "", &t.app.prefs.theme, None),
        Control::Toggle(false),
        "the toggle shows the sidebar as it is"
    );
    let (x, y) = t.settings_part(0, RowPart::Control);
    t.click(x, y);
    assert!(t.app.sidebar.visible, "one click brings it back");
    assert!(TestApp::config_text(&scratch).contains("visible = true"));
}

/// Whole numbers the file keeps without a decimal point stay so.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "the value checked is a setting as stored or a size laid out in whole pixels; close is not what is promised"
)]
fn a_setting_keeps_the_files_way_of_writing_numbers() {
    use flux_renderer::RowPart;
    let scratch = Scratch::new("settings-ints");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    t.act(Action::OpenSettings);
    let (x, y) = t.settings_part(3, RowPart::More);
    t.click(x, y);
    let text = TestApp::config_text(&scratch);
    assert!(text.contains("padding_horizontal = 12\n"), "{text}");
    assert!(text.contains("padding_vertical = 12\n"));
    let reread: FluxConfig = toml::from_str(&text).expect("still a config");
    assert_eq!(reread.window.padding_horizontal, 12.0);
}

/// A font that is not installed is refused by name, not saved and
/// quietly swapped for another.
#[test]
fn a_font_that_is_not_installed_is_refused() {
    use flux_renderer::RowPart;
    let scratch = Scratch::new("settings-nofont");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    let before = t.app.prefs.config.font.family.clone();
    t.act(Action::OpenSettings);
    let (x, y) = t.settings_part(1, RowPart::Control);
    t.click(x, y);
    t.type_text("NoSuchFontXyz");
    t.key(NamedKey::Enter);
    assert_eq!(t.app.prefs.config.font.family, before);
    assert!(
        t.notice_text().contains("is installed"),
        "{:?}",
        t.notice_text()
    );
    assert_eq!(TestApp::config_text(&scratch), SHIPPED_CONFIG);
}

/// Text being typed is kept when the page is left by a click on a
/// tab, as it is by a click elsewhere on the page.
#[test]
fn typed_text_is_kept_when_the_page_is_left() {
    use flux_renderer::RowPart;
    let Some(mut t) = TestApp::new() else { return };
    let before = t.app.prefs.config.font.family.clone();
    t.act(Action::OpenSettings);
    let (x, y) = t.settings_part(1, RowPart::Control);
    t.click(x, y);
    for _ in 0..before.chars().count() {
        t.key(NamedKey::Backspace);
    }
    t.type_text("Monaco");
    let (x, y) = t.sidebar_entry(0);
    t.click(x, y);
    assert!(!t.app.term.settings_shown());
    assert_eq!(t.app.prefs.config.font.family, "Monaco");
}

/// A save of the file that Flux has not yet looked at is taken in
/// before a setting is written on top of it, not marked as seen.
#[test]
fn a_setting_does_not_hide_an_edit_made_to_the_file_meanwhile() {
    use flux_renderer::RowPart;
    let scratch = Scratch::new("settings-race");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    t.act(Action::OpenSettings);
    // The user saves a new theme name; Flux has not looked yet.
    std::fs::write(
        scratch.dir().join("config.toml"),
        shipped_config_with(
            "name = \"tokyo-night-storm\"",
            "name = \"catppuccin-latte\"",
        ),
    )
    .unwrap();
    let (x, y) = t.settings_part(0, RowPart::More);
    t.click(x, y);
    assert_eq!(
        t.app.prefs.config.theme.name.as_deref(),
        Some("catppuccin-latte"),
        "the edit was taken in"
    );
    let text = TestApp::config_text(&scratch);
    assert!(
        text.contains("name = \"catppuccin-latte\""),
        "and kept in the file"
    );
    assert!(text.contains("size = 15.0"), "with the setting on top");
}

/// The interface's text size is on a settings page of its own: the
/// page resizes under the pointer as it changes, so pressing again
/// where "+" was must never change some other setting. The config a
/// window starts with sizes the interface too.
#[test]
fn the_interface_size_stepper_changes_nothing_else() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::OpenSettings);
    let section = crate::settings::sections()
        .iter()
        .position(|(_, rows)| rows == &[crate::settings::Setting::UiSize])
        .expect("a page with the interface size alone on it");
    let (x, y) = t.settings_section(section);
    t.click(x, y);
    let before = t.app.prefs.config.clone();
    let entry = t.app.view.renderer.as_ref().unwrap().sidebar_entry_height();

    let (x, y) = t.settings_part(0, flux_renderer::RowPart::More);
    for _ in 0..12 {
        t.click(x, y);
    }
    let after = t.app.prefs.config.clone();
    assert!(after.ui.font_size > 13.0 && after.ui.font_size <= 20.0);
    let mut same_but_size = after.clone();
    same_but_size.ui = before.ui.clone();
    assert_eq!(
        format!("{same_but_size:?}"),
        format!("{before:?}"),
        "another setting was changed"
    );
    let grown = t.app.view.renderer.as_ref().unwrap().sidebar_entry_height();
    assert!(
        (grown / entry - after.ui.font_size / 13.0).abs() < 0.03,
        "the sidebar is drawn at the new size"
    );

    // A window that starts with a size in its config is drawn at it.
    let Some(mut started) = TestApp::bare_with(|config| config.ui.font_size = 19.5) else {
        return;
    };
    started.app.new_tab();
    let at_start = started
        .app
        .view
        .renderer
        .as_ref()
        .unwrap()
        .sidebar_entry_height();
    assert!(
        (at_start / entry - 1.5).abs() < 0.03,
        "{at_start} from {entry}"
    );
}

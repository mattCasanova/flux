//! The theme picker: preview as you move, keep on Enter, put back on
//! Esc.

use winit::keyboard::NamedKey;

use crate::app::PopupState;
use crate::config::FluxConfig;
use crate::keys::Action;

use super::scratch::{SHIPPED_CONFIG, Scratch, rgb, shipped_config_with};
use super::test_app::{RUNNING, TestApp};

/// Moving through the picker shows each theme in the live window.
/// It is a preview: the config is untouched, and Esc puts back the
/// theme that was there.
#[test]
fn the_picker_previews_as_you_move_and_esc_puts_the_old_theme_back() {
    let scratch = Scratch::new("picker-preview");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    let storm = t.app.prefs.theme.clone();

    t.act(Action::PickTheme);
    assert!(t.picker_open());
    assert_eq!(t.app.prefs.theme, storm, "it opens on the theme in use");

    moving_down_the_list_previews_each_theme(&mut t);
    assert_eq!(
        TestApp::config_text(&scratch),
        SHIPPED_CONFIG,
        "only a preview"
    );
    esc_puts_the_old_theme_back(&mut t, &scratch, &storm);
}

/// The built-in theme called `name`.
fn built_in_theme(name: &str) -> flux_types::ResolvedTheme {
    crate::theme::Themes::built_in().load(name).unwrap().theme
}

/// Each row moved onto is the theme the window wears, down to the
/// last row and no further.
fn moving_down_the_list_previews_each_theme(t: &mut TestApp) {
    t.key(NamedKey::ArrowDown);
    assert_eq!(t.app.prefs.theme, built_in_theme("tokyo-night"));
    assert_eq!(
        t.pane_color(),
        rgb(built_in_theme("tokyo-night").background)
    );
    let latte = crate::theme::BUILT_IN
        .iter()
        .position(|(name, _)| *name == "catppuccin-latte")
        .unwrap();
    for _ in 1..latte {
        t.key(NamedKey::ArrowDown);
    }
    assert_eq!(t.app.prefs.theme, built_in_theme("catppuccin-latte"));
    // The window behind the list is not dimmed: its far corner is
    // the theme's own sidebar color.
    let frame = t.app.view.renderer.as_mut().unwrap().capture().unwrap();
    assert_eq!(
        frame.pixel(20, 980),
        rgb(built_in_theme("catppuccin-latte").ui.tab_bg)
    );
    // Past the end stays on the last.
    let last = crate::theme::BUILT_IN.last().unwrap().0;
    for _ in 0..crate::theme::BUILT_IN.len() {
        t.key(NamedKey::ArrowDown);
    }
    assert_eq!(t.app.prefs.theme, built_in_theme(last));
}

/// Esc closes the picker with the theme, the pane and the config as
/// they were, and nothing is picked up as a change afterwards.
fn esc_puts_the_old_theme_back(
    t: &mut TestApp,
    scratch: &Scratch,
    storm: &flux_types::ResolvedTheme,
) {
    t.key(NamedKey::Escape);
    assert!(!t.picker_open());
    assert_eq!(t.app.prefs.theme, *storm);
    assert_eq!(t.pane_color(), rgb(storm.background));
    assert_eq!(TestApp::config_text(scratch), SHIPPED_CONFIG);
    assert!(!t.notice());
    // And nothing is picked up as a change afterwards.
    t.look();
    assert_eq!(t.app.prefs.theme, *storm);
}

/// Enter keeps the highlighted theme: in the window, and as one
/// changed line in the config, comments and all else untouched.
#[test]
fn enter_keeps_the_theme_and_writes_one_line_of_the_config() {
    let scratch = Scratch::new("picker-keep");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    t.act(Action::PickTheme);
    t.type_text("latte");
    t.key(NamedKey::Enter);
    assert!(!t.picker_open());
    let latte = crate::theme::Themes::built_in()
        .load("catppuccin-latte")
        .unwrap()
        .theme;
    assert_eq!(t.app.prefs.theme, latte);
    assert_eq!(
        t.app.prefs.config.theme.name.as_deref(),
        Some("catppuccin-latte")
    );
    assert_eq!(
        TestApp::config_text(&scratch),
        shipped_config_with(
            "name = \"tokyo-night-storm\"",
            "name = \"catppuccin-latte\""
        )
    );
    assert_eq!(t.notice_text(), "theme: Catppuccin Latte");

    // Flux wrote the file itself: the next look does not take it for
    // an edit and announce the theme a second time.
    t.app.notices.drop_passing();
    t.app.refresh_notice();
    t.look();
    assert!(!t.notice());
    assert_eq!(t.app.prefs.theme, latte);

    // Opened again, the picker starts on it and marks it.
    t.act(Action::PickTheme);
    assert_eq!(
        t.app.overlays.theme_picker.picked().unwrap().name,
        "catppuccin-latte"
    );
    assert_eq!(
        t.app.overlays.theme_picker.current.as_deref(),
        Some("catppuccin-latte")
    );
}

/// Typing narrows the list and shows the best match; with no match
/// the theme from before is on show, and Enter keeps nothing.
#[test]
fn typing_in_the_picker_shows_the_best_match_or_the_old_theme() {
    let scratch = Scratch::new("picker-type");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    let storm = t.app.prefs.theme.clone();
    t.act(Action::PickTheme);
    t.type_text("day");
    assert_eq!(
        t.app.prefs.theme,
        crate::theme::Themes::built_in()
            .load("tokyo-night-day")
            .unwrap()
            .theme
    );
    t.type_text("zzz");
    assert_eq!(
        t.app.prefs.theme, storm,
        "nothing matches: nothing new on show"
    );
    t.key(NamedKey::Enter);
    assert!(!t.picker_open());
    assert_eq!(t.app.prefs.theme, storm);
    assert_eq!(TestApp::config_text(&scratch), SHIPPED_CONFIG);
}

/// Every other way out of the picker is a way back to the old theme:
/// a click, the picker's own key, or switching to another overlay.
#[test]
fn leaving_the_picker_any_other_way_puts_the_old_theme_back() {
    let Some(mut t) = TestApp::new() else { return };
    let storm = t.app.prefs.theme.clone();
    let preview = |t: &mut TestApp| {
        t.act(Action::PickTheme);
        t.key(NamedKey::ArrowDown);
        assert_ne!(t.app.prefs.theme, storm);
    };

    preview(&mut t);
    let (x, y) = t.in_pane();
    t.click(x, y);
    assert!(!t.picker_open());
    assert_eq!(t.app.prefs.theme, storm, "a click");

    preview(&mut t);
    t.act(Action::PickTheme);
    assert!(!t.picker_open());
    assert_eq!(t.app.prefs.theme, storm, "its own key");

    preview(&mut t);
    t.act(Action::CommandPalette);
    assert!(matches!(t.app.overlays.popup, PopupState::Palette));
    assert_eq!(t.app.prefs.theme, storm, "another overlay");
    t.key(NamedKey::Escape);

    preview(&mut t);
    t.act(Action::ShowShortcuts);
    assert_eq!(t.app.prefs.theme, storm, "the cheat sheet");
}

/// The picker is reached from the palette by name, and with no
/// config file to write, Enter still changes the window.
#[test]
fn the_picker_opens_from_the_palette() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::CommandPalette);
    t.type_text("change theme");
    t.key(NamedKey::Enter);
    assert!(t.picker_open());
    t.key(NamedKey::ArrowDown);
    t.key(NamedKey::Enter);
    assert_eq!(
        t.app.prefs.theme,
        crate::theme::Themes::built_in()
            .load("tokyo-night")
            .unwrap()
            .theme
    );
    assert_eq!(
        t.app.prefs.config.theme.name.as_deref(),
        Some("tokyo-night")
    );
}

/// If the config cannot be written, the theme is kept for the window
/// and Flux says the choice will not last.
#[test]
fn a_config_that_cannot_be_written_is_said() {
    let scratch = Scratch::new("picker-readonly");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    // The user has made the config read-only: it is not written over.
    let config = scratch.dir().join("config.toml");
    let mut locked = std::fs::metadata(&config).unwrap().permissions();
    locked.set_readonly(true);
    std::fs::set_permissions(&config, locked).unwrap();
    t.act(Action::PickTheme);
    t.key(NamedKey::ArrowDown);
    t.key(NamedKey::Enter);
    assert_eq!(
        t.app.prefs.theme,
        crate::theme::Themes::built_in()
            .load("tokyo-night")
            .unwrap()
            .theme
    );
    assert_eq!(
        t.notice_text(),
        "theme kept for this window only — the config could not be written"
    );
    assert_eq!(TestApp::config_text(&scratch), SHIPPED_CONFIG);
}

/// A config saved while the picker is open is taken in underneath
/// it: Esc then shows the theme the config now names, not the one
/// from before the save.
#[test]
fn a_config_saved_while_the_picker_is_open_is_what_esc_goes_back_to() {
    let scratch = Scratch::new("picker-config-saved");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    let themes = crate::theme::Themes::built_in();
    let of = |name: &str| themes.load(name).unwrap().theme;
    t.act(Action::PickTheme);
    t.key(NamedKey::ArrowDown);
    assert_eq!(t.app.prefs.theme, of("tokyo-night"), "the preview");

    std::fs::write(
        scratch.dir().join("config.toml"),
        shipped_config_with(
            "name = \"tokyo-night-storm\"",
            "name = \"catppuccin-latte\"",
        ),
    )
    .unwrap();
    t.look();
    assert!(t.picker_open());
    assert_eq!(
        t.app.prefs.theme,
        of("tokyo-night"),
        "the preview is not painted over"
    );
    assert!(!t.notice(), "nothing is announced over the picker");
    assert_eq!(
        t.app.overlays.theme_picker.current.as_deref(),
        Some("catppuccin-latte")
    );

    t.key(NamedKey::Escape);
    assert_eq!(
        t.app.prefs.theme,
        of("catppuccin-latte"),
        "what the config now says"
    );
    assert_eq!(
        t.app.prefs.config.theme.name.as_deref(),
        Some("catppuccin-latte")
    );
}

/// The user's own theme saved while the picker is open: the preview
/// follows the file, and Enter keeps the new colors, not the copy
/// read when the picker opened.
#[test]
fn a_theme_file_saved_while_the_picker_is_open_is_what_enter_keeps() {
    let scratch = Scratch::new("picker-theme-saved");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    let own = scratch.dir().join("paper.toml");
    std::fs::write(&own, "background = \"#fafafa\"\nforeground = \"#111111\"\n").unwrap();
    std::fs::write(
        scratch.dir().join("config.toml"),
        shipped_config_with("name = \"tokyo-night-storm\"", "name = \"paper\""),
    )
    .unwrap();
    t.look();
    assert_eq!(t.pane_color(), [0xfa, 0xfa, 0xfa, 255]);

    t.act(Action::PickTheme);
    assert_eq!(t.app.overlays.theme_picker.picked().unwrap().name, "paper");
    std::fs::write(&own, "background = \"#102030\"\nforeground = \"#eeeeee\"\n").unwrap();
    t.look();
    assert_eq!(
        t.pane_color(),
        [0x10, 0x20, 0x30, 255],
        "the preview follows the file"
    );
    t.key(NamedKey::Enter);
    assert_eq!(
        t.pane_color(),
        [0x10, 0x20, 0x30, 255],
        "and Enter keeps it"
    );

    // Saved once more before Enter in a later visit, unseen: Enter
    // still keeps what the file holds.
    t.act(Action::PickTheme);
    std::fs::write(&own, "background = \"#203040\"\nforeground = \"#eeeeee\"\n").unwrap();
    t.key(NamedKey::Enter);
    assert_eq!(t.pane_color(), [0x20, 0x30, 0x40, 255]);
}

/// With colors set in the config itself and no theme named, opening
/// the picker changes nothing until the first move.
#[test]
fn opening_the_picker_with_no_theme_named_changes_nothing_by_itself() {
    // The shipped config as it was before themes had files: colors
    // in the config, and no name.
    let old_style = shipped_config_with(
        "name = \"tokyo-night-storm\"",
        "background = \"#101820\"\nforeground = \"#f0f0f0\"",
    );
    let Some(mut t) = TestApp::bare_with(|config| {
        *config = FluxConfig::from_str_for_test(&old_style).unwrap();
    }) else {
        return;
    };
    t.app.new_tab();
    let own = t.app.prefs.theme.clone();
    assert_eq!(
        own.background,
        flux_types::Color::from_hex("#101820").unwrap()
    );

    t.act(Action::PickTheme);
    assert_eq!(t.app.prefs.theme, own, "opening is not a choice");
    t.key(NamedKey::Enter);
    assert_eq!(
        t.app.prefs.theme, own,
        "Enter with nothing highlighted keeps nothing"
    );
    assert_eq!(t.app.prefs.config.theme.name, None);

    t.act(Action::PickTheme);
    t.key(NamedKey::ArrowDown);
    let first = crate::theme::Themes::built_in()
        .load("tokyo-night-storm")
        .unwrap()
        .theme;
    assert_eq!(t.app.prefs.theme, first, "the first theme on the list");
    t.key(NamedKey::Escape);
    assert_eq!(t.app.prefs.theme, own);
}

/// A change to the padding rule alone shows on screen at once, not
/// when the program next prints.
#[test]
fn a_change_to_the_padding_rule_alone_is_drawn_at_once() {
    let scratch = Scratch::new("live-alt-drawn");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    // A full-screen program with a red background: under "sync" the
    // window's edge takes its red.
    t.feed(0, RUNNING);
    t.feed(0, b"\x1b[?1049h\x1b[41m\x1b[2J\x1b[Hred\r\n");
    for _ in 0..4 {
        t.app.update_display();
    }
    let edge = |t: &mut TestApp| {
        let frame = t.app.view.renderer.as_mut().unwrap().capture().unwrap();
        frame.pixel(1596, 996)
    };
    let theme = rgb(t.app.prefs.theme.background);
    assert_ne!(edge(&mut t), theme, "the program's red");

    std::fs::write(
        scratch.dir().join("config.toml"),
        shipped_config_with(
            "# alt_screen_background = \"sync\"",
            "alt_screen_background = \"theme\"",
        ),
    )
    .unwrap();
    t.look();
    assert_eq!(
        edge(&mut t),
        theme,
        "the theme's background, with no further output"
    );
}

/// A fault in the theme that turns up while the picker is open is
/// said when the picker closes, not lost behind it.
#[test]
fn a_theme_fault_found_while_the_picker_is_open_is_said_when_it_closes() {
    let scratch = Scratch::new("picker-fault");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    t.act(Action::PickTheme);
    t.key(NamedKey::ArrowDown);
    std::fs::write(
        scratch.dir().join("config.toml"),
        shipped_config_with("name = \"tokyo-night-storm\"", "name = \"no-such\""),
    )
    .unwrap();
    t.look();
    assert!(!t.notice(), "not over the picker");
    t.key(NamedKey::Escape);
    assert!(
        t.notice_text().starts_with("no theme called \"no-such\""),
        "{}",
        t.notice_text()
    );
}

/// A theme whose file was deleted while the picker was open: Enter
/// says so and does not write its name into the config.
#[test]
fn enter_on_a_theme_whose_file_has_gone_writes_nothing() {
    let scratch = Scratch::new("picker-gone");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    let own = scratch.dir().join("paper.toml");
    std::fs::write(&own, "background = \"#fafafa\"\nforeground = \"#111111\"\n").unwrap();
    t.act(Action::PickTheme);
    t.type_text("paper");
    assert_eq!(t.app.overlays.theme_picker.picked().unwrap().name, "paper");
    std::fs::remove_file(&own).unwrap();
    t.key(NamedKey::Enter);
    assert!(
        t.notice_text().starts_with("no theme called \"paper\""),
        "{}",
        t.notice_text()
    );
    assert_eq!(TestApp::config_text(&scratch), SHIPPED_CONFIG);
}

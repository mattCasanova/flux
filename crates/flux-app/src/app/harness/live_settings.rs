//! Settings saved to the config while flux runs: which apply at
//! once, which wait, and which are refused.

use super::scratch::{SHIPPED_CONFIG, Scratch, shipped_config_with};
use super::test_app::{PROMPT, TestApp};

/// A setting the window can change as it runs is applied when the
/// config is saved, and Flux says so; a theme change saved with it
/// is applied too, and has its say first.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "the value checked is a setting as stored or a size laid out in whole pixels; close is not what is promised"
)]
fn a_saved_setting_is_applied_to_the_running_window() {
    let scratch = Scratch::new("live-rest");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    let cols = t.app.term.mux.focused_pane().unwrap().terminal.cols();
    let both = shipped_config_with("name = \"tokyo-night-storm\"", "name = \"tokyo-night\"")
        .replacen("width = 230", "width = 300", 1)
        .replacen("size = 14.0", "size = 18.0", 1);
    std::fs::write(scratch.dir().join("config.toml"), both).unwrap();
    t.look();
    assert_eq!(t.app.prefs.config.sidebar.width, 300.0);
    assert_eq!(t.app.sidebar_width_px(), 300.0 * t.app.view.screen.scale);
    assert_eq!(
        t.app.view.font_size, 18.0,
        "the text is drawn at the new size"
    );
    assert!(
        t.app.term.mux.focused_pane().unwrap().terminal.cols() < cols,
        "and the pane is fitted to it"
    );
    assert_eq!(
        t.app.prefs.theme,
        crate::theme::Themes::built_in()
            .load("tokyo-night")
            .unwrap()
            .theme
    );
    // The theme's word first; the other notice in turn behind it.
    assert_eq!(t.notice_text(), "theme applied: tokyo-night");
    assert_eq!(
        t.app.notices.waiting().first().copied(),
        Some("config applied")
    );
}

/// A setting the window cannot change as it runs waits for the next
/// launch, and Flux says so — also when it is saved together with
/// one that is applied.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "the value checked is a setting as stored or a size laid out in whole pixels; close is not what is promised"
)]
fn settings_that_cannot_change_live_wait_and_flux_says_so() {
    let scratch = Scratch::new("live-waits");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    let title = t.app.prefs.config.window.title.clone();
    let both = SHIPPED_CONFIG
        .replacen("title = \"Flux", "title = \"Mine", 1)
        .replacen("width = 230", "width = 300", 1);
    assert_ne!(both, SHIPPED_CONFIG);
    std::fs::write(scratch.dir().join("config.toml"), both).unwrap();
    t.look();
    assert_eq!(
        t.app.prefs.config.window.title, title,
        "not until the next launch"
    );
    assert_eq!(
        t.app.prefs.config.sidebar.width, 300.0,
        "applied all the same"
    );
    assert_eq!(
        t.notice_text(),
        "config saved — some changes take effect at the next launch"
    );
}

/// `alt_screen_background` sits under [theme] and is applied live;
/// a save that changes nothing on screen confirms nothing.
#[test]
fn the_padding_rule_applies_live_and_nothing_is_confirmed_for_nothing() {
    let scratch = Scratch::new("live-alt");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    let policy = |t: &TestApp| t.app.view.renderer.as_ref().unwrap().alt_bg_policy();
    assert_eq!(policy(&t), flux_renderer::AltBgPolicy::Sync);
    std::fs::write(
        scratch.dir().join("config.toml"),
        shipped_config_with(
            "# alt_screen_background = \"sync\"",
            "alt_screen_background = \"theme\"",
        ),
    )
    .unwrap();
    t.look();
    assert_eq!(policy(&t), flux_renderer::AltBgPolicy::Theme);
    assert_eq!(t.notice_text(), "theme applied: tokyo-night-storm");

    // A color key that is ignored while a theme is named: the file
    // changed, the screen did not, and Flux does not say it did.
    t.app.notices.drop_passing();
    t.app.refresh_notice();
    std::fs::write(
        scratch.dir().join("config.toml"),
        shipped_config_with(
            "# alt_screen_background = \"sync\"",
            "alt_screen_background = \"theme\"\nbackground = \"#123456\"",
        ),
    )
    .unwrap();
    t.look();
    assert!(!t.notice(), "{:?}", t.app.notices);
}

/// A setting outside [theme] changed once is said once: later theme
/// saves are confirmed as theme saves.
#[test]
fn a_setting_is_reported_once_not_at_every_later_save() {
    let scratch = Scratch::new("live-once");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    let wider = SHIPPED_CONFIG.replacen("width = 230", "width = 300", 1);
    std::fs::write(scratch.dir().join("config.toml"), &wider).unwrap();
    t.look();
    assert_eq!(t.notice_text(), "config applied");

    std::fs::write(
        scratch.dir().join("config.toml"),
        wider.replacen("name = \"tokyo-night-storm\"", "name = \"tokyo-night\"", 1),
    )
    .unwrap();
    t.look();
    assert_eq!(t.notice_text(), "theme applied: tokyo-night");
    assert!(t.app.notices.waiting().is_empty());
}

/// A number saved in the config that Flux cannot draw with is not
/// taken: the window carries on as it was and says why. These are the
/// values an editor passes through as you type, and the ones that
/// once stopped the window dead.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "the value checked is a setting as stored or a size laid out in whole pixels; close is not what is promised"
)]
fn a_saved_value_flux_cannot_draw_with_is_refused() {
    let scratch = Scratch::new("live-bad");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    let cols = t.app.term.mux.focused_pane().unwrap().terminal.cols();
    for (find, bad, what) in [
        ("size = 14.0", "size = 0", "[font] size"),
        ("size = 14.0", "size = 5000.0", "[font] size"),
        ("size = 14.0", "size = nan", "[font] size"),
        ("line_height = 1.2", "line_height = 0", "[font] line_height"),
        (
            "line_height = 1.2",
            "line_height = -1.0",
            "[font] line_height",
        ),
        (
            "line_height = 1.2",
            "line_height = inf",
            "[font] line_height",
        ),
        (
            "padding_horizontal = 10",
            "padding_horizontal = -4",
            "[window] padding_horizontal",
        ),
        ("width = 230", "width = nan", "[sidebar] width"),
        ("width = 230", "width = 100000", "[sidebar] width"),
        ("font_size = 13.0", "font_size = 0", "[ui] font_size"),
        ("font_size = 13.0", "font_size = 300", "[ui] font_size"),
    ] {
        t.app.notices.drop_passing();
        let text = SHIPPED_CONFIG.replacen(find, bad, 1);
        assert_ne!(text, SHIPPED_CONFIG, "{find}");
        std::fs::write(scratch.dir().join("config.toml"), text).unwrap();
        t.look();
        assert!(
            t.notice_text().starts_with(&format!("config: {what} = ")),
            "{bad}: {:?}",
            t.notice_text()
        );
        assert_eq!(t.app.prefs.config.font.size, 14.0, "{bad}");
        assert_eq!(t.app.prefs.config.font.line_height, 1.2, "{bad}");
        assert_eq!(t.app.prefs.config.sidebar.width, 230.0, "{bad}");
        assert_eq!(t.app.prefs.config.ui.font_size, 13.0, "{bad}");
        assert_eq!(
            t.app.term.mux.focused_pane().unwrap().terminal.cols(),
            cols,
            "{bad}: the window is as it was"
        );
        assert!(
            t.app.notices.waiting().is_empty(),
            "{bad}: nothing claims it was applied"
        );
    }
}

/// The UI has its own text size, apart from the terminal's: saved in
/// the config, the sidebar's rows and the page grow with it at once,
/// and the terminal's text does not change. Its font can be named,
/// and one that is not installed is refused.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "the value checked is a setting as stored or a size laid out in whole pixels; close is not what is promised"
)]
fn the_ui_font_follows_the_config_and_leaves_the_terminal_alone() {
    let scratch = Scratch::new("live-ui-font");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    let entry = |t: &TestApp| t.app.view.renderer.as_ref().unwrap().sidebar_entry_height();
    let cell = |t: &TestApp| t.app.view.renderer.as_ref().unwrap().cell_metrics().height;
    let (was, cell_was) = (entry(&t), cell(&t));
    let save = |t: &mut TestApp, text: String| {
        std::fs::write(scratch.dir().join("config.toml"), text).unwrap();
        t.look();
    };

    save(
        &mut t,
        shipped_config_with("font_size = 13.0", "font_size = 19.5"),
    );
    assert_eq!(t.app.prefs.config.ui.font_size, 19.5);
    assert!(
        (entry(&t) / was - 1.5).abs() < 0.02,
        "{} from {was}",
        entry(&t)
    );
    assert_eq!(cell(&t), cell_was, "the terminal's text is its own size");
    // Clicks go by the new measure: the second entry is where the
    // renderer now says it is.
    t.app.new_tab();
    t.feed(1, PROMPT);
    assert_eq!(t.current_tab(), 1);
    let (x, y) = t.sidebar_entry(0);
    t.click(x, y);
    assert_eq!(t.current_tab(), 0);

    // A font by name; then one that is not there.
    save(
        &mut t,
        shipped_config_with("font_family = \"\"", "font_family = \"menlo\""),
    );
    assert_eq!(t.app.prefs.config.ui.font_family, "menlo");
    assert!((entry(&t) - was).abs() < 0.5, "the size went back");
    t.app.notices.drop_passing();
    save(
        &mut t,
        shipped_config_with("font_family = \"\"", "font_family = \"No Such Font\""),
    );
    assert!(
        t.notice_text().contains("no font named \"No Such Font\""),
        "{:?}",
        t.notice_text()
    );
    assert_eq!(t.app.prefs.config.ui.font_family, "menlo", "kept");
}

/// A font that is not installed is refused when saved in the config
/// too, as it is on the settings page.
#[test]
fn a_saved_font_that_is_not_installed_is_refused() {
    let scratch = Scratch::new("live-nofont");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    let before = t.app.prefs.config.font.family.clone();
    std::fs::write(
        scratch.dir().join("config.toml"),
        SHIPPED_CONFIG.replacen(
            &format!("family = \"{before}\""),
            "family = \"No Such Font\"",
            1,
        ),
    )
    .unwrap();
    t.look();
    assert_eq!(t.app.prefs.config.font.family, before);
    assert!(
        t.notice_text().contains("no font named \"No Such Font\""),
        "{:?}",
        t.notice_text()
    );
}

/// Each kind of live setting reaches the screen: line height changes
/// the rows, padding the columns, and the sidebar switch the sidebar.
#[test]
fn every_live_setting_reaches_the_screen_when_saved() {
    let scratch = Scratch::new("live-each");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    let size = |t: &TestApp| {
        let terminal = &t.app.term.mux.focused_pane().unwrap().terminal;
        (terminal.cols(), terminal.rows())
    };
    let save = |t: &mut TestApp, find: &str, to: &str| {
        let text = TestApp::config_text(&scratch).replacen(find, to, 1);
        std::fs::write(scratch.dir().join("config.toml"), text).unwrap();
        t.look();
    };
    let (cols, rows) = size(&t);
    save(&mut t, "line_height = 1.2", "line_height = 2.25");
    assert!(size(&t).1 < rows, "taller rows, fewer of them");
    assert_eq!(size(&t).0, cols);

    save(
        &mut t,
        "padding_horizontal = 10",
        "padding_horizontal = 120",
    );
    assert!(size(&t).0 < cols, "more padding, fewer columns");

    let narrow = size(&t).0;
    save(&mut t, "visible = true", "visible = false");
    assert!(!t.app.sidebar.visible);
    assert!(size(&t).0 > narrow, "the sidebar's room goes to the pane");

    save(&mut t, "visible = false", "visible = true\n");
    save(&mut t, "rail = false", "rail = true");
    assert!(t.app.sidebar.as_rail, "the rail is a live setting too");
}

/// "Some changes wait for the next launch" is said for the save that
/// made such a change, not for every save after it.
#[test]
fn the_next_launch_notice_is_for_the_save_that_earned_it() {
    let scratch = Scratch::new("live-sticky");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    let titled = SHIPPED_CONFIG.replacen("title = \"Flux", "title = \"Mine", 1);
    std::fs::write(scratch.dir().join("config.toml"), &titled).unwrap();
    t.look();
    assert!(
        t.notice_text().contains("next launch"),
        "{:?}",
        t.notice_text()
    );

    t.app.notices.drop_passing();
    std::fs::write(
        scratch.dir().join("config.toml"),
        titled.replacen("width = 230", "width = 300", 1),
    )
    .unwrap();
    t.look();
    assert_eq!(
        t.notice_text(),
        "config applied",
        "this save changed a live setting only"
    );

    // The title put back to what Flux started with: nothing waits.
    t.app.notices.drop_passing();
    std::fs::write(
        scratch.dir().join("config.toml"),
        SHIPPED_CONFIG.replacen("width = 230", "width = 300", 1),
    )
    .unwrap();
    t.look();
    assert!(
        !t.notice() || !t.notice_text().contains("next launch"),
        "nothing waits, and Flux said something did"
    );
}

/// What a refused value gives way to is what the window is running
/// with, not what Flux ships with.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "the value checked is a setting as stored or a size laid out in whole pixels; close is not what is promised"
)]
fn a_refused_value_keeps_what_is_in_force() {
    let scratch = Scratch::new("live-keep");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    let file = scratch.dir().join("config.toml");
    std::fs::write(
        &file,
        SHIPPED_CONFIG.replacen("size = 14.0", "size = 18.0", 1),
    )
    .unwrap();
    t.look();
    assert_eq!(t.app.view.font_size, 18.0);
    std::fs::write(&file, SHIPPED_CONFIG.replacen("size = 14.0", "size = 0", 1)).unwrap();
    t.look();
    assert_eq!(t.app.view.font_size, 18.0);
    assert_eq!(t.app.prefs.config.font.size, 18.0);
}

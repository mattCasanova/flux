//! Themes at launch: a named theme, a missing one, and a user's own.

use super::scratch::Scratch;
use super::test_app::TestApp;

/// A theme named in the config colors the window and every pane.
#[test]
fn the_named_theme_colors_the_window_and_its_panes() {
    let Some(t) = TestApp::themed("catppuccin-latte") else {
        return;
    };
    let latte = crate::theme::Themes::built_in()
        .load("catppuccin-latte")
        .unwrap()
        .theme;
    assert_eq!(t.app.prefs.theme, latte);
    assert!(t.app.prefs.theme_problems.is_empty());
    assert!(!t.notice());
    // Drawn: an empty stretch of the pane is the theme's background.
    let mut t = t;
    t.app.update_display();
    let frame = t.app.view.renderer.as_mut().unwrap().capture().unwrap();
    let pixel = frame.pixel(1500, 500);
    let want = latte.background;
    let near = |got: u8, want: f32| (f32::from(got) - want * 255.0).abs() <= 1.5;
    assert!(
        near(pixel[0], want.r) && near(pixel[1], want.g) && near(pixel[2], want.b),
        "{pixel:?} is not {want:?}"
    );
}

/// A theme that is not there: the default look, and a notice that
/// leads with what is wrong and fits on its line, list of names and
/// all.
#[test]
fn a_theme_that_is_not_there_is_said_on_screen() {
    let Some(mut t) = TestApp::themed("tokio-night") else {
        return;
    };
    assert_eq!(t.app.prefs.theme, flux_types::ResolvedTheme::default());
    t.app.report_theme_problems();
    assert_eq!(
        t.notice_text(),
        "no theme called \"tokio-night\" (there are: tokyo-night-storm, tokyo-night, tokyo-night-day, toky…"
    );
    assert!(t.notice_text().chars().count() <= 96);
}

/// A theme of the user's own, from their themes folder, colors the
/// app; a mistake in it is shown with the count of the rest.
#[test]
fn a_users_own_theme_is_used_and_its_mistakes_are_counted() {
    let scratch = Scratch::new("own-theme");
    std::fs::write(
        scratch.dir().join("paper.toml"),
        "background = \"#fafafa\"\nforeground = \"#111111\"\nred = \"tomato\"\ngreen = 3\n",
    )
    .unwrap();
    let Some(mut t) = TestApp::bare_with(|config| config.theme.name = Some("paper".into())) else {
        return;
    };
    assert_eq!(
        t.app.prefs.theme_problems.len(),
        1,
        "not found among the built-ins"
    );

    t.app
        .prefs
        .use_themes(crate::theme::Themes::with_dir(scratch.dir().to_path_buf()));
    assert_eq!(
        t.app.prefs.theme.background,
        flux_types::Color::from_hex("#fafafa").unwrap()
    );
    t.app.new_tab();
    t.app.report_theme_problems();
    assert_eq!(
        t.notice_text(),
        "theme paper: `red`: \"tomato\" is not a color; write \"#rrggbb\" or \"#rrggbbaa\" (+1 more in the log)"
    );
}

/// A theme fault at launch waits its turn behind a notice about the
/// session: neither is lost.
#[test]
fn a_theme_notice_waits_behind_a_session_notice() {
    let Some(mut t) = TestApp::themed("tokio-night") else {
        return;
    };
    t.app.flash_notice(
        "another Flux is running".into(),
        flux_renderer::NoticeTone::Info,
    );
    t.app.report_theme_problems();
    assert_eq!(
        t.notice_text(),
        "another Flux is running",
        "first come, first shown"
    );

    // Its time passes; the theme's turn comes with no key pressed.
    let shown = t.app.notices.passing_since().unwrap();
    let later = shown + crate::notices::FLASH_WINDOW;
    let wake = t.app.run_timers(later);
    let drawn = t
        .app
        .view
        .renderer
        .as_ref()
        .unwrap()
        .notice()
        .unwrap()
        .to_string();
    assert!(
        drawn.starts_with("no theme called \"tokio-night\""),
        "{drawn}"
    );
    assert_eq!(
        wake,
        Some(later + crate::notices::FLASH_WINDOW),
        "and it lapses in turn"
    );
    assert!(t.app.notices.waiting().is_empty());
}

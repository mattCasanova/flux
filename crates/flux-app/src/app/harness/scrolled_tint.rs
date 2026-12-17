//! The window's edge while scrolled up into history: no tint, a fixed
//! one, or the theme's own, which follows the theme on show.

use winit::keyboard::NamedKey;

use crate::keys::Action;

use super::scratch::{Scratch, built_in, rgb, shipped_config_with};
use super::shared::{fill_scrollback, offset};
use super::test_app::TestApp;

/// An app whose config has `line` in place of the shipped
/// `scrolled_background` comment, followed in `scratch`, with a pane
/// full of history and the view at its live tail.
fn with_history(scratch: &Scratch, line: &str) -> Option<TestApp> {
    let text = shipped_config_with("# scrolled_background = \"theme\"", line);
    let mut t = TestApp::watching_config(scratch, &text)?;
    fill_scrollback(&mut t, 0);
    Some(t)
}

impl TestApp {
    /// The window's edge as drawn now, which is also what the next
    /// frame draws: a tint set and not yet drawn fails here.
    fn edge(&mut self) -> [u8; 4] {
        let now = self.edge_color();
        self.app.update_display();
        assert_eq!(self.edge_color(), now, "the next frame draws another edge");
        now
    }

    /// Scroll a page up into history, and say that the view is there.
    fn scroll_up(&mut self) {
        self.act(Action::ScrollPageUp);
        assert!(offset(self) > 0, "scrolled up");
    }

    /// Pick the theme the picker lists after the one in use, as a
    /// preview: the picker stays open.
    fn preview_next_theme(&mut self) {
        self.act(Action::PickTheme);
        self.key(NamedKey::ArrowDown);
        assert!(self.picker_open());
    }
}

/// With "theme", the edge is the background at the live tail and the
/// theme's own tint scrolled up. The picker's preview, Esc and Enter
/// each bring the tint of the theme they put on show, and a theme
/// with no tint of its own has one worked out.
#[test]
fn the_themes_tint_follows_the_theme_on_show() {
    let scratch = Scratch::new("scrolled-theme");
    let Some(mut t) = with_history(&scratch, "scrolled_background = \"theme\"") else {
        return;
    };
    let storm = built_in("tokyo-night-storm");
    assert_eq!(t.edge(), rgb(storm.background), "at the live tail");
    t.scroll_up();
    assert_ne!(rgb(storm.ui.scrolled_bg), rgb(storm.background));
    assert_eq!(t.edge(), rgb(storm.ui.scrolled_bg));

    t.preview_next_theme();
    let night = built_in("tokyo-night");
    assert_eq!(t.app.prefs.theme, night);
    assert_ne!(rgb(night.ui.scrolled_bg), rgb(storm.ui.scrolled_bg));
    assert_eq!(t.edge(), rgb(night.ui.scrolled_bg), "the preview");
    t.key(NamedKey::Escape);
    assert_eq!(t.edge(), rgb(storm.ui.scrolled_bg), "put back");

    t.act(Action::PickTheme);
    t.type_text("latte");
    t.key(NamedKey::Enter);
    let latte = built_in("catppuccin-latte");
    assert_eq!(t.app.prefs.theme, latte);
    assert_eq!(t.edge(), rgb(latte.ui.scrolled_bg), "the one kept");

    // #fafafa with 8% of #111111: 250 less 233 × 0.08 is 231.
    scratch.paper();
    t.act(Action::PickTheme);
    t.type_text("paper");
    t.key(NamedKey::Enter);
    assert_eq!(t.app.prefs.config.theme.name.as_deref(), Some("paper"));
    assert_eq!(t.edge(), [231, 231, 231, 255], "worked out");
    assert!(offset(&t) > 0, "still scrolled up");
}

/// A fixed color is the edge scrolled up under every theme: the
/// preview and the theme kept leave it as it was.
#[test]
fn a_fixed_tint_stays_whatever_the_theme() {
    let scratch = Scratch::new("scrolled-fixed");
    let Some(mut t) = with_history(&scratch, "scrolled_background = \"#123456\"") else {
        return;
    };
    let fixed = [0x12, 0x34, 0x56, 255];
    let storm = rgb(built_in("tokyo-night-storm").background);
    assert_eq!(t.edge(), storm, "at the live tail");
    t.scroll_up();
    assert_eq!(t.edge(), fixed);

    t.preview_next_theme();
    assert_eq!(t.app.prefs.theme, built_in("tokyo-night"));
    assert_eq!(t.edge(), fixed, "the preview");
    t.key(NamedKey::Enter);
    assert_eq!(t.app.prefs.theme, built_in("tokyo-night"));
    assert_eq!(t.edge(), fixed, "the one kept");
}

/// With the key left out the edge is the theme's background, scrolled
/// up or not, before a theme change, during the preview and after.
#[test]
fn without_the_key_the_edge_is_never_tinted() {
    let scratch = Scratch::new("scrolled-none");
    let Some(mut t) = with_history(&scratch, "# scrolled_background = \"theme\"") else {
        return;
    };
    let storm = rgb(built_in("tokyo-night-storm").background);
    assert_eq!(t.edge(), storm, "at the live tail");
    t.scroll_up();
    assert_eq!(t.edge(), storm, "scrolled up");

    t.preview_next_theme();
    let night = built_in("tokyo-night");
    assert_eq!(t.app.prefs.theme, night);
    assert_eq!(t.edge(), rgb(night.background), "the preview");
    t.key(NamedKey::Enter);
    assert_eq!(t.app.prefs.theme, night);
    assert_eq!(t.edge(), rgb(night.background), "the one kept");
}

/// A save that changes only `scrolled_background` is taken at once,
/// with the view scrolled up and no theme change: none to "theme",
/// "theme" to a hex, a hex to none. Flux says it was applied, not
/// that it waits for the next launch.
#[test]
fn a_saved_scrolled_background_is_taken_at_once() {
    let scratch = Scratch::new("scrolled-saved");
    let none = "# scrolled_background = \"theme\"";
    let Some(mut t) = with_history(&scratch, none) else {
        return;
    };
    t.scroll_up();
    let storm = built_in("tokyo-night-storm");
    assert_eq!(t.edge(), rgb(storm.background));
    for (line, edge) in [
        ("scrolled_background = \"theme\"", rgb(storm.ui.scrolled_bg)),
        ("scrolled_background = \"#123456\"", [0x12, 0x34, 0x56, 255]),
        (none, rgb(storm.background)),
    ] {
        let saved = shipped_config_with(none, line);
        std::fs::write(scratch.dir().join("config.toml"), saved).unwrap();
        t.look();
        assert_eq!(t.edge(), edge, "{line}");
        assert_eq!(t.notice_text(), "config applied", "{line}");
        assert_eq!(t.app.notices.waiting(), Vec::<&str>::new(), "{line}");
        assert!(offset(&t) > 0, "still scrolled up");
        t.app.notices.drop_passing();
        t.app.refresh_notice();
    }
}

/// The warnings about `scrolled_background` in `log`.
fn tint_warnings(log: &[(log::Level, String)]) -> Vec<&str> {
    flux_testlog::at(log, log::Level::Warn)
        .into_iter()
        .filter(|line| line.contains("scrolled_background"))
        .collect()
}

/// A value that is neither "theme" nor a color is warned of once,
/// when it is taken in, not at each theme the picker shows; a
/// different one saved later is warned of in its turn. Neither tints.
#[test]
fn a_bad_value_is_warned_of_once_for_each_value() {
    let scratch = Scratch::new("scrolled-bad");
    let (made, log) =
        flux_testlog::logged(|| with_history(&scratch, "scrolled_background = \"blue\""));
    let Some(mut t) = made else {
        return;
    };
    let said = ["invalid [scrollback] scrolled_background \"blue\""];
    assert_eq!(tint_warnings(&log), said, "at launch");

    let ((), log) = flux_testlog::logged(|| {
        t.scroll_up();
        t.act(Action::PickTheme);
        for _ in 0..4 {
            t.key(NamedKey::ArrowDown);
        }
        t.key(NamedKey::Escape);
        t.preview_next_theme();
        t.key(NamedKey::Enter);
    });
    assert_eq!(t.app.prefs.theme, built_in("tokyo-night"));
    assert_eq!(tint_warnings(&log), Vec::<&str>::new(), "six themes shown");
    assert_eq!(t.edge(), rgb(built_in("tokyo-night").background));

    let saved = shipped_config_with(
        "# scrolled_background = \"theme\"\n",
        "scrolled_background = \"#12\"\n",
    )
    .replacen("name = \"tokyo-night-storm\"", "name = \"tokyo-night\"", 1);
    std::fs::write(scratch.dir().join("config.toml"), saved).unwrap();
    let ((), log) = flux_testlog::logged(|| t.look());
    let said = ["invalid [scrollback] scrolled_background \"#12\""];
    assert_eq!(tint_warnings(&log), said, "a new value, saved");
}

//! Config and theme files saved while flux runs: the open window
//! picks the change up.

use crate::config::FluxConfig;
use crate::keys::Action;

use super::scratch::{SHIPPED_CONFIG, Scratch, rgb, shipped_config_with};
use super::test_app::{RUNNING, TestApp};

/// Save the config with another theme named: the open window takes
/// it within a second, old output and chrome included, and says so.
#[test]
fn saving_the_config_with_another_theme_recolors_the_open_window() {
    let scratch = Scratch::new("live-theme");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    let storm = t.app.prefs.theme.clone();
    assert_eq!(t.pane_color(), rgb(storm.background));
    t.act(Action::NewTab);
    t.act(Action::PrevTab);

    std::fs::write(
        scratch.dir().join("config.toml"),
        shipped_config_with(
            "name = \"tokyo-night-storm\"",
            "name = \"catppuccin-latte\"",
        ),
    )
    .unwrap();
    // Not before it is time to look.
    let due = t.app.prefs.watch.as_ref().unwrap().due;
    t.app.run_timers(
        due.checked_sub(std::time::Duration::from_millis(1))
            .unwrap(),
    );
    assert_eq!(t.app.prefs.theme, storm);

    t.look();
    let latte = crate::theme::Themes::built_in()
        .load("catppuccin-latte")
        .unwrap()
        .theme;
    assert_eq!(t.app.prefs.theme, latte);
    assert_eq!(t.pane_color(), rgb(latte.background));
    assert_eq!(t.notice_text(), "theme applied: catppuccin-latte");
    // The sidebar was redrawn in the new colors (its cache was not
    // trusted), and a pane in a tab not on screen has them too.
    let frame = t.app.view.renderer.as_mut().unwrap().capture().unwrap();
    assert_eq!(frame.pixel(200, 900), rgb(latte.ui.tab_bg));
    t.act(Action::NextTab);
    assert_eq!(t.pane_color(), rgb(latte.background));

    // Nothing changed since: looking again does nothing.
    t.app.notices.drop_passing();
    t.app.refresh_notice();
    t.look();
    assert!(!t.notice());
}

/// A theme of the user's own is followed too: save a color, see it.
/// A mistake saved into it is said; the fix is confirmed.
#[test]
fn editing_your_own_theme_file_shows_as_you_save() {
    let scratch = Scratch::new("live-own");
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
    assert_eq!(t.notice_text(), "theme applied: paper");

    std::fs::write(&own, "background = \"#eeeedd\"\nforeground = \"#111111\"\n").unwrap();
    t.look();
    assert_eq!(t.pane_color(), [0xee, 0xee, 0xdd, 255]);

    std::fs::write(
        &own,
        "background = \"#eeeedd\"\nforeground = \"#111111\"\nred = \"tomato\"\n",
    )
    .unwrap();
    t.look();
    assert_eq!(
        t.notice_text(),
        "theme paper: `red`: \"tomato\" is not a color; write \"#rrggbb\" or \"#rrggbbaa\""
    );
    assert_eq!(
        t.pane_color(),
        [0xee, 0xee, 0xdd, 255],
        "the rest still applies"
    );

    std::fs::write(
        &own,
        "background = \"#eeeedd\"\nforeground = \"#111111\"\nred = \"#cc0000\"\n",
    )
    .unwrap();
    t.look();
    assert_eq!(t.notice_text(), "theme applied: paper");

    // A file that stops being a theme at all: the default look, said.
    std::fs::write(&own, "background = \n").unwrap();
    t.look();
    assert!(
        t.notice_text()
            .starts_with("theme paper: not valid TOML (line 1)"),
        "{}",
        t.notice_text()
    );
    assert_eq!(t.app.prefs.theme, flux_types::ResolvedTheme::default());
}

/// A config saved with a mistake changes nothing and is left as it
/// was saved: it is being edited, not replaced.
#[test]
fn a_config_saved_with_a_mistake_changes_nothing() {
    let scratch = Scratch::new("live-broken");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    let before = t.app.prefs.theme.clone();
    let broken = "[theme]\nname = \"catppuccin-latte\nsize = 3\n";
    std::fs::write(scratch.dir().join("config.toml"), broken).unwrap();
    t.look();
    assert_eq!(t.app.prefs.theme, before);
    assert!(
        t.notice_text().starts_with("config not applied — line 2: "),
        "{}",
        t.notice_text()
    );
    assert_eq!(
        std::fs::read_to_string(scratch.dir().join("config.toml")).unwrap(),
        broken
    );
    assert!(!scratch.has("config.toml.bak"));

    // Mended: taken in.
    std::fs::write(
        scratch.dir().join("config.toml"),
        shipped_config_with("name = \"tokyo-night-storm\"", "name = \"tokyo-night\""),
    )
    .unwrap();
    t.look();
    assert_eq!(t.notice_text(), "theme applied: tokyo-night");
}

/// The files are looked at once a second and the loop is told when.
#[test]
fn the_files_are_looked_at_once_a_second() {
    let scratch = Scratch::new("live-poll");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    let due = t.app.prefs.watch.as_ref().unwrap().due;
    assert_eq!(
        t.app
            .run_timers(due.checked_sub(crate::watch::POLL / 2).unwrap()),
        Some(due)
    );
    assert_eq!(t.app.run_timers(due), Some(due + crate::watch::POLL));
    // An app that follows no file sets no such alarm.
    let mut plain = TestApp::new().unwrap();
    assert_eq!(plain.app.run_timers(plain.app.now()), None);
}

/// Custom keys in the config (a table whose order is not fixed) do
/// not make a theme-only save read as a change to other settings.
#[test]
fn a_config_with_custom_keys_still_reads_a_theme_save_as_just_that() {
    let scratch = Scratch::new("live-keys");
    let keys = "[keys]\nnew_tab = \"cmd+t\"\nclose_tab = \"cmd+shift+w\"\nnext_tab = \"cmd+]\"\n\
                prev_tab = \"cmd+[\"\nsplit_right = \"cmd+enter\"\ncopy = \"cmd+c\"\n";
    let with_keys = SHIPPED_CONFIG.replacen("[keys]\n", keys, 1);
    assert_ne!(with_keys, SHIPPED_CONFIG);
    for round in 0..5 {
        let Some(mut t) = TestApp::bare_with(|config| {
            *config = FluxConfig::from_str_for_test(&with_keys).unwrap();
        }) else {
            return;
        };
        t.app.new_tab();
        std::fs::write(scratch.dir().join("config.toml"), &with_keys).unwrap();
        let now = t.app.now();
        t.app
            .prefs
            .watch_config(scratch.dir().join("config.toml"), now);
        std::fs::write(
            scratch.dir().join("config.toml"),
            with_keys.replacen("name = \"tokyo-night-storm\"", "name = \"tokyo-night\"", 1),
        )
        .unwrap();
        t.look();
        assert_eq!(
            t.notice_text(),
            "theme applied: tokyo-night",
            "round {round}"
        );
        assert!(t.app.notices.waiting().is_empty(), "round {round}");
    }
}

/// The config and the theme's own file saved in the same second:
/// both are taken in.
#[test]
fn a_theme_file_and_the_config_saved_together_are_both_taken_in() {
    let scratch = Scratch::new("live-both");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    let own = scratch.dir().join("paper.toml");
    std::fs::write(&own, "background = \"#fafafa\"\nforeground = \"#111111\"\n").unwrap();
    let paper = shipped_config_with("name = \"tokyo-night-storm\"", "name = \"paper\"");
    std::fs::write(scratch.dir().join("config.toml"), &paper).unwrap();
    t.look();
    assert_eq!(t.pane_color(), [0xfa, 0xfa, 0xfa, 255]);

    std::fs::write(&own, "background = \"#ddeeff\"\nforeground = \"#111111\"\n").unwrap();
    std::fs::write(
        scratch.dir().join("config.toml"),
        paper.replacen("width = 230", "width = 300", 1),
    )
    .unwrap();
    t.look();
    assert_eq!(
        t.pane_color(),
        [0xdd, 0xee, 0xff, 255],
        "the theme file's change"
    );
    assert_eq!(t.notice_text(), "theme applied: paper");
    assert_eq!(
        t.app.notices.waiting().len(),
        1,
        "the other notice waits its turn"
    );
}

/// A theme fault and a change to another setting in one save: the
/// fault is shown, and the other notice waits behind it.
#[test]
fn a_theme_fault_is_not_lost_behind_the_next_launch_notice() {
    let scratch = Scratch::new("live-fault");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    let both = shipped_config_with("name = \"tokyo-night-storm\"", "name = \"no-such\"").replacen(
        "width = 230",
        "width = 300",
        1,
    );
    std::fs::write(scratch.dir().join("config.toml"), both).unwrap();
    t.look();
    assert!(
        t.notice_text().starts_with("no theme called \"no-such\""),
        "{}",
        t.notice_text()
    );
    assert_eq!(
        t.app.notices.waiting().first().copied(),
        Some("config applied")
    );
}

/// Under a full-screen program, the window's edge takes the new
/// theme at once: the color the old theme had settled on is dropped.
#[test]
fn the_edge_under_a_full_screen_program_takes_the_new_theme() {
    let scratch = Scratch::new("live-edge");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    // A program on the alternate screen, painted in the theme's own
    // background (as vim is with no color scheme of its own).
    t.feed(0, RUNNING);
    t.feed(0, b"\x1b[?1049h\x1b[2J\x1b[Hfull screen\r\n");
    for _ in 0..4 {
        t.app.update_display();
    }
    let edge = |t: &mut TestApp| {
        let frame = t.app.view.renderer.as_mut().unwrap().capture().unwrap();
        frame.pixel(1596, 996)
    };
    let storm = t.app.prefs.theme.background;
    assert_eq!(edge(&mut t), rgb(storm));

    std::fs::write(
        scratch.dir().join("config.toml"),
        shipped_config_with(
            "name = \"tokyo-night-storm\"",
            "name = \"catppuccin-latte\"",
        ),
    )
    .unwrap();
    t.look();
    let latte = t.app.prefs.theme.background;
    assert_ne!(latte, storm);
    assert_eq!(
        edge(&mut t),
        rgb(latte),
        "no frame of the old color is left"
    );
}

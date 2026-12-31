use flux_config::Config;
use flux_keys::Action;
use flux_math::Point;

use super::{Home, says, says_of};
use crate::drive::PLACEHOLDER;

const APPLIED: &str = "settings applied";

// A setting changed on the settings page is the window's at once, is in
// the file, and is the next start's.
#[test]
fn a_setting_changed_on_the_page_is_in_the_file_and_is_the_next_starts() {
    let home = Home::new();
    let mut flux = home.start();
    let at_first = Config::default().font.size;
    flux.press(Action::OpenSettings);
    // The first stepper on the page is the text's size.
    flux.click_on("+");
    let larger = at_first + 1.0;
    assert!(says(&flux.frame(), &larger.to_string()), "at once");
    flux.until("the settings file says the larger size", |_| {
        (home.settings().font.size - larger).abs() < f32::EPSILON
    });
    flux.quit();

    let mut again = home.start();
    again.press(Action::OpenSettings);
    assert!(says(&again.frame(), &larger.to_string()));
}

// A person saves the settings file while Flux runs, and the window has
// what changed with no restart: the sidebar goes, and Flux says so.
#[test]
fn a_settings_file_saved_while_flux_runs_is_taken_with_no_restart() {
    let home = Home::new();
    let mut flux = home.start();
    assert!(says(&flux.frame(), PLACEHOLDER), "the sidebar, at first");

    home.save_settings(
        &home
            .settings_text()
            .replace("visible = true", "visible = false"),
    );
    flux.until_it_reads(&home, "the sidebar goes", |it| {
        !says(&it.frame(), PLACEHOLDER)
    });
    assert!(says(&flux.frame(), APPLIED));

    // A value Flux cannot use is said on screen, and the rest is taken.
    home.save_settings(&home.settings_text().replace("width = 230", "width = 2"));
    flux.until_it_reads(&home, "the width that is too small is said", |it| {
        says_of(&it.frame(), "[sidebar] width")
    });
}

// A file that is not TOML is the person's, half-written or broken: Flux
// runs on its own settings and writes nothing over it, whatever is
// pressed and wherever the window is left.
#[test]
fn a_settings_file_flux_cannot_read_is_never_written_over() {
    const BROKEN: &str = "[sidebar\nvisible = false\n# mine\n";
    let home = Home::with_settings(BROKEN);
    let mut flux = home.start();
    assert_eq!(flux.opened_as.size, Config::default().window.size);
    assert!(says(&flux.frame(), PLACEHOLDER), "Flux's own settings");

    flux.press(Action::ToggleSidebar);
    flux.press(Action::ToggleFooter);
    flux.moved_to(Point::new(40.0, 60.0), (900, 640));
    flux.quit();
    assert_eq!(home.settings_text(), BROKEN);
}

// A theme picked on the settings page colors the window at once, is
// named in the file, and is the next start's. The file is the person's:
// its other lines stay as they were written.
#[test]
fn a_theme_picked_on_the_page_is_named_in_the_file_and_is_the_next_starts() {
    const THEIRS: &str = "# my own note\n";
    // What the themes call themselves, and the second's name in the file.
    const AT_FIRST: &str = "Tokyo Night Storm";
    const PICKED: &str = "Gruvbox Dark";
    const PICKED_IN_THE_FILE: &str = "gruvbox-dark";
    let home = Home::new();
    let mut flux = home.start();
    home.save_settings(&format!("{THEIRS}{}", home.settings_text()));
    flux.press(Action::OpenSettings);
    flux.click_on("Theme and colors");
    // The themes there are come from the first look at their folder,
    // made on a thread of its own: until then the row has the name the
    // file gives, and nothing to pick from.
    flux.until("the row has the theme's own name", |it| {
        says(&it.frame(), AT_FIRST)
    });
    let colors_at_first = flux.shown();
    flux.click_on(AT_FIRST);
    flux.click_on(PICKED);
    assert_ne!(flux.shown(), colors_at_first, "at once");
    flux.until("the settings file names the theme", |_| {
        home.settings().theme.name.as_deref() == Some(PICKED_IN_THE_FILE)
    });
    assert!(home.settings_text().starts_with(THEIRS));
    flux.quit();

    let mut again = home.start();
    again.press(Action::OpenSettings);
    again.click_on("Theme and colors");
    again.until("the row has the picked theme's own name", |it| {
        says(&it.frame(), PICKED)
    });
}

// What the settings say of a pane's box: whether its line is colored as it
// is typed (`[input] color`), and whether Tab offers names that start with a
// dot before the dot is typed (`[completion] show_hidden`). Both are taken
// while Flux runs.

use std::time::Duration;

use flux_color::Color;
use flux_config::Config;
use flux_drawlist::CellText;
use flux_engine::{FaceNamed, Live, News, PaneRules, SettingsRead};
use flux_input::{Modifiers, NamedKey};
use flux_testscene::{default_theme, named};

use crate::box_pane::Pane;
use crate::branches::in_folder;
use crate::completion::{answer, asks, at_work};
use crate::drive::handed;
use crate::headers::mark_saying;
use crate::live::at_the_start;

// The settings file is read, and says this of the box.
fn the_file_says(pane: &mut Pane, rules: PaneRules) -> bool {
    let live = Live {
        rules,
        ..at_the_start()
    };
    the_file_has(pane, live)
}

// The settings file is read, and a running window is to take this from it.
pub(crate) fn the_file_has(pane: &mut Pane, live: Live) -> bool {
    let read = News::Settings(SettingsRead::Taken {
        live,
        theme: Box::new(default_theme()),
        theme_named: None,
        problems: Vec::new(),
        face: FaceNamed::of(&Config::default()),
    });
    pane.router.hear(read, handed(pane.now))
}

const BOTH: PaneRules = PaneRules {
    colors_the_line: true,
    offers_hidden: true,
    programs_copy: true,
};

// The colors of the characters in the box, each once.
fn colors(pane: &Pane) -> Vec<[u8; 3]> {
    let line = pane.line().expect("a box");
    let mut colors: Vec<[u8; 3]> = Vec::new();
    for cell in line.rows.iter().flat_map(|row| &row.cells) {
        let is_typed = matches!(cell.text, CellText::Char(character) if character != ' ');
        let color = Color::to_rgb(cell.color);
        if is_typed && !colors.contains(&color) {
            colors.push(color);
        }
    }
    colors
}

#[test]
fn a_line_is_colored_until_the_settings_say_not_and_again_when_they_say_so() {
    let mut pane = Pane::at_a_prompt();
    pane.writes(&[in_folder("/w"), mark_saying("N", "names=git ls;")].concat());
    pane.types("git -x 'a'");
    // The caret is past the end, so no character is under it.
    pane.types(" ");
    let theme = pane.router.theme().clone();
    let [green, yellow, cyan] = [2, 3, 6].map(|color| theme.indexed(color).to_rgb());
    assert_eq!(colors(&pane), [green, cyan, yellow]);

    let plainly = PaneRules {
        colors_the_line: false,
        ..BOTH
    };
    assert!(the_file_says(&mut pane, plainly), "it is drawn again");
    assert_eq!(colors(&pane), [theme.ui.input_text.to_rgb()]);
    pane.types("ls");
    assert_eq!(colors(&pane), [theme.ui.input_text.to_rgb()]);
    assert_eq!(
        pane.looked_at.asked(),
        [],
        "the disk is asked nothing for a line that is not colored"
    );

    // With the word typed since, which is no command where it is.
    assert!(the_file_says(&mut pane, BOTH));
    let plain = theme.ui.input_text.to_rgb();
    assert_eq!(colors(&pane), [green, cyan, yellow, plain]);
}

fn offered(pane: &mut Pane, names: &[&str]) -> Vec<String> {
    let asked = asks(pane);
    let _drawn = pane.router.hear(answer(&asked, names), handed(pane.now));
    let rows = pane.menu().expect("a menu is open");
    pane.presses(named(NamedKey::Escape), Modifiers::default());
    rows
}

#[test]
fn tab_offers_hidden_names_after_the_rest_until_the_settings_say_not() {
    let names = [".git/", "src/", ".env", "a.txt"];
    let mut pane = at_work();
    pane.types("ls ");
    assert_eq!(
        offered(&mut pane, &names),
        ["*src/", "a.txt", ".git/", ".env"]
    );

    let without = PaneRules {
        offers_hidden: false,
        ..BOTH
    };
    // The notice of it comes down first: it is drawn over the menu's rows.
    let _noticed = the_file_says(&mut pane, without);
    pane.passes(Duration::from_secs(60));
    assert_eq!(offered(&mut pane, &names), ["*src/", "a.txt"]);
    pane.types(".");
    assert_eq!(offered(&mut pane, &names), ["*.git/", ".env"]);
}

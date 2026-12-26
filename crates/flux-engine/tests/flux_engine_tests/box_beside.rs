// What a box shows beside what is typed in it: its colors, by the names its
// shell has said and what the disk says, and in gray the rest of a command run
// before.

use std::path::PathBuf;

use flux_color::Color;
use flux_drawlist::CellText;
use flux_engine::{News, PathsAsked, PathsFound};
use flux_input::{Input, Modifiers, NamedKey};
use flux_lookup::Found;
use flux_testlog::logged;
use flux_testscene::{named, typed};

use crate::box_pane::{Pane, ends, runs_line};
use crate::branches::in_folder;
use crate::drive::handed;
use crate::headers::mark_saying;
use crate::history::entries;

const NONE: Modifiers = Modifiers {
    shift: false,
    control: false,
    alt: false,
    super_key: false,
};
const ALT: Modifiers = Modifiers { alt: true, ..NONE };

fn knowing(names: &str, commands: &[&str]) -> Pane {
    let mut pane = Pane::at_a_prompt();
    pane.writes(
        &[
            in_folder("/w"),
            mark_saying("N", &format!("names={names};")),
        ]
        .concat(),
    );
    let found = Found::Before(entries(commands));
    let _nothing_drawn = pane.router.hear(News::History(found), handed(pane.now));
    pane
}

// The disk's answer to all it was asked at once.
fn says(pane: &mut Pane, asked: PathsAsked, is_there: bool) -> bool {
    let there = vec![is_there; asked.paths.len()];
    let found = News::Paths(PathsFound { asked, there });
    pane.router.hear(found, handed(pane.now))
}

// The box's characters of one color, side by side.
fn parts(pane: &Pane) -> Vec<(String, Color)> {
    let mut parts: Vec<(String, Color)> = Vec::new();
    for cell in pane
        .line()
        .expect("a box")
        .rows
        .iter()
        .flat_map(|row| &row.cells)
    {
        let CellText::Char(character) = cell.text else {
            panic!("{:?} is no character", cell.text);
        };
        match parts.last_mut() {
            Some((text, color)) if *color == cell.color => text.push(character),
            _ => parts.push((character.to_string(), cell.color)),
        }
    }
    parts
}

// What is drawn in gray, with the character the caret is on, which has the
// color of one under a caret.
fn offered(pane: &Pane) -> String {
    let ui = &pane.router.theme().ui;
    let of_it = [ui.input_dim, ui.cursor_text].map(Color::to_rgb);
    let its = parts(pane).into_iter();
    its.filter(|(_, color)| of_it.contains(&color.to_rgb()))
        .map(|(text, _)| text)
        .collect()
}

fn color_of(pane: &Pane, text: &str) -> [u8; 3] {
    let mut parts = parts(pane).into_iter();
    let part = parts.find(|(part, _)| part == text);
    part.unwrap_or_else(|| panic!("no {text:?}: {:?}", self::parts(pane)))
        .1
        .to_rgb()
}

#[test]
fn a_line_has_its_colors_as_it_is_typed_by_the_names_its_shell_said() {
    let mut pane = knowing("git ls", &[]);
    let theme = pane.router.theme().clone();
    let [red, green, yellow, cyan] = [1, 2, 3, 6].map(|color| theme.indexed(color).to_rgb());
    let plain = theme.ui.input_text.to_rgb();
    pane.types("gi");
    assert_eq!(color_of(&pane, "gi"), green, "it may be git yet");
    pane.types("t -x 'a' b");
    for (text, color) in [("git", green), ("-x", cyan), ("'a'", yellow), ("b", plain)] {
        assert_eq!(color_of(&pane, text), color, "{text}");
    }
    pane.types(" | gx y");
    let asked = pane.looked_at.asked().pop().expect("the disk is asked");
    let missing = PathBuf::from("/w/gx");
    assert_eq!(color_of(&pane, "gxy"), plain, "it is not known yet");
    assert!(says(&mut pane, asked, false));
    if color_of(&pane, "gx") != red {
        let later = pane.looked_at.asked().pop().expect("and for the rest");
        assert!(later.paths.contains(&missing));
    }
    // Another is named once the shell says so.
    pane.writes(&mark_saying("N", "names=git ls gx;"));
    assert_eq!(color_of(&pane, "gx"), green);
}

#[test]
fn what_is_there_on_the_disk_has_a_line_under_it_once_the_disk_has_said() {
    let mut pane = knowing("cat", &[]);
    pane.types("cat src");
    let asked = pane.looked_at.asked().pop().expect("it is asked");
    let pane_id = pane.id;
    let paths = vec![PathBuf::from("/w/src")];
    assert_eq!(
        asked,
        PathsAsked {
            pane: pane_id,
            paths
        }
    );
    let lines = |of: &Pane| {
        let (_, place) = of.boxes().pop().expect("a box");
        let drawn = of.router.draw_list(handed(of.now));
        let on_its_foot = drawn.rects().filter(|(rect, _)| {
            (rect.bottom() - place.bottom()).abs() < 0.01 && rect.size.height <= 1.0
        });
        on_its_foot
            .map(|(rect, _)| (rect.origin.x - place.origin.x, rect.size.width))
            .collect::<Vec<(f32, f32)>>()
    };
    assert_eq!(lines(&pane), []);
    assert!(says(&mut pane, asked, true));
    assert_eq!(lines(&pane), [(32.0, 24.0)]);
    pane.gives(Input::FocusLost);
    assert_eq!(lines(&pane), [], "nor where nobody types");
}

#[test]
fn the_rest_of_the_newest_that_begins_so_is_offered_and_taken_whole_or_by_a_word() {
    let mut pane = knowing("git", &["git log", "git status -sb now", "ls"]);
    assert_eq!(offered(&pane), "", "nothing is typed");
    pane.types("git s");
    assert_eq!(offered(&pane), "tatus-sbnow");
    assert_eq!(pane.caret(), Some(5), "the caret stays");
    pane.presses(named(NamedKey::ArrowRight), ALT);
    pane.presses(named(NamedKey::ArrowRight), ALT);
    assert_eq!((pane.caret(), offered(&pane).as_str()), (Some(14), "now"));
    pane.presses(named(NamedKey::ArrowRight), NONE);
    assert_eq!(
        (pane.text().as_str(), offered(&pane).as_str()),
        ("git status -sb now", "")
    );
    pane.presses(typed("u"), crate::box_pane::ctrl());
    pane.types("git l");
    pane.presses(named(NamedKey::End), NONE);
    assert_eq!(pane.text(), "git log");
    assert_eq!(pane.sent(), [b""; 0]);
}

#[test]
fn nothing_is_offered_where_a_key_would_not_take_it() {
    let mut pane = knowing("git", &["git log", "git log\ndone"]);
    pane.types("git ");
    assert_eq!(
        offered(&pane),
        "log\u{2026}",
        "its first line, and that there is more"
    );
    pane.presses(named(NamedKey::ArrowLeft), NONE);
    assert_eq!(offered(&pane), "", "the caret is before the end");
    pane.presses(named(NamedKey::End), NONE);
    assert_eq!(pane.text(), "git log\u{2026}", "End only went there");
    pane.gives(Input::FocusLost);
    assert_eq!(offered(&pane), "git", "all is dim, and nothing is offered");
    pane.gives(Input::FocusGained);
    pane.presses(named(NamedKey::ArrowUp), NONE);
    assert_eq!(offered(&pane), "", "nor in a walk");
}

#[test]
fn what_just_ran_is_offered_next() {
    let mut pane = knowing("echo", &["echo old"]);
    pane.writes(&[runs_line("echo%20new"), ends()].concat());
    pane.types("echo ");
    assert_eq!(offered(&pane), "new");
}

#[test]
fn none_of_it_is_in_the_log() {
    let (router, lines) = logged(|| {
        let mut pane = knowing("cat secret-name", &["cat secret-file"]);
        pane.types("cat /secret-path");
        let asked = pane.looked_at.asked().pop().expect("it is asked");
        format!("{:?} {asked:?}", pane.router)
    });
    assert!(!router.contains("secret"));
    assert!(
        !lines.iter().any(|(_, line)| line.contains("secret")),
        "{lines:?}"
    );
}

fn tabs(pane: &mut Pane) -> bool {
    pane.presses(named(NamedKey::Tab), NONE)
}

#[test]
fn a_tab_at_a_commands_name_fills_it_in_from_what_the_shell_said_and_asks_no_disk() {
    let mut pane = knowing("git gs grep zshconfig zsh", &[]);
    pane.types("zshc");
    assert!(tabs(&mut pane));
    assert_eq!(pane.text(), "zshconfig");
    assert_eq!(pane.menu(), None, "the only one that fits needs no menu");
    assert_eq!(pane.wanted.asked().len(), 0, "the names are held already");
    pane.types("; gr");
    assert!(tabs(&mut pane));
    assert_eq!(pane.text(), "zshconfig; grep", "after a `;` too");
}

#[test]
fn several_names_that_fit_open_the_menu_and_the_one_picked_is_put_in() {
    let mut pane = knowing("git gs grep ls", &[]);
    pane.types("g");
    assert!(tabs(&mut pane));
    assert_eq!(pane.text(), "g", "they share no more than that");
    let menu = pane.menu().expect("a menu of the three");
    assert_eq!(menu, ["*git", "grep", "gs"]);
    assert!(pane.menu_says().iter().any(|says| says == "Command"));
    pane.types("r");
    assert_eq!(pane.menu().expect("it narrows"), ["*grep"]);
    assert!(pane.presses(named(NamedKey::Enter), NONE));
    assert_eq!((pane.text().as_str(), pane.menu()), ("grep", None));
    assert_eq!(pane.wanted.asked().len(), 0);
}

#[test]
fn a_tab_at_a_name_does_nothing_where_none_fits_or_the_shell_has_said_none() {
    let mut pane = knowing("git ls", &[]);
    pane.types("q");
    assert!(!tabs(&mut pane));
    assert_eq!((pane.text().as_str(), pane.menu()), ("q", None));
    let mut unsaid = Pane::at_a_prompt();
    unsaid.writes(&in_folder("/w"));
    unsaid.types("gi");
    assert!(!tabs(&mut unsaid));
    assert_eq!((unsaid.text().as_str(), unsaid.menu()), ("gi", None));
    assert_eq!(unsaid.wanted.asked().len(), 0);
}

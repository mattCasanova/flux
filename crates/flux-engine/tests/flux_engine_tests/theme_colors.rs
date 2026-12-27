use flux_color::Color;
use flux_config::rows::THEME_NAME;
use flux_config::{Config, WriteError};
use flux_engine::{
    ColorAsked, Colored, ColoredTheme, FaceNamed, News, NotSaved, Router, SettingsRead, ThemeJob,
    WindowShape,
};
use flux_input::{Input, Modifiers, NamedKey};
use flux_keys::Action;
use flux_testscene::{HalfItsSize, named, typed};
use flux_theme::{Slot, Theme, ThemeListed, Themes};
use flux_window::App as _;

use crate::drive::{Drive as _, WINDOW, at_any_moment, chord_of, key_of, noting, press, said};
use crate::engine::{Running, SIZE, running_on};
use crate::fakes::{Asked, FakeThemes};
use crate::live::at_the_start;

const TEAL: Color = Color::hex(0x00_80_80);
const PINK: Color = Color::hex(0xff_00_aa);

fn listed(name: &str) -> ThemeListed {
    let loaded = Themes::built_in().load(name);
    let loaded = loaded.unwrap_or_else(|error| panic!("{name}: {error}"));
    ThemeListed {
        name: name.to_owned(),
        title: loaded.title,
        theme: loaded.theme,
    }
}

fn colors(name: &str) -> Theme {
    listed(name).theme
}

fn hears(router: &mut Router, news: News) -> bool {
    router.hear(news, at_any_moment(&HalfItsSize))
}

fn keys(router: &mut Router, each: &[NamedKey]) {
    for one in each {
        let _drawn = router.given(Input::Key(named(*one)));
    }
}

// Typed over the code of the row the keys are on, and taken.
fn types_a_code(router: &mut Router, code: &str) {
    keys(router, &[NamedKey::Enter]);
    for digit in code.chars() {
        let _drawn = router.given(Input::Key(typed(&digit.to_string())));
    }
    keys(router, &[NamedKey::Enter]);
}

fn says(router: &Router, words: &str) -> bool {
    said(router).iter().any(|text| text == words)
}

// Flux on its own theme, told of three to pick from, with the settings
// page open at "Theme and colors" and the keys on the background's row,
// the first under the theme's.
fn on_the_backgrounds_row() -> Router {
    let (mut router, _shells) = noting(WINDOW, Config::default().sidebar, &HalfItsSize);
    let three = ["tokyo-night-storm", "nord", "dracula"].map(listed);
    let _nothing_drawn = hears(&mut router, News::Themes(three.into()));
    let _drawn = press(&mut router, chord_of(Action::OpenSettings));
    let _let_go = router.given(Input::Modifiers(Modifiers::default()));
    keys(
        &mut router,
        &[NamedKey::Tab, NamedKey::ArrowDown, NamedKey::ArrowDown],
    );
    router
}

fn asked(theme: Option<&str>, slot: Slot, color: Color) -> ColorAsked {
    ColorAsked {
        theme: theme.map(str::to_owned),
        slot,
        color,
    }
}

fn job(theme: Option<&str>, slot: Slot, color: Color) -> ThemeJob {
    ThemeJob::Color(asked(theme, slot, color))
}

// Word that a color was set in `name`, which is then in these colors.
fn set_in(name: &str, title: &str, theme: Theme, is_a_copy: bool) -> News {
    News::Colored(Colored {
        asked: asked(None, Slot::BACKGROUND, TEAL),
        result: Ok(ColoredTheme {
            name: name.to_owned(),
            title: title.to_owned(),
            theme: Box::new(theme),
            is_a_copy,
        }),
    })
}

fn not_set(why: &str) -> News {
    News::Colored(Colored {
        asked: asked(None, Slot::BACKGROUND, TEAL),
        result: Err(why.to_owned()),
    })
}

fn read(named: Option<&str>, theme: Theme) -> News {
    News::Settings(SettingsRead::Taken {
        live: at_the_start(),
        theme: Box::new(theme),
        theme_named: named.map(str::to_owned),
        problems: Vec::new(),
        face: FaceNamed::of(&Config::default()),
    })
}

// The storm theme with a teal background: what its copy holds.
fn storm_in_teal() -> Theme {
    Theme {
        background: TEAL,
        ..colors("tokyo-night-storm")
    }
}

#[test]
fn a_code_typed_over_a_colors_is_asked_of_the_themes_folder_and_changes_nothing_yet() {
    let mut router = on_the_backgrounds_row();
    let storm = colors("tokyo-night-storm");
    assert!(says(&router, "Background") && says(&router, &storm.background.to_hex()));

    types_a_code(&mut router, "008080");
    assert_eq!(
        router.asked_of_the_themes(),
        [job(None, Slot::BACKGROUND, TEAL)],
        "of Flux's own theme, which the file names by no name"
    );
    assert_eq!(router.asked_of_the_themes(), [], "taken once");
    assert_eq!(router.asked_to_save(), [], "a color is no line of the file");
    assert_eq!(*router.theme(), storm, "until word of it is back");

    // The code it has already, a code that is none, and one dropped.
    types_a_code(&mut router, &storm.background.to_hex());
    assert_eq!(router.asked_of_the_themes(), []);
    types_a_code(&mut router, "teal");
    assert_eq!(
        router.asked_of_the_themes(),
        [],
        "t and l are no digits: \"ea\""
    );
    assert!(says(
        &router,
        "not changed: a color is # and six or eight hex digits, like #7aa2f7"
    ));
    keys(&mut router, &[NamedKey::Enter]);
    let _typed = router.given(Input::Key(typed("0")));
    keys(&mut router, &[NamedKey::Escape]);
    assert_eq!(router.asked_of_the_themes(), []);
}

#[test]
fn a_color_set_in_a_theme_that_ships_puts_the_window_on_the_copy_and_names_it_in_the_file() {
    let mut router = on_the_backgrounds_row();
    types_a_code(&mut router, "#008080");
    let _asked = router.asked_of_the_themes();

    let copy = set_in("storm-custom", "Storm (custom)", storm_in_teal(), true);
    assert!(hears(&mut router, copy));
    assert_eq!(*router.theme(), storm_in_teal());
    assert_eq!(router.asked_to_save(), [THEME_NAME.set_to("storm-custom")]);
    assert!(says(&router, "now editing a copy: Storm (custom)"));
    assert!(says(&router, "#008080"), "the row has the color");
    // The list has no such theme until the folder is listed again.
    assert!(says(&router, "storm-custom"), "{:?}", said(&router));

    // The next color goes in the copy, which is the person's own.
    types_a_code(&mut router, "ff00aa");
    assert_eq!(
        router.asked_of_the_themes(),
        [job(Some("storm-custom"), Slot::BACKGROUND, PINK)]
    );
    let in_place = Theme {
        background: PINK,
        ..storm_in_teal()
    };
    let word = set_in("storm-custom", "Mine", in_place.clone(), false);
    assert!(hears(&mut router, word));
    assert_eq!(*router.theme(), in_place);
    assert_eq!(router.asked_to_save(), [], "the file names it already");
    assert!(!says(&router, "now editing a copy: Mine"));
}

// The first color makes the copy, and the second must go in it.
#[test]
fn a_second_color_waits_for_word_of_the_first_and_goes_in_the_copy_it_made() {
    let mut router = on_the_backgrounds_row();
    types_a_code(&mut router, "008080");
    keys(&mut router, &[NamedKey::ArrowDown]);
    types_a_code(&mut router, "ff00aa");
    keys(&mut router, &[NamedKey::ArrowDown]);
    types_a_code(&mut router, "008080");
    assert_eq!(
        router.asked_of_the_themes(),
        [job(None, Slot::BACKGROUND, TEAL)],
        "one at a time"
    );

    let copy = set_in("nord-custom", "Nord (custom)", storm_in_teal(), true);
    let _drawn = hears(&mut router, copy);
    assert_eq!(
        router.asked_of_the_themes(),
        [job(Some("nord-custom"), Slot::FOREGROUND, PINK)]
    );
    // One that was not set does not hold up the next.
    assert!(hears(
        &mut router,
        not_set("theme nord-custom could not be changed")
    ));
    assert!(says(
        &router,
        "color not changed: theme nord-custom could not be changed"
    ));
    assert_eq!(*router.theme(), storm_in_teal(), "as it was");
    assert_eq!(
        router.asked_of_the_themes(),
        [job(Some("nord-custom"), Slot::CURSOR, TEAL)]
    );
    let _said = hears(&mut router, not_set("no"));
    assert_eq!(router.asked_of_the_themes(), [], "none waits");
}

fn not_saved(name: &str) -> News {
    News::NotSaved(NotSaved {
        changes: vec![THEME_NAME.set_to(name)],
        cause: WriteError::ReadOnly,
    })
}

// The old Flux's: a copy that the settings file cannot be told of would be
// made again at every start.
#[test]
fn a_copy_whose_name_the_settings_file_did_not_take_is_removed_and_the_window_goes_back() {
    let mut router = on_the_backgrounds_row();
    types_a_code(&mut router, "008080");
    keys(&mut router, &[NamedKey::ArrowDown]);
    types_a_code(&mut router, "ff00aa");
    let _asked = router.asked_of_the_themes();
    let copy = set_in("nord-custom", "Nord (custom)", storm_in_teal(), true);
    let _drawn = hears(&mut router, copy);
    let _the_next = router.asked_of_the_themes();
    let _its_name = router.asked_to_save();

    assert!(hears(&mut router, not_saved("nord-custom")));
    assert_eq!(
        router.asked_of_the_themes(),
        [ThemeJob::Discard("nord-custom".to_owned())]
    );
    assert_eq!(*router.theme(), colors("tokyo-night-storm"));
    assert!(says(
        &router,
        "color not changed: the settings file could not be written"
    ));
    assert!(says(&router, "Tokyo Night Storm"), "the theme's row");
    // Word of the color that went in the copy meanwhile, and none waits.
    let _said = hears(
        &mut router,
        not_set("theme nord-custom could not be changed"),
    );
    assert_eq!(router.asked_of_the_themes(), []);

    // A line that is not a copy's name is said as any is.
    assert!(hears(&mut router, not_saved("dracula")));
    assert_eq!(router.asked_of_the_themes(), []);
    assert!(says(
        &router,
        "[theme] name = \"dracula\" is not saved: the file is read-only"
    ));
}

#[test]
fn a_copy_the_settings_file_has_come_to_name_is_never_removed() {
    let mut router = on_the_backgrounds_row();
    types_a_code(&mut router, "008080");
    let _asked = router.asked_of_the_themes();
    let copy = set_in("nord-custom", "Nord (custom)", storm_in_teal(), true);
    let _drawn = hears(&mut router, copy);
    let _taken = hears(&mut router, read(Some("nord-custom"), storm_in_teal()));
    assert_eq!(*router.theme(), storm_in_teal());

    let _said = hears(&mut router, not_saved("nord-custom"));
    assert_eq!(router.asked_of_the_themes(), [], "it is the person's own");
    assert_eq!(*router.theme(), storm_in_teal());
}

fn started() -> Running {
    let window = WindowShape {
        size: SIZE,
        ..WINDOW
    };
    let (router, _shells) = noting(window, Config::default().sidebar, &HalfItsSize);
    running_on(router)
}

// The frame the engine draws now: what it is cleared to, and what its
// text says.
fn frame(running: &mut Running) -> (Color, Vec<String>) {
    let _before = running.asked();
    running.engine.draw();
    let drawn = running.asked().into_iter().find_map(|asked| match asked {
        Asked::Draw { background, list } => Some((background, list)),
        Asked::Resize(_)
        | Asked::EndResize
        | Asked::SetScale(_)
        | Asked::SetTerminalFace(_)
        | Asked::SetInterfaceFamily(_)
        | Asked::SetInterfaceWeight(_) => None,
    });
    let (background, list) = drawn.unwrap_or_else(|| panic!("no frame was drawn"));
    let says = list.texts().map(|text| text.content.clone());
    (background, says.collect())
}

// The engine's side: the page is opened and a code typed over the
// background's.
fn types_teal(running: &mut Running) {
    let chord = chord_of(Action::OpenSettings);
    running.engine.input(Input::Modifiers(chord.modifiers));
    running.engine.input(key_of(chord));
    running.engine.input(Input::Modifiers(Modifiers::default()));
    let enter = NamedKey::Enter;
    let down = NamedKey::ArrowDown;
    for key in [NamedKey::Tab, down, down, enter] {
        running.engine.input(Input::Key(named(key)));
    }
    for digit in "008080".chars() {
        running.engine.input(Input::Key(typed(&digit.to_string())));
    }
    running.engine.input(Input::Key(named(enter)));
}

#[test]
fn the_engine_hands_a_color_to_whoever_writes_themes_and_the_word_back_to_the_router() {
    let mut running = started();
    let (themes, jobs) = FakeThemes::new();
    running.engine.write_themes_with(Some(Box::new(themes)));
    types_teal(&mut running);
    assert_eq!(*jobs.borrow(), [job(None, Slot::BACKGROUND, TEAL)]);

    let copy = set_in("nord-custom", "Nord (custom)", storm_in_teal(), true);
    running.messenger.tell(copy);
    running.engine.woken();
    assert_eq!(frame(&mut running).0, TEAL);
    assert_eq!(
        *running.widths_saved.borrow(),
        [THEME_NAME.set_to("nord-custom")],
        "the copy's name goes to the settings file"
    );
}

#[test]
fn with_nobody_to_write_themes_a_color_is_refused_in_words() {
    let mut running = started();
    types_teal(&mut running);
    let (background, said) = frame(&mut running);
    assert!(
        said.iter()
            .any(|text| text == "color not changed: nothing is writing themes"),
        "{said:?}"
    );
    assert_eq!(background, colors("tokyo-night-storm").background);
}

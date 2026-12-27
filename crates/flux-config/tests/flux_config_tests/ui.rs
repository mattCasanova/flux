use flux_config::{Config, Loaded, UiWeight, read, rows};
use flux_testdir::Scratch;

const DEFAULT_FILE: &str = include_str!("../../default-config.toml");

fn loaded(text: &str) -> Loaded {
    let scratch = Scratch::for_this_test(&[("config.toml", text)]);
    read(&scratch.path().join("config.toml"))
        .unwrap_or_else(|error| panic!("{error}"))
        .unwrap_or_else(|| panic!("no file was read"))
}

fn near(one: f32, other: f32) -> bool {
    (one - other).abs() < 0.0001
}

#[test]
fn the_size_and_the_family_of_fluxs_own_text_are_read_and_no_longer_wait() {
    let loaded = loaded("[ui]\nfont_size = 19.5\nfont_family = \"Helvetica\"\n");
    assert!(near(loaded.config.ui.font_size, 19.5));
    assert_eq!(loaded.config.ui.font_family, "Helvetica");
    assert_eq!(loaded.problems, []);
    assert_eq!(loaded.later, Vec::<String>::new());
}

// The old Flux's: 13 points is the size its screens were laid out at, and
// no family named is the system's own.
#[test]
fn a_file_that_does_not_say_has_thirteen_points_and_the_systems_family() {
    for text in ["", "[ui]\n", "[font]\nsize = 12\n"] {
        let loaded = loaded(text);
        assert!(near(loaded.config.ui.font_size, 13.0), "{text:?}");
        assert_eq!(loaded.config.ui.font_family, "", "{text:?}");
        assert_eq!(loaded.problems, [], "{text:?}");
    }
    let shipped = loaded(DEFAULT_FILE);
    assert_eq!(shipped.config.ui, Config::default().ui);
    assert_eq!(shipped.problems, []);
}

#[test]
fn everything_is_drawn_as_many_times_as_large_as_the_text_is_of_thirteen_points() {
    let zoom = |font_size: f32| {
        loaded(&format!("[ui]\nfont_size = {font_size}\n"))
            .config
            .ui
            .zoom()
    };
    assert!(near(zoom(13.0), 1.0));
    assert!(near(zoom(19.5), 1.5));
    assert!(near(zoom(9.75), 0.75));
    assert!(near(Config::default().ui.zoom(), 1.0));
}

// The old Flux's range, 9 to 24: past it a window cannot be drawn well.
#[test]
fn a_size_past_the_range_is_a_problem_and_thirteen_points_are_kept() {
    for (text, refused) in [("8.9", true), ("9", false), ("24", false), ("24.5", true)] {
        let loaded = loaded(&format!("[ui]\nfont_size = {text}\n"));
        let said: Vec<String> = loaded.problems.iter().map(ToString::to_string).collect();
        assert_eq!(said.len(), usize::from(refused), "{text}: {said:?}");
        if refused {
            assert!(
                said[0].starts_with(&format!("[ui] font_size = {text}")),
                "{said:?}"
            );
            assert!(near(loaded.config.ui.font_size, 13.0), "{text}");
        }
    }
    let loaded = loaded("[ui]\nfont_family = 3\n");
    assert_eq!(loaded.problems.len(), 1);
    assert_eq!(loaded.config.ui.font_family, "");
}

#[test]
fn the_size_is_written_as_its_line_of_the_file() {
    assert_eq!(
        rows::UI_FONT_SIZE.set_to(15.0).to_string(),
        "[ui] font_size = 15"
    );
    assert_eq!(
        rows::UI_FONT_FAMILY.set_to("Helvetica").to_string(),
        "[ui] font_family = \"Helvetica\""
    );
    assert_eq!(
        rows::UI_FONT_WEIGHT.set_to(UiWeight::Semibold).to_string(),
        "[ui] font_weight = \"semibold\""
    );
}

// Its own weight, apart from the terminal's: `[font] weight` does not
// reach it, nor this the terminal.
#[test]
fn how_heavy_fluxs_own_text_is_is_read_and_is_normal_where_the_file_does_not_say() {
    for (text, weight) in [
        ("", UiWeight::Normal),
        ("[font]\nweight = \"bold\"\n", UiWeight::Normal),
        ("[ui]\nfont_weight = \"normal\"\n", UiWeight::Normal),
        ("[ui]\nfont_weight = \"semibold\"\n", UiWeight::Semibold),
        ("[ui]\nfont_weight = \"Bold\"\n", UiWeight::Bold),
    ] {
        let loaded = loaded(text);
        assert_eq!(loaded.config.ui.font_weight, weight, "{text:?}");
        assert_eq!(loaded.problems, [], "{text:?}");
    }
    let terminal = loaded("[ui]\nfont_weight = \"bold\"\n").config.font.weight;
    assert_eq!(terminal, flux_config::FontWeight::Normal);
}

#[test]
fn a_weight_that_is_none_of_the_three_is_a_problem_and_normal_is_kept() {
    let loaded = loaded("[ui]\nfont_weight = \"heavy\"\n");
    let said: Vec<String> = loaded.problems.iter().map(ToString::to_string).collect();
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].starts_with("[ui] font_weight"), "{said:?}");
    assert_eq!(loaded.config.ui.font_weight, UiWeight::Normal);
}

#[test]
fn whether_every_font_is_listed_is_read_and_is_off_where_the_file_does_not_say() {
    assert!(!loaded("").config.ui.all_fonts);
    let on = loaded("[ui]\nall_fonts = true\n");
    assert!(on.config.ui.all_fonts);
    assert_eq!(on.problems, []);
    assert_eq!(
        rows::UI_ALL_FONTS.set_to(true).to_string(),
        "[ui] all_fonts = true"
    );
}

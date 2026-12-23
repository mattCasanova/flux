use flux_config::{Config, Loaded, read};
use flux_testdir::Scratch;

// The file a person with no settings file is given, as the crate
// compiles it in.
const DEFAULT_FILE: &str = include_str!("../../default-config.toml");

fn loaded(text: &str) -> Loaded {
    let scratch = Scratch::for_this_test(&[("config.toml", text)]);
    read(&scratch.path().join("config.toml"))
        .unwrap_or_else(|error| panic!("{error}"))
        .unwrap_or_else(|| panic!("no file was read"))
}

fn said(loaded: &Loaded) -> Vec<String> {
    loaded.problems.iter().map(ToString::to_string).collect()
}

// The old Flux's range: none, which keeps nothing, to ten million.
#[test]
fn the_lines_kept_are_as_many_as_the_file_says() {
    for lines in [0, 1, 500, 10_000_000] {
        let loaded = loaded(&format!("[scrollback]\nlines = {lines}\n"));
        assert_eq!(loaded.config.scrollback.lines, lines);
        assert_eq!(loaded.problems, []);
        assert_eq!(loaded.later, Vec::<String>::new());
    }
}

#[test]
fn a_file_that_does_not_say_keeps_ten_thousand_and_the_default_file_says_so() {
    for text in ["", "[scrollback]\n", "[font]\nsize = 12\n"] {
        let loaded = loaded(text);
        assert_eq!(loaded.config.scrollback.lines, 10_000, "{text:?}");
        assert_eq!(loaded.problems, [], "{text:?}");
    }
    assert_eq!(Config::default().scrollback.lines, 10_000);
    assert!(DEFAULT_FILE.contains("\n[scrollback]\n"));
    assert!(DEFAULT_FILE.contains("\nlines = 10000\n"));
    assert_eq!(loaded(DEFAULT_FILE).config.scrollback.lines, 10_000);
}

#[test]
fn more_lines_than_the_most_is_a_problem_and_ten_thousand_are_kept() {
    let loaded = loaded("[scrollback]\nlines = 10000001\n[font]\nsize = 12\n");
    assert_eq!(loaded.config.scrollback.lines, 10_000);
    assert_eq!(said(&loaded).len(), 1, "{:?}", said(&loaded));
    assert!(said(&loaded)[0].starts_with("[scrollback] lines = 10000001"));
    assert!((loaded.config.font.size - 12.0).abs() < f32::EPSILON);
}

use flux_config::{Config, CursorStyle, Loaded, read};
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

// The old Flux's two words.
#[test]
fn each_of_the_two_words_reads_as_its_own_style_whatever_its_capitals() {
    for (word, read_as) in [
        ("block", CursorStyle::Block),
        ("underline", CursorStyle::Underline),
        ("Underline", CursorStyle::Underline),
        ("BLOCK", CursorStyle::Block),
    ] {
        let loaded = loaded(&format!("[cursor]\nstyle = \"{word}\"\n"));
        assert_eq!(loaded.config.cursor.style, read_as, "{word}");
        assert_eq!(loaded.problems, [], "{word}");
        assert_eq!(loaded.later, Vec::<String>::new(), "{word}");
    }
}

#[test]
fn a_file_that_does_not_say_has_a_block_and_the_default_file_says_so() {
    for text in ["", "[cursor]\n", "[font]\nsize = 12\n"] {
        let loaded = loaded(text);
        assert_eq!(loaded.config.cursor.style, CursorStyle::Block, "{text:?}");
        assert_eq!(loaded.problems, [], "{text:?}");
    }
    assert_eq!(Config::default().cursor.style, CursorStyle::Block);
    assert!(DEFAULT_FILE.contains("\n[cursor]\n"));
    assert!(DEFAULT_FILE.contains("\nstyle = \"block\"\n"));
    assert_eq!(loaded(DEFAULT_FILE).config.cursor.style, CursorStyle::Block);
}

// A bar is a program's to ask for and no word of the settings: the
// old Flux reads this same file, and would refuse the word.
#[test]
fn a_word_that_is_neither_is_named_with_the_two_and_a_block_is_kept() {
    for word in ["bar", "beam", "hollow", ""] {
        let loaded = loaded(&format!(
            "[cursor]\nstyle = \"{word}\"\n[font]\nsize = 12\n"
        ));
        assert_eq!(
            said(&loaded),
            [format!(
                "[cursor] style = \"{word}\" is not one of \"block\", \"underline\"; \
                 keeping \"block\""
            )]
        );
        assert_eq!(loaded.config.cursor.style, CursorStyle::Block);
        assert!(
            (loaded.config.font.size - 12.0).abs() < f32::EPSILON,
            "the rest of the file still applies"
        );
    }
}

#[test]
fn a_number_is_not_a_word_and_is_named() {
    let loaded = loaded("[cursor]\nstyle = 2\n");
    assert_eq!(said(&loaded), ["[cursor] style must be text in quotes"]);
    assert_eq!(loaded.config.cursor.style, CursorStyle::Block);
}

#[test]
fn it_blinks_where_the_file_says_so_and_not_where_it_says_nothing() {
    assert!(
        !loaded("[cursor]\nstyle = \"underline\"\n")
            .config
            .cursor
            .blink
    );
    let loaded = loaded("[cursor]\nstyle = \"underline\"\nblink = true\n");
    assert_eq!(loaded.problems, []);
    assert_eq!(loaded.later, Vec::<String>::new());
    assert!(loaded.config.cursor.blink);
    assert_eq!(loaded.config.cursor.style, CursorStyle::Underline);
}

use flux_config::{Config, Loaded, OptionAsAlt, read};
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

#[test]
fn each_of_the_four_words_reads_as_its_own_value_whatever_its_capitals() {
    for (word, read_as) in [
        ("none", OptionAsAlt::Neither),
        ("left", OptionAsAlt::Left),
        ("right", OptionAsAlt::Right),
        ("both", OptionAsAlt::Both),
        ("Left", OptionAsAlt::Left),
        ("BOTH", OptionAsAlt::Both),
    ] {
        let loaded = loaded(&format!("[terminal]\noption_as_alt = \"{word}\"\n"));
        assert_eq!(loaded.config.terminal.option_as_alt, read_as, "{word}");
        assert_eq!(loaded.problems, [], "{word}");
        assert_eq!(loaded.later, Vec::<String>::new(), "{word}");
    }
}

#[test]
fn a_file_that_does_not_say_leaves_both_option_keys_typing_and_the_default_file_says_so() {
    for text in ["", "[terminal]\n", "[font]\nsize = 12\n"] {
        let loaded = loaded(text);
        assert_eq!(
            loaded.config.terminal.option_as_alt,
            OptionAsAlt::Neither,
            "{text:?}"
        );
        assert_eq!(loaded.problems, [], "{text:?}");
    }
    assert_eq!(
        Config::default().terminal.option_as_alt,
        OptionAsAlt::Neither
    );
    assert!(DEFAULT_FILE.contains("\noption_as_alt = \"none\"\n"));
    assert_eq!(
        loaded(DEFAULT_FILE).config.terminal.option_as_alt,
        OptionAsAlt::Neither
    );
}

#[test]
fn a_word_that_is_none_of_the_four_is_named_with_them_and_neither_option_is_alt() {
    for word in ["yes", "all", "only_left", ""] {
        let loaded = loaded(&format!(
            "[terminal]\noption_as_alt = \"{word}\"\n[font]\nsize = 12\n"
        ));
        assert_eq!(
            said(&loaded),
            [format!(
                "[terminal] option_as_alt = \"{word}\" is not one of \"none\", \"left\", \
                 \"right\", \"both\"; keeping \"none\""
            )]
        );
        assert_eq!(loaded.config.terminal.option_as_alt, OptionAsAlt::Neither);
        assert_eq!(loaded.config.font.size, 12.0, "the rest still applies");
    }
}

// Other terminals take true and false here. Flux has four words,
// and says so.
#[test]
fn true_is_not_a_word_and_is_named() {
    let loaded = loaded("[terminal]\noption_as_alt = true\n");
    assert_eq!(
        said(&loaded),
        ["[terminal] option_as_alt must be text in quotes"]
    );
    assert_eq!(loaded.config.terminal.option_as_alt, OptionAsAlt::Neither);
}

// `[terminal]` has another setting, which is on where the file does not
// say: a program in a pane may put text on the clipboard.
#[test]
fn programs_may_write_the_clipboard_until_the_file_says_not() {
    assert!(loaded("[terminal]\n").config.terminal.osc52_write);
    let loaded = loaded("[terminal]\nosc52_write = false\noption_as_alt = \"right\"\n");
    assert_eq!(loaded.problems, []);
    assert_eq!(loaded.later, Vec::<String>::new());
    assert!(!loaded.config.terminal.osc52_write);
    assert_eq!(loaded.config.terminal.option_as_alt, OptionAsAlt::Right);
}

use flux_config::{Config, Footer, Loaded, read};
use flux_testdir::Scratch;

const DEFAULT_FILE: &str = include_str!("../../default-config.toml");

fn loaded(text: &str) -> Loaded {
    let scratch = Scratch::for_this_test(&[("config.toml", text)]);
    read(&scratch.path().join("config.toml"))
        .unwrap_or_else(|error| panic!("{error}"))
        .unwrap_or_else(|| panic!("no file was read"))
}

#[test]
fn the_strip_is_shown_and_in_color_unless_the_file_says_otherwise() {
    let shown_in_color = Footer {
        show: true,
        muted: false,
    };
    for text in ["", "[footer]\n", DEFAULT_FILE] {
        let loaded = loaded(text);
        assert_eq!(loaded.config.footer, shown_in_color);
        assert_eq!(loaded.problems, []);
    }
    assert_eq!(Config::default().footer, shown_in_color);
    let loaded = loaded("[footer]\nshow = false\nmuted = true\n");
    assert_eq!(
        loaded.config.footer,
        Footer {
            show: false,
            muted: true
        }
    );
    assert_eq!(loaded.problems, []);
}

#[test]
fn a_muted_that_is_no_yes_or_no_is_said_and_the_strip_stays_in_color() {
    let loaded = loaded("[footer]\nmuted = \"gray\"\n");
    assert!(!loaded.config.footer.muted);
    assert_eq!(loaded.problems.len(), 1);
}

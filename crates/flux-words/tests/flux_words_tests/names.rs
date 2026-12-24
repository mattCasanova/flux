use flux_words::{Quote, Quotes, is_writable, written};

const fn within(quote: Quote) -> Quotes {
    Quotes {
        before: Quote::None,
        within: quote,
        after: Quote::None,
    }
}

#[test]
fn where_no_quote_is_open_a_backslash_is_before_all_a_shell_would_act_on() {
    for (name, text) in [
        ("My file.txt", "My\\ file.txt"),
        ("; rm -rf ~", "\\;\\ rm\\ -rf\\ \\~"),
        ("$(x)`b`", "\\$\\(x\\)\\`b\\`"),
        ("it's \"so\"", "it\\'s\\ \\\"so\\\""),
        ("a!b*c?[d]", "a\\!b\\*c\\?\\[d\\]"),
        ("#a=b^c{d,e}", "\\#a\\=b\\^c\\{d,e\\}"),
        ("back\\slash", "back\\\\slash"),
        ("a-dash_.,:@%+", "a-dash_.,:@%+"),
        ("日本語 é.txt", "日本語\\ é.txt"),
        // An accent of its own, as a Mac names a file.
        ("e\u{301}a", "e\u{301}a"),
        ("a🙂b…c", "a\\🙂b\\…c"),
    ] {
        assert_eq!(written(name, Quotes::default()), text, "{name:?}");
    }
}

#[test]
fn in_a_quote_a_name_is_written_as_that_quote_needs() {
    let name = "a$b\"c`d\\e'f!g h";
    for (quote, text) in [
        (Quote::Single, "'a$b\"c`d'\\\\'e'\\''f!g h'"),
        (Quote::Double, "\"a\\$b\\\"c\"\\`\"d\\\\e'f\"\\!\"g h\""),
        (Quote::Dollar, "$'a$b\"c`d\\\\e\\'f'\\!$'g h'"),
    ] {
        assert_eq!(written(name, within(quote)), text);
    }
}

#[test]
fn a_quote_that_is_open_is_not_opened_again_and_one_is_left_open_when_asked() {
    let all = |before, after| {
        written(
            "a b",
            Quotes {
                before,
                within: Quote::Double,
                after,
            },
        )
    };
    assert_eq!(all(Quote::Double, Quote::None), "a b\"");
    assert_eq!(all(Quote::None, Quote::Double), "\"a b");
    assert_eq!(all(Quote::Double, Quote::Double), "a b");
    assert_eq!(all(Quote::Double, Quote::Single), "a b\"'");
}

#[test]
fn a_name_that_would_act_as_a_key_cannot_be_written() {
    for name in [
        "",
        "a\nb",
        "a\tb",
        "a\rb",
        "a\x1b[201~",
        "\u{7}",
        "\x7f",
        "a\u{9b}b",
    ] {
        assert!(!is_writable(name), "{name:?}");
    }
    for name in [" ", "a b", "-", "~", "e\u{301}"] {
        assert!(is_writable(name), "{name:?}");
    }
}

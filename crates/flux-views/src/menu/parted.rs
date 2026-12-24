// A name's first characters, which are typed, and the rest: each is drawn by
// itself, the first in bold. An accent goes with its letter. A name with any
// letter of a script that is read from the right, or whose letters join, is the
// rest alone: in two parts they would be in another order, or come apart.
pub(super) fn parted(name: &str, typed: usize) -> (&str, &str) {
    if typed == 0 || name.chars().any(is_of_one_run) {
        return ("", name);
    }
    let mut after = name.char_indices().skip(typed);
    let end = after.find(|(_, character)| !goes_with_the_last(*character));
    name.split_at(end.map_or(name.len(), |(at, _)| at))
}

const fn goes_with_the_last(character: char) -> bool {
    matches!(
        character,
        // Accents, and those of Cyrillic.
        '\u{300}'..='\u{36f}'
            | '\u{483}'..='\u{489}'
            | '\u{1ab0}'..='\u{1aff}'
            | '\u{1dc0}'..='\u{1dff}'
            | '\u{20d0}'..='\u{20ff}'
            | '\u{fe20}'..='\u{fe2f}'
            // The vowel and the end of a Korean syllable.
            | '\u{1160}'..='\u{11ff}'
            // The two marks of kana.
            | '\u{3099}' | '\u{309a}'
            // Which form of a character, and which skin.
            | '\u{fe00}'..='\u{fe0f}'
            | '\u{1f3fb}'..='\u{1f3ff}'
    )
}

const fn is_of_one_run(character: char) -> bool {
    matches!(
        character,
        // Hebrew and Arabic, on to those of India, Thai and Burmese.
        '\u{590}'..='\u{109f}'
            // Khmer, Mongolian and more of the same.
            | '\u{1700}'..='\u{1aaf}'
            | '\u{1b00}'..='\u{1c7f}'
            | '\u{a800}'..='\u{a95f}'
            | '\u{a980}'..='\u{aaff}'
            | '\u{abc0}'..='\u{abff}'
            // Hebrew and Arabic again, as they are printed.
            | '\u{fb1d}'..='\u{fdff}'
            | '\u{fe70}'..='\u{fefe}'
            | '\u{10800}'..='\u{11fff}'
            | '\u{1e800}'..='\u{1efff}'
    )
}

#[cfg(test)]
mod tests {
    use super::parted;

    #[test]
    fn a_name_is_parted_after_a_whole_character_with_its_accents() {
        for (name, typed, parts) in [
            ("foo.rs", 2, ("fo", "o.rs")),
            ("foo", 0, ("", "foo")),
            ("foo", 9, ("foo", "")),
            ("re\u{301}sume", 2, ("re\u{301}", "sume")),
            ("re\u{323}\u{301}s", 2, ("re\u{323}\u{301}", "s")),
            ("r\u{e9}s", 2, ("r\u{e9}", "s")),
            (
                "\u{304b}\u{3099}\u{304d}",
                1,
                ("\u{304b}\u{3099}", "\u{304d}"),
            ),
            (
                "\u{1112}\u{1161}\u{11ab}a",
                1,
                ("\u{1112}\u{1161}\u{11ab}", "a"),
            ),
        ] {
            assert_eq!(parted(name, typed), parts, "{name:?} {typed}");
        }
    }

    #[test]
    fn a_name_that_is_read_from_the_right_or_whose_letters_join_is_in_one_part() {
        for name in [
            "\u{5e9}\u{5dc}\u{5d5}\u{5dd}.txt",
            "a-\u{645}\u{644}\u{641}",
            "\u{915}\u{94d}\u{937}",
        ] {
            assert_eq!(parted(name, 1), ("", name));
        }
    }
}

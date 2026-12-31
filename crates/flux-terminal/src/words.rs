use crate::constants::CUT;

// A program's own words, where Flux shows them beside its own: a line of
// what it is doing, a notice. They are trusted with nothing. What reorders
// or hides text is taken out, so that no program's words can pass for
// Flux's, or for other words than they are.

// Whether it is one line of plain text: no control character, and no line
// break of any kind.
pub(crate) fn is_a_plain_line(text: &str) -> bool {
    !text.chars().any(breaks_a_line)
}

// Without what draws nothing, and without the space around it.
pub(crate) fn shown(text: &str) -> String {
    let seen: String = text.chars().filter(|drawn| !is_unseen(*drawn)).collect();
    seen.trim().to_owned()
}

// As one line of plain text, whatever it holds, and no longer than so many
// characters: a break or a control character is a blank, and what is cut
// ends in a mark. For words a program may put any byte in.
pub(crate) fn as_a_plain_line(bytes: &[u8], most: usize) -> String {
    let text = String::from_utf8_lossy(bytes);
    let blanked: String = text
        .chars()
        .map(|drawn| if breaks_a_line(drawn) { ' ' } else { drawn })
        .collect();
    let line = shown(&blanked);
    if line.chars().count() <= most {
        return line;
    }
    let kept = line.chars().take(most.saturating_sub(1));
    kept.chain([CUT]).collect()
}

const fn breaks_a_line(character: char) -> bool {
    character.is_control() || matches!(character, '\u{2028}' | '\u{2029}')
}

// A character that draws nothing, or changes how those beside it are drawn
// or ordered: direction marks and overrides, zero-width and filler
// characters, variation selectors, tags. The old Flux's list.
const fn is_unseen(character: char) -> bool {
    matches!(
        character,
        '\u{00AD}'
            | '\u{034F}'
            | '\u{061C}'
            | '\u{115F}'..='\u{1160}'
            | '\u{17B4}'..='\u{17B5}'
            | '\u{180B}'..='\u{180F}'
            | '\u{200B}'..='\u{200F}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2060}'..='\u{206F}'
            | '\u{2800}'
            | '\u{3164}'
            | '\u{FE00}'..='\u{FE0F}'
            | '\u{FEFF}'
            | '\u{FFA0}'
            | '\u{FFF9}'..='\u{FFFB}'
            | '\u{1D173}'..='\u{1D17A}'
            | '\u{E0000}'..='\u{E0FFF}'
    )
}

#[cfg(test)]
mod tests {
    use super::{as_a_plain_line, is_a_plain_line, shown};

    #[test]
    fn words_of_any_bytes_are_one_plain_line_cut_with_a_mark() {
        let line = as_a_plain_line(b" build\r\ndone\x1b[31m \xff\xe2\x80\xae! ", 40);
        assert_eq!(line, "build  done [31m \u{fffd}!");
        assert_eq!(as_a_plain_line(b"abcdef", 6), "abcdef");
        assert_eq!(as_a_plain_line(b"abcdefg", 6), "abcde\u{2026}");
        assert_eq!(
            as_a_plain_line("\u{e9}\u{e9}\u{e9}".as_bytes(), 2),
            "\u{e9}\u{2026}"
        );
        assert_eq!(as_a_plain_line(b" \n\t ", 6), "");
    }

    #[test]
    fn what_hides_or_reorders_text_is_taken_out_and_a_break_is_no_plain_line() {
        assert_eq!(
            shown("  run\u{202e}ning\u{200b} tests\u{feff} "),
            "running tests"
        );
        assert_eq!(shown("\u{200b}"), "");
        assert!(is_a_plain_line("running tests \u{2014} 3 of 9"));
        for broken in [
            "a\nb",
            "a\x1b[31m",
            "a\u{2028}b",
            "a\u{2029}",
            "\x07",
            "a\u{9b}b",
        ] {
            assert!(!is_a_plain_line(broken), "{broken:?}");
        }
    }
}

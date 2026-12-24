use flux_words::{Part, Quote, TokenKind, tokens};

use crate::helpers::{said, split, typed, words};

#[test]
fn a_line_is_its_words_with_their_quotes_and_its_signs() {
    for (line, parts) in [
        ("", &[][..]),
        ("  ls  ", &["ls"]),
        (
            "git commit -m 'a b' --amend",
            &["git", "commit", "-m", "'a b'", "--amend"],
        ),
        (
            "a|b||c&&d;e&",
            &["a", "|", "b", "||", "c", "&&", "d", ";", "e", "&"],
        ),
        ("a |& b;;", &["a", "|&", "b", ";;"]),
        ("(cd x)", &["(", "cd", "x", ")"]),
        ("a\nb", &["a", "\n", "b"]),
        ("ls My\\ Do\\", &["ls", "My\\ Do\\"]),
        // Only a space, a tab and a line's end end a word.
        ("ls\ta\u{a0}b c\u{3000}d", &["ls", "a\u{a0}b", "c\u{3000}d"]),
        (
            "ls \"a\\\" b\" 'a b'c\\ d",
            &["ls", "\"a\\\" b\"", "'a b'c\\ d"],
        ),
        ("ls 'open; x", &["ls", "'open; x"]),
        ("ls \\\nsr s\\\nr", &["ls", "sr", "s\\\nr"]),
    ] {
        assert_eq!(split(line), parts, "{line:?}");
    }
}

#[test]
fn a_redirection_is_a_sign_with_its_number() {
    for (line, parts) in [
        ("make 2> err.log", &["make", "2>", "err.log"][..]),
        ("ls 2>&1 sr", &["ls", "2>&", "1", "sr"]),
        ("a>b<c>>d", &["a", ">", "b", "<", "c", ">>", "d"]),
        ("a &>all &>>more", &["a", "&>", "all", "&>>", "more"]),
        ("a >|b <>c <<<d", &["a", ">|", "b", "<>", "c", "<<<", "d"]),
        // Not a number: the word before.
        ("a2>b '2'>c", &["a2", ">", "b", "'2'", ">", "c"]),
        ("a >&2;b", &["a", ">&", "2", ";", "b"]),
    ] {
        assert_eq!(split(line), parts, "{line:?}");
    }
}

#[test]
fn a_comment_goes_to_its_lines_end_from_where_a_word_could_start() {
    for (line, parts) in [
        ("ls # c | 'd\npwd", &["ls", "# c | 'd", "\n", "pwd"][..]),
        ("ls a#b '#'c \\#d", &["ls", "a#b", "'#'c", "\\#d"]),
        ("ls;#x", &["ls", ";", "#x"]),
    ] {
        assert_eq!(split(line), parts, "{line:?}");
    }
}

#[test]
fn the_text_a_redirection_takes_is_no_words_and_ends_at_its_line() {
    for (line, parts) in [
        (
            "cat <<EOF >x\nit's\n EOF\nEOF\nls",
            &[
                "cat",
                "<<",
                "EOF",
                ">",
                "x",
                "\n",
                "it's\n EOF\nEOF",
                "\n",
                "ls",
            ][..],
        ),
        (
            "cat <<-'E F'\n\ta\n\tE F\nls",
            &["cat", "<<-", "'E F'", "\n", "\ta\n\tE F", "\n", "ls"],
        ),
        (
            "cat <<A <<B\na\nA\nb\nB\nls",
            &[
                "cat", "<<", "A", "<<", "B", "\n", "a\nA", "b\nB", "\n", "ls",
            ],
        ),
        (
            "cat <<A\nhalf 'typed",
            &["cat", "<<", "A", "\n", "half 'typed"],
        ),
        ("cat <<A", &["cat", "<<", "A"]),
    ] {
        assert_eq!(split(line), parts, "{line:?}");
    }
}

#[test]
#[expect(
    clippy::literal_string_with_formatting_args,
    reason = "`${A:-b}` is a shell's, and no format's"
)]
fn quoting_is_taken_off_as_a_shell_takes_it_off() {
    for (word, says) in [
        ("a\\ b", "a b"),
        ("'a\\b'", "a\\b"),
        ("\"a\\\\b\\c\"", "a\\b\\c"),
        ("\"\\$H\"\\$H'$H'", "$H$H$H"),
        ("a\\\nb\"c\\\nd\"", "abcd"),
        ("$'it\\'s'", "it's"),
        ("a$ $/ \"$\"", "a$|$/|$"),
        // Each `$` is one thing only the shell can say.
        ("$HOME/x${A:-b}y$1z$?", "$/x$y$z$"),
        ("$((1<<2))a", "$a"),
        ("x$(ls 'a)b' \"$(pwd)\")y", "x`y"),
        ("\"`date \"+%s\"`\"/", "`/"),
        ("<(sort a)", "`"),
    ] {
        assert_eq!(words(word).join("|"), says, "{word:?}");
    }
}

#[test]
fn a_command_inside_a_word_is_a_line_to_read_in_its_turn() {
    let line = "echo \"$(ls 'a b' | wc)\"/x";
    let read = tokens(line);
    let TokenKind::Word(word) = &read[1].kind else {
        panic!("{read:?}");
    };
    assert_eq!(said(&word.pieces), "`/x");
    let Part::Command(inside) = &word.pieces[0].part else {
        panic!("{word:?}");
    };
    let inside = line.get(inside.clone()).expect("a part of the line");
    assert_eq!(split(inside), ["ls", "'a b'", "|", "wc"]);
}

#[test]
fn the_quote_a_line_leaves_open_is_said_by_its_last_word() {
    for (line, open) in [
        ("a 'b", Quote::Single),
        ("a \"b", Quote::Double),
        ("a $'b", Quote::Dollar),
        ("a \"b$(c 'd", Quote::Double),
        ("a 'b' ", Quote::None),
    ] {
        let read = tokens(line);
        let TokenKind::Word(word) = &read.last().expect("a word").kind else {
            panic!("{read:?}");
        };
        assert_eq!(word.open, open, "{line:?}");
    }
}

// Every part is in its place, none over another, whatever is typed.
#[test]
fn whatever_is_typed_its_parts_are_in_order_and_whole() {
    let parts = [
        "a", " ", "'", "\"", "\\", "$", "(", ")", "`", "{", "}", "<", ">", "&", "|", ";", "\n",
        "#", "=", "é", "1", "<<", "[", "\t", "~", "/",
    ];
    let mut next = crate::helpers::numbers(0x9e37_79b9_7f4a_7c15);
    for _ in 0..20_000_u32 {
        let count = next(12);
        let line: String = (0..count).map(|_| parts[next(parts.len())]).collect();
        let mut ended = 0;
        for token in tokens(&line) {
            assert!(token.at.start >= ended, "{line:?}: {token:?}");
            ended = token.at.end;
            let _whole = typed(&line, &token);
            if let TokenKind::Word(word) = token.kind {
                let mut piece_ended = token.at.start;
                for piece in word.pieces {
                    assert!(piece.at.start >= piece_ended, "{line:?}: {piece:?}");
                    piece_ended = piece.at.end;
                }
                assert!(piece_ended <= ended, "{line:?}");
            }
        }
        assert!(ended <= line.len(), "{line:?}");
        for caret in (0..=line.len()).filter(|&at| line.is_char_boundary(at)) {
            let _read = flux_words::at_caret(&line, caret);
        }
    }
}

// Were each level to call itself, this would end the test's thread.
#[test]
fn a_line_that_goes_very_deep_is_read_all_the_same() {
    for opens in ["$(", "(", "`", "\"$(", "${", "$((", "<(", "a=(", "<<a "] {
        let line = opens.repeat(64 * 1024 / opens.len());
        assert!(!tokens(&line).is_empty(), "{opens:?}");
        let _read = flux_words::at_caret(&line, line.len());
        let _middle = flux_words::at_caret(&line, 0);
    }
}

#[test]
fn nothing_typed_is_printed() {
    let printed = format!("{:?}", tokens("secret 'word'"));
    assert!(
        !printed.contains("'s'") && !printed.contains('"'),
        "{printed}"
    );
    assert!(
        !printed.contains("secret") && !printed.contains("word"),
        "{printed}"
    );
}

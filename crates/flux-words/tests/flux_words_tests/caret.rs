use flux_testlog::logged;
use flux_words::{AtCaret, Quote, Role, TokenKind, at_caret};

use crate::helpers::said;

// The caret is at the bar.
fn at(marked: &str) -> Option<AtCaret> {
    let (before, after) = marked.split_once('|')?;
    at_caret(&format!("{before}{after}"), before.len())
}

fn command(at: &AtCaret) -> Option<String> {
    let words = at
        .before
        .iter()
        .rev()
        .filter_map(|token| match &token.kind {
            TokenKind::Word(word) => Some(word),
            _ => None,
        });
    let command = words.into_iter().find(|word| word.role == Role::Command);
    command.map(|word| said(&word.pieces))
}

#[test]
fn it_is_in_the_command_it_is_typed_after() {
    for (line, name, starts) in [
        ("cd /tmp; ls fo|", "ls", 12),
        ("echo hi | cat fo", "cat", 14),
        ("(cd sr", "cd", 4),
        ("echo $(ls sr", "ls", 10),
        ("echo \"$(ls sr", "ls", 11),
        ("echo hi\nls sr", "ls", 11),
        ("ls 2>&1 sr", "ls", 8),
        ("echo 'a; ls' fo", "echo", 13),
        ("echo a\\; ls fo", "echo", 12),
        ("echo $(date); ls sr", "ls", 17),
        ("echo $(ls a) fo", "echo", 13),
        ("ls `pwd`/fo", "ls", 3),
        ("(cd /tmp)ls sr", "ls", 12),
        ("ls a(cd sr", "cd", 8),
        ("ls s\\\nr", "ls", 3),
        ("ls x ", "ls", 5),
        ("ls\ta b", "ls", 5),
        ("sudo ls ", "ls", 8),
    ] {
        let line = line.trim_end_matches('|');
        let read = at_caret(line, line.len()).expect("a word");
        assert_eq!(command(&read).as_deref(), Some(name), "{line:?}");
        assert_eq!(read.starts, starts, "{line:?}");
        assert_eq!(read.word.role, Role::Argument, "{line:?}");
    }
}

// In each a name put at the bar might be read as more than a name, by zsh at
// a prompt or by any shell, or change how what is after it is read.
#[test]
fn where_it_is_not_sure_how_a_name_would_be_read_there_is_no_word() {
    for line in [
        // One layer of backslashes goes first, however deep it is.
        "echo `cat fo|`",
        "echo `cat fo|",
        "echo \"`cat fo|`\"",
        "echo $(a `b $(c fo|)`)",
        // Inside of something.
        "ls fo\\|;cmd",
        "ls fo\\|",
        "ls ..\\|;cmd",
        "ls \"a\\|$(cmd)\"",
        "ls \"a\\|\"",
        "ls >|>x",
        "ls a&|&b",
        "ls 2>|&1",
        "ls $|HOME",
        "ls $HO|ME",
        "ls ${HO|ME}",
        "ls $|(cmd)",
        "ls <|(cmd)",
        "cat <|<E",
        // Zsh takes a comment's quotes for quotes.
        "ls # x|",
        "ls # it's\nls |",
        "ls $(a # b\n) |",
        "ls #|",
        "ls |# x",
        "ls |\\\n# x",
        // Where such a text ends is told in more ways than one.
        "cat <<E\n|",
        "cat <<E\nab|\nE",
        "cat <<E\nE\nls |",
        "ls $(cat <<E) |",
        // An old command in the place of what is typed.
        "ls !x |",
        "ls \"a!b|",
        "ls a !\" |",
        "ls ${!x} |",
        "^a^b |",
        "ls\n^a^b |",
        // Brackets that do not say where they end.
        "ls ${a:-\"}\"} |",
        "ls ${a:-${b}} |",
        "ls ${a |",
        "ls $((1+$(b))) $(( 'a )) |",
        "ls $((a); b) |",
        "ls $((1 |",
        "ls $[1] |",
        "ls $(case x in a) b;; esac) |",
        // Joined on to a sign, or in front of what has the same place.
        "ls 2|>x",
        "ls |>x",
        "ls a|(b)",
        "ls > | x",
        "ls >| \\\n x",
        // A quote that takes in all that follows.
        "ls \"fo| ;cmd",
        "ls 'a| b",
    ] {
        assert_eq!(at(line), None, "{line:?}");
    }
}

#[test]
#[expect(
    clippy::literal_string_with_formatting_args,
    reason = "`${a:-b}` is a shell's, and no format's"
)]
fn and_wherever_it_is_sure_there_is_one() {
    for line in [
        "ls '# x|",
        "ls a#b |",
        "ls `it's` |",
        "ls `a'b` c'd` fo|'",
        "ls ! x != a\\!b 'a!b' |",
        "ls ${HOME} ${a:-b} $((1<<2)) $x |",
        "((a<<2)); ls |",
        "ls > | && b",
        "ls > |; b",
        "ls >|x",
        "ls | && b",
        "ls \"$(ls 'a |')\"",
        "ls \\\n|",
        "ls fo| # x",
        "ls fo|\n# it's",
        "echo \"$(cat \"fo|",
    ] {
        assert!(at(line).is_some(), "{line:?}");
    }
}

#[test]
fn what_is_left_of_the_word_is_read_on_from_the_quote_open_at_the_caret() {
    for (line, typed, open, rest) in [
        ("ls fo|o.txt -l", "fo", Quote::None, "o.txt"),
        ("ls |foo", "", Quote::None, "foo"),
        ("ls | foo", "", Quote::None, ""),
        ("ls \"a| b\" -l", "a", Quote::Double, " b"),
        ("ls \"a|\"'b;'\\ c;d", "a", Quote::Double, "b; c"),
        ("ls a|$(b c)d", "a", Quote::None, "`d"),
        ("ls a|`b c`d", "a", Quote::None, "`d"),
        ("ls $(cat a|b) c", "a", Quote::None, "b"),
        ("ls a|b\\\nc", "a", Quote::None, "bc"),
        ("ls a|$(b", "a", Quote::None, "`"),
        ("ls 'a|", "a", Quote::Single, ""),
    ] {
        let read = at(line).expect("a word");
        assert_eq!(said(&read.word.pieces), typed, "{line:?}");
        assert_eq!(read.word.open, open, "{line:?}");
        assert_eq!(said(&read.rest), rest, "{line:?}");
    }
}

#[test]
fn a_caret_that_is_in_no_place_of_the_line_is_logged_and_is_in_no_word() {
    for caret in [4, 99] {
        let (read, lines) = logged(|| at_caret("cd \u{e9}", caret));
        assert_eq!(read, None);
        assert_eq!(lines.len(), 1, "{lines:?}");
    }
}

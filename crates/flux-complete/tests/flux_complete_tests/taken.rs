// What a name taken makes of the line. The bar is the caret, before and
// after.

use flux_complete::Kind;
use flux_words::{Quote, Quotes, TokenKind, literal, tokens, written};

use crate::helpers::{
    LINK_TO_A_FOLDER, after, answer, at, found, line, numbers, offered, one, tabbed,
};

fn alone(marked: &str, name: &str) -> String {
    let line = tabbed(marked, &found(&[name]));
    line.unwrap_or_else(|| panic!("{name:?} is offered for {marked:?}"))
}

#[test]
fn one_that_fits_alone_is_filled_in() {
    for (typed, name, line) in [
        ("ls src", "src_notes", "ls src_notes|"),
        ("cat ", "a", "cat a|"),
        ("ls sub/i", "inner/", "ls sub/inner/|"),
        // The name is written as the disk has it.
        ("cd ONE", "one/", "cd one/|"),
        ("ls ~/D", "Docs/", "ls ~/Docs/|"),
        ("make >o", "out", "make >out|"),
    ] {
        assert_eq!(alone(typed, name), line, "{typed:?}");
    }
    assert_eq!(tabbed("ls x", &found(&["a", "b"])), None);
}

#[test]
fn a_name_is_written_in_the_quote_that_is_open() {
    for (typed, name, line) in [
        ("cat My", "My file.txt", "cat My\\ file.txt|"),
        ("cat \"My f", "My file.txt", "cat \"My file.txt\"|"),
        ("cat 'My f", "My file.txt", "cat 'My file.txt'|"),
        ("cat $'My f", "My file.txt", "cat $'My file.txt'|"),
        ("cat ", "$(x)", "cat \\$\\(x\\)|"),
        ("cat \"a", "a$b\"c", "cat \"a\\$b\\\"c\"|"),
        ("cat 'it", "it's", "cat 'it'\\''s'|"),
        ("cat \"a", "a!b", "cat \"a\"\\!\"b\"|"),
        ("cat ", "~x", "cat \\~x|"),
        // What was typed of the name is written afresh with the rest.
        ("cat My\\ f", "My file.txt", "cat My\\ file.txt|"),
        ("cat M\"y f", "My file.txt", "cat \"My file.txt\"|"),
        ("echo \"$(cat \"M", "My f", "echo \"$(cat \"My f\"|"),
    ] {
        assert_eq!(alone(typed, name), line, "{typed:?}");
    }
}

#[test]
fn a_folder_leaves_the_quote_open_and_what_was_typed_before_it_as_it_was() {
    for (typed, name, line) in [
        ("ls My\\ Do", "My Docs/", "ls My\\ Docs/|"),
        ("ls \"My Do", "My Docs/", "ls \"My Docs/|"),
        ("ls 'My Docs/i", "in ner/", "ls 'My Docs/in ner/|"),
        ("ls \"My Docs/a", "a file", "ls \"My Docs/a file\"|"),
        ("ls 'My Docs'/a", "a file", "ls 'My Docs'/a\\ file|"),
        ("ls M'y D'ocs/a", "a file", "ls M'y D'ocs/a\\ file|"),
        ("ls My\\ Docs\\/i", "in ner/", "ls My\\ Docs\\/in\\ ner/|"),
        ("ls 'My Docs/'i", "in ner/", "ls 'My Docs/in ner/'|"),
        ("ls \"My Docs/\"i", "in ner/", "ls \"My Docs/in ner/\"|"),
    ] {
        assert_eq!(alone(typed, name), line, "{typed:?}");
    }
}

#[test]
fn a_name_that_would_be_read_as_an_option_is_said_to_be_in_this_folder() {
    for (typed, line) in [
        ("rm -", "rm ./-rf|"),
        ("rm \"-", "rm \"./-rf\"|"),
        ("rm '-", "rm './-rf'|"),
        ("rm sub/", "rm sub/-rf|"),
        ("rm ./-", "rm ./-rf|"),
    ] {
        assert_eq!(alone(typed, "-rf"), line, "{typed:?}");
    }
    // `vim +cmd` runs it.
    assert_eq!(alone("vim ", "+!cmd"), "vim ./+\\!cmd|");
    assert_eq!(alone("vim +", "+x"), "vim ./+x|");
    assert_eq!(alone("vim 'a/'", "+x"), "vim 'a/+x'|");
}

#[test]
fn a_link_to_a_folder_has_a_slash_only_where_a_folder_is_all_that_will_do() {
    let to_a_folder = [one("link", LINK_TO_A_FOLDER)];
    assert_eq!(tabbed("cd li", &to_a_folder).as_deref(), Some("cd link/|"));
    for command in ["rm", "cp", "ls", "mv"] {
        let line = tabbed(&format!("{command} li"), &to_a_folder);
        assert_eq!(line, Some(format!("{command} link|")));
        assert_eq!(offered(&format!("{command} li"), &to_a_folder), ["link"]);
    }
}

#[test]
fn a_folders_name_typed_in_full_is_given_its_slash_and_nothing_is_looked_up() {
    for (typed, line) in [
        ("cd ~", "cd ~/|"),
        ("ls ..", "ls ../|"),
        ("ls ../..", "ls ../../|"),
        ("ls \"..", "ls \"../|"),
        ("ls \"..|\"", "ls \"../|\""),
        ("ls ..|/x", "ls ../|x"),
        ("ls \"..|\"/x", "ls \"../\"|x"),
        ("ls ~|/x", "ls ~/|x"),
    ] {
        assert_eq!(at(typed).look(), &flux_complete::Look::Nowhere);
        assert_eq!(tabbed(typed, &[]).as_deref(), Some(line), "{typed:?}");
    }
}

#[test]
fn of_several_the_most_they_all_begin_with_is_filled_in() {
    let names = found(&["Documents/", "Docs/", "Do it"]);
    assert_eq!(tabbed("ls d", &names).as_deref(), Some("ls Do|"));
    assert_eq!(tabbed("ls Doc", &names[..2]), None, "there is no more");
    assert_eq!(tabbed("ls \"d", &names).as_deref(), Some("ls \"Do|"));
    assert_eq!(tabbed("ls ", &found(&["a", "b"])), None);
    let blanks = found(&["a b1", "a b2"]);
    assert_eq!(tabbed("ls a", &blanks).as_deref(), Some("ls a\\ b|"));
    assert_eq!(tabbed("ls 'a", &blanks).as_deref(), Some("ls 'a b|"));
    assert_eq!(tabbed("ls 'x/'a", &blanks).as_deref(), Some("ls 'x/a b'|"));
    let dashes = found(&["-ab", "-ac"]);
    assert_eq!(tabbed("rm ", &dashes).as_deref(), Some("rm ./-a|"));
    // Where their capitals differ, what is typed stays.
    assert_eq!(tabbed("ls do", &found(&["docs", "Documents"])), None);
    let accents = found(&["e\u{301}a", "e\u{301}b"]);
    assert_eq!(tabbed("ls \u{e9}", &accents), None);
}

#[test]
fn any_of_them_can_be_taken() {
    let names = found(&["src/", "src-old/", "src.rs"]);
    let asked = at("ls src");
    let found = answer(&asked, &names);
    let lines: Vec<String> = asked
        .fits(&found)
        .expect("it was found for this")
        .those
        .into_iter()
        .map(|fits| after("ls src", &asked.takes(fits)))
        .collect();
    assert_eq!(lines, ["ls src/|", "ls src-old/|", "ls src.rs|"]);
    assert_eq!(line("ls s|rc").1, 4);
}

// By the reader that `flux-words` checks against the shells themselves: the
// word is the name and what is past it, and the words after it are the same.
#[test]
fn whatever_the_name_and_the_quote_the_line_reads_as_it_should() {
    const PARTS: [&str; 25] = [
        " ", "'", "\"", "$", "`", "\\", "!", "*", "~", "#", ";", "&", "(", ")", "<", "=", "{", "-",
        "+", ".", "a", "7", "é", "e\u{301}", "$HOME",
    ];
    let mut next = numbers(0x2545_f491_4f6c_dd1d);
    for _ in 0..20_000_u32 {
        let count = next(6) + 1;
        let name: String = (0..count).map(|_| PARTS[next(PARTS.len())]).collect();
        // Neither of the two is the name of an entry.
        if name.chars().all(|character| character == '.') {
            continue;
        }
        let quote = [Quote::None, Quote::Single, Quote::Double, Quote::Dollar][next(4)];
        let typed: String = name.chars().take(next(4)).collect();
        if typed == ".." {
            continue;
        }
        let folder = ["", "in dir/"][next(2)];
        let left_open = Quotes {
            before: Quote::None,
            within: quote,
            after: quote,
        };
        let before = format!("ls {}", written(&format!("{folder}{typed}"), left_open));
        let past = ["", "Z"][next(2)];
        let marked = format!("{before}|{past}{} tail 'x y'", quote.closes());
        let is_a_folder = next(3) == 0;
        let kind = if is_a_folder {
            Kind::Folder
        } else {
            Kind::File
        };
        let edit = at(&marked).takes(&one(&name, kind));
        let line = after(&marked, &edit).replacen('|', "", 1);
        let guard = if folder.is_empty() && name.starts_with(['-', '+']) {
            "./"
        } else {
            ""
        };
        let slash = if is_a_folder { "/" } else { "" };
        let whole = format!("{guard}{folder}{name}{slash}{past}");
        let read: Vec<Option<String>> = tokens(&line)
            .iter()
            .filter_map(|token| match &token.kind {
                TokenKind::Word(word) => Some(literal(&word.pieces)),
                _ => None,
            })
            .collect();
        let wanted = ["ls", &whole, "tail", "x y"].map(|word| Some(word.to_owned()));
        assert_eq!(read, wanted, "{marked:?} became {line:?}");
    }
}

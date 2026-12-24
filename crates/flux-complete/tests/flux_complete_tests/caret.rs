// The caret in the middle of a word: what is past it is not written twice,
// and what stays is read as it was.

use crate::helpers::{found, tabbed};

fn each(cases: &[(&str, &str, &str)]) {
    for &(typed, name, line) in cases {
        let tabbed = tabbed(typed, &found(&[name]));
        assert_eq!(tabbed.as_deref(), Some(line), "{typed:?}");
    }
}

#[test]
fn what_is_typed_of_the_name_past_the_caret_is_not_written_twice() {
    each(&[
        ("ls fo|o.txt", "foo.txt", "ls foo.txt|"),
        ("ls fo|.txt", "foo.txt", "ls foo.txt|"),
        ("ls fo|o.txt -l", "foo.txt", "ls foo.txt| -l"),
        ("ls fo|O.TXT", "foo.txt", "ls foo.txt|"),
        ("ls a|\\ b", "a b", "ls a\\ b|"),
        ("ls |foo.txt", "foo.txt", "ls foo.txt|"),
        ("ls \"a |\"", "a b", "ls \"a b\"|"),
        ("ls 'a |' -l", "a b", "ls 'a b'| -l"),
        ("ls \"fo|o.txt\"", "foo.txt", "ls \"foo.txt\"|"),
        ("ls 'a| b'", "a b", "ls 'a b'|"),
        ("ls fo|\"o.txt\"", "foo.txt", "ls foo.txt|"),
        ("echo $(cat fo|o) x", "foo", "echo $(cat foo|) x"),
    ]);
}

#[test]
fn a_folder_typed_in_the_middle_of_a_path_keeps_the_path_after_it() {
    each(&[
        ("ls sr|/main.rs", "src/", "ls src/|main.rs"),
        ("ls s|rc/main.rs", "src/", "ls src/|main.rs"),
        ("ls \"my |\"", "my dir/", "ls \"my dir/|\""),
        ("ls \"my |dir\"/x", "my dir/", "ls \"my dir/\"|x"),
        ("ls 'my |dir/x y'", "my dir/", "ls 'my dir/|x y'"),
        ("ls m|y' dir/x y'", "my dir/", "ls my\\ dir/'|x y'"),
        // No folder is there, so the slash is left.
        ("ls fo|/x", "foo", "ls foo|/x"),
    ]);
}

#[test]
fn what_is_past_the_caret_and_none_of_the_name_stays_and_is_read_as_it_was() {
    each(&[
        ("ls fo|x", "foo.txt", "ls foo.txt|x"),
        ("ls fo| bar", "foo.txt", "ls foo.txt| bar"),
        // The old Flux closed the quote here, and so opened another.
        ("ls \"fo|x\"", "foo.txt", "ls \"foo.txt|x\""),
        ("ls fo|$X", "foo.txt", "ls foo.txt|$X"),
        ("ls m|y", "mdir/", "ls mdir/|y"),
    ]);
}

#[test]
fn the_start_several_share_is_not_put_before_the_rest_of_one_of_them() {
    let names = found(&["foo.txt", "foobar"]);
    assert_eq!(tabbed("ls f|oo.txt", &names), None);
    assert_eq!(tabbed("ls \"f|\"", &names).as_deref(), Some("ls \"foo|\""));
    assert_eq!(tabbed("ls f|/x", &names).as_deref(), Some("ls foo|/x"));
}

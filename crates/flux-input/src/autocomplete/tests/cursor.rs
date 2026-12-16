//! Tests of Tab with the cursor inside a word: what follows the
//! cursor is not written twice.

use super::typed::taken_at;
use super::*;

/// The line after Tab with the cursor at `|` in `marked`, typed in
/// `dir`, when one entry is offered.
fn completed_at(dir: &Path, marked: &str) -> String {
    let cursor = marked.find('|').expect("a `|` marks the cursor");
    let line = marked.replacen('|', "", 1);
    let word = Autocomplete::should_trigger(&line, cursor).expect("a word to complete");
    let mut ac = Autocomplete::default();
    ac.trigger(Some(dir), &word).unwrap();
    assert_eq!(
        ac.visible_len(),
        1,
        "{marked:?}: {:?}",
        ac.visible_candidates()
    );
    taken_at(&ac, &line, cursor)
}

/// When what is written ends with what follows the cursor in the
/// word, that is replaced with the rest: the end of a name is not
/// written twice, nor a quote that is already closed.
#[test]
fn what_follows_the_cursor_is_not_written_twice() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("foo.txt"), "").unwrap();
    fs::write(dir.path().join("a b"), "").unwrap();
    fs::create_dir(dir.path().join("my dir")).unwrap();
    let cases = [
        ("ls fo|o.txt", "ls foo.txt"),
        ("ls fo|.txt", "ls foo.txt"),
        ("ls fo|o.txt -l", "ls foo.txt -l"),
        ("ls \"a |\"", "ls \"a b\""),
        ("ls 'a |'", "ls 'a b'"),
        ("ls \"a |\" -l", "ls \"a b\" -l"),
        ("ls \"fo|o.txt\"", "ls \"foo.txt\""),
        ("ls 'a| b'", "ls 'a b'"),
        ("ls a|\\ b", "ls a\\ b"),
        // A folder leaves its quote open; one closed after the
        // cursor stays where it is, after the slash.
        ("ls \"my |\"", "ls \"my dir/\""),
        // What follows is not the end of what is written: it stays.
        ("ls fo|x", "ls foo.txtx"),
        ("ls fo| bar", "ls foo.txt bar"),
    ];
    for (marked, wanted) in cases {
        assert_eq!(completed_at(dir.path(), marked), wanted, "{marked:?}");
    }
}

//! Tests of names that start with a dot, of a list longer than a
//! menu, and of `~name`.

use super::*;

/// A folder holding `.git/`, `.env`, `src/`, `a.txt` and
/// `sub/.cache/`.
fn tree() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    for folder in [".git", "src", "sub/.cache", "sub/seen"] {
        fs::create_dir_all(dir.path().join(folder)).unwrap();
    }
    for file in [".env", "a.txt"] {
        fs::write(dir.path().join(file), "").unwrap();
    }
    dir
}

/// The names on offer after Tab at the end of `line`, typed in
/// `dir`, with hidden names shown or not.
fn offered(dir: &Path, line: &str, show_hidden: bool) -> (Autocomplete, Vec<String>) {
    let word = Autocomplete::should_trigger(line, line.len()).expect("a word to complete");
    let mut ac = Autocomplete::default();
    ac.set_show_hidden(show_hidden);
    ac.trigger(Some(dir), &word).unwrap();
    let names = names(&ac);
    (ac, names)
}

fn names(ac: &Autocomplete) -> Vec<String> {
    ac.visible_candidates()
        .iter()
        .map(|entry| entry.name.clone())
        .collect()
}

/// With nothing typed of a name, the setting decides whether hidden
/// names are offered; when they are, they come after the others.
#[test]
fn the_setting_decides_hidden_names_when_no_dot_is_typed() {
    let dir = tree();
    let (_, shown) = offered(dir.path(), "ls ", true);
    assert_eq!(shown, ["src", "sub", "a.txt", ".git", ".env"]);
    let (_, not_shown) = offered(dir.path(), "ls ", false);
    assert_eq!(not_shown, ["src", "sub", "a.txt"]);
    // `cd` is offered folders only, hidden ones last.
    let (_, folders) = offered(dir.path(), "cd ", true);
    assert_eq!(folders, ["src", "sub", ".git"]);
    let (_, inside) = offered(dir.path(), "ls sub/", true);
    assert_eq!(inside, ["seen", ".cache"]);
}

/// A dot typed asks for hidden names, whatever the setting says; `.`
/// and `..` themselves are never among them.
#[test]
fn a_dot_typed_always_offers_hidden_names() {
    let dir = tree();
    for show_hidden in [true, false] {
        let (ac, all) = offered(dir.path(), "ls .", show_hidden);
        assert_eq!(all, [".git", ".env"], "shown: {show_hidden}");
        assert_eq!(ac.commit("ls .", 4), Some((3, ".git/".to_string())));
        let (_, one) = offered(dir.path(), "cat .e", show_hidden);
        assert_eq!(one, [".env"]);
        let (ac, inside) = offered(dir.path(), "ls sub/.", show_hidden);
        assert_eq!(inside, [".cache"]);
        assert_eq!(
            ac.commit("ls sub/.", 8),
            Some((3, "sub/.cache/".to_string()))
        );
    }
    // `..` is the folder above, whose entries are offered after it.
    let (ac, above) = offered(&dir.path().join("sub"), "ls ..", false);
    assert_eq!(above, ["src", "sub", "a.txt"]);
    assert_eq!(ac.commit("ls ..", 5), Some((3, "../src/".to_string())));
}

/// A dot typed after the menu is up brings the hidden names in, and
/// taking it back takes them out again.
#[test]
fn typing_a_dot_in_an_open_menu_offers_hidden_names() {
    let dir = tree();
    let (mut ac, _) = offered(dir.path(), "ls ", false);
    assert!(ac.update_filter("ls .", 4));
    assert_eq!(names(&ac), [".git", ".env"]);
    assert!(ac.update_filter("ls ", 3));
    assert_eq!(names(&ac), ["src", "sub", "a.txt"]);
}

/// Every match can be stood on, however many there are: the choice
/// stops at the last of them, and cycling wraps from the last to the
/// first and back.
#[test]
fn every_match_of_a_long_list_can_be_reached() {
    let dir = tempfile::tempdir().unwrap();
    for i in 0..30 {
        fs::write(dir.path().join(format!("f{i:02}")), "").unwrap();
    }
    let (mut ac, all) = offered(dir.path(), "ls ", true);
    assert_eq!(all.len(), 30);
    assert_eq!(ac.visible_len(), 30);
    for _ in 0..40 {
        ac.select_next();
    }
    assert_eq!(ac.selected_index(), 29, "stops at the last");
    assert_eq!(ac.commit("ls ", 3), Some((3, "f29".to_string())));
    ac.cycle_next();
    assert_eq!(ac.selected_index(), 0, "wraps to the first");
    ac.cycle_prev();
    assert_eq!(ac.selected_index(), 29, "and back to the last");
    assert!(ac.select(17));
    assert_eq!(ac.commit("ls ", 3), Some((3, "f17".to_string())));
    assert!(!ac.select(30), "past the last");
    // Narrowing keeps the choice on a row that is left.
    assert!(ac.update_filter("ls f0", 5));
    assert_eq!((ac.visible_len(), ac.selected_index()), (10, 9));
}

/// Only `~` alone and `~/…` are the home folder. `~name` is another
/// user's, which Flux does not look up: nothing is offered, and
/// nothing typed is replaced, even if a folder is named so.
#[test]
fn a_tilde_and_a_name_is_not_the_home_folder() {
    let home = dirs::home_dir().expect("the tests run as a user with a home folder");
    let home = home.to_string_lossy();
    let filled = |typed: &str| crate::autocomplete::listing::expand_shell_vars(typed, &|_| None);
    assert_eq!(filled("~"), home);
    assert_eq!(filled("~/x"), format!("{home}/x"));
    assert_eq!(filled("~flux/x"), "~flux/x");
    assert_eq!(filled("~flux"), "~flux");

    let dir = tree();
    fs::create_dir_all(dir.path().join("~flux/inner")).unwrap();
    for line in ["ls ~flux/", "ls ~flux", "ls ~flux/in", "ls ~fl"] {
        let (ac, none) = offered(dir.path(), line, true);
        assert_eq!(none, [""; 0], "{line:?}");
        assert!(!ac.active());
        assert_eq!(ac.commit(line, line.len()), None);
    }
}

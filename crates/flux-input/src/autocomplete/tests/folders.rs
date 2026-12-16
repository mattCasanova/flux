//! Tests of a folder typed in full: Tab gives it its slash and does
//! not go inside, as a shell's does.

use super::typed::{names, tab, taken};
use super::*;

/// `src/` and `src-old/`, `one/only/`, `a/` (empty), `nodirs/file`,
/// and (on unix) `link`, a link to `one`.
fn tree() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    for folder in ["src", "src-old", "one/only", "a", "nodirs"] {
        fs::create_dir_all(dir.path().join(folder)).unwrap();
    }
    fs::write(dir.path().join("nodirs/file"), "").unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(dir.path().join("one"), dir.path().join("link")).unwrap();
    dir
}

/// The line after Tab at its end and taking the first entry offered,
/// and how many were offered.
fn tabbed(dir: &Path, line: &str) -> (String, usize) {
    let ac = tab(Some(dir), line, "").unwrap();
    assert!(ac.active(), "{line:?} offers nothing");
    (taken(&ac, line), ac.visible_len())
}

/// A name that is a folder is matched like any other: every entry
/// that starts with it is offered, the folder itself among them.
#[test]
fn a_folder_s_name_is_a_start_to_match_like_any_other() {
    let dir = tree();
    let ac = tab(Some(dir.path()), "cd src", "").unwrap();
    assert_eq!(names(&ac), ["src", "src-old"]);
    assert_eq!(ac.listed(), dir.path());
}

/// A folder typed in full that is the only match gets its slash, and
/// Tab does not go inside it: not into its one entry, and it is not
/// dead because the folder has no folders, or nothing, in it.
#[test]
fn one_tab_gives_a_folder_its_slash_and_goes_no_further() {
    let dir = tree();
    let cases = [
        ("cd one", "cd one/"),
        ("ls nodirs", "ls nodirs/"),
        ("cd nodirs", "cd nodirs/"),
        ("cd a", "cd a/"),
        ("cd src-old", "cd src-old/"),
        ("cd one/only", "cd one/only/"),
        // The name is written as the folder lists it.
        ("cd ONE", "cd one/"),
        ("ls ..", "ls ../"),
    ];
    for (line, wanted) in cases {
        assert_eq!(
            tabbed(dir.path(), line),
            (wanted.to_string(), 1),
            "{line:?}"
        );
    }
    let whole = format!("ls {}/one", dir.path().display());
    assert_eq!(tabbed(Path::new("/"), &whole), (format!("{whole}/"), 1));
    // The second Tab, after the slash, lists inside.
    let ac = tab(Some(dir.path()), "cd one/", "").unwrap();
    assert_eq!(names(&ac), ["only"]);
    assert!(!tab(Some(dir.path()), "cd a/", "").unwrap().active());
    assert!(!tab(Some(dir.path()), "cd nodirs/", "").unwrap().active());
}

/// A variable or `~` that is a folder gets its slash too, kept as
/// typed.
#[test]
fn a_variable_that_is_a_folder_gets_its_slash() {
    let dir = tree();
    let one = format!("{}/one", dir.path().display());
    for (line, flux_t, wanted) in [
        ("ls $FLUX_T", one.clone(), "ls $FLUX_T/"),
        ("ls $FLUX_T", format!("{one}/"), "ls $FLUX_T/"),
        ("ls ${FLUX_T}", one.clone(), "ls ${FLUX_T}/"),
        ("ls \"$FLUX_T", one.clone(), "ls \"$FLUX_T/"),
    ] {
        let ac = tab(Some(Path::new("/")), line, &flux_t).unwrap();
        assert_eq!(
            (taken(&ac, line).as_str(), ac.visible_len()),
            (wanted, 1),
            "{line:?}"
        );
        assert_eq!(ac.selected_path().unwrap().0, Path::new(&one));
    }
    let home = tab(Some(Path::new("/")), "ls ~", "").unwrap();
    assert_eq!(taken(&home, "ls ~"), "ls ~/");
    // Not a folder: nothing to give a slash to.
    let file = format!("{}/nodirs/file", dir.path().display());
    assert!(
        !tab(Some(Path::new("/")), "ls $FLUX_T", &file)
            .unwrap()
            .active()
    );
}

/// A link to a folder is a folder to `cd`: offered, given a slash,
/// and gone into.
#[cfg(unix)]
#[test]
fn a_link_to_a_folder_is_a_folder_throughout() {
    let dir = tree();
    assert_eq!(tabbed(dir.path(), "cd li"), ("cd link/".to_string(), 1));
    let ac = tab(Some(dir.path()), "cd li", "").unwrap();
    assert_eq!(ac.visible_candidates()[0].kind, CandidateKind::Symlink);
    assert!(ac.visible_candidates()[0].takes_slash());
    let inside = tab(Some(dir.path()), "cd link/", "").unwrap();
    assert_eq!(names(&inside), ["only"]);
    // For any other command it is written bare: `rm link/` and
    // `cp -R link/ x` would act on the folder it leads to.
    for command in ["rm", "cp", "ls", "mv"] {
        let line = format!("{command} li");
        assert_eq!(tabbed(dir.path(), &line), (format!("{command} link"), 1));
        let ac = tab(Some(dir.path()), &line, "").unwrap();
        assert!(!ac.visible_candidates()[0].takes_slash());
    }
    // With its slash typed, any command is offered what is inside.
    let inside = tab(Some(dir.path()), "ls link/", "").unwrap();
    assert_eq!(names(&inside), ["only"]);
    // A link to a file is not.
    std::os::unix::fs::symlink(dir.path().join("nodirs/file"), dir.path().join("lf")).unwrap();
    assert!(!tab(Some(dir.path()), "cd lf", "").unwrap().active());
    assert_eq!(tabbed(dir.path(), "cat lf"), ("cat lf".to_string(), 1));
}

/// Taking back the slash of the folder listed leaves a word that is
/// the folder's own name again, to be matched in its parent: the
/// menu closes, and Tab opens the right one.
#[test]
fn taking_back_the_folder_s_slash_closes_the_menu() {
    let dir = tree();
    let mut ac = tab(Some(dir.path()), "ls one/", "").unwrap();
    assert!(ac.active());
    assert!(!ac.update_filter("ls one", 6));
    assert!(!ac.active());
    // A menu of the word itself goes with any change to the word,
    // and one whose word has moved along the line goes too.
    let mut itself = tab(Some(dir.path()), "ls ..", "").unwrap();
    assert!(itself.active());
    assert!(!itself.update_filter("ls ..", 5));
    let mut moved = tab(Some(dir.path()), "ls one/", "").unwrap();
    assert!(!moved.update_filter("ls x one/", 9), "another word now");
    let root = tab(Some(dir.path()), "ls /", "").unwrap();
    let mut root = root;
    assert!(root.active());
    assert!(!root.update_filter("ls ", 3), "the only slash, taken back");
}

//! Tests of a typed word read as a path: which folder is listed, and
//! that what was typed before the last part is kept as typed.

use super::*;

/// A folder holding `sub/entry.txt`, `sub/inner/` and `subway`.
pub(super) fn tree() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir_all(dir.path().join("sub/inner")).unwrap();
    fs::write(dir.path().join("sub/entry.txt"), "").unwrap();
    fs::write(dir.path().join("subway"), "").unwrap();
    dir
}

/// The popup after Tab at the end of `line`, typed in `cwd`, with
/// `$FLUX_T` holding `flux_t`.
pub(super) fn tab(
    cwd: Option<&Path>,
    line: &str,
    flux_t: &str,
) -> Result<Autocomplete, TriggerError> {
    let token = Autocomplete::should_trigger(line, line.len()).expect("a word to complete");
    let mut ac = Autocomplete::default();
    ac.set_show_hidden(true);
    let vars = |name: &str| (name == "FLUX_T").then(|| flux_t.to_string());
    ac.trigger_with(cwd, &token, &vars)?;
    Ok(ac)
}

/// The line after the entry stood on is taken.
pub(super) fn taken(ac: &Autocomplete, line: &str) -> String {
    taken_at(ac, line, line.len())
}

/// The line after the entry stood on is taken with the cursor at
/// byte `cursor` of it.
pub(super) fn taken_at(ac: &Autocomplete, line: &str, cursor: usize) -> String {
    let (over, text) = ac.commit(line, cursor).expect("an entry to take");
    let before = line.get(..over.start).expect("the word starts in the line");
    let after = line.get(over.end..).expect("the word ends in the line");
    format!("{before}{text}{after}")
}

/// The names on offer.
pub(super) fn names(ac: &Autocomplete) -> Vec<&str> {
    ac.visible_candidates()
        .iter()
        .map(|entry| entry.name.as_str())
        .collect()
}

/// Blanks before the command are not the command: the name being
/// typed after them is not a path to complete.
#[test]
fn the_command_name_is_not_completed_after_leading_blanks() {
    for line in ["   cd", " ls", "\t\tcat", "echo hi\n    cd"] {
        assert_eq!(
            Autocomplete::should_trigger(line, line.len()),
            None,
            "{line:?}"
        );
    }
    let line = "   cd sr";
    assert_eq!(
        Autocomplete::should_trigger(line, line.len()),
        Some(token(line, 8, 6, "cd"))
    );
    let line = "   cd ";
    assert_eq!(
        Autocomplete::should_trigger(line, line.len()),
        Some(token(line, 6, 6, "cd"))
    );
}

/// A name with no folder before it is looked for in the shell's
/// folder. The tests run in this crate's folder, which holds `src`
/// and `Cargo.toml`: neither is in the shell's folder here.
#[test]
fn a_relative_name_is_looked_up_in_the_shell_s_folder() {
    assert!(Path::new("src").is_dir(), "the tests run in the crate");
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("src_notes"), "").unwrap();
    fs::write(dir.path().join("srcfile"), "").unwrap();
    let ac = tab(Some(dir.path()), "ls src", "").unwrap();
    assert!(ac.active());
    assert_eq!(ac.listed(), dir.path());
    assert_eq!(names(&ac), ["src_notes", "srcfile"]);
    assert_eq!(taken(&ac, "ls src"), "ls src_notes");

    // And a folder of the shell's is one, though Flux's own folder
    // has none of that name.
    let dir = tree();
    assert!(!Path::new("sub").exists());
    let ac = tab(Some(dir.path()), "cat sub/", "").unwrap();
    assert_eq!(ac.listed(), dir.path().join("sub"));
    assert_eq!(names(&ac), ["inner", "entry.txt"]);
    assert_eq!(taken(&ac, "cat sub/"), "cat sub/inner/");
}

/// With the shell's folder not known, a path from the root is still
/// completed; a relative one is an error that says why, and nothing
/// is offered.
#[test]
fn with_no_shell_folder_only_a_whole_path_is_completed() {
    let dir = tree();
    let line = format!("ls {}/sub/e", dir.path().display());
    let ac = tab(None, &line, "").unwrap();
    assert_eq!(names(&ac), ["entry.txt"]);
    for line in ["ls ", "ls su", "ls sub/"] {
        let error = tab(None, line, "").unwrap_err();
        assert!(
            matches!(error, TriggerError::ShellFolderUnknown),
            "{line:?}"
        );
        assert!(
            error.to_string().contains("which folder it is in"),
            "{error}"
        );
    }
}

/// What is typed before the last part of a path is kept byte for
/// byte, and the entry taken is written after it.
#[test]
fn an_entry_is_written_after_the_folder_typed() {
    let dir = tree();
    let line = format!("ls {}/sub/", dir.path().display());
    let ac = tab(Some(Path::new("/")), &line, "").unwrap();
    assert_eq!(ac.listed(), dir.path().join("sub"));
    assert_eq!(taken(&ac, &line), format!("{line}inner/"));
    let (on_disk, typed) = ac.selected_path().unwrap();
    assert_eq!(on_disk, dir.path().join("sub/inner"));
    assert_eq!(typed, format!("{}/sub/inner/", dir.path().display()));
}

/// A variable is kept as typed, whether or not what it holds ends in
/// a slash (`$TMPDIR` does on macOS); so is `~`.
#[test]
fn a_variable_is_kept_as_typed() {
    let dir = tree();
    let sub = format!("{}/sub", dir.path().display());
    let top = dir.path().display().to_string();
    let cases = [
        ("ls $FLUX_T/", format!("{sub}/"), "ls $FLUX_T/inner/"),
        ("ls $FLUX_T/", sub.clone(), "ls $FLUX_T/inner/"),
        ("ls ${FLUX_T}/", sub.clone(), "ls ${FLUX_T}/inner/"),
        ("ls $FLUX_T/e", sub.clone(), "ls $FLUX_T/entry.txt"),
        ("ls \"$FLUX_T\"/e", sub, "ls \"$FLUX_T\"/entry.txt"),
        ("ls $FLUX_T/sub", format!("{top}/"), "ls $FLUX_T/sub/"),
        ("ls $FLUX_T/sub/in", top.clone(), "ls $FLUX_T/sub/inner/"),
        ("ls ${FLUX_T}/subw", top, "ls ${FLUX_T}/subway"),
    ];
    for (line, flux_t, wanted) in cases {
        let ac = tab(Some(Path::new("/")), line, &flux_t).unwrap();
        assert!(ac.active(), "{line:?} with {flux_t:?}");
        assert_eq!(taken(&ac, line), wanted, "{line:?} with {flux_t:?}");
    }
    let home = dirs::home_dir().expect("the tests run as a user with a home folder");
    let ac = tab(Some(Path::new("/")), "ls ~/", "").unwrap();
    assert_eq!(ac.listed(), home);
    assert!(ac.commit("ls ~/", 5).unwrap().1.starts_with("~/"));
    // Quoted, `~` is a name like any other.
    let quoted = tab(Some(dir.path()), "ls '~'/", "").unwrap();
    assert!(!quoted.active());
}

/// A last part made of a variable and more (`${FLUX_T}way`) is not a
/// name to match: nothing is offered, so nothing typed is replaced.
#[test]
fn a_variable_inside_the_last_part_offers_nothing() {
    let dir = tree();
    let flux_t = format!("{}/sub", dir.path().display());
    let ac = tab(Some(dir.path()), "ls ${FLUX_T}way", &flux_t).unwrap();
    assert!(!ac.active());
    assert_eq!(ac.commit("ls ${FLUX_T}way", 15), None);
}

/// Typing on after the menu is up narrows it only while the folder
/// typed is still the one listed; otherwise the menu closes, and an
/// entry is never written after a folder it is not in.
#[test]
fn typing_on_keeps_the_folder_or_closes_the_menu() {
    let dir = tree();
    let line = format!("ls {}/sub/", dir.path().display());
    let open = || tab(Some(Path::new("/")), &line, "").unwrap();

    let mut ac = open();
    let more = format!("{line}e");
    assert!(ac.update_filter(&more, more.len()));
    assert_eq!(names(&ac), ["entry.txt"]);
    assert_eq!(taken(&ac, &more), format!("{line}entry.txt"));
    assert!(ac.update_filter(&line, line.len()), "back to the slash");
    assert_eq!(names(&ac), ["inner", "entry.txt"]);
    // A quote opened while typing the name is the one it is written
    // in.
    let quoted = format!("{line}\"e");
    assert!(ac.update_filter(&quoted, quoted.len()));
    assert_eq!(taken(&ac, &quoted), format!("{line}\"entry.txt\""));

    // A folder deeper is not the one listed.
    let mut ac = open();
    let deeper = format!("{line}inner/x");
    assert!(!ac.update_filter(&deeper, deeper.len()));
    assert!(!ac.active());

    // Nor is its parent, with the same letters as a name to match.
    let mut ac = tab(Some(dir.path()), "ls sub/", "").unwrap();
    assert!(!ac.update_filter("ls su", 5));
}

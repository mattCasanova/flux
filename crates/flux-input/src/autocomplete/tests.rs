//! Tests of autocomplete: when it opens, what it lists, and what it
//! commits; paths, and the branches the app hands over.

use std::fs;

use super::*;

mod branches;
mod choice;
mod command;
mod cursor;
mod dropped;
mod folders;
mod hidden;
mod listing;
mod quoting;
mod typed;

/// The word of `buffer` from byte `start` to the cursor, typed
/// after `command`.
fn token<'a>(buffer: &'a str, cursor: usize, start: usize, command: &str) -> Token<'a> {
    Token {
        buffer,
        start,
        cursor,
        command: command.to_string(),
        args: Vec::new(),
    }
}

/// The popup after `command` and a space are typed in `dir`.
fn after_command(dir: &Path, command: &str) -> Autocomplete {
    let line = format!("{command} ");
    let word = token(&line, line.len(), line.len(), command);
    let mut ac = Autocomplete::default();
    ac.trigger(Some(dir), &word).unwrap();
    ac
}

/// The entry stood on can be picked by its place in the list,
/// and is known by where it is on disk and how it will be typed.
#[test]
fn the_entry_stood_on_is_known_by_its_path() {
    let dir = std::env::temp_dir().join(format!("flux-ac-path-{}", std::process::id()));
    drop(fs::remove_dir_all(&dir));
    fs::create_dir_all(dir.join("src/alpha")).unwrap();
    fs::write(dir.join("src/beta.rs"), "x").unwrap();
    let mut ac = Autocomplete::default();
    assert_eq!(ac.selected_path(), None);
    assert!(!ac.select(0), "nothing is on offer");

    ac.trigger(Some(&dir), &token("cat src/", 8, 4, "cat"))
        .unwrap();
    assert_eq!(ac.listed(), dir.join("src"));
    assert_eq!(
        ac.selected_path(),
        Some((dir.join("src/alpha"), "src/alpha/".to_string()))
    );
    assert!(ac.select(1));
    assert_eq!(
        ac.selected_path(),
        Some((dir.join("src/beta.rs"), "src/beta.rs".to_string()))
    );
    assert!(!ac.select(2), "past the last");
    assert_eq!(ac.selected_index(), 1, "left where it was");
    ac.dismiss();
    assert_eq!(ac.selected_path(), None);
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn trigger_on_cd_space() {
    let result = Autocomplete::should_trigger("cd ", 3);
    assert_eq!(
        result.map(|found| (found.start, found.command)),
        Some((3, "cd".to_string()))
    );
}

#[test]
fn trigger_on_cd_partial() {
    let result = Autocomplete::should_trigger("cd /tm", 6);
    assert_eq!(result.map(|found| found.start), Some(3));
}

#[test]
fn no_trigger_while_typing_command() {
    assert_eq!(Autocomplete::should_trigger("cd", 2), None);
}

/// A command Flux knows nothing of is offered paths, as a shell
/// offers them: an alias (`la`), a function, a script.
#[test]
fn any_command_is_offered_paths() {
    assert_eq!(
        Autocomplete::should_trigger("foobar /t", 9),
        Some(token("foobar /t", 9, 7, "foobar"))
    );
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir(dir.path().join("subdir")).unwrap();
    fs::write(dir.path().join("file.txt"), "").unwrap();
    for line in ["la ", "v fi", "./run.sh s"] {
        let ac = typed::tab(Some(dir.path()), line, "").unwrap();
        assert_eq!(ac.visible_len(), 1 + usize::from(line == "la "), "{line:?}");
    }
}

#[test]
fn trigger_on_ls_with_flags() {
    let result = Autocomplete::should_trigger("ls -la /tm", 10);
    assert_eq!(result.map(|found| found.start), Some(7));
}

#[test]
fn cd_shows_only_directories() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir(dir.path().join("subdir")).unwrap();
    fs::write(dir.path().join("file.txt"), "").unwrap();

    let ac = after_command(dir.path(), "cd");
    assert!(ac.active());
    let visible = ac.visible_candidates();
    assert_eq!(visible.len(), 1);
    assert_eq!(visible[0].name, "subdir");
    assert_eq!(visible[0].kind, CandidateKind::Directory);
}

#[test]
fn ls_shows_files_and_directories() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir(dir.path().join("subdir")).unwrap();
    fs::write(dir.path().join("file.txt"), "").unwrap();

    let ac = after_command(dir.path(), "ls");
    assert!(ac.active());
    let visible = ac.visible_candidates();
    assert_eq!(visible.len(), 2);
    assert_eq!(visible[0].name, "subdir");
    assert_eq!(visible[1].name, "file.txt");
}

#[test]
fn hides_dotfiles() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir(dir.path().join(".hidden")).unwrap();
    fs::write(dir.path().join("visible.txt"), "").unwrap();

    let ac = after_command(dir.path(), "ls");
    let visible = ac.visible_candidates();
    assert_eq!(visible.len(), 1);
    assert_eq!(visible[0].name, "visible.txt");
}

#[test]
fn commit_appends_slash_for_dirs() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir(dir.path().join("mydir")).unwrap();

    let mut ac = Autocomplete::default();
    ac.trigger(Some(dir.path()), &token("cd ", 3, 3, "cd"))
        .unwrap();
    let (over, result) = ac.commit("cd ", 3).unwrap();
    assert_eq!(over, 3..3);
    assert_eq!(result, "mydir/"); // raw_dir_token is "" so just the name
}

#[test]
fn filter_narrows_candidates() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir(dir.path().join("alpha")).unwrap();
    fs::create_dir(dir.path().join("beta")).unwrap();
    fs::write(dir.path().join("gamma.txt"), "").unwrap();

    let mut ac = Autocomplete::default();
    ac.trigger(Some(dir.path()), &token("ls ", 3, 3, "ls"))
        .unwrap();
    assert_eq!(ac.visible_candidates().len(), 3);

    // Simulate typing "al"
    ac.update_filter("ls al", 5);
    let visible = ac.visible_candidates();
    assert_eq!(visible.len(), 1);
    assert_eq!(visible[0].name, "alpha");
}

/// The token starts after the whole of the space before it, even
/// a space of several bytes (the start used to land inside it,
/// and the next step to panic).
#[test]
fn a_token_after_a_wide_space_starts_on_a_character() {
    // A wide space is a character of the word, as it is to a shell:
    // the word after it starts where the wide space does.
    let buffer = "cd x\u{3000}sr";
    let found = Autocomplete::should_trigger(buffer, buffer.len()).unwrap();
    assert_eq!((found.start, found.command.as_str()), (3, "cd"));
    assert_eq!(buffer.get(found.start..), Some("x\u{3000}sr"));
    assert_eq!(Autocomplete::should_trigger("cd\u{3000}sr", 7), None);
    assert_eq!(
        Autocomplete::should_trigger("cd sr", 5),
        Some(token("cd sr", 5, 3, "cd"))
    );
}

/// Offsets that are not places in the line open nothing.
#[test]
fn offsets_that_are_not_in_the_line_open_nothing() {
    let buffer = "cd \u{e9}";
    assert_eq!(Autocomplete::should_trigger(buffer, 4), None);
    assert_eq!(Autocomplete::should_trigger(buffer, 99), None);
    let mut ac = Autocomplete::default();
    let here = Path::new(".");
    assert!(ac.trigger(Some(here), &token(buffer, 4, 3, "cd")).is_err());
    assert!(ac.trigger(Some(here), &token(buffer, 2, 3, "cd")).is_err());
    assert!(!ac.active());
    ac.active = true;
    ac.token_start = 3;
    assert!(!ac.update_filter(buffer, 4));
    assert!(!ac.active());
}

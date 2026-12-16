//! Tests of what a folder is listed as, and of `~` and variables
//! filled in.

use super::*;
use crate::autocomplete::listing::expand_shell_vars;

/// `$NAME` and `${NAME}` are replaced by what the variable holds; a
/// variable that is not set is left as it was typed. (`cargo test`
/// sets `CARGO_PKG_NAME` to this crate's name.)
#[test]
fn variables_that_are_set_are_filled_in() {
    let cases = [
        ("$CARGO_PKG_NAME/x", "flux-input/x"),
        ("${CARGO_PKG_NAME}/x", "flux-input/x"),
        ("a/${CARGO_PKG_NAME}s", "a/flux-inputs"),
        ("$CARGO_PKG_NAME", "flux-input"),
        ("$FLUX_NO_SUCH_VARIABLE/y", "$FLUX_NO_SUCH_VARIABLE/y"),
        ("${FLUX_NO_SUCH_VARIABLE}/y", "${FLUX_NO_SUCH_VARIABLE}/y"),
        ("plain/path", "plain/path"),
        ("", ""),
    ];
    for (typed, wanted) in cases {
        assert_eq!(expand_shell_vars(typed, &from_env), wanted, "{typed:?}");
    }
}

#[test]
fn a_tilde_at_the_start_is_the_home_folder() {
    let home = dirs::home_dir().expect("the tests run as a user with a home folder");
    let home = home.to_string_lossy();
    assert_eq!(expand_shell_vars("~/x~", &from_env), format!("{home}/x~"));
    assert_eq!(expand_shell_vars("a/~", &from_env), "a/~");
}

/// Folders first, then files, then links, then the rest, by name
/// within each. A link is a link wherever it leads.
#[cfg(unix)]
#[test]
fn entries_are_listed_by_kind_then_by_name() {
    let dir = tempfile::tempdir().unwrap();
    let at = |name: &str| dir.path().join(name);
    fs::create_dir(at("b_dir")).unwrap();
    fs::write(at("z_file"), "").unwrap();
    fs::write(at("a_file"), "").unwrap();
    std::os::unix::fs::symlink(at("a_file"), at("c_link")).unwrap();
    std::os::unix::fs::symlink(at("b_dir"), at("a_link")).unwrap();

    let listed: Vec<(String, CandidateKind)> = list_directory(dir.path(), false)
        .unwrap()
        .into_iter()
        .map(|entry| (entry.name, entry.kind))
        .collect();
    let wanted = [
        ("b_dir", CandidateKind::Directory),
        ("a_file", CandidateKind::File),
        ("z_file", CandidateKind::File),
        ("a_link", CandidateKind::Symlink),
        ("c_link", CandidateKind::Symlink),
    ]
    .map(|(name, kind)| (name.to_string(), kind));
    assert_eq!(listed, wanted);

    let folders = list_directory(dir.path(), true).unwrap();
    assert_eq!(folders.len(), 1);
    assert_eq!(folders[0].name, "b_dir");
}

/// What is neither a folder, a file nor a link (here a device) is
/// listed as the rest.
#[cfg(unix)]
#[test]
fn a_device_is_none_of_folder_file_or_link() {
    let devices = list_directory(Path::new("/dev"), false).unwrap();
    let null = devices.iter().find(|entry| entry.name == "null");
    assert_eq!(null.map(|entry| entry.kind), Some(CandidateKind::Other));
}

#[test]
fn a_folder_that_is_not_there_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    assert!(list_directory(&dir.path().join("gone"), false).is_err());
}

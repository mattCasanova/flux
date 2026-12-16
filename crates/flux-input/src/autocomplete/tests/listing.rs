//! Tests of what a folder is listed as.

use super::*;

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

    // Folders only: the folder, and the link that leads to one.
    let folders: Vec<String> = list_directory(dir.path(), true)
        .unwrap()
        .into_iter()
        .map(|entry| entry.name)
        .collect();
    assert_eq!(folders, ["b_dir", "a_link"]);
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
    let error = list_directory(&dir.path().join("gone"), false).unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::NotFound);
}

/// A folder with more entries than are read is cut at the most, and
/// the log says so once: the rest are not offered.
#[test]
fn a_folder_of_very_many_entries_is_cut() {
    use crate::autocomplete::listing::MOST_ENTRIES;
    let dir = tempfile::tempdir().unwrap();
    for i in 0..MOST_ENTRIES + 3 {
        fs::write(dir.path().join(format!("f{i}")), "").unwrap();
    }
    let (listed, log) = flux_testlog::logged(|| list_directory(dir.path(), false).unwrap());
    assert_eq!(listed.len(), MOST_ENTRIES);
    let said = flux_testlog::at(&log, log::Level::Info);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].contains("more than 10000 entries"), "{said:?}");
    // One fewer than the most: all of them, and nothing said.
    for i in 0..4 {
        fs::remove_file(dir.path().join(format!("f{i}"))).unwrap();
    }
    let (listed, log) = flux_testlog::logged(|| list_directory(dir.path(), false).unwrap());
    assert_eq!(listed.len(), MOST_ENTRIES - 1);
    assert_eq!(flux_testlog::at(&log, log::Level::Info), [""; 0]);
}

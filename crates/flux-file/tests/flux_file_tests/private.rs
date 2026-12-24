use std::error::Error as _;
use std::fs::{self, Permissions};
use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _};
use std::path::{Path, PathBuf};

use flux_file::{KeepError, keep_private};
use flux_testdir::Scratch;

const TEXT: &str = "# read by a shell\n";

fn places(scratch: &Scratch) -> (PathBuf, PathBuf) {
    let under = scratch.path().join("state").join("shell");
    let file = under.join("zsh-1").join(".zshenv");
    (under, file)
}

fn mode(path: &Path) -> u32 {
    fs::metadata(path).expect("it is there").mode() & 0o777
}

fn loosen(path: &Path, mode: u32) {
    fs::set_permissions(path, Permissions::from_mode(mode)).expect("its mode is changed");
}

fn assert_kept(under: &Path, file: &Path) {
    assert_eq!(fs::read_to_string(file).expect("it is there"), TEXT);
    assert_eq!(mode(file), 0o600);
    let folder = file.parent().expect("a folder");
    assert_eq!(mode(folder), 0o700);
    assert_eq!(mode(under), 0o700);
    let inside = fs::read_dir(folder).expect("a folder").count();
    assert_eq!(inside, 1, "nothing half-made is left beside it");
}

#[test]
fn a_file_that_is_not_there_is_written_with_its_folders_for_the_person_alone() {
    let scratch = Scratch::for_this_test(&[]);
    let (under, file) = places(&scratch);
    keep_private(&under, &file, TEXT).expect("it is written");
    assert_kept(&under, &file);
}

// A file moved into place would be another file, with another number.
#[test]
fn a_file_as_it_is_to_be_is_left_alone() {
    let scratch = Scratch::for_this_test(&[]);
    let (under, file) = places(&scratch);
    keep_private(&under, &file, TEXT).expect("it is written");
    let before = fs::metadata(&file).expect("it is there").ino();
    keep_private(&under, &file, TEXT).expect("nothing to do");
    assert_eq!(fs::metadata(&file).expect("it is there").ino(), before);
    assert_kept(&under, &file);
}

#[test]
fn a_file_that_holds_anything_else_is_put_right() {
    let scratch = Scratch::for_this_test(&[]);
    let (under, file) = places(&scratch);
    keep_private(&under, &file, TEXT).expect("it is written");
    for other in ["", "# read by a shelL\n", "# read by a shell\nrm x\n"] {
        fs::write(&file, other).expect("it is changed");
        keep_private(&under, &file, TEXT).expect("it is put right");
        assert_kept(&under, &file);
    }
}

#[test]
fn permissions_anyone_else_could_use_are_put_right_and_the_file_not_written_again() {
    let scratch = Scratch::for_this_test(&[]);
    let (under, file) = places(&scratch);
    keep_private(&under, &file, TEXT).expect("it is written");
    let before = fs::metadata(&file).expect("it is there").ino();
    loosen(&file, 0o666);
    loosen(file.parent().expect("a folder"), 0o777);
    loosen(&under, 0o755);
    keep_private(&under, &file, TEXT).expect("they are put right");
    assert_kept(&under, &file);
    assert_eq!(fs::metadata(&file).expect("it is there").ino(), before);
}

#[test]
fn a_folder_above_the_private_ones_keeps_its_permissions() {
    let scratch = Scratch::for_this_test(&[]);
    let (under, file) = places(&scratch);
    let above = under.parent().expect("a folder");
    fs::create_dir_all(above).expect("it is made");
    loosen(above, 0o755);
    keep_private(&under, &file, TEXT).expect("it is written");
    assert_eq!(mode(above), 0o755);
}

#[test]
fn a_file_where_a_folder_is_to_be_is_an_error_that_names_it_and_its_cause() {
    let scratch = Scratch::for_this_test(&[("state", "a file")]);
    let (under, file) = places(&scratch);
    let error = keep_private(&under, &file, TEXT).expect_err("no folder can be made");
    assert!(matches!(&error, KeepError::Folder(folder, _) if *folder == under));
    assert_eq!(
        error.to_string(),
        format!("{} could not be made a private folder", under.display())
    );
    assert!(error.source().is_some());
}

// A link to itself is there, and cannot be looked into.
#[test]
fn a_file_that_cannot_be_looked_at_is_an_error_that_says_so() {
    let scratch = Scratch::for_this_test(&[]);
    let (under, file) = places(&scratch);
    fs::create_dir_all(file.parent().expect("a folder")).expect("it is made");
    std::os::unix::fs::symlink(&file, &file).expect("a link");
    let error = keep_private(&under, &file, TEXT).expect_err("a link without end");
    assert!(matches!(&error, KeepError::Unread(path, _) if *path == file));
    assert_eq!(
        error.to_string(),
        format!("{} could not be read", file.display())
    );
    assert!(error.source().is_some());
}

#[test]
fn a_folder_where_the_file_is_to_be_is_an_error_that_names_the_file() {
    let scratch = Scratch::for_this_test(&[]);
    let (under, file) = places(&scratch);
    fs::create_dir_all(&file).expect("a folder in its place");
    let error = keep_private(&under, &file, TEXT).expect_err("it cannot be written");
    assert!(matches!(&error, KeepError::Unwritten(path, _) if *path == file));
    assert!(error.source().is_some());
}

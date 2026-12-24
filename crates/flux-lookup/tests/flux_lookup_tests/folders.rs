use std::ffi::OsStr;
use std::fs::{self, Permissions};
use std::io::ErrorKind;
use std::os::unix::ffi::OsStrExt as _;
use std::os::unix::fs::{PermissionsExt as _, symlink};
use std::os::unix::net::UnixListener;
use std::process::Command;

use flux_complete::{Candidate, Kind, Look};
use flux_lookup::{Listing, Unlisted, list};
use flux_testdir::Scratch;

fn names(listing: &Listing) -> Vec<(&str, Kind)> {
    let mut names: Vec<_> = listing
        .found
        .candidates()
        .iter()
        .map(|entry| (entry.name(), entry.kind()))
        .collect();
    names.sort_unstable_by_key(|(name, _)| *name);
    names
}

#[test]
fn each_entry_is_there_with_its_kind_and_a_link_says_whether_it_leads_to_a_folder() {
    let test = Scratch::for_this_test(&[("a file", ""), (".hidden", "")]);
    let at = |name: &str| test.path().join(name);
    fs::create_dir_all(at("folder")).expect("a folder");
    symlink(at("folder"), at("to a folder")).expect("a link");
    symlink(at("a file"), at("to a file")).expect("a link");
    symlink(at("gone"), at("to nothing")).expect("a link");
    symlink(at("round"), at("round")).expect("a link");
    let socket = UnixListener::bind(at("s"));
    let link = |is_to_a_folder| Kind::Link { is_to_a_folder };
    let listing = list(test.path()).expect("a folder");
    let mut wanted = vec![
        (".hidden", Kind::File),
        ("a file", Kind::File),
        ("folder", Kind::Folder),
        ("round", link(false)),
        ("s", Kind::Other),
        ("to a file", link(false)),
        ("to a folder", link(true)),
        ("to nothing", link(false)),
    ];
    if socket.is_err() {
        // Where no socket can be made, or not by so long a name.
        wanted.retain(|(name, _)| *name != "s");
    }
    assert_eq!(names(&listing), wanted);
    assert_eq!((listing.left_out, listing.found.is_cut()), (0, false));
    let asked = Look::Folder(test.path().to_path_buf());
    assert_eq!(listing.found.look(), &asked, "it serves no other");
}

// Opened, the pipe might hold the thread up for ever.
#[test]
fn what_is_no_folder_or_has_gone_or_may_not_be_read_is_said_to_be_so() {
    let test = Scratch::for_this_test(&[("file", "")]);
    let at = |name: &str| test.path().join(name);
    let made = Command::new("mkfifo").arg(at("pipe")).status();
    assert!(made.expect("mkfifo runs").success());
    symlink(at("pipe"), at("to the pipe")).expect("a link");
    for name in ["pipe", "to the pipe", "file", "file/under", "pipe/under"] {
        assert_eq!(list(&at(name)), Err(Unlisted::NotAFolder), "{name}");
    }
    assert_eq!(list(&at("gone")), Err(Unlisted::Gone));
    let with_a_nul = list(&at("a\0b"));
    let no_path = Unlisted::System(ErrorKind::InvalidInput);
    assert_eq!(with_a_nul, Err(no_path));

    fs::create_dir_all(at("closed")).expect("a folder");
    let allow = |mode| fs::set_permissions(at("closed"), Permissions::from_mode(mode));
    allow(0o000).expect("its owner's to say");
    let is_read_all_the_same = fs::read_dir(at("closed")).is_ok();
    let closed = list(&at("closed"));
    allow(0o755).expect("its owner's to say");
    if !is_read_all_the_same {
        let refused = Unlisted::System(ErrorKind::PermissionDenied);
        assert_eq!(closed, Err(refused));
        assert_eq!(
            refused.to_string(),
            "the folder cannot be read: permission denied"
        );
    }
}

#[test]
fn a_name_no_line_can_hold_is_left_out_and_counted() {
    let test = Scratch::for_this_test(&[
        ("plain", ""),
        ("two words", ""),
        ("line\nbreak", ""),
        ("tab\there", ""),
        ("-rf", ""),
        ("~", ""),
        ("$x", ""),
        ("it's", ""),
    ]);
    // A disk that takes only text as a name, as a Mac's does, refuses it.
    let no_text = test.path().join(OsStr::from_bytes(b"bad\xff"));
    let left_out = 2 + usize::from(fs::write(no_text, "").is_ok());
    let listing = list(test.path()).expect("a folder");
    let kept: Vec<&str> = names(&listing).into_iter().map(|(name, _)| name).collect();
    assert_eq!(kept, ["$x", "-rf", "it's", "plain", "two words", "~"]);
    assert_eq!(listing.left_out, left_out);
}

#[test]
fn of_a_folder_of_very_many_ten_thousand_are_listed_and_that_is_said() {
    let test = Scratch::for_this_test(&[]);
    let make = |number: u32| fs::write(test.path().join(format!("f{number}")), "");
    for number in 0..10_000 {
        make(number).expect("a file");
    }
    let count = |listing: Listing| (listing.found.candidates().len(), listing.found.is_cut());
    assert_eq!(list(test.path()).map(count), Ok((10_000, false)));
    make(10_000).expect("a file");
    assert_eq!(list(test.path()).map(count), Ok((10_000, true)));
}

#[test]
fn nothing_of_a_folder_or_its_names_is_printed() {
    let test = Scratch::for_this_test(&[("secret", "")]);
    let listing = list(test.path());
    let printed = format!("{listing:?}");
    assert!(!printed.contains("secret") && !printed.contains("flux-test"));
    assert_eq!(
        listing.map(|listing| listing.found.candidates().to_vec()),
        Ok(Vec::from_iter(Candidate::of(b"secret", Kind::File)))
    );
}

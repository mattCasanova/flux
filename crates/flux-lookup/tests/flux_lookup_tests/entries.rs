use std::fs::{self, Permissions};
use std::os::unix::fs::{PermissionsExt as _, symlink};
use std::os::unix::net::UnixListener;
use std::time::{SystemTime, UNIX_EPOCH};

use flux_lookup::{Entry, MOST_COUNTED, What, look_at};
use flux_testdir::Scratch;

// The bits that say who may do what, less those that say what it is.
const WHO_MAY: u32 = 0o777;

fn there(entry: Entry) -> (What, Option<u64>, u32) {
    match entry {
        Entry::There {
            what,
            changed,
            mode,
        } => (what, changed, mode & WHO_MAY),
        other @ (Entry::Gone | Entry::Unread) => {
            panic!("it is there, and was said to be {other:?}")
        }
    }
}

#[test]
fn a_file_says_how_big_it_is_when_it_changed_and_who_may_do_what_with_it() {
    let test = Scratch::for_this_test(&[("notes.md", "four")]);
    let path = test.path().join("notes.md");
    fs::set_permissions(&path, Permissions::from_mode(0o640)).expect("its permissions");
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("a day after 1970");
    let (what, changed, mode) = there(look_at(&path));
    assert_eq!(what, What::File { bytes: 4 });
    assert_eq!(mode, 0o640);
    let changed = changed.expect("the disk says when");
    assert!(
        now.as_secs().abs_diff(changed) < 60,
        "it was written just now"
    );
}

#[test]
fn a_folder_says_how_many_it_holds_and_one_that_cannot_be_opened_says_none() {
    let test = Scratch::for_this_test(&[]);
    let at = |name: &str| test.path().join(name);
    fs::create_dir_all(at("src/inner")).expect("a folder");
    fs::write(at("src/a.rs"), "").expect("a file");
    fs::write(at("src/b.rs"), "").expect("a file");
    fs::create_dir_all(at("shut")).expect("a folder");
    assert_eq!(
        there(look_at(&at("src"))).0,
        What::Folder { items: Some(3) }
    );
    assert_eq!(
        there(look_at(&at("src/inner"))).0,
        What::Folder { items: Some(0) }
    );
    fs::set_permissions(at("shut"), Permissions::from_mode(0o000)).expect("its permissions");
    let shut = there(look_at(&at("shut")));
    fs::set_permissions(at("shut"), Permissions::from_mode(0o755)).expect("its permissions");
    assert_eq!((shut.0, shut.2), (What::Folder { items: None }, 0o000));
}

#[test]
fn a_folder_of_very_many_is_counted_no_further_than_one_past_the_most() {
    let test = Scratch::for_this_test(&[]);
    for number in 0..MOST_COUNTED + 5 {
        fs::write(test.path().join(format!("f{number}")), "").expect("a file");
    }
    assert_eq!(
        there(look_at(test.path())).0,
        What::Folder {
            items: Some(MOST_COUNTED + 1)
        }
    );
}

#[test]
fn a_link_says_where_it_leads_as_it_is_written_whether_or_not_anything_is_there() {
    let test = Scratch::for_this_test(&[("notes.md", "")]);
    let at = |name: &str| test.path().join(name);
    symlink("notes.md", at("latest")).expect("a link");
    symlink("gone", at("to nothing")).expect("a link");
    let to = |name: &str| What::Link {
        to: Some(name.to_owned()),
    };
    assert_eq!(there(look_at(&at("latest"))).0, to("notes.md"));
    assert_eq!(there(look_at(&at("to nothing"))).0, to("gone"));
}

#[test]
fn a_socket_is_another_thing_and_what_is_not_there_is_gone() {
    let test = Scratch::for_this_test(&[]);
    let at = |name: &str| test.path().join(name);
    let socket = UnixListener::bind(at("s"));
    if socket.is_ok() {
        assert_eq!(there(look_at(&at("s"))).0, What::Other);
    }
    assert_eq!(look_at(&at("nope")), Entry::Gone);
}

#[test]
fn where_a_link_leads_is_not_printed() {
    let link = What::Link {
        to: Some("secret-plans.md".to_owned()),
    };
    assert_eq!(format!("{link:?}"), "Link(hidden)");
}

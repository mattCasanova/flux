use flux_complete::{Candidate, Found, Kind, Look};

use crate::helpers::{LINK, LINK_TO_A_FOLDER, answer, at, found, offered, one, tabbed};

fn mixed() -> Vec<Candidate> {
    vec![
        one("z_file", Kind::File),
        one("to_folder", LINK_TO_A_FOLDER),
        one("socket", Kind::Other),
        one("b_dir", Kind::Folder),
        one("to_file", LINK),
        one("a_file", Kind::File),
        one("a_dir", Kind::Folder),
    ]
}

#[test]
fn they_are_in_order_by_kind_and_then_by_name() {
    let all = [
        "a_dir/",
        "b_dir/",
        "a_file",
        "z_file",
        "to_file",
        "to_folder",
        "socket",
    ];
    assert_eq!(offered("ls ", &mixed()), all);
}

#[test]
fn after_cd_there_are_folders_and_links_to_them_alone() {
    assert_eq!(offered("cd ", &mixed()), ["a_dir/", "b_dir/", "to_folder/"]);
    assert_eq!(offered("cd > ", &mixed()).len(), 7, "a file to write to");
}

#[test]
fn each_row_says_what_it_is() {
    let asked = at("ls ");
    let says = |kind| asked.row(&one("a", kind)).says;
    let kinds = [Kind::Folder, Kind::File, LINK, Kind::Other];
    assert_eq!(kinds.map(says), ["Directory", "File", "Link", "Special"]);
}

#[test]
fn a_hidden_name_is_there_only_once_a_dot_is_typed() {
    let found = found(&[".git/", "src/", ".env", "a.txt"]);
    assert_eq!(offered("ls ", &found), ["src/", "a.txt"]);
    assert_eq!(offered("ls sub/", &found), ["src/", "a.txt"]);
    assert_eq!(offered("ls .", &found), [".git/", ".env"]);
    assert_eq!(offered("ls sub/.e", &found), [".env"]);
    assert_eq!(offered("cd '.", &found), [".git/"]);
}

#[test]
fn a_name_fits_whatever_its_capitals_and_whichever_form_its_accents_are_in() {
    let as_two = "Re\u{301}sume\u{301}";
    let as_one = "r\u{e9}sum\u{e9}s";
    let names = found(&[as_two, as_one, "resume"]);
    for typed in ["r\u{e9}", "re\u{301}", "R\u{c9}SUM\u{c9}"] {
        assert_eq!(offered(&format!("ls {typed}"), &names), [as_two, as_one]);
    }
    let kana = found(&["か\u{3099}き", "がく"]);
    assert_eq!(offered("ls が", &kana), ["か\u{3099}き", "がく"]);
    // It is written as the disk has it.
    let line = tabbed("ls r\u{e9}sume\u{301}", &names[..1]);
    assert_eq!(line, Some(format!("ls {as_two}|")));
}

#[test]
fn a_name_no_line_can_hold_is_no_candidate() {
    for name in [
        &b"a\nb"[..],
        b"a\tb",
        b"\x1b[2J",
        b"bad\xff",
        b"",
        b"a\xc2\x9bb",
    ] {
        assert_eq!(Candidate::of(name, Kind::File), None, "{name:?}");
    }
}

#[test]
fn nothing_of_a_name_is_printed() {
    let secret = one("secret", Kind::File);
    let asked = at("ls se");
    let printed = format!(
        "{secret:?} {:?} {:?}",
        asked.row(&secret),
        asked.takes(&secret)
    );
    assert!(!printed.contains("secret"), "{printed}");
}

#[test]
fn what_was_looked_up_for_one_key_serves_the_next_while_the_folder_is_the_same() {
    let first = at("ls sub/");
    for (typed, is_the_same) in [
        ("ls sub/e", true),
        ("ls sub/\"e", true),
        ("ls 'sub'/e", true),
        ("ls su", false),
        ("ls sub/in/", false),
        ("ls ~/sub/", false),
    ] {
        let next = at(typed);
        assert_eq!(next.look() == first.look(), is_the_same, "{typed:?}");
        let found = answer(&first, &[]);
        assert_eq!(next.fits(&found).is_some(), is_the_same, "{typed:?}");
    }
}

// Past the bound there may be another that fits.
#[test]
fn of_a_list_that_was_cut_nothing_is_filled_in_without_a_choice() {
    let asked = at("ls fo");
    let cut = Found {
        is_cut: true,
        ..answer(&asked, &found(&["foo"]))
    };
    let fits = asked.fits(&cut).expect("it was found for this");
    assert_eq!(fits.those.len(), 1);
    assert_eq!(asked.at_once(&fits), None);
    let whole = answer(&asked, &found(&["foo"]));
    let all = asked.fits(&whole).expect("it was found for this");
    assert!(asked.at_once(&all).is_some());
    assert_eq!(asked.slash(), None);
    let whole_name = at("ls ..");
    assert_eq!(whole_name.look(), &Look::Nowhere);
    assert!(whole_name.slash().is_some());
}

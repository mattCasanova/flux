//! Names in the saved file: a tab's name written in its own lines
//! and read back onto the same tab; what `name_tab` keeps always
//! saves; a file from before names is what it was; and what a file
//! may hold, checked with the reason.

use super::super::support::{mux_with_tabs, seed};
use crate::{Layout, MuxState, SplitAxis, Tab, Within};

/// The mux that the file `text` restores.
fn restored(text: &str) -> MuxState {
    let mut mux = mux_with_tabs(0);
    let layout = Layout::from_toml(text).unwrap();
    mux.restore(&layout, |_| seed(0, 80, 24)).unwrap();
    mux
}

/// Every tab's name, in order.
fn names(mux: &MuxState) -> Vec<Option<&str>> {
    mux.tabs.iter().map(Tab::name).collect()
}

/// A tab in a file: the lines of its own, then one pane.
fn tab_lines(own: &str) -> String {
    format!("[[tabs]]\nfocus = 0\n{own}\n[tabs.root]\nkind = \"pane\"\n")
}

/// A file of two tabs, the second with `own` among its lines; in one
/// unnamed group (version 1, no list of groups), or in two groups of
/// one tab each (version 2, a list).
fn two_tabs(own: &str, two_groups: bool) -> String {
    let (version, groups) = if two_groups {
        (2, "[[groups]]\ntabs = 1\n\n[[groups]]\ntabs = 1\n\n")
    } else {
        (1, "")
    };
    let (plain, other) = (tab_lines(""), tab_lines(own));
    format!("version = {version}\ncurrent_tab = 0\n\n{groups}{plain}\n{other}")
}

/// A group's name in a file is held to the same rule as a tab's: no
/// control character, as well as not blank and not too long. The
/// error has the group for its context. Fails on a group's name not
/// checked, or a context that is only words.
#[test]
fn a_file_with_a_control_character_in_a_group_name_is_refused() {
    let group = "[[groups]]\nname = \"a\\u0007b\"\ntabs = 1\n";
    let text = format!("version = 2\ncurrent_tab = 0\n{group}\n{}", tab_lines(""));
    let refused = Layout::from_toml(&text).unwrap_err();
    assert_eq!(refused.downcast_ref(), Some(&Within::Group(0)));
    let error = format!("{refused:#}");
    let reason = "in group 0: the name holds the control character '\\u{7}'";
    assert!(error.contains(reason), "{error}");
}

/// Names typed with what a file may not hold (U+0085 and U+009B are
/// control characters, and so is a tab; U+2028 and U+2029 break
/// lines), or what is hard to write in one,
/// are stored as `kept` has them, and those go through the file and
/// back as they were: a name given never stops the session saving.
#[test]
fn a_kept_name_goes_through_the_file_as_it_was_kept() {
    let wide = "界".repeat(70);
    let typed = [
        ("a\u{85}b", "ab".to_owned()),
        ("a\u{9b}b", "ab".to_owned()),
        ("a\u{2028}b\u{2029}", "ab".to_owned()),
        ("\u{2029}c\u{2029}d", "cd".to_owned()),
        ("\u{a0}e\u{a0}f\u{a0}", "e\u{a0}f".to_owned()),
        ("g\th", "gh".to_owned()),
        (wide.as_str(), "界".repeat(64)),
        ("say \"hi\" \\ #1 'x'", "say \"hi\" \\ #1 'x'".to_owned()),
    ];
    let mut mux = mux_with_tabs(typed.len());
    for (place, (name, _)) in typed.iter().enumerate() {
        assert!(mux.name_tab(place, Some((*name).to_owned())));
    }
    let kept: Vec<Option<&str>> = typed.iter().map(|(_, kept)| Some(kept.as_str())).collect();
    assert_eq!(names(&mux), kept);
    let text = mux.layout().unwrap().to_toml().unwrap();
    assert_eq!(names(&restored(&text)), kept, "{text}");
}

/// One named tab among three, in one unnamed group: its name is in
/// its own lines, the file is still version 1, and the name comes
/// back on that tab.
#[test]
fn a_name_goes_to_the_file_and_comes_back() {
    let mut mux = mux_with_tabs(3);
    assert!(mux.name_tab(1, Some("api".into())));
    let text = mux.layout().unwrap().to_toml().unwrap();
    let (plain, api) = (tab_lines(""), tab_lines("name = \"api\"\n"));
    let want = format!("version = 1\ncurrent_tab = 2\n\n{plain}\n{api}\n{plain}");
    assert_eq!(text, want);

    let back = restored(&text);
    assert_eq!(names(&back), [None, Some("api"), None]);
    assert_eq!(back.layout().unwrap().to_toml().unwrap(), text);
}

/// With two groups the file is version 2, as for groups alone, and
/// the tab's name is in the tab's lines, not the group's.
#[test]
fn a_named_tab_in_two_groups_is_version_2() {
    let mut mux = mux_with_tabs(1);
    mux.create_group(seed(0, 80, 24)).unwrap();
    assert!(mux.name_tab(1, Some("api".into())));
    let text = mux.layout().unwrap().to_toml().unwrap();
    let groups = "[[groups]]\ntabs = 1\n\n[[groups]]\ntabs = 1\n\n";
    let (plain, api) = (tab_lines(""), tab_lines("name = \"api\"\n"));
    let want = format!("version = 2\ncurrent_tab = 1\n\n{groups}{plain}\n{api}");
    assert_eq!(text, want);
    assert_eq!(restored(&text).tabs[1].name(), Some("api"));
}

/// Three groups, a named tab in each, the last of them split and
/// zoomed: its name sits after `zoomed`, before its tree, and every
/// name comes back on its own tab.
#[test]
fn names_on_split_tabs_in_three_groups_go_through_the_file() {
    let mut mux = mux_with_tabs(2);
    mux.create_group(seed(0, 80, 24)).unwrap();
    mux.create_group(seed(0, 80, 24)).unwrap();
    mux.split_focused(SplitAxis::Vertical, seed(0, 80, 24))
        .unwrap();
    assert!(mux.focused_tab_mut().unwrap().toggle_zoom());
    for (place, name) in [(0, "web"), (2, "docs"), (3, "api")] {
        assert!(mux.name_tab(place, Some(name.into())));
    }
    let text = mux.layout().unwrap().to_toml().unwrap();
    assert_eq!(text.matches("[[groups]]").count(), 3, "{text}");
    let split =
        "[[tabs]]\nfocus = 1\nzoomed = true\nname = \"api\"\n\n[tabs.root]\nkind = \"split\"\n";
    assert!(text.contains(split), "{text}");

    let back = restored(&text);
    assert_eq!(back.groups().len(), 3);
    assert_eq!(names(&back), [Some("web"), None, Some("docs"), Some("api")]);
    assert!(back.tabs[3].is_zoomed());
    assert_eq!(back.layout().unwrap().to_toml().unwrap(), text);
}

/// Files as master wrote them, taken from its tests (the pane alone
/// of `the_file_format_is_what_it_was`, and the two files of
/// `one_unnamed_group_writes_todays_file`): restored and written
/// again, each is what it was, byte for byte, and no tab has a name.
#[test]
fn a_file_from_before_names_reads_and_writes_as_it_was() {
    let tab = tab_lines("");
    for before in [
        format!("version = 1\ncurrent_tab = 0\n\n{tab}"),
        format!("version = 1\ncurrent_tab = 1\n\n{tab}\n{tab}"),
        format!(
            "version = 2\ncurrent_tab = 1\n\n[[groups]]\nname = \"flux\"\ntabs = 2\n\n{tab}\n{tab}"
        ),
    ] {
        let mux = restored(&before);
        assert!(mux.tabs.iter().all(|tab| tab.name().is_none()), "{before}");
        assert_eq!(mux.layout().unwrap().to_toml().unwrap(), before);
    }
}

/// A tab's name in a file that is blank (by any blank Unicode knows),
/// too long (in characters, not bytes), or holds a control character
/// (U+009B among them) or a line or paragraph separator makes the
/// file a bad one, and the error names the tab, in words and as its
/// context: with no list of groups and with one.
#[test]
fn a_file_with_a_bad_tab_name_is_refused_with_the_reason() {
    let long = format!("name = \"{}\"\n", "é".repeat(65));
    for (own, reason) in [
        ("name = \"\"\n", "the name is blank"),
        ("name = \" \\t \"\n", "the name is blank"),
        ("name = \"\\u00A0\\u3000\\u2028\"\n", "the name is blank"),
        (&long, "the name is 65 characters; the most is 64"),
        (
            "name = \"api\\nweb\"\n",
            "the name holds the control character '\\n'",
        ),
        (
            "name = \"a\\u009Bb\"\n",
            "the name holds the control character '\\u{9b}'",
        ),
        (
            "name = \"a\\u2028b\"\n",
            "the name holds the line break '\\u{2028}'",
        ),
        (
            "name = \"a\\u2029b\"\n",
            "the name holds the line break '\\u{2029}'",
        ),
    ] {
        for two_groups in [false, true] {
            let text = two_tabs(own, two_groups);
            let refused = Layout::from_toml(&text).unwrap_err();
            assert_eq!(refused.downcast_ref(), Some(&Within::Tab(1)));
            let error = format!("{refused:#}");
            let reason = format!("in tab 1: {reason}");
            assert!(error.contains(&reason), "wanted {reason:?} in {error:?}");
        }
    }
}

/// What a file may hold loads as it is written, and is saved again
/// as it was: blanks at the ends put there by hand stay, and 64 `é`
/// (128 bytes) is not too long.
#[test]
fn a_name_in_a_file_loads_as_written() {
    for name in ["  web  ".to_owned(), "é".repeat(64)] {
        let text = two_tabs(&format!("name = \"{name}\"\n"), false);
        let back = restored(&text);
        assert_eq!(back.tabs[1].name(), Some(name.as_str()));
        assert_eq!(back.layout().unwrap().to_toml().unwrap(), text);
    }
}

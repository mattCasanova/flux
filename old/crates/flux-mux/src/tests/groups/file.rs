//! Groups in the saved file: written only when there is more than
//! one group or a name, read back whole, and refused with the reason
//! when the list does not describe the tabs.

use super::super::support::{mux_with_tabs, seed};
use super::{grouped, on_screen, shape};
use crate::{Layout, MuxState, Page, PaneNode, SplitAxis};

/// `mux` through the file's text and into a new mux.
pub(super) fn through_the_file(mux: &MuxState) -> (String, MuxState) {
    let text = mux.layout().unwrap().to_toml().unwrap();
    let mut back = mux_with_tabs(0);
    back.restore(&Layout::from_toml(&text).unwrap(), |_| seed(0, 80, 24))
        .unwrap();
    (text, back)
}

/// Three named groups, one of them with its front on its second tab
/// while another group is open; the ids no longer the places. All of
/// it comes back.
#[test]
fn groups_names_and_fronts_survive_the_trip() {
    let mut mux = grouped(&[1, 3, 2, 2]);
    mux.close_tab(0);
    mux.select_tab(1);
    mux.select_tab(5);
    mux.select_tab(3);
    for (k, name) in ["web", "mobile", "games"].into_iter().enumerate() {
        mux.name_group(k, Some(name.into()));
    }
    assert_eq!(shape(&mux)[0], (vec![1, 2, 3], 2));
    assert_eq!(on_screen(&mux), 4);

    let (text, back) = through_the_file(&mux);
    assert!(text.starts_with("version = 2\ncurrent_tab = 3\n"), "{text}");
    assert_eq!(text.matches("[[groups]]").count(), 3, "{text}");
    assert_eq!(text.matches("front = ").count(), 1, "{text}");
    assert!(
        text.contains("name = \"web\"\ntabs = 3\nfront = 1\n"),
        "{text}"
    );
    assert_eq!(back.groups(), mux.groups());
    assert_eq!(back.current_tab, 3);
    // In the restored mux too, group 0 comes forward on its second tab.
    let mut back = back;
    assert!(back.select_group(0));
    assert_eq!(back.current_tab, 1);
}

/// One group with no name writes today's file, at version 1; a name
/// alone is enough for a list and version 2.
#[test]
fn one_unnamed_group_writes_todays_file() {
    let mut mux = grouped(&[2]);
    mux.open_page(Page::Settings);
    let layout = mux.layout().unwrap();
    assert_eq!(layout.version, 1);
    let tab = "[[tabs]]\nfocus = 0\n\n[tabs.root]\nkind = \"pane\"\n";
    let today = format!("version = 1\ncurrent_tab = 1\n\n{tab}\n{tab}");
    assert_eq!(layout.to_toml().unwrap(), today);

    mux.name_group(0, Some("flux".into()));
    let (text, back) = through_the_file(&mux);
    let named = "version = 2\ncurrent_tab = 1\n\n[[groups]]\nname = \"flux\"\ntabs = 2\n\n";
    assert_eq!(text, format!("{named}{tab}\n{tab}"));
    assert_eq!(back.groups()[0].name, Some("flux"));
}

/// A file with two groups and one tab in each, `groups` and the
/// version as given, the second tab in front.
fn file(version: u32, groups: &str) -> String {
    let tab = "[[tabs]]\nfocus = 0\n[tabs.root]\nkind = \"pane\"\n";
    format!("version = {version}\ncurrent_tab = 1\n{groups}\n{tab}{tab}")
}

/// Each way the list can be wrong is refused, with its reason.
#[test]
fn a_bad_list_of_groups_is_refused_with_the_reason() {
    let one = "[[groups]]\ntabs = 1\n";
    let named = |name: &str| format!("[[groups]]\nname = \"{name}\"\ntabs = 1\n{one}");
    for (text, reason) in [
        (
            file(1, &format!("{one}{one}")),
            "version 1 layout has a list of groups",
        ),
        (file(2, ""), "version 2 layout has no list of groups"),
        (file(3, &format!("{one}{one}")), "it reads 1 and 2"),
        (file(2, "groups = []\n"), "the list of groups is empty"),
        (
            file(2, &format!("[[groups]]\ntabs = 0\n{one}{one}")),
            "a group holds no tabs",
        ),
        (file(2, one), "the groups hold 1 tabs, and the layout has 2"),
        (
            file(2, &format!("{one}{one}{one}")),
            "the groups hold more than the layout's 2 tabs",
        ),
        (
            file(2, "[[groups]]\ntabs = 2\nfront = 2\n"),
            "the front is tab 2, and the group holds 2",
        ),
        (
            file(2, &format!("{one}[[groups]]\ntabs = 1\nfront = 0\n")),
            "group 1 holds the tab in front, and names a front",
        ),
        (file(2, &named("")), "the name is blank"),
        (file(2, &named(" \t ")), "the name is blank"),
        (
            file(2, &named(&"é".repeat(65))),
            "the name is 65 characters",
        ),
        // Counts whose sum wraps round to the one tab there is: each is
        // refused before any is added.
        (
            format!(
                "version = 2\ncurrent_tab = 0\n{huge}{huge}[[groups]]\ntabs = 3\n\n{tab}",
                huge = "[[groups]]\ntabs = 9223372036854775807\n",
                tab = "[[tabs]]\nfocus = 0\n[tabs.root]\nkind = \"pane\"\n",
            ),
            "in group 0: a group holds 9223372036854775807 tabs; a layout holds at most 64",
        ),
    ] {
        let error = format!("{:#}", Layout::from_toml(&text).unwrap_err());
        assert!(
            error.contains(reason),
            "wanted {reason:?} in {error:?} for\n{text}"
        );
    }
}

/// What may be in the list loads: a front on a group that is not the
/// open one, a front of 0 written out, and the longest name, counted
/// in characters, not bytes.
#[test]
fn a_good_list_of_groups_loads() {
    let tab = "[[tabs]]\nfocus = 0\n[tabs.root]\nkind = \"pane\"\n";
    let groups = "[[groups]]\nname = \"é\"\ntabs = 1\n[[groups]]\ntabs = 1\nfront = 0\n";
    let text = format!("version = 2\ncurrent_tab = 0\n{groups}{}", tab.repeat(2));
    Layout::from_toml(&text).unwrap();

    let groups = "[[groups]]\ntabs = 1\n[[groups]]\ntabs = 2\nfront = 1\n";
    let text = format!("version = 2\ncurrent_tab = 0\n{groups}{}", tab.repeat(3));
    let mut mux = mux_with_tabs(0);
    mux.restore(&Layout::from_toml(&text).unwrap(), |_| seed(0, 80, 24))
        .unwrap();
    assert!(mux.select_group(1));
    assert_eq!(mux.current_tab, 2, "group 1's second tab");

    let named = format!("[[groups]]\nname = \"{}\"\ntabs = 2\n", "é".repeat(64));
    Layout::from_toml(&file(2, &named)).unwrap();
}

/// Nine groups of one tab load; ten are refused with the reason, as
/// a file with too many tabs is.
#[test]
fn a_file_with_more_than_nine_groups_is_refused() {
    let tab = "[[tabs]]\nfocus = 0\n[tabs.root]\nkind = \"pane\"\n";
    let one = "[[groups]]\ntabs = 1\n";
    let text = |count: usize| {
        format!(
            "version = 2\ncurrent_tab = 0\n{}{}",
            one.repeat(count),
            tab.repeat(count)
        )
    };
    let mut mux = mux_with_tabs(0);
    mux.restore(&Layout::from_toml(&text(9)).unwrap(), |_| seed(0, 80, 24))
        .unwrap();
    assert_eq!(mux.groups().len(), 9);
    let error = format!("{:#}", Layout::from_toml(&text(10)).unwrap_err());
    assert!(
        error.contains("the layout has 10 groups; the most allowed is 9"),
        "{error}"
    );
}

/// A tab that cannot be pictured (a page among its panes, which
/// should never be) is left out of the file, and its group's count
/// with it; a group with nothing left in the picture is left out.
#[test]
fn a_tab_left_out_of_the_picture_is_left_out_of_its_group() {
    let mut mux = grouped(&[1, 2, 1]);
    mux.select_tab(2);
    mux.select_tab(3);
    for place in [0, 2] {
        let pane = std::mem::replace(&mut mux.tabs[place].root, PaneNode::Page(Page::Settings));
        mux.tabs[place].root = PaneNode::Split {
            axis: SplitAxis::Horizontal,
            ratio: 0.5,
            first: Box::new(pane),
            second: Box::new(PaneNode::Page(Page::Settings)),
        };
    }
    let text = mux.layout().unwrap().to_toml().unwrap();
    let groups = "[[groups]]\ntabs = 1\n\n[[groups]]\ntabs = 1\n\n";
    assert!(
        text.starts_with(&format!("version = 2\ncurrent_tab = 1\n\n{groups}[[tabs]]")),
        "{text}"
    );
}

use std::error::Error as _;
use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt as _;
use std::path::PathBuf;

use flux_mux::{Axis, BadLayout, Layout, NodeLayout, TabLayout};
use flux_session::{Holder, Unread, Unwritten, from_text, to_text};
use flux_testlog::{at, logged};
use log::Level;

use crate::given::{HOME, one_tab, pane, split, three_tabs};

fn text_of(layout: &Layout) -> String {
    to_text(layout).unwrap_or_else(|error| panic!("{error}"))
}

const ONE_PANE: &str = "\
current_tab = 0
version = 1

[[tabs]]
focus = 0

[tabs.root]
folder = \"/Users/someone\"
kind = \"pane\"
";

// A split, as a file's text, with `second` put where its second side goes.
fn split_text(at: &str, second: &str) -> String {
    format!(
        "[{at}]\nkind = \"split\"\naxis = \"across\"\nratio = 0.5\n\
         [{at}.first]\nkind = \"pane\"\n{second}"
    )
}

// A file of one tab whose room is `root`, written under `[tabs.root]`.
fn file_with(root: &str) -> String {
    format!("version = 1\ncurrent_tab = 0\n[[tabs]]\nfocus = 0\n{root}")
}

// So many panes, each split from the one before: as deep as they go.
fn chain_text(panes: usize) -> String {
    let mut at = String::from("tabs.root");
    let mut text = String::new();
    for _ in 1..panes {
        text.push_str(&split_text(&at, ""));
        at.push_str(".second");
    }
    let last = format!("[{at}]\nkind = \"pane\"\n");
    text.push_str(&last);
    file_with(&text)
}

#[test]
fn one_tab_of_one_pane_is_written_as_these_lines() {
    assert_eq!(text_of(&one_tab(pane(HOME))), ONE_PANE);
    assert_eq!(from_text(ONE_PANE), Ok(one_tab(pane(HOME))));
}

#[test]
fn what_is_written_is_read_back_as_it_was() {
    let layout = three_tabs();
    let text = text_of(&layout);
    assert_eq!(from_text(&text), Ok(layout));
    assert!(text.contains("axis = \"down\"") && text.contains("axis = \"across\""));
    assert!(text.contains("folder = \"/Users/someone/my work\""));
}

#[test]
fn a_layout_that_could_not_be_built_again_is_not_written() {
    let no_tabs = Layout {
        current: 0,
        tabs: Vec::new(),
    };
    assert_eq!(to_text(&no_tabs), Err(Unwritten::Bad(BadLayout::NoTabs)));
    let thin = one_tab(split(Axis::Across, 0.01, pane(HOME), pane(HOME)));
    let refused = to_text(&thin).expect_err("a share no drag leaves");
    assert_eq!(
        refused.to_string(),
        "it holds tabs that could not be built again"
    );
    let cause = refused.source().expect("the mux's own reason");
    assert!(
        cause.to_string().starts_with("tab 1 has a split"),
        "{cause}"
    );
}

#[test]
fn a_folder_whose_name_is_not_text_is_left_out_and_the_log_says_so_without_it() {
    let odd = PathBuf::from(OsStr::from_bytes(b"/tmp/\xff\xfe"));
    let layout = one_tab(NodeLayout::Pane { folder: Some(odd) });
    let (text, said) = logged(|| text_of(&layout));
    let no_folder = one_tab(NodeLayout::Pane { folder: None });
    assert_eq!(from_text(&text), Ok(no_folder));
    assert_eq!(
        at(&said, Level::Warn),
        ["a pane's folder has a name that is not text: it is not saved"]
    );
}

#[test]
fn a_file_of_another_version_or_of_none_is_refused() {
    let newer = ONE_PANE.replace("version = 1", "version = 2");
    assert_eq!(from_text(&newer), Err(Unread::Version { found: 2 }));
    let none = ONE_PANE.replace("version = 1\n", "");
    let missing = Unread::Missing {
        holder: Holder::File,
        key: "version",
    };
    assert_eq!(from_text(&none), Err(missing));
    assert_eq!(missing.to_string(), "the file has no `version`");
    assert_eq!(
        Unread::Version { found: 2 }.to_string(),
        "it is version 2, and this Flux reads version 1"
    );
}

#[test]
fn a_line_this_flux_does_not_know_is_refused_wherever_it_is() {
    let split = file_with(&split_text(
        "tabs.root",
        "[tabs.root.second]\nkind = \"pane\"\n",
    ));
    for (file, holder) in [
        (format!("name = \"x\"\n{ONE_PANE}"), Holder::File),
        (
            ONE_PANE.replace("focus = 0", "focus = 0\nzoomed = true"),
            Holder::Tab,
        ),
        (ONE_PANE.replace("kind", "cwd = \"/\"\nkind"), Holder::Pane),
        (
            split.replace("ratio = 0.5", "ratio = 0.5\nlocked = true"),
            Holder::Split,
        ),
    ] {
        assert_eq!(from_text(&file), Err(Unread::Unknown { holder }), "{file}");
    }
    let _read = from_text(&split).unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(
        Unread::Unknown {
            holder: Holder::Tab
        }
        .to_string(),
        "a tab holds a line this Flux does not know"
    );
}

#[test]
fn a_line_that_holds_the_wrong_thing_is_named_with_what_it_was_to_hold() {
    let split = file_with(&split_text(
        "tabs.root",
        "[tabs.root.second]\nkind = \"pane\"\n",
    ));
    let wrong = |holder, key, wanted| Unread::Wrong {
        holder,
        key,
        wanted,
    };
    let whole = "a whole number from 0 up";
    for (file, refused) in [
        (
            ONE_PANE.replace("current_tab = 0", "current_tab = \"0\""),
            wrong(Holder::File, "current_tab", whole),
        ),
        (
            ONE_PANE.replace("focus = 0", "focus = -1"),
            wrong(Holder::Tab, "focus", whole),
        ),
        (
            ONE_PANE.replace("focus = 0", "focus = 0.0"),
            wrong(Holder::Tab, "focus", whole),
        ),
        (
            ONE_PANE.replace("\"pane\"", "\"window\""),
            wrong(Holder::Node, "kind", "\"pane\" or \"split\""),
        ),
        (
            ONE_PANE.replace("\"pane\"", "7"),
            wrong(Holder::Node, "kind", "text"),
        ),
        (
            ONE_PANE.replace("\"/Users/someone\"", "7"),
            wrong(Holder::Pane, "folder", "text"),
        ),
        (
            split.replace("\"across\"", "\"sideways\""),
            wrong(Holder::Split, "axis", "\"across\" or \"down\""),
        ),
        (
            split.replace("ratio = 0.5", "ratio = 1"),
            wrong(Holder::Split, "ratio", "a number with a point"),
        ),
        (
            split.replace("[tabs.root.first]\nkind = \"pane\"\n", "first = 3\n"),
            wrong(Holder::Split, "first", "a table"),
        ),
    ] {
        assert_eq!(from_text(&file), Err(refused), "{file}");
    }
    assert_eq!(
        wrong(Holder::Split, "ratio", "a number with a point").to_string(),
        "a split has a `ratio` that is not a number with a point"
    );
}

#[test]
fn tabs_that_are_no_list_of_tables_are_refused() {
    let refused = Unread::Wrong {
        holder: Holder::File,
        key: "tabs",
        wanted: "a list of tables",
    };
    for tabs in ["3", "[3]", "\"none\""] {
        let file = format!("version = 1\ncurrent_tab = 0\ntabs = {tabs}\n");
        assert_eq!(from_text(&file), Err(refused), "{file}");
    }
}

#[test]
fn a_line_that_is_not_there_is_named() {
    let split = file_with(&split_text(
        "tabs.root",
        "[tabs.root.second]\nkind = \"pane\"\n",
    ));
    let missing = |holder, key| Unread::Missing { holder, key };
    for (file, refused) in [
        (
            "version = 1\ncurrent_tab = 0\n".to_owned(),
            missing(Holder::File, "tabs"),
        ),
        (
            ONE_PANE.replace("focus = 0\n", ""),
            missing(Holder::Tab, "focus"),
        ),
        (
            ONE_PANE.replace("kind = \"pane\"\n", ""),
            missing(Holder::Node, "kind"),
        ),
        (
            split.replace("ratio = 0.5\n", ""),
            missing(Holder::Split, "ratio"),
        ),
        (
            split.replace("[tabs.root.second]\nkind = \"pane\"\n", ""),
            missing(Holder::Split, "second"),
        ),
    ] {
        assert_eq!(from_text(&file), Err(refused), "{file}");
    }
    assert_eq!(
        missing(Holder::Split, "second").to_string(),
        "a split has no `second`"
    );
}

#[test]
fn what_is_read_is_checked_as_any_layout_is() {
    let no_such_pane = ONE_PANE.replace("focus = 0", "focus = 4");
    let refused = from_text(&no_such_pane).expect_err("one pane");
    let cause = BadLayout::NoSuchPane {
        tab: 0,
        focus: 4,
        panes: 1,
    };
    assert_eq!(refused, Unread::Bad(cause));
    assert_eq!(refused.to_string(), "it holds tabs that cannot be built");
    assert_eq!(
        refused.source().map(ToString::to_string),
        Some(cause.to_string())
    );
    let no_tabs = "version = 1\ncurrent_tab = 0\ntabs = []\n";
    assert_eq!(from_text(no_tabs), Err(Unread::Bad(BadLayout::NoTabs)));
}

#[test]
fn a_tab_as_deep_as_one_may_be_is_read_and_one_deeper_is_not_followed_down() {
    let full = from_text(&chain_text(32)).unwrap_or_else(|error| panic!("{error}"));
    let TabLayout { root, .. } = &full.tabs[0];
    assert!(matches!(root, NodeLayout::Split { .. }));
    assert_eq!(from_text(&chain_text(33)), Err(Unread::TooDeep));
}

// As deep as a file of the most bytes read can name a table. The
// library that reads TOML stops long before, so nothing follows it down.
#[test]
fn one_line_that_names_a_table_half_a_million_deep_is_refused_and_flux_goes_on() {
    let deep = format!(
        "version = 1\ncurrent_tab = 0\n[[tabs]]\nfocus = 0\n[tabs.root{}]\nkind = \"pane\"\n",
        ".a".repeat(500_000)
    );
    assert_eq!(from_text(&deep), Err(Unread::NotToml { line: Some(5) }));
}

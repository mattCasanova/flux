//! Names a person gives tabs and groups: one rule for what is kept of
//! a name typed, and a tab's name held by the tab whatever goes on
//! around it. Names in the saved file are in `file.rs`.

use super::support::{mux_with_tabs, seed};
use crate::{MOST_NAME_CHARS, MuxState, Page, SplitAxis, Tab};
use flux_types::Rect;

mod file;

/// How a name typed for a tab or a group comes out.
type Kept = fn(&str) -> Option<String>;

/// What a tab is called once `typed` is given it.
fn kept_for_a_tab(typed: &str) -> Option<String> {
    let mut mux = mux_with_tabs(1);
    assert!(mux.name_tab(0, Some(typed.to_owned())));
    mux.tabs[0].name().map(str::to_owned)
}

/// What a group is called once `typed` is given it.
fn kept_for_a_group(typed: &str) -> Option<String> {
    let mut mux = mux_with_tabs(1);
    assert!(mux.name_group(0, Some(typed.to_owned())));
    mux.groups()[0].name.map(str::to_owned)
}

const BOTH: [Kept; 2] = [kept_for_a_tab, kept_for_a_group];

/// The name of the tab with id `id`, wherever it is now.
fn name_of(mux: &MuxState, id: u64) -> Option<&str> {
    let tab = mux.tabs.iter().find(|tab| tab.id == id);
    tab.expect("the tab is still there").name()
}

/// Every tab's name, in order.
fn names(mux: &MuxState) -> Vec<Option<&str>> {
    mux.tabs.iter().map(Tab::name).collect()
}

#[test]
fn a_tab_is_named_and_a_blank_name_takes_the_name_away() {
    let mut mux = mux_with_tabs(2);
    assert!(mux.name_tab(1, Some("api".into())));
    assert_eq!(mux.tabs[1].name(), Some("api"));
    assert_eq!(mux.tabs[0].name(), None, "only the tab named");
    for blank in [None, Some(""), Some("   "), Some(" \t\n ")] {
        assert!(mux.name_tab(1, Some("api".into())));
        assert!(mux.name_tab(1, blank.map(str::to_owned)), "{blank:?}");
        assert_eq!(mux.tabs[1].name(), None, "{blank:?}");
    }
}

/// Seventy `é` are 140 bytes: a cut by bytes keeps 32 of them.
#[test]
fn a_name_is_cut_to_64_characters_not_bytes() {
    assert_eq!(MOST_NAME_CHARS, 64);
    for kept in BOTH {
        assert_eq!(kept(&"é".repeat(70)), Some("é".repeat(64)));
        assert_eq!(kept(&"é".repeat(64)), Some("é".repeat(64)));
    }
}

/// The blanks at both ends go, and again at the end of a name the
/// cut leaves ending in one.
#[test]
fn blanks_at_the_ends_are_cut_for_a_tab_and_a_group() {
    for kept in BOTH {
        assert_eq!(kept("  web  ").as_deref(), Some("web"));
        assert_eq!(kept(" my  site\u{a0}").as_deref(), Some("my  site"));
        let long = format!("{} {}", "a".repeat(63), "b".repeat(10));
        assert_eq!(kept(&long), Some("a".repeat(63)));
        let long = format!("   {}", "a".repeat(64));
        assert_eq!(kept(&long), Some("a".repeat(64)), "the blanks go first");
        let long = format!("{}{}", " ".repeat(10), "a".repeat(60));
        assert_eq!(kept(&long), Some("a".repeat(60)), "ten blanks go first");
    }
}

/// A newline or a tab typed or pasted is dropped, not kept as a
/// blank; they go before the blanks are cut, so none is left at an
/// end.
#[test]
fn control_characters_typed_are_dropped() {
    for kept in BOTH {
        assert_eq!(kept("api\nweb\tdocs").as_deref(), Some("apiwebdocs"));
        assert_eq!(kept("\u{7} web \u{1b}").as_deref(), Some("web"));
        assert_eq!(kept("\r\n\t\u{7f}"), None);
        let long = format!("{}web", "\n".repeat(64));
        assert_eq!(kept(&long).as_deref(), Some("web"), "they do not count");
    }
}

/// The line and paragraph separators (U+2028, U+2029) break a line
/// as a newline does, though they are not control characters: typed
/// or pasted, they are dropped as a newline is. Fails on a name that
/// holds a line break.
#[test]
fn line_and_paragraph_separators_typed_are_dropped() {
    for kept in BOTH {
        assert_eq!(kept("a\u{2028}b\u{2029}c").as_deref(), Some("abc"));
        assert_eq!(kept("\u{2029} web \u{2028}").as_deref(), Some("web"));
        assert_eq!(kept("\u{2028}\u{2029}"), None);
    }
}

/// A page, and a place past the end, take no name, nor take one away:
/// the names the shells already hold are as they were.
#[test]
fn a_page_and_a_tab_not_there_are_not_named() {
    let mut mux = mux_with_tabs(2);
    assert!(mux.name_tab(0, Some("web".into())));
    assert!(mux.name_tab(1, Some("api".into())));
    mux.open_page(Page::Settings);
    let page = mux.current_tab;
    assert_eq!(mux.tabs[page].page(), Some(Page::Settings));
    for name in [Some("prefs"), None] {
        assert!(!mux.name_tab(page, name.map(str::to_owned)), "{name:?}");
        assert!(!mux.name_tab(3, name.map(str::to_owned)), "{name:?}");
        assert_eq!(names(&mux), [Some("web"), Some("api"), None], "{name:?}");
    }
}

/// The name is the tab's, not its focused pane's: it stays through a
/// split, the focus moving back to the first pane, and zoom; and
/// zoomed, it can still be taken away.
#[test]
fn a_tab_keeps_its_name_through_splits_focus_and_zoom() {
    let mut mux = mux_with_tabs(2);
    let id = mux.tabs[1].id;
    assert!(mux.name_tab(1, Some("api".into())));

    let first = mux.tabs[1].focus;
    mux.split_focused(SplitAxis::Horizontal, seed(0, 80, 24))
        .unwrap();
    assert_eq!(name_of(&mux, id), Some("api"), "after a split");
    let tab = mux.focused_tab_mut().unwrap();
    tab.layout(Rect::new(0.0, 0.0, 800.0, 600.0), 1.0);
    assert!(tab.focus_direction(-1, 0));
    assert_eq!(tab.focus, first);
    assert_eq!(name_of(&mux, id), Some("api"), "after the focus moved");
    assert!(mux.focused_tab_mut().unwrap().toggle_zoom());
    assert_eq!(name_of(&mux, id), Some("api"), "zoomed");
    assert_eq!(
        names(&mux),
        [None, Some("api")],
        "the name went nowhere else"
    );
    assert!(mux.name_tab(1, None));
    assert_eq!(names(&mux), [None, None], "taken away while zoomed");
}

/// Panes closing inside the named tab leave its name, by both roads,
/// each time the first pane being the one that goes: closed while it
/// has the focus, and its shell exiting.
#[test]
fn a_tab_keeps_its_name_when_its_panes_close() {
    let mut mux = mux_with_tabs(1);
    let id = mux.tabs[0].id;
    assert!(mux.name_tab(0, Some("api".into())));
    for _ in 0..2 {
        mux.split_focused(SplitAxis::Horizontal, seed(0, 80, 24))
            .unwrap();
    }
    let first = mux.tabs[0].root.ids()[0];
    mux.tabs[0].focus = first;
    assert!(!mux.close_focused_pane(), "two panes are left");
    assert!(!mux.tabs[0].root.contains(first));
    assert_eq!(name_of(&mux, id), Some("api"), "the focused pane closed");

    let first = mux.tabs[0].root.ids()[0];
    assert_eq!(mux.remove_pane_anywhere(first), None, "one pane is left");
    assert_eq!(mux.tabs[0].root.ids().len(), 1);
    assert_eq!(name_of(&mux, id), Some("api"), "a shell exited");
}

/// The name goes with its tab: down into the next group, back up, down
/// again and down inside the group, and through another tab's close
/// that takes that tab's group with it.
#[test]
fn a_tab_keeps_its_name_through_moves_and_closes() {
    let mut mux = mux_with_tabs(2);
    mux.create_group(seed(0, 80, 24)).unwrap();
    let (other, id) = (mux.tabs[0].id, mux.tabs[1].id);
    assert!(mux.name_tab(1, Some("api".into())));
    assert!(mux.select_tab(1));
    let group_in_front = |mux: &MuxState| mux.open_group().unwrap();

    for (step, group, after) in [
        (1, 1, "into the next group"),
        (-1, 0, "back up"),
        (1, 1, "down again"),
        (1, 1, "down inside the group"),
    ] {
        assert!(mux.step_tab(step), "{after}");
        assert_eq!(group_in_front(&mux), group, "{after}");
        assert_eq!(mux.tabs[mux.current_tab].id, id, "{after}");
        assert_eq!(name_of(&mux, id), Some("api"), "{after}");
    }

    let at = mux.tabs.iter().position(|tab| tab.id == other).unwrap();
    mux.close_tab(at);
    assert_eq!(mux.groups().len(), 1, "the other tab's group went");
    assert_eq!(
        names(&mux),
        [None, Some("api")],
        "after another tab's close"
    );
}

/// A tab in a group that is not open is named where it is: nothing
/// comes in front.
#[test]
fn a_tab_outside_the_open_group_is_named() {
    let mut mux = mux_with_tabs(2);
    mux.create_group(seed(0, 80, 24)).unwrap();
    assert_eq!(mux.open_group(), Some(1));
    assert!(mux.name_tab(0, Some("web".into())));
    assert_eq!(names(&mux), [Some("web"), None, None]);
    assert_eq!((mux.open_group(), mux.current_tab), (Some(1), 2));
}

/// Characters to try in names: every control character, every blank
/// std knows, some that draw nothing or turn text round, some a file
/// must quote, and a spread of the rest.
fn spread() -> Vec<char> {
    let every = (0..=u32::from(char::MAX)).filter_map(char::from_u32);
    let mut chars: Vec<char> = every
        .clone()
        .filter(|c| c.is_control() || c.is_whitespace())
        .collect();
    chars.extend(every.step_by(997));
    chars.extend("\u{200b}\u{feff}\u{ad}\u{301}\u{202e}\u{2066}é界🦀\"\\#'".chars());
    chars
}

/// Whatever is kept of a name typed, a file may hold: a name given
/// never stops the session saving.
#[test]
fn what_is_kept_of_a_typed_name_a_file_may_hold() {
    let mut held = 0;
    for c in spread() {
        let one = c.to_string();
        for typed in [
            one.clone(),
            format!("a{c}b"),
            format!("{c}web{c}"),
            one.repeat(70),
            format!("{}{c}b", "a".repeat(63)),
        ] {
            if let Some(name) = crate::name::kept(Some(typed.clone())) {
                crate::name::check(&name)
                    .unwrap_or_else(|e| panic!("{typed:?} is kept as {name:?}: {e:#}"));
                held += 1;
            }
        }
    }
    assert!(held > 4000, "only {held} names were kept");
}

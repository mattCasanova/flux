// The sidebar's search field, searching the tabs.

use std::time::Instant;

use flux_input::{Modifiers, NamedKey};
use flux_math::{Point, Rect};
use flux_mux::Mux;
use flux_testscene::{Given, named, typed};
use flux_views::{Context, Hit, Sidebar, SidebarHit, View as _};

use crate::helpers::AsContext as _;
use crate::rows::{Said, drawn_at, full, said, says, tabs};

const BOUNDS: Rect = Rect::new(0.0, 34.0, 230.0, 566.0);
const ON_THE_FIRST_ROW: Point = Point::new(100.0, 96.0);
const ON_THE_SECOND_ROW: Point = Point::new(100.0, 142.0);

// Three tabs in the one folder, `flux`: vim on `main`, cargo on
// `fix/parser`, and a shell that says nothing.
fn three() -> (Given, Said) {
    tabs([
        says(Some("vim notes.md"), Some("main"), None),
        says(Some("cargo build"), Some("fix/parser"), None),
        says(None, None, None),
    ])
}

// With the keys in its field and this typed there.
fn searching(text: &str) -> Sidebar {
    let mut sidebar = full();
    assert!(sidebar.press(SidebarHit::Search, &mut Mux::new(None)));
    if !text.is_empty() {
        assert!(sidebar.key(&typed(text), Modifiers::default()));
    }
    sidebar
}

// The rows' words, less what is in the field.
fn rows(sidebar: &Sidebar, tabs: &(Given, Said)) -> Vec<String> {
    let list = drawn_at(sidebar, 230.0, tabs, Instant::now(), None);
    said(&list).into_iter().map(str::to_owned).collect()
}

fn hit(sidebar: &Sidebar, (given, said): &(Given, Said), at: Point) -> Option<Hit> {
    let context = Context {
        frames: said,
        ..given.context(None)
    };
    sidebar.hit(BOUNDS, context, at)
}

#[test]
fn while_the_field_has_the_keys_only_the_tabs_its_words_are_found_in_have_rows() {
    let tabs = three();
    let all = rows(&full(), &tabs);
    assert_eq!(all.len(), 5, "{all:?}");
    assert_eq!(rows(&searching(""), &tabs), all, "nothing is looked for");
    let vim = rows(&searching("VIM"), &tabs);
    assert_eq!(vim, ["flux", "vim notes.md \u{b7} main"], "in any case");
    // Every word, each wherever it is: what runs, and the branch.
    let cargo = rows(&searching(" parser  cargo "), &tabs);
    assert_eq!(cargo, ["flux", "cargo build \u{b7} fix/parser"]);
    // The folder finds them all, by its path from home, and the name of
    // whose home it is finds none.
    assert_eq!(rows(&searching("flux"), &tabs), all);
    assert_eq!(rows(&searching("~/fl"), &tabs), all);
    assert_eq!(rows(&searching("someone"), &tabs), ["No tab found"]);
    // No word is found across two of a tab's lines, or two tabs.
    assert_eq!(rows(&searching("main cargo"), &tabs), ["No tab found"]);
    assert_eq!(rows(&searching("fluxvim"), &tabs), ["No tab found"]);
}

#[test]
fn a_row_found_is_drawn_first_and_a_press_on_it_is_a_press_on_its_tab() {
    let tabs = three();
    let sidebar = searching("cargo");
    let second_tab = Some(Hit::Sidebar(SidebarHit::Row(1)));
    assert_eq!(hit(&sidebar, &tabs, ON_THE_FIRST_ROW), second_tab);
    let ground = Some(Hit::Sidebar(SidebarHit::Ground));
    assert_eq!(hit(&sidebar, &tabs, ON_THE_SECOND_ROW), ground);
    let (mut given, said) = tabs;
    let mut sidebar = sidebar;
    assert!(sidebar.press(SidebarHit::Row(1), &mut given.tabs));
    assert_eq!(given.tabs.current(), 1);
    // The keys have left the field, so every tab has its row again.
    assert!(!sidebar.has_keys());
    let all = (given, said);
    assert_eq!(rows(&sidebar, &all).len(), 5);
    assert_eq!(hit(&sidebar, &all, ON_THE_SECOND_ROW), second_tab);
    assert_eq!(sidebar.search().text(), "cargo", "what was typed stays");
}

#[test]
fn enter_goes_to_the_first_tab_found_and_ends_the_search() {
    let (mut given, said) = three();
    let enter = named(NamedKey::Enter);
    let home = given.home.clone();
    let pick =
        |sidebar: &mut Sidebar, tabs: &mut Mux| sidebar.picks(&enter, tabs, &said, home.as_deref());
    let mut sidebar = searching("build");
    assert_eq!(pick(&mut sidebar, &mut given.tabs), Some(true));
    assert_eq!((given.tabs.current(), sidebar.has_keys()), (1, false));
    assert_eq!(pick(&mut sidebar, &mut given.tabs), None, "no search");
    // With no tab found it does nothing, and with nothing typed it is no
    // key of the search's.
    let mut none = searching("zz");
    assert_eq!(pick(&mut none, &mut given.tabs), Some(false));
    assert_eq!((given.tabs.current(), none.has_keys()), (1, true));
    let mut empty = searching("");
    assert_eq!(pick(&mut empty, &mut given.tabs), None);
    let typed_key = typed("b");
    let other = none.picks(&typed_key, &mut given.tabs, &said, home.as_deref());
    assert_eq!(other, None, "another key is the field's");
}

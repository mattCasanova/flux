//! Rule 6's scanner, tried on what it must find and what it must
//! let be.

use super::*;
use crate::known::file;

/// How the code names `Action` and `Area`: `r` for each read, `b`
/// for each build, in order.
fn kinds(text: &str) -> String {
    let file = SourceFile::of("crates/flux-app/src/a.rs", text);
    let kinds = mentions(&file).into_iter();
    kinds
        .map(|mention| if mention.read { 'r' } else { 'b' })
        .collect()
}

#[test]
fn a_variant_is_read_in_a_pattern_or_a_comparison() {
    assert_eq!(
        kinds(
            "fn a(x: Action) {\n    match x {\n        Action::Copy | Action::Paste => copy(),\n        other => run(other),\n    }\n}\n"
        ),
        "rr"
    );
    assert_eq!(
        kinds(
            "fn a(x: Option<Action>) {\n    match x {\n        Some(Action::Copy) => {}\n        _ => {}\n    }\n}\n"
        ),
        "r"
    );
    assert_eq!(
        kinds("fn a(x: Action) { if x == Action::Copy { copy() } }\n"),
        "r"
    );
    assert_eq!(
        kinds("fn a(x: Action) { if Action::Copy != x { copy() } }\n"),
        "r"
    );
    assert_eq!(
        kinds("fn a(x: Action) { if let Action::Copy = x { copy() } }\n"),
        "r"
    );
    assert_eq!(
        kinds("fn a(x: Option<Action>) { let Some(Action::Copy) = x else { return }; }\n"),
        "r"
    );
    assert_eq!(
        kinds("fn a(x: Action) { if matches!(x, Action::Copy | Action::Paste) { copy() } }\n"),
        "rr"
    );
    assert_eq!(
        kinds("fn a(x: Action) { if ok && let Some(Action::Find) = pick(x) { find() } }\n"),
        "r"
    );
    // A category's own `Action` is an `Action` too.
    assert_eq!(
        kinds(
            "fn a(x: tabs::Action) {\n    match x {\n        tabs::Action::NewTab => new(),\n    }\n}\n"
        ),
        "r"
    );
    // So is `Area`, an action as its category's own.
    assert_eq!(
        kinds(
            "fn a(x: Action) {\n    match x.area() {\n        Area::Tabs(own) => tab(own),\n        Area::View(own) => view(own),\n    }\n}\n"
        ),
        "rr"
    );
    assert_eq!(
        kinds("fn a(x: Action) { if matches!(x.area(), Area::Tabs(_)) { tab() } }\n"),
        "r"
    );
}

#[test]
fn a_variant_handed_on_is_built() {
    assert_eq!(kinds("fn a() -> Action { Action::Copy }\n"), "b");
    assert_eq!(
        kinds("fn a(app: &mut App) { let copy = Action::Copy; app.run_action(copy); }\n"),
        "b"
    );
    assert_eq!(
        kinds(
            "fn a(x: Kind) -> Action {\n    match x {\n        Kind::A => Action::Copy,\n    }\n}\n"
        ),
        "b"
    );
    assert_eq!(
        kinds("const ITEMS: [Entry; 2] = [Do(Action::Copy), Do(Action::Paste)];\n"),
        "bb"
    );
    assert_eq!(
        kinds("fn a(t: tabs::Action) -> Area { Area::Tabs(t) }\n"),
        "b"
    );
    assert_eq!(
        kinds(
            "fn a(x: Action) -> Area {\n    match x {\n        Action::NewTab => Area::Tabs(tabs::Action::NewTab),\n    }\n}\n"
        ),
        "rbb"
    );
}

#[test]
fn what_is_not_a_variant_of_the_enum_is_not_counted() {
    assert_eq!(
        kinds("fn a() { for x in Action::ALL { Action::from_name(x.name()); } }\n"),
        ""
    );
    assert_eq!(
        kinds(
            "fn a(x: Mouse) {\n    match x {\n        Mouse::Action(a) => run(a),\n        MouseAction::Up => {}\n    }\n}\n"
        ),
        ""
    );
    assert_eq!(
        kinds("// Action::Copy\nfn a() { say(\"Action::Copy\") }\n"),
        ""
    );
    assert_eq!(
        kinds(
            "#[cfg(test)]\nmod tests {\n    fn a(x: Action) { assert!(x == Action::Copy); }\n}\n"
        ),
        ""
    );
}

fn judged(name: &str, text: &str) -> Vec<String> {
    let source = SourceFile::of(name, text);
    let readers = [(
        Named::Action,
        function(
            "crates/flux-app/src/app/keyboard.rs",
            "run_action",
            "the one place",
        ),
    )];
    let builders = [file("crates/flux-app/src/menu.rs", "the menu's items")];
    // Only the exceptions this one file could use, so that none
    // is called stale.
    let readers: Vec<(Named, Known)> = readers
        .into_iter()
        .filter(|(_, known)| known.file == name)
        .collect();
    let builders: Vec<Known> = builders
        .into_iter()
        .filter(|known| known.file == name)
        .collect();
    faults(&[&source], &readers, &builders, &[])
}

#[test]
fn a_read_is_for_the_named_function_not_its_file() {
    let acts = "impl App {\n    fn run_action(&mut self, x: Action) {\n        match x {\n            Action::Copy => self.copy(),\n        }\n    }\n}\n";
    assert_eq!(judged("crates/flux-app/src/app/keyboard.rs", acts), [""; 0]);
    let also = "impl App {\n    fn also(&mut self, x: Action) {\n        if x == Action::Paste { self.paste() }\n    }\n}\n";
    let beside = format!("{acts}{also}");
    assert_eq!(
        judged("crates/flux-app/src/app/keyboard.rs", &beside),
        [
            "crates/flux-app/src/app/keyboard.rs:10: an `Action` is read: if x == Action::Paste { self.paste() }"
        ]
    );
}

/// What the rule finds in one file, judged by the rule's own
/// lists. A name on them that this one file does not need is
/// left out.
fn judged_by_the_rule(name: &str, text: &str) -> Vec<String> {
    let source = SourceFile::of(name, text);
    let found = faults(&[&source], &READERS, &BUILDERS, &[]);
    let needed = found.into_iter();
    needed
        .filter(|fault| !fault.ends_with("take it off the list"))
        .collect()
}

#[test]
fn run_action_may_not_read_an_action() {
    let acts = "impl App {\n    fn run_action(&mut self, x: Action) -> bool {\n        match x {\n            Action::Copy => self.handle_copy(),\n        }\n    }\n}\n";
    assert_eq!(
        judged_by_the_rule(KEYBOARD, acts),
        [
            "crates/flux-app/src/app/keyboard.rs:4: an `Action` is read: Action::Copy => self.handle_copy(),"
        ]
    );
}

#[test]
fn a_category_function_may_not_read_an_area() {
    let acts = "impl App {\n    fn run_tab_action(&mut self, x: Action) -> bool {\n        match x.area() {\n            Area::Tabs(own) => self.tab(own),\n        }\n    }\n}\n";
    assert_eq!(
        judged_by_the_rule(KEYBOARD, acts),
        [
            "crates/flux-app/src/app/keyboard.rs:4: an `Area` is read: Area::Tabs(own) => self.tab(own),"
        ]
    );
}

#[test]
fn on_settings_may_not_read_an_area() {
    let asks = "fn on_settings(action: Action) -> OnSettings {\n    match action.area() {\n        Area::Panes(_) => OnSettings::HasNothingToActOn,\n    }\n}\n";
    assert_eq!(
        judged_by_the_rule("crates/flux-app/src/app/settings.rs", asks),
        [
            "crates/flux-app/src/app/settings.rs:3: an `Area` is read: Area::Panes(_) => OnSettings::HasNothingToActOn,"
        ]
    );
}

#[test]
fn a_type_alias_of_either_enum_is_refused() {
    let mouse = "crates/flux-app/src/app/mouse.rs";
    assert_eq!(
        judged_by_the_rule(mouse, "type A = crate::keys::Area;\n"),
        [
            "crates/flux-app/src/app/mouse.rs:1: `Action` or `Area` under another name: type A = crate::keys::Area;"
        ]
    );
    assert_eq!(judged_by_the_rule(mouse, "type B = Action;\n").len(), 1);
    // Not an alias of either.
    assert_eq!(judged_by_the_rule(mouse, "type A = Vec<Area>;\n"), [""; 0]);
    assert_eq!(judged_by_the_rule(mouse, "type A = SubArea;\n"), [""; 0]);
    assert_eq!(
        judged_by_the_rule(mouse, "type B = keys::MouseAction;\n"),
        [""; 0]
    );
}

#[test]
fn a_variant_under_another_name_is_refused_where_it_may_be_built() {
    let palette = "crates/flux-app/src/palette.rs";
    let renamed =
        |line: &str| judged_by_the_rule(palette, &format!("fn cheat_sheet() {{\n    {line}\n}}\n"));
    assert_eq!(
        renamed("use crate::keys::Area::Tabs as T;"),
        [
            "crates/flux-app/src/palette.rs:2: `Action` or `Area` under another name: use crate::keys::Area::Tabs as T;"
        ]
    );
    assert_eq!(renamed("use crate::keys::Action::Copy as C;").len(), 1);
    assert_eq!(renamed("use crate::keys::Area;"), [""; 0]);
    // Under its own name it is a build: a fault where none may be.
    assert_eq!(
        judged_by_the_rule(
            "crates/flux-app/src/app/mouse.rs",
            "use crate::keys::Area::Tabs;\n"
        ),
        ["crates/flux-app/src/app/mouse.rs:1: an `Area` is built: use crate::keys::Area::Tabs;"]
    );
}

/// Each reader on the rule's own list reads the one name it is
/// listed with.
#[test]
fn each_reader_reads_its_own_name() {
    let area = "    fn run_action(&mut self, x: Action) -> bool {\n        match x.area() {\n            Area::Tabs(own) => self.run_tab_action(own),\n        }\n    }\n";
    let action = "    fn run_tab_action(&mut self, x: tabs::Action) -> bool {\n        match x {\n            tabs::Action::NewTab => self.new_tab(),\n        }\n    }\n";
    let acts = format!("impl App {{\n{area}{action}}}\n");
    assert_eq!(judged_by_the_rule(KEYBOARD, &acts), [""; 0]);
}

#[test]
fn an_area_read_anywhere_else_is_a_fault() {
    let elsewhere = "impl App {\n    fn click(&mut self, x: Action) -> bool {\n        match x.area() {\n            Area::Tabs(own) => self.run_tab_action(own),\n        }\n    }\n}\n";
    assert_eq!(
        judged_by_the_rule("crates/flux-app/src/app/mouse.rs", elsewhere),
        [
            "crates/flux-app/src/app/mouse.rs:4: an `Area` is read: Area::Tabs(own) => self.run_tab_action(own),"
        ]
    );
}

#[test]
fn a_file_that_builds_actions_may_not_read_one() {
    let builds = "fn items() -> Vec<Action> { vec![Action::Copy, Action::Paste] }\n";
    assert_eq!(judged("crates/flux-app/src/menu.rs", builds), [""; 0]);
    let reads = "fn items() -> Vec<Action> { vec![Action::Copy] }\nfn pick(x: Action) { if matches!(x, Action::Copy) { copy() } }\n";
    assert_eq!(
        judged("crates/flux-app/src/menu.rs", reads),
        [
            "crates/flux-app/src/menu.rs:2: an `Action` is read: fn pick(x: Action) { if matches!(x, Action::Copy) { copy() } }"
        ]
    );
    assert_eq!(
        judged(
            "crates/flux-app/src/app/mouse.rs",
            "fn click(app: &mut App) { app.run_action(Action::Copy); }\n"
        ),
        [
            "crates/flux-app/src/app/mouse.rs:1: an `Action` is built: fn click(app: &mut App) { app.run_action(Action::Copy); }"
        ]
    );
}

#[test]
fn the_enum_under_another_name_is_found() {
    let found = |text: &str| judged("crates/flux-app/src/app/mouse.rs", text).len();
    assert_eq!(found("use crate::keys::Action as A;\n"), 1);
    assert_eq!(found("use crate::keys::Action::*;\n"), 1);
    assert_eq!(found("use crate::keys::Action::{Copy, Paste};\n"), 1);
    assert_eq!(found("use crate::keys::Action;\n"), 0);
    assert_eq!(found("use crate::keys::Area as A;\n"), 1);
    assert_eq!(found("use crate::keys::Area::*;\n"), 1);
    assert_eq!(found("use crate::keys::Area::{Tabs, View};\n"), 1);
    assert_eq!(found("use crate::keys::{Action, Area};\n"), 0);
}
